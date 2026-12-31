//! Each program's own volume, the equalizer, quieter music while somebody speaks, sound levels, and the Mac's sound on a device.
//! macOS 14.2 and later let a program tap what others play. The tapped programs fall silent while LapControls listens, and
//! LapControls plays them again, changed. If it stops for any reason, macOS lets them be heard as before.
use super::control::hidden;
use super::sound::{myself, players, rate, uid_of_output};
use super::{App, BANDS, Band, Wish, name_of, running, spectrum, tidy};
use block2::RcBlock;
use objc2::rc::{Allocated, Retained};
use objc2::runtime::{AnyClass, AnyObject};
use objc2::msg_send;
use objc2_core_foundation::{CFDictionary, CFString};
use objc2_foundation::{NSArray, NSData, NSJSONReadingOptions, NSJSONSerialization, NSNumber, NSString, NSUUID};
use serde_json::json;
use std::collections::BTreeMap;
use std::ffi::c_void;
use std::path::Path;
use std::ptr::null;
use std::sync::atomic::{AtomicU32, AtomicUsize, Ordering::Relaxed};
use std::sync::Arc;

/// One more than how many programs can have their own volume at the same time.
const TAPS: usize = 24;
/// Samples that are remembered for the levels and for listening: a third of a second.
const PAST: usize = 1 << 15;

// ---- the calculating, which knows nothing about macOS
/// Written by everyone, read by the audio thread, which must never wait for a lock.
struct Shared {
    /// how loud each tap is played, 0 to 1
    gain: [AtomicU32; TAPS],
    /// decibels for each band
    eq: [AtomicU32; BANDS.len()],
    /// how much of the others is left while the voice speaks
    duck: AtomicU32,
    /// 0 while a device plays the sound instead
    here: AtomicU32,
    /// left and right in turn, over and over
    past: Vec<AtomicU32>,
    /// how many samples were ever written
    written: AtomicUsize,
}

fn get(a: &AtomicU32) -> f32 {
    f32::from_bits(a.load(Relaxed))
}
fn put(a: &AtomicU32, v: f32) {
    a.store(v.to_bits(), Relaxed);
}

impl Shared {
    fn new() -> Self {
        let ones = || AtomicU32::new(1f32.to_bits());
        Self { gain: std::array::from_fn(|_| ones()), eq: Default::default(), duck: ones(), here: ones(), past: (0..PAST).map(|_| AtomicU32::new(0)).collect(), written: AtomicUsize::new(0) }
    }
}



/// What the audio thread works with. Nobody else touches it.
struct Work {
    shared: Arc<Shared>,
    rate: f32,
    /// what is played again; the taps that are only listened to are heard anyway
    play: Vec<bool>,
    voice: Option<usize>,
    bands: [Band; BANDS.len()],
    now: [f32; TAPS],
    speaking: f32,
    quiet: f32,
}

impl Work {
    fn new(shared: Arc<Shared>, rate: f32, play: Vec<bool>, voice: Option<usize>) -> Self {
        Self { shared, rate, play, voice, bands: Default::default(), now: [0.0; TAPS], speaking: 0.0, quiet: 1.0 }
    }

