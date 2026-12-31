//! The volume of each program, the moving bars, and the sound for a device to listen to.
//! Windows lets nobody change the sound itself without a driver, so there is no equalizer here.
use super::apps::file_of;
use super::sound::{all, devices, in_use, streams, uid};
use super::{App, Wish, com, name_of, place_of, spectrum};
use std::collections::{HashSet, VecDeque};
use std::sync::atomic::{AtomicBool, Ordering::Relaxed};
use std::sync::{Arc, Mutex};
use std::time::Duration;
use windows::Win32::Media::Audio::*;
use windows::Win32::System::Com::{CLSCTX_ALL, CoTaskMemFree};

/// So much of the past is kept, as left and right in turn.
const PAST: usize = 48000;

#[derive(Default)]
struct Line {
    /// the sound, and how much of it there ever was
    past: Mutex<(VecDeque<f32>, usize)>,
    over: AtomicBool,
    rate: Mutex<u32>,
}

/// Listens to one output.
struct Running {
    on: String,
    line: Arc<Line>,
}

impl Drop for Running {
    fn drop(&mut self) {
        self.line.over.store(true, Relaxed);
    }
}

pub struct Mixer {
    running: Option<Running>,
    sent: usize,
    /// the programs that LapControls made louder or quieter
    given: HashSet<String>,
}

/// It was LapControls that made the laptop silent, because the sound is on a device.
static SILENCED: AtomicBool = AtomicBool::new(false);

fn silence(on: bool) {
    if SILENCED.load(Relaxed) != on && (!on || !super::muted()) {
        super::mute(on);
        SILENCED.store(on, Relaxed);
    }
}

/// Lets the laptop be heard again.
pub(super) fn let_go() {
    silence(false);
}

fn owner(pid: u32) -> App {
    let file = file_of(pid);
    match place_of(&file) {
        Some(id) => App { name: name_of(&id).unwrap_or_default(), id, pid: pid as i32 },
        None => App { name: super::bare_name(&file).into(), id: file, pid: pid as i32 },
    }
}

/// Every output counts, because each program may have its own.
fn playing_now() -> Vec<(App, ISimpleAudioVolume, bool)> {
    devices(false).iter().flat_map(streams).map(|(pid, knob, on)| (owner(pid), knob, on)).filter(|(a, ..)| !a.id.is_empty()).collect()
}

/// Passes on what the output plays, until it is told to stop.
fn listen(line: &Line) -> Option<()> {
    com();
    let output = in_use(false)?;
    // SAFETY: Windows makes the objects; each packet is read only as far as it says, then given back
    unsafe {
        let client: IAudioClient = output.Activate(CLSCTX_ALL, None).ok()?;
        let kind = client.GetMixFormat().ok()?;
        let (sides, rate, bits) = ((*kind).nChannels as usize, (*kind).nSamplesPerSec, (*kind).wBitsPerSample);
        let begun = client.Initialize(AUDCLNT_SHAREMODE_SHARED, AUDCLNT_STREAMFLAGS_LOOPBACK, 2_000_000, 0, kind, None);
        CoTaskMemFree(Some(kind.cast()));
        begun.ok()?;
        // what Windows mixes is always in this form
        if bits != 32 || sides == 0 { return None }
        *line.rate.lock().unwrap_or_else(|broken| broken.into_inner()) = rate;
        let ear: IAudioCaptureClient = client.GetService().ok()?;
        client.Start().ok()?;
        while !line.over.load(Relaxed) {
            std::thread::sleep(Duration::from_millis(10));
            while ear.GetNextPacketSize().ok()? > 0 {
                let (mut data, mut count, mut about) = (std::ptr::null_mut(), 0, 0);
                ear.GetBuffer(&mut data, &mut count, &mut about, None, None).ok()?;
                let silent = data.is_null() || about & AUDCLNT_BUFFERFLAGS_SILENT.0 as u32 != 0;
                let sound = if silent { &[] } else { std::slice::from_raw_parts(data.cast::<f32>(), count as usize * sides) };
                {
                    let mut past = line.past.lock().unwrap_or_else(|broken| broken.into_inner());
                    match silent {
                        true => past.0.extend(std::iter::repeat_n(0.0, count as usize * 2)),
                        false => past.0.extend(sound.chunks_exact(sides).flat_map(|s| [s[0], s[1.min(sides - 1)]])),
                    }
                    past.1 += count as usize * 2;
                    let more = past.0.len().saturating_sub(PAST);
                    past.0.drain(..more);
                }
                ear.ReleaseBuffer(count).ok()?;
            }
        }
        let _ = client.Stop();
    }
    Some(())
}

