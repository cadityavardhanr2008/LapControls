//! Each program's own volume, the equalizer, quieter music while somebody speaks, sound levels, and the laptop's sound on a device.
//! For the equalizer, and for sound on a device instead of here, everything plays into an output that LapControls makes. LapControls listens
//! there and plays it on the real one. If it ends without tidying up, the next start does that.
use super::sound::{all, chosen, pactl, who};
use super::{App, BANDS, Band, Wish, bare_name, running, spectrum};
use serde_json::Value;
use std::collections::{HashMap, VecDeque};
use std::io::{Read, Write};
use std::process::{Child, Command, Stdio};
use std::sync::atomic::{AtomicBool, Ordering::Relaxed};
use std::sync::{Arc, Mutex, MutexGuard};

/// The output that LapControls makes.
pub(super) const OURS: &str = "lapcontrols";
const RATE: u32 = 48000;
/// Samples that are remembered: a third of a second.
const PAST: usize = 1 << 15;

/// The output in between, by its number, and the real one.
static BETWEEN: Mutex<Option<(String, String)>> = Mutex::new(None);

fn between() -> MutexGuard<'static, Option<(String, String)>> {
    BETWEEN.lock().unwrap_or_else(|broken| broken.into_inner())
}

pub(super) fn real() -> Option<String> {
    between().as_ref().map(|(_, real)| real.clone())
}

/// The mixer notices the new one by itself.
pub(super) fn play_on(uid: &str) {
    if let Some((_, real)) = between().as_mut() {
        *real = uid.into();
    }
}

fn streams(all: &Value) -> impl Iterator<Item = (u64, &Value)> {
    all["plays"].as_array().into_iter().flatten().filter(|p| p["properties"]["application.name"] != "LapControls").filter_map(|p| Some((p["index"].as_u64()?, p)))
}

fn move_all(to: &str) {
    for (n, _) in streams(&all()) {
        let _ = pactl(&["move-sink-input", &n.to_string(), to]);
    }
}

/// Puts the output in between in place.
fn step_in() -> Option<()> {
    if between().is_some() {
        return Some(());
    }
    let real = chosen(&all(), false)?;
    let number = pactl(&["load-module", "module-null-sink", &format!("sink_name={OURS}"), &format!("rate={RATE}"), "channels=2", "sink_properties=device.description=LapControls"]).ok()?;
    *between() = Some((number.trim().into(), real));
    pactl(&["set-default-sink", OURS]).ok()?;
    move_all(OURS);
    Some(())
}

/// Takes it away again, so that everything plays as before.
pub(super) fn let_go() {
    let Some((number, real)) = between().take() else { return };
    let _ = pactl(&["set-default-sink", &real]);
    move_all(&real);
    let _ = pactl(&["unload-module", &number]);
}

/// Runs in a thread of its own: what was heard, and the equalizer.
struct Line {
    past: Mutex<(VecDeque<f32>, usize)>,
    eq: Mutex<[f32; BANDS.len()]>,
    quiet: AtomicBool,
}

struct Running {
    from: String,
    to: Option<String>,
    ear: Child,
    mouth: Option<Child>,
}

impl Running {
    fn start(from: String, to: Option<String>, line: &Arc<Line>) -> Option<Self> {
        let tool = |name: &str, on: &str| {
            let mut c = Command::new(name);
            c.args(["--client-name=LapControls", &format!("--device={on}"), "--format=float32le", &format!("--rate={RATE}"), "--channels=2", "--latency-msec=20", "--raw"]).stderr(Stdio::null());
            c
        };
        let mut ear = tool("parec", &from).stdin(Stdio::null()).stdout(Stdio::piped()).spawn().ok()?;
        let mut mouth = to.as_ref().and_then(|to| tool("pacat", to).arg("--playback").stdin(Stdio::piped()).stdout(Stdio::null()).spawn().ok());
        let (mut hear, mut say, line) = (ear.stdout.take()?, mouth.as_mut().and_then(|m| m.stdin.take()), line.clone());
        std::thread::spawn(move || {
            let (mut bands, mut bytes) = ([Band::default(); BANDS.len()], [0u8; 480 * 8]);
            while hear.read_exact(&mut bytes).is_ok() {
                let mut now: Vec<f32> = bytes.chunks_exact(4).map(|b| f32::from_le_bytes([b[0], b[1], b[2], b[3]])).collect();
                {
                    let mut past = line.past.lock().unwrap_or_else(|broken| broken.into_inner());
                    past.0.extend(&now);
                    past.1 += now.len();
                    let more = past.0.len().saturating_sub(PAST);
                    past.0.drain(..more);
                }
                let Some(say) = &mut say else { continue };
                change(&mut bands, &line.eq.lock().unwrap_or_else(|broken| broken.into_inner())[..], &mut now);
                if line.quiet.load(Relaxed) {
                    now.fill(0.0);
                }
                let out: Vec<u8> = now.iter().flat_map(|v| v.to_le_bytes()).collect();
                if say.write_all(&out).is_err() {
                    break;
                }
            }
        });
        Some(Self { from, to, ear, mouth })
    }
}