    /// Mixes one moment of all taps into left and right, for `frames` moments. `take(tap, frame)` gives what a tap heard.
    fn mix(&mut self, frames: usize, take: impl Fn(usize, usize) -> [f32; 2], mut give: impl FnMut(usize, [f32; 2])) {
        for (band, (db, hz)) in self.bands.iter_mut().zip(self.shared.eq.iter().zip(BANDS)) {
            let db = get(db).clamp(-12.0, 12.0);
            if db != band.db {
                band.tune(db, hz, self.rate);
            }
        }
        let (duck, here) = (get(&self.shared.duck).clamp(0.0, 1.0), get(&self.shared.here));
        let (soon, slow) = (1.0 / (0.01 * self.rate), 1.0 / (0.35 * self.rate));
        let mut at = self.shared.written.load(Relaxed);
        for frame in 0..frames {
            if let Some(voice) = self.voice {
                let [l, r] = take(voice, frame);
                let loud = l.abs().max(r.abs());
                self.speaking = if loud > self.speaking { loud } else { self.speaking * (1.0 - slow) };
                let want = if self.speaking > 0.012 { duck } else { 1.0 };
                self.quiet += (want - self.quiet) * if want < self.quiet { soon * 0.3 } else { slow };
            }
            let (mut heard, mut out) = ([0f32; 2], [0f32; 2]);
            for (tap, play) in self.play.iter().enumerate() {
                // volumes glide, so nobody hears a click
                self.now[tap] += (get(&self.shared.gain[tap]).clamp(0.0, 1.5) - self.now[tap]) * soon;
                let quiet = if self.voice.is_some_and(|v| v != tap) { self.quiet } else { 1.0 };
                let sample = take(tap, frame).map(|x| x * self.now[tap] * quiet);
                heard = [heard[0] + sample[0], heard[1] + sample[1]];
                if *play {
                    out = [out[0] + sample[0], out[1] + sample[1]];
                }
            }
            for (side, x) in out.iter_mut().enumerate() {
                for band in self.bands.iter_mut().filter(|b| b.db != 0.0) {
                    *x = band.pass(side, *x);
                }
                *x = x.clamp(-1.0, 1.0) * here;
                put(&self.shared.past[(at + side) % PAST], heard[side]);
            }
            at += 2;
            give(frame, out);
        }
        self.shared.written.store(at, Relaxed);
    }
}


// ---- macOS
type Sides = unsafe extern "C" fn(u32, *const c_void, *const Buffers, *const c_void, *mut Buffers, *const c_void, *mut c_void) -> i32;

#[link(name = "CoreAudio", kind = "framework")]
unsafe extern "C" {
    fn AudioHardwareCreateAggregateDevice(about: &CFDictionary, id: *mut u32) -> i32;
    fn AudioHardwareDestroyAggregateDevice(id: u32) -> i32;
    fn AudioDeviceCreateIOProcID(id: u32, work: Sides, client: *mut c_void, made: *mut *mut c_void) -> i32;
    fn AudioDeviceDestroyIOProcID(id: u32, work: *mut c_void) -> i32;
    fn AudioDeviceStart(id: u32, work: *mut c_void) -> i32;
    fn AudioDeviceStop(id: u32, work: *mut c_void) -> i32;
}

#[repr(C)]
#[derive(Clone, Copy)]
struct Buffer {
    channels: u32,
    bytes: u32,
    data: *mut f32,
}
#[repr(C)]
struct Buffers {
    count: u32,
    first: [Buffer; 1],
}

/// SAFETY: `all` has to be a list from CoreAudio, or null.
unsafe fn buffers<'a>(all: *const Buffers) -> &'a [Buffer] {
    if all.is_null() { &[] } else { unsafe { std::slice::from_raw_parts((&raw const (*all).first).cast(), (*all).count as usize) } }
}

unsafe extern "C" fn sides(_: u32, _: *const c_void, input: *const Buffers, _: *const c_void, output: *mut Buffers, _: *const c_void, work: *mut c_void) -> i32 {
    // SAFETY: `work` is the box that Mixer keeps until this has been stopped, and the buffers are as large as they say
    unsafe {
        let work = &mut *work.cast::<Work>();
        let (all, out) = (buffers(input), buffers(output));
        // a microphone in the same device comes first, the taps are last
        let taps = &all[all.len().saturating_sub(work.play.len())..];
        let frames = |b: &Buffer| b.bytes as usize / 4 / b.channels.max(1) as usize;
        for b in out.iter().filter(|b| !b.data.is_null()) {
            b.data.write_bytes(0, b.bytes as usize / 4);
        }
        let count = taps.iter().chain(out).map(frames).min().unwrap_or(0);
        let take = |tap: usize, frame: usize| match taps.get(tap) {
            Some(b) if !b.data.is_null() => {
                let at = b.data.add(frame * b.channels as usize);
                [*at, if b.channels > 1 { *at.add(1) } else { *at }]
            }
            _ => [0.0; 2],
        };
        work.mix(count, take, |frame, sample| {
            let mut side = 0;
            for b in out.iter().filter(|b| !b.data.is_null()) {
                for channel in 0..b.channels as usize {
                    if side < 2 {
                        *b.data.add(frame * b.channels as usize + channel) = sample[side];
                    }
                    side += 1;
                }
            }
        });
    }
    0
}