impl Mixer {
    pub fn new() -> Self {
        Self { running: None, sent: 0, given: HashSet::new() }
    }

    /// The programs that play something, and whether they are heard this moment.
    pub fn playing() -> Vec<(App, bool)> {
        let mut found: Vec<(App, bool)> = vec![];
        for (app, _, on) in playing_now() {
            match found.iter_mut().find(|(a, _)| a.id == app.id) {
                Some((_, playing)) => *playing |= on,
                None => found.push((app, on)),
            }
        }
        found.sort_by_cached_key(|(a, _)| a.name.to_lowercase());
        found
    }

    /// Makes what is heard match the wish. Called once a second and after every change.
    pub fn follow(&mut self, wish: &Wish) {
        if !wish.volumes.is_empty() || wish.voice.is_some() || !self.given.is_empty() {
            self.volumes(wish);
        }
        silence(wish.elsewhere);
        if !wish.elsewhere && !wish.watch {
            return self.running = None;
        }
        let Some(on) = all().and_then(|_| in_use(false)).map(|d| uid(&d)) else { return self.running = None };
        if self.running.as_ref().is_none_or(|r| r.on != on || r.line.over.load(Relaxed)) {
            let line = Arc::new(Line::default());
            self.sent = 0;
            self.running = Some(Running { on, line: line.clone() });
            std::thread::spawn(move || {
                let _ = listen(&line);
                line.over.store(true, Relaxed);
            });
        }
    }

    /// Windows can't make a program louder than it is by itself. The others are quieter for as long as the voice plays at all.
    fn volumes(&mut self, wish: &Wish) {
        let list = playing_now();
        let voice = wish.voice.as_ref().filter(|(app, _)| list.iter().any(|(a, _, on)| a.id == *app && *on));
        for (app, knob, _) in &list {
            let duck = voice.filter(|(v, _)| *v != app.id).map_or(1.0, |v| v.1);
            let want = (wish.volumes.get(&app.id).copied().unwrap_or(1.0) * duck).clamp(0.0, 1.0);
            // what LapControls never touched keeps the volume the person gave it in Windows
            if want < 1.0 || self.given.contains(&app.id) || wish.volumes.contains_key(&app.id) {
                // SAFETY: a plain number
                unsafe { if knob.GetMasterVolume().is_ok_and(|v| (v - want).abs() > 0.005) { _ = knob.SetMasterVolume(want, std::ptr::null()) } };
                if want < 1.0 { self.given.insert(app.id.clone()) } else { self.given.remove(&app.id) };
            }
        }
    }

    pub fn works(&self) -> bool {
        self.running.is_some() || !self.given.is_empty()
    }

    /// From low to high sounds, each 0 to 1.
    pub fn levels(&self, count: usize) -> Option<Vec<f32>> {
        let line = &self.running.as_ref()?.line;
        let rate = *line.rate.lock().unwrap_or_else(|broken| broken.into_inner());
        let past = line.past.lock().unwrap_or_else(|broken| broken.into_inner());
        let from = past.0.len().saturating_sub(4096) & !1;
        let both: Vec<f32> = past.0.iter().skip(from).copied().collect::<Vec<_>>().chunks_exact(2).map(|s| (s[0] + s[1]) / 2.0).collect();
        (rate > 0).then(|| spectrum(&both, rate as f32, count))
    }

    /// The sound since the last time, as 16 bits for left and right in turn, and how many of those pairs are a second.
    pub fn sound(&mut self) -> Option<(Vec<u8>, u32)> {
        let line = &self.running.as_ref()?.line;
        let rate = *line.rate.lock().unwrap_or_else(|broken| broken.into_inner());
        let past = line.past.lock().unwrap_or_else(|broken| broken.into_inner());
        let new = (past.1 - self.sent.min(past.1)).min(past.0.len()).min(PAST / 2);
        self.sent = past.1;
        let words = past.0.iter().skip(past.0.len() - new).flat_map(|v| ((v.clamp(-1.0, 1.0) * 32767.0) as i16).to_le_bytes());
        (rate > 0).then(|| (words.collect(), rate))
    }
}

impl Drop for Mixer {
    fn drop(&mut self) {
        let_go();
    }
}

/// Windows lets every program hear what the laptop plays.
pub fn may_hear() -> Option<bool> {
    Some(true)
}

pub fn ask_to_hear(then: impl Fn(bool) + 'static) -> Result<(), String> {
    then(true);
    Ok(())
}