impl Drop for Running {
    fn drop(&mut self) {
        for child in [Some(&mut self.ear), self.mouth.as_mut()].into_iter().flatten() {
            let _ = child.kill();
            let _ = child.wait();
        }
    }
}

/// The equalizer, for left and right in turn.
fn change(bands: &mut [Band], eq: &[f32], sound: &mut [f32]) {
    for ((band, db), hz) in bands.iter_mut().zip(eq).zip(BANDS) {
        if *db != band.db {
            band.tune(*db, hz, RATE as f32);
        }
    }
    for (n, x) in sound.iter_mut().enumerate() {
        for band in bands.iter_mut().filter(|b| b.db != 0.0) {
            *x = band.pass(n % 2, *x);
        }
        *x = x.clamp(-1.0, 1.0);
    }
}

pub struct Mixer {
    line: Arc<Line>,
    running: Option<Running>,
    /// how much of the sound listeners already have
    sent: usize,
    /// what LapControls gave each stream, in percent
    given: HashMap<u64, u32>,
}

/// The program behind a stream, as the rest of LapControls knows it.
fn owner(name: &str, stream: &Value, known: &[App]) -> App {
    let place = super::place_of(name).or_else(|| super::place_of(stream["properties"]["application.name"].as_str()?));
    known.iter().find(|a| Some(&a.id) == place.as_ref()).cloned().unwrap_or_else(|| match place {
        Some(id) => App { name: super::name_of(&id).unwrap_or_else(|| bare_name(&id).into()), id, pid: 0 },
        None => App { id: name.into(), name: name.into(), pid: 0 },
    })
}

impl Mixer {
    pub fn new() -> Self {
        // left behind by one that didn't end by itself
        let left = all()["sinks"].as_array().into_iter().flatten().find(|s| s["name"] == OURS).map(|s| s["owner_module"].to_string().trim_matches('"').to_string());
        if let Some(number) = left {
            let _ = pactl(&["unload-module", &number]);
        }
        Self { line: Arc::new(Line { past: Mutex::default(), eq: Mutex::default(), quiet: AtomicBool::new(false) }), running: None, sent: 0, given: HashMap::new() }
    }

    /// The programs that play something, and whether they are heard this moment.
    pub fn playing() -> Vec<(App, bool)> {
        let (all, known) = (all(), running());
        let mut found: Vec<(App, bool)> = vec![];
        for (_, stream) in streams(&all) {
            let (app, on) = (owner(&who(stream), stream, &known), stream["corked"] != true);
            match found.iter_mut().find(|(a, _)| a.id == app.id) {
                Some((_, playing)) => *playing |= on,
                None => found.push((app, on)),
            }
        }
        found.sort_by_cached_key(|(a, _)| a.name.to_lowercase());
        found
    }

    /// Makes what is heard match the wish. Cheap when nothing changed; called once a second and after every change.
    pub fn follow(&mut self, wish: &Wish) {
        if !wish.volumes.is_empty() || wish.voice.is_some() || !self.given.is_empty() {
            self.volumes(wish);
        }
        let changes = wish.eq.iter().any(|d| *d != 0.0) || wish.elsewhere;
        if !changes && !wish.watch {
            self.running = None;
            return let_go();
        }
        if changes { _ = step_in() } else { let_go() }
        *self.line.eq.lock().unwrap_or_else(|broken| broken.into_inner()) = wish.eq;
        self.line.quiet.store(wish.elsewhere, Relaxed);
        let Some(output) = chosen(&all(), false) else { return self.running = None };
        let (from, to) = if real().is_some() { (format!("{OURS}.monitor"), Some(output)) } else { (format!("{output}.monitor"), None) };
        let alive = self.running.as_mut().is_some_and(|r| r.from == from && r.to == to && matches!(r.ear.try_wait(), Ok(None)) && r.mouth.as_mut().is_none_or(|m| matches!(m.try_wait(), Ok(None))));
        if !alive {
            self.running = None;
            self.running = Running::start(from, to, &self.line);
        }
    }

    /// shortcut: the others are quieter for as long as the voice plays at all, also while it is silent; listen to it alone when that bothers somebody
    fn volumes(&mut self, wish: &Wish) {
        let (all, known) = (all(), running());
        let list: Vec<_> = streams(&all).map(|(n, s)| (n, owner(&who(s), s, &known).id, s["corked"] != true)).collect();
        let voice = wish.voice.as_ref().filter(|(app, _)| list.iter().any(|(_, id, on)| id == app && *on));
        self.given.retain(|n, _| list.iter().any(|(m, ..)| m == n));
        for (n, id, _) in &list {
            let duck = voice.filter(|(app, _)| app != id).map_or(1.0, |v| v.1);
            let want = (wish.volumes.get(id).copied().unwrap_or(1.0) * duck * 100.0).round() as u32;
            if self.given.get(n).copied().unwrap_or(100) != want && pactl(&["set-sink-input-volume", &n.to_string(), &format!("{want}%")]).is_ok() {
                if want == 100 { self.given.remove(n) } else { self.given.insert(*n, want) };
            }
        }
    }