/// Which programs are tapped, and whether LapControls plays them itself.
#[derive(Clone, PartialEq)]
struct Tap {
    app: String,
    /// CoreAudio's numbers; for the rest of the sound, those that are left out
    ids: Vec<u32>,
    rest: bool,
    play: bool,
}

/// Taps, with a device of our own around them that only LapControls can see.
struct Running {
    taps: Vec<Tap>,
    output: String,
    made: Vec<u32>,
    device: u32,
    work: *mut c_void,
    state: *mut Work,
    rate: f32,
}
// SAFETY: the pointers are only used to stop and free, by whoever owns this
unsafe impl Send for Running {}

fn library<T: Copy>(name: &std::ffi::CStr) -> Option<T> {
    // SAFETY: only used below, with the types from Apple's headers
    unsafe { hidden("/System/Library/Frameworks/CoreAudio.framework/CoreAudio", name) }
}

impl Running {
    fn start(taps: Vec<Tap>, output: String, voice: Option<usize>, shared: &Arc<Shared>) -> Option<Self> {
        let create: unsafe extern "C" fn(&AnyObject, *mut u32) -> i32 = library(c"AudioHardwareCreateProcessTap")?;
        let mut new = Self { output, made: vec![], device: 0, work: std::ptr::null_mut(), state: std::ptr::null_mut(), rate: 48000.0, taps };
        let mut names = vec![];
        for tap in &new.taps {
            let ids = NSArray::from_retained_slice(&tap.ids.iter().map(|id| NSNumber::new_u32(*id)).collect::<Vec<_>>());
            let mut id = 0;
            // SAFETY: the class and its methods are those of CATapDescription.h
            unsafe {
                let class = AnyClass::get(c"CATapDescription")?;
                let empty: Allocated<AnyObject> = msg_send![class, alloc];
                let about: Retained<AnyObject> = if tap.rest { msg_send![empty, initStereoGlobalTapButExcludeProcesses: &*ids] } else { msg_send![empty, initStereoMixdownOfProcesses: &*ids] };
                let _: () = msg_send![&*about, setName: &*NSString::from_str("LapControls")];
                let _: () = msg_send![&*about, setPrivate: true];
                let _: () = msg_send![&*about, setMuteBehavior: if tap.play { 2isize } else { 0 }]; // 2: silent for as long as we listen
                if create(&about, &mut id) != 0 {
                    return None; // what was made so far is taken down by Drop
                }
                let uuid: Retained<NSUUID> = msg_send![&*about, UUID];
                names.push(uuid.UUIDString().to_string());
            }
            new.made.push(id);
        }
        let about = json!({
            "uid": format!("app.lapcontrols.{:x}", getrandom::u64().ok()?), "name": "LapControls", "master": new.output, "private": true, "stacked": false, "tapautostart": true,
            "subdevices": [{ "uid": new.output, "channels-in": 0 }], "taps": names.iter().map(|n| json!({ "uid": n, "drift": true })).collect::<Vec<_>>(),
        });
        // SAFETY: a dictionary made from an object, and pointers that outlive the calls; `state` stays until Drop
        unsafe {
            let about = NSJSONSerialization::JSONObjectWithData_options_error(&NSData::with_bytes(about.to_string().as_bytes()), NSJSONReadingOptions::empty()).ok()?;
            if AudioHardwareCreateAggregateDevice(&*Retained::as_ptr(&about).cast::<CFDictionary>(), &mut new.device) != 0 {
                return None;
            }
            new.rate = rate(new.device) as f32;
            new.state = Box::into_raw(Box::new(Work::new(shared.clone(), new.rate, new.taps.iter().map(|t| t.play).collect(), voice)));
            if AudioDeviceCreateIOProcID(new.device, sides, new.state.cast(), &mut new.work) != 0 || AudioDeviceStart(new.device, new.work) != 0 {
                return None;
            }
        }
        Some(new)
    }
}

impl Drop for Running {
    fn drop(&mut self) {
        // SAFETY: each is taken down once, the user of the memory before the memory
        unsafe {
            if !self.work.is_null() {
                AudioDeviceStop(self.device, self.work);
                AudioDeviceDestroyIOProcID(self.device, self.work);
            }
            if self.device != 0 {
                AudioHardwareDestroyAggregateDevice(self.device);
            }
            if let Some(destroy) = library::<unsafe extern "C" fn(u32) -> i32>(c"AudioHardwareDestroyProcessTap") {
                for tap in &self.made {
                    destroy(*tap);
                }
            }
            if !self.state.is_null() {
                drop(Box::from_raw(self.state));
            }
        }
    }
}


/// `[identifier or path, name]`, or a helper's name if it belongs to no program.
fn owner(bundle: &str, pid: i32, running: &[App]) -> App {
    if let Some(app) = running.iter().find(|a| a.pid == pid) {
        return app.clone();
    }
    let name = name_of(bundle).unwrap_or_else(|| bundle.rsplit('.').next().unwrap_or_default().to_string());
    let name = name.split(" Helper").next().unwrap_or_default().to_string(); // browsers play through helpers of their own
    running.iter().find(|a| a.name == name || Path::new(&a.id).file_stem().is_some_and(|s| *s == *name)).cloned().unwrap_or(App { id: if name.is_empty() { bundle.into() } else { name.clone() }, name, pid })
}

pub struct Mixer {
    shared: Arc<Shared>,
    running: Option<Running>,
    /// how much of the sound listeners already have
    sent: usize,
    failed: Option<(Vec<Tap>, String)>,
}

impl Mixer {
    pub fn new() -> Self {
        Self { shared: Arc::new(Shared::new()), running: None, sent: 0, failed: None }
    }

    /// The programs that play something: their identifier, name, and whether they are heard this moment.
    pub fn playing() -> Vec<(App, bool)> {
        tidy(|| {
            let running = running();
            let mut all: Vec<(App, bool)> = vec![];
            for p in players() {
                let app = owner(&p.bundle, p.pid, &running);
                if app.name.is_empty() {
                    continue;
                }
                match all.iter_mut().find(|(a, _)| a.id == app.id) {
                    Some((_, playing)) => *playing |= p.playing,
                    None => all.push((app, p.playing)),
                }
            }
            all.sort_by_cached_key(|(a, _)| a.name.to_lowercase());
            all
        })
    }