    pub fn works(&self) -> bool {
        self.running.is_some() || !self.given.is_empty()
    }

    /// From low to high sounds, each 0 to 1.
    pub fn levels(&self, count: usize) -> Option<Vec<f32>> {
        self.running.as_ref()?;
        let past = self.line.past.lock().unwrap_or_else(|broken| broken.into_inner());
        let from = past.0.len().saturating_sub(4096) & !1;
        let both: Vec<f32> = past.0.iter().skip(from).copied().collect::<Vec<_>>().chunks_exact(2).map(|s| (s[0] + s[1]) / 2.0).collect();
        Some(spectrum(&both, RATE as f32, count))
    }

    /// The sound since the last time, as 16 bits for left and right in turn, and how many of those pairs are a second.
    pub fn sound(&mut self) -> Option<(Vec<u8>, u32)> {
        self.running.as_ref()?;
        let past = self.line.past.lock().unwrap_or_else(|broken| broken.into_inner());
        let new = (past.1 - self.sent.min(past.1)).min(past.0.len()).min(PAST / 2);
        self.sent = past.1;
        let words = past.0.iter().skip(past.0.len() - new).flat_map(|v| ((v.clamp(-1.0, 1.0) * 32767.0) as i16).to_le_bytes());
        Some((words.collect(), RATE))
    }
}

/// Linux lets every program of a person hear what the laptop plays.
pub fn may_hear() -> Option<bool> {
    Some(true)
}

pub fn ask_to_hear(then: impl Fn(bool) + 'static) -> Result<(), String> {
    then(true);
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_equalizer_lifts_only_what_it_should() {
        let tone = |hz: f32| (0..RATE as usize).flat_map(|n| [(std::f32::consts::TAU * hz * n as f32 / RATE as f32).sin() * 0.1; 2]).collect::<Vec<f32>>();
        let loud = |s: &[f32]| s[s.len() / 2..].iter().fold(0f32, |m, v| m.max(v.abs()));
        let mut eq = [0f32; BANDS.len()];
        eq[5] = 12.0; // 1000 Hz
        for (hz, more) in [(1000.0, 3.5..4.5), (60.0, 0.9..1.1)] {
            let mut sound = tone(hz);
            change(&mut [Band::default(); BANDS.len()], &eq, &mut sound);
            assert!(more.contains(&(loud(&sound) / 0.1)), "{hz}: {}", loud(&sound) / 0.1);
        }
    }

    /// Run with a sound server of its own: `cargo test the_whole_way -- --ignored`
    #[test]
    #[ignore = "changes where this laptop plays"]
    fn the_whole_way_through_the_equalizer() {
        let before = chosen(&all(), false).unwrap();
        let mut tone = Command::new("sh").args(["-c", "gst-launch-1.0 -q audiotestsrc freq=1000 volume=0.2 ! audioconvert ! pulsesink client-name=tone"]).spawn().unwrap();
        std::thread::sleep(std::time::Duration::from_secs(1));
        let mut mixer = Mixer::new();
        let mut wish = Wish { watch: true, ..Wish::default() };
        let step = |mixer: &mut Mixer, wish: &Wish| { mixer.follow(wish); std::thread::sleep(std::time::Duration::from_millis(900)); mixer.follow(wish) };
        step(&mut mixer, &wish);
        let heard = mixer.levels(24).unwrap();
        assert!(real().is_none() && heard.iter().copied().fold(0.0, f32::max) > 0.5, "{heard:?}");
        assert!(!mixer.sound().unwrap().0.is_empty());
        wish.eq[5] = 6.0;
        step(&mut mixer, &wish);
        assert_eq!((real(), chosen(&all(), false)), (Some(before.clone()), Some(before.clone())));
        assert!(mixer.levels(24).unwrap().iter().copied().fold(0.0, f32::max) > 0.5);
        wish = Wish { volumes: Mixer::playing().into_iter().map(|(a, _)| (a.id, 0.5)).collect(), ..Wish::default() };
        assert_eq!(wish.volumes.len(), 1);
        step(&mut mixer, &wish);
        std::thread::sleep(std::time::Duration::from_secs(1));
        let now = all();
        assert_eq!((now["out"].as_str(), streams(&now).next().and_then(|(_, s)| super::super::sound::level(s))), (Some(before.as_str()), Some(50)));
        tone.kill().unwrap();
        tone.wait().unwrap();
        let _ = Command::new("pkill").args(["-f", "client-name=tone"]).status();
    }
}