    /// Makes what is heard match the wish. Cheap when nothing changed; called once a second and after every change.
    pub fn follow(&mut self, wish: &Wish) {
        let changes = !wish.volumes.is_empty() || wish.voice.is_some() || wish.eq.iter().any(|d| *d != 0.0) || wish.elsewhere;
        let Some(output) = uid_of_output().filter(|_| (changes || wish.watch) && may_hear() == Some(true)) else {
            self.running = None;
            return;
        };
        let (taps, voice) = tidy(|| {
            let (programs, all) = (running(), players());
            let mut groups: BTreeMap<String, Vec<u32>> = BTreeMap::new();
            for p in &all {
                groups.entry(owner(&p.bundle, p.pid, &programs).id).or_default().push(p.id);
            }
            let voice = wish.voice.as_ref().map(|(app, _)| app).filter(|app| groups.contains_key(*app));
            let apart = groups.iter().filter(|(app, _)| wish.volumes.contains_key(*app) || voice == Some(app)).take(TAPS - 1);
            let mut taps: Vec<Tap> = apart.map(|(app, ids)| Tap { app: app.clone(), ids: ids.clone(), rest: false, play: true }).collect();
            let play = wish.eq.iter().any(|d| *d != 0.0) || voice.is_some() || wish.elsewhere;
            if play || wish.watch {
                let mut not: Vec<u32> = taps.iter().flat_map(|t| t.ids.clone()).chain(myself()).collect();
                not.sort_unstable();
                taps.push(Tap { app: String::new(), ids: not, rest: true, play });
            }
            let voice = voice.and_then(|v| taps.iter().position(|t| t.app == *v));
            (taps, voice)
        });
        for (gain, tap) in self.shared.gain.iter().zip(&taps) {
            put(gain, wish.volumes.get(&tap.app).copied().unwrap_or(1.0));
        }
        for (band, db) in self.shared.eq.iter().zip(wish.eq) {
            put(band, db);
        }
        put(&self.shared.duck, wish.voice.as_ref().map_or(1.0, |v| v.1));
        put(&self.shared.here, if wish.elsewhere { 0.0 } else { 1.0 });
        if taps.is_empty() {
            self.running = None;
        } else if self.running.as_ref().is_none_or(|r| r.taps != taps || r.output != output) {
            self.running = None; // before the new one, or the old taps would hear each other
            if self.failed.as_ref().is_some_and(|(t, o)| *t == taps && *o == output) {
                return; // it did not work a moment ago either
            }
            self.running = Running::start(taps.clone(), output.clone(), voice, &self.shared);
            self.failed = self.running.is_none().then_some((taps, output));
            self.sent = self.shared.written.load(Relaxed);
        }
    }

    pub fn works(&self) -> bool {
        self.running.is_some()
    }

    /// From low to high sounds, each 0 to 1.
    pub fn levels(&self, count: usize) -> Option<Vec<f32>> {
        let r = self.running.as_ref()?;
        let end = self.shared.written.load(Relaxed);
        let sample = |n: usize| get(&self.shared.past[n % PAST]);
        let both: Vec<f32> = (0..2048).map(|i| (end + PAST - 4096 + i * 2) % PAST).map(|at| (sample(at) + sample(at + 1)) / 2.0).collect();
        Some(spectrum(&both, r.rate, count))
    }

    /// The sound since the last time, as 16 bits for left and right in turn, and how many of those pairs are a second.
    pub fn sound(&mut self) -> Option<(Vec<u8>, u32)> {
        let r = self.running.as_ref()?;
        let end = self.shared.written.load(Relaxed);
        let from = self.sent.max(end.saturating_sub(PAST / 2));
        self.sent = end;
        let word = |n: usize| ((get(&self.shared.past[n % PAST]).clamp(-1.0, 1.0) * 32767.0) as i16).to_le_bytes();
        Some(((from..end).flat_map(word).collect(), r.rate as u32))
    }
}

/// Whether this macOS lets programs hear others at all: 14.2 and later.
pub fn can_hear() -> bool {
    library::<*mut c_void>(c"AudioHardwareCreateProcessTap").is_some()
}

/// True or false once the person decided, nothing before that.
pub fn may_hear() -> Option<bool> {
    library::<*mut c_void>(c"AudioHardwareCreateProcessTap")?;
    // SAFETY: takes a string and no options
    let known = unsafe {
        let ask: unsafe extern "C" fn(&CFString, *const c_void) -> i32 = hidden("/System/Library/PrivateFrameworks/TCC.framework/TCC", c"TCCAccessPreflight")?;
        ask(&CFString::from_static_str("kTCCServiceAudioCapture"), null())
    };
    match known {
        0 => Some(true),
        1 => Some(false),
        _ => None,
    }
}

/// Shows macOS's question. `then` hears when it was answered.
pub fn ask_to_hear(then: impl Fn(bool) + 'static) -> Result<(), String> {
    if library::<*mut c_void>(c"AudioHardwareCreateProcessTap").is_none() {
        return Err("This needs macOS 14.2 or later".into());
    }
    if may_hear() == Some(false) {
        super::open("x-apple.systempreferences:com.apple.preference.security?Privacy_AudioCapture");
        return Err("On your Mac, allow LapControls in System Settings, Privacy & Security, Screen & System Audio Recording".into());
    }
    let answer = RcBlock::new(move |yes: u8| then(yes != 0));
    // SAFETY: takes a string, no options, and a block that is copied
    unsafe {
        let ask: unsafe extern "C" fn(&CFString, *const c_void, &block2::Block<dyn Fn(u8)>) = hidden("/System/Library/PrivateFrameworks/TCC.framework/TCC", c"TCCAccessRequest").ok_or("This macOS can’t be asked")?;
        ask(&CFString::from_static_str("kTCCServiceAudioCapture"), null(), &answer);
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    const RATE: f32 = 48000.0;

    /// A tone of `hz` through the mixer, and how loud it is in the end.
    fn through(work: &mut Work, hz: f32, others: [f32; 2]) -> f32 {
        let tone = |n: usize| (std::f32::consts::TAU * hz * n as f32 / RATE).sin();
        let mut most = 0f32;
        work.mix(RATE as usize, |tap, n| [tone(n) * others[tap]; 2], |n, out| if n > 40000 { most = most.max(out[0].abs()) });
        most
    }

    #[test]
    fn volumes_and_the_equalizer_change_what_they_should() {
        let shared = Arc::new(Shared::new());
        let mut work = Work::new(shared.clone(), RATE, vec![true, true], None);
        put(&shared.gain[0], 0.25);
        assert!((through(&mut work, 1000.0, [0.4, 0.0]) - 0.1).abs() < 0.002);
        put(&shared.gain[0], 1.0);
        put(&shared.eq[5], 6.0); // twice as loud around 1000 Hz
        assert!((through(&mut work, 1000.0, [0.2, 0.0]) - 0.4).abs() < 0.01);
        assert!((through(&mut work, 60.0, [0.2, 0.0]) - 0.2).abs() < 0.01, "and nowhere else");
        assert!(through(&mut work, 1000.0, [1.0, 1.0]) <= 1.0, "never past what a speaker can do");
    }

    #[test]
    fn others_get_quieter_while_the_voice_speaks() {
        let shared = Arc::new(Shared::new());
        put(&shared.duck, 0.2);
        let mut work = Work::new(shared.clone(), RATE, vec![true, true], Some(0));
        assert!((through(&mut work, 500.0, [0.0, 0.5]) - 0.5).abs() < 0.01, "nobody speaks");
        assert!((through(&mut work, 500.0, [0.1, 0.5]) - 0.2).abs() < 0.02, "the voice as it is, the others at a fifth");
        through(&mut work, 500.0, [0.0, 0.5]);
        through(&mut work, 500.0, [0.0, 0.5]);
        assert!(through(&mut work, 500.0, [0.0, 0.5]) > 0.45, "and back again");
    }

    #[test]
    fn only_listening_plays_nothing_twice() {
        let shared = Arc::new(Shared::new());
        let mut work = Work::new(shared.clone(), RATE, vec![false], None);
        assert_eq!(through(&mut work, 440.0, [0.5, 0.0]), 0.0);
        assert!(shared.past.iter().any(|s| get(s) > 0.4), "but it is heard");
    }


    #[test]
    fn programs_that_play_have_names() {
        for (app, playing) in Mixer::playing() {
            println!("{} {} {playing}", app.name, app.id);
            assert!(!app.name.is_empty());
        }
        println!("may hear: {:?}", may_hear());
        // without the person's yes, no program may be touched
        if may_hear() != Some(true) {
            let mut mixer = Mixer::new();
            mixer.follow(&Wish { eq: [3.0; 10], ..Wish::default() });
            assert!(!mixer.works());
        }
    }
}
