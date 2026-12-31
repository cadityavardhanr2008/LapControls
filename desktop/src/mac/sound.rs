//! Speakers, microphones and cameras, through CoreAudio and CoreMediaIO.
use super::{Sounding, Way, looks};
use objc2_core_foundation::{CFRetained, CFString};
use std::ffi::c_void;
use std::ptr::{NonNull, null, null_mut};
use std::sync::{Mutex, OnceLock};
use std::sync::atomic::{AtomicBool, Ordering::Relaxed};

#[repr(C)]
struct Address(u32, u32, u32);

const fn at(name: &[u8; 4]) -> Address {
    Address(u32::from_be_bytes(*name), GLOBAL, 0)
}
const fn of(name: &[u8; 4], side: u32) -> Address {
    Address(u32::from_be_bytes(*name), side, 0)
}

type Heard = extern "C" fn(u32, u32, *const Address, *mut c_void) -> i32;
type Size = unsafe extern "C" fn(u32, *const Address, u32, *const c_void, *mut u32) -> i32;

#[link(name = "CoreAudio", kind = "framework")]
unsafe extern "C" {
    fn AudioObjectGetPropertyDataSize(id: u32, at: *const Address, qualifiers: u32, qualifier: *const c_void, size: *mut u32) -> i32;
    fn AudioObjectGetPropertyData(id: u32, at: *const Address, qualifiers: u32, qualifier: *const c_void, size: *mut u32, data: *mut c_void) -> i32;
    fn AudioObjectAddPropertyListener(id: u32, at: *const Address, heard: Heard, extra: *mut c_void) -> i32;
    fn AudioObjectRemovePropertyListener(id: u32, at: *const Address, heard: Heard, extra: *mut c_void) -> i32;
    fn AudioObjectSetPropertyData(id: u32, at: *const Address, qualifiers: u32, qualifier: *const c_void, size: u32, data: *const c_void) -> i32;
}
#[link(name = "CoreMediaIO", kind = "framework")]
unsafe extern "C" {
    fn CMIOObjectGetPropertyDataSize(id: u32, at: *const Address, qualifiers: u32, qualifier: *const c_void, size: *mut u32) -> i32;
    fn CMIOObjectGetPropertyData(id: u32, at: *const Address, qualifiers: u32, qualifier: *const c_void, room: u32, size: *mut u32, data: *mut c_void) -> i32;
}

const SYSTEM: u32 = 1;
const GLOBAL: u32 = u32::from_be_bytes(*b"glob");
const OUTPUT: u32 = u32::from_be_bytes(*b"outp");
const INPUT: u32 = u32::from_be_bytes(*b"inpt");
const RUNNING: Address = at(b"gone");

/// T has to be what the property holds: u32, f32, f64 or an address.
fn read<T: Default>(id: u32, at: &Address) -> Option<T> {
    let (mut value, mut size) = (T::default(), size_of::<T>() as u32);
    // SAFETY: `size` is the size of `value`, and both outlive the call
    let status = unsafe { AudioObjectGetPropertyData(id, at, 0, null(), &mut size, (&raw mut value).cast()) };
    (status == 0).then_some(value)
}

fn write<T>(id: u32, at: &Address, value: T) -> bool {
    // SAFETY: the size given is the size of `value`, which outlives the call
    unsafe { AudioObjectSetPropertyData(id, at, 0, null(), size_of::<T>() as u32, (&raw const value).cast()) == 0 }
}

/// A list of numbers, whose size has to be asked for first.
fn list(id: u32, at: &Address, size: Size, get: impl FnOnce(*mut u32, *mut c_void) -> i32) -> Vec<u32> {
    let mut bytes = 0;
    // SAFETY: `bytes` outlives the call
    if unsafe { size(id, at, 0, null(), &mut bytes) } != 0 {
        return vec![];
    }
    let mut all = vec![0u32; bytes as usize / 4];
    if get(&mut bytes, all.as_mut_ptr().cast()) != 0 {
        return vec![];
    }
    all.truncate(bytes as usize / 4);
    all
}

fn sounds(id: u32, at: &Address) -> Vec<u32> {
    // SAFETY: the list has the room that is given
    list(id, at, AudioObjectGetPropertyDataSize, |size, data| unsafe { AudioObjectGetPropertyData(id, at, 0, null(), size, data) })
}

fn words(id: u32, at: &Address) -> Option<String> {
    let text = read::<usize>(id, at)?;
    // SAFETY: these properties hand over a string that is ours to release
    NonNull::new(text as *mut CFString).map(|t| unsafe { CFRetained::from_raw(t) }.to_string())
}

fn output() -> Option<u32> {
    read(SYSTEM, &at(b"dOut"))
}

static WAKE: OnceLock<Box<dyn Fn() + Send + Sync>> = OnceLock::new();

/// macOS calls this from a thread of its own.
extern "C" fn heard(_: u32, _: u32, _: *const Address, _: *mut c_void) -> i32 {
    if let Some(wake) = WAKE.get() {
        wake();
    }
    0
}

/// Calls `wake` as soon as somebody turns the volume, mutes, or plays on something else, with whatever they do it.
/// The output in use can change, so this is called again and again; only a new output costs anything.
pub fn hear_volume(wake: impl Fn() + Send + Sync + 'static) {
    static ON: Mutex<Option<u32>> = Mutex::new(None);
    let mut on = ON.lock().unwrap_or_else(|broken| broken.into_inner());
    // SAFETY: `heard` is there for as long as the program runs, and is given nothing that could be gone
    let first = WAKE.set(Box::new(wake)).is_ok();
    if first {
        unsafe { AudioObjectAddPropertyListener(SYSTEM, &at(b"dOut"), heard, null_mut()) };
    }
    let now = output();
    if *on != now {
        for about in [of(b"vmvc", OUTPUT), of(b"mute", OUTPUT)] {
            unsafe {
                on.map(|old| AudioObjectRemovePropertyListener(old, &about, heard, null_mut()));
                now.map(|new| AudioObjectAddPropertyListener(new, &about, heard, null_mut()));
            }
        }
        *on = now;
    }
}

/// 0 to 100, or nothing for an output without a volume, such as many monitors.
pub fn volume() -> Option<u8> {
    let out = output()?;
    let level: f32 = read(out, &of(b"vmvc", OUTPUT))?;
    if silent(out, OUTPUT) { Some(0) } else { Some((level * 100.0).round() as u8) }
}

pub fn set_volume(percent: u8) -> bool {
    output().is_some_and(|out| set_level(out, OUTPUT, percent))
}


fn side(input: bool) -> u32 {
    if input { INPUT } else { OUTPUT }
}

fn chosen(input: bool) -> Address {
    at(if input { b"dIn " } else { b"dOut" })
}

fn by_uid(uid: &str) -> Option<u32> {
    sounds(SYSTEM, &at(b"dev#")).into_iter().find(|d| words(*d, &at(b"uid ")).as_deref() == Some(uid))
}

pub(super) fn uid_of_output() -> Option<String> {
    words(output()?, &at(b"uid "))
}

/// Every output, or every microphone. What programs make up for themselves stays out of it.
pub fn ways(input: bool) -> Vec<Way> {
    let now = read::<u32>(SYSTEM, &chosen(input));
    let all = sounds(SYSTEM, &at(b"dev#")).into_iter().filter(|d| !sounds(*d, &of(b"stm#", side(input))).is_empty());
    all.filter_map(|d| way(d, input, now == Some(d))).collect()
}

/// Where the Mac plays right now.
pub fn playing_on() -> Option<Way> {
    way(output()?, false, true)
}

fn way(d: u32, input: bool, on: bool) -> Option<Way> {
    let uid = words(d, &at(b"uid ")).filter(|u| !u.starts_with("app.lapcontrols") && !u.starts_with("CADefaultDevice"))?;
    let name = words(d, &at(b"lnam"))?;
    // what is plugged into the Mac's own socket counts as built in, and is told apart by where the sound goes
    let socket = read::<u32>(d, &of(b"ssrc", side(input))).is_some_and(|s| [*b"hdpn", *b"emic"].contains(&s.to_be_bytes())) || uid.starts_with("BuiltInHeadphone");
    let how = match &read::<u32>(d, &at(b"tran")).unwrap_or(0).to_be_bytes() {
        b"blue" | b"blea" => "Bluetooth",
        b"hdmi" | b"dprt" => "Screen",
        b"airp" => "AirPlay",
        b"usb " => "USB",
        b"bltn" if socket => "Cable",
        _ => "",
    };
    let icon = if input { "mic" } else { looks(&name, how, read::<u32>(d, &at(b"tran")) == Some(u32::from_be_bytes(*b"bltn"))) };
    let level = read::<f32>(d, &of(b"vmvc", side(input))).map(|l| (l * 100.0).round() as u8);
    Some(Way { on, level: if silent(d, side(input)) { level.map(|_| 0) } else { level }, uid, name, icon, how })
}


pub fn choose_way(uid: &str, input: bool) -> bool {
    by_uid(uid).is_some_and(|d| write(SYSTEM, &chosen(input), d))
}

pub fn set_way(uid: &str, input: bool, percent: u8) -> bool {
    by_uid(uid).is_some_and(|d| set_level(d, side(input), percent))
}

fn silent(device: u32, side: u32) -> bool {
    read::<u32>(device, &of(b"mute", side)) == Some(1)
}

fn set_level(device: u32, side: u32, percent: u8) -> bool {
    if percent > 0 && silent(device, side) {
        write(device, &of(b"mute", side), 0u32);
    }
    write(device, &of(b"vmvc", side), f32::from(percent.min(100)) / 100.0)
}

/// Mutes, or unmutes, the output in use.
pub fn mute(on: bool) -> bool {
    output().is_some_and(|out| write(out, &of(b"mute", OUTPUT), u32::from(on)))
}

pub fn muted() -> bool {
    output().is_some_and(|out| silent(out, OUTPUT))
}

/// -100 is all left, 100 all right. Nothing for an output that can't lean to one side.
pub fn balance() -> Option<i32> {
    read::<f32>(output()?, &of(b"vmbc", OUTPUT)).map(|b| (b * 200.0 - 100.0).round() as i32)
}

pub fn set_balance(to: i32) -> bool {
    output().is_some_and(|out| write(out, &of(b"vmbc", OUTPUT), (to.clamp(-100, 100) as f32 + 100.0) / 200.0))
}

/// How loud each microphone was before it was silenced. Some have no mute of their own.
static BEFORE: Mutex<Vec<(u32, f32)>> = Mutex::new(Vec::new());

/// Is the microphone in use silenced? Nothing when there is none.
pub fn mic_off() -> Option<bool> {
    let mic = read::<u32>(SYSTEM, &chosen(true)).filter(|d| *d != 0)?;
    Some(silent(mic, INPUT) || read::<f32>(mic, &of(b"vmvc", INPUT)) == Some(0.0))
}

/// It was this program that silenced them.
static OURS: AtomicBool = AtomicBool::new(false);

/// macOS has no switch of its own for this, so nobody could undo it once LapControls is gone.
pub fn free_mic() {
    if OURS.load(Relaxed) && mic_off() == Some(true) {
        set_mic(false);
    }
}

/// Silences every microphone, or lets them all hear again.
pub fn set_mic(off: bool) -> bool {
    OURS.store(off, Relaxed);
    let mut before = BEFORE.lock().unwrap_or_else(|broken| broken.into_inner());
    let mics: Vec<u32> = sounds(SYSTEM, &at(b"dev#")).into_iter().filter(|d| !sounds(*d, &of(b"stm#", INPUT)).is_empty()).collect();
    for mic in &mics {
        if write(*mic, &of(b"mute", INPUT), u32::from(off)) && silent(*mic, INPUT) == off {
            if off || read::<f32>(*mic, &of(b"vmvc", INPUT)) != Some(0.0) {
                continue;
            }
        }
        let known = before.iter().position(|(d, _)| d == mic);
        if off {
            let level = read::<f32>(*mic, &of(b"vmvc", INPUT)).unwrap_or(0.0);
            if level > 0.0 && known.is_none() {
                before.push((*mic, level));
            }
            write(*mic, &of(b"vmvc", INPUT), 0f32);
        } else {
            write(*mic, &of(b"vmvc", INPUT), known.map_or(0.75, |n| before.swap_remove(n).1));
        }
    }
    mic_off() == Some(off)
}

/// A program as CoreAudio sees it: its number there, and its identifier.
pub(super) struct Player {
    pub id: u32,
    pub bundle: String,
    pub pid: i32,
    pub playing: bool,
}

pub(super) fn players() -> Vec<Player> {
    let mine = std::process::id() as i32;
    let one = |id| Some(Player { id, pid: read(id, &at(b"ppid"))?, bundle: words(id, &at(b"pbid")).unwrap_or_default(), playing: read::<u32>(id, &at(b"piro")) == Some(1) });
    sounds(SYSTEM, &at(b"prs#")).into_iter().filter_map(one).filter(|p| p.pid != mine).collect()
}


pub fn sounding() -> Vec<Sounding> {
    let one = |id| Some(Sounding { plays: read::<u32>(id, &at(b"piro")) == Some(1), hears: read::<u32>(id, &at(b"piri")) == Some(1), bundle: String::new() }).filter(|s| s.plays || s.hears).map(|s| Sounding { bundle: words(id, &at(b"pbid")).unwrap_or_default(), ..s });
    sounds(SYSTEM, &at(b"prs#")).into_iter().filter_map(one).collect()
}

/// LapControls itself, which must never hear its own sound again.
pub(super) fn myself() -> Option<u32> {
    let mine = std::process::id() as i32;
    sounds(SYSTEM, &at(b"prs#")).into_iter().find(|id| read(*id, &at(b"ppid")) == Some(mine))
}

pub(super) fn rate(device: u32) -> f64 {
    read(device, &at(b"nsrt")).unwrap_or(48000.0)
}

/// The programs that listen to a microphone right now, without the system's own helpers. Before macOS 14 nobody could tell which ones, only that somebody does.
pub fn listeners() -> Vec<String> {
    let programs = sounds(SYSTEM, &at(b"prs#"));
    if !programs.is_empty() {
        let listening = programs.into_iter().filter(|p| read::<u32>(*p, &at(b"piri")) == Some(1));
        return listening.filter_map(|p| words(p, &at(b"pbid"))).filter(|id| !id.is_empty() && !id.starts_with("com.apple.CoreSpeech") && id != "com.apple.corespeechd" && id != "com.apple.MediaRemoteUIService").collect();
    }
    let on = sounds(SYSTEM, &at(b"dev#")).into_iter().any(|d| !sounds(d, &of(b"stm#", INPUT)).is_empty() && read::<u32>(d, &RUNNING) == Some(1));
    if on { vec![String::new()] } else { vec![] }
}

pub fn camera_on() -> bool {
    let read = |id: u32, at: &Address| {
        // SAFETY: the list has the room that is given
        list(id, at, CMIOObjectGetPropertyDataSize, |size, data| unsafe { CMIOObjectGetPropertyData(id, at, 0, null(), *size, size, data) })
    };
    read(SYSTEM, &at(b"dev#")).into_iter().any(|camera| read(camera, &RUNNING).first() == Some(&1))
}

#[cfg(test)]
mod tests {
    use super::*;


    #[test]
    #[ignore = "turns this Mac's volume by one for a moment"]
    fn a_turned_volume_is_heard_at_once() {
        let (say, hear) = std::sync::mpsc::channel();
        hear_volume(move || _ = say.send(()));
        let before = volume().unwrap();
        let then = std::time::Instant::now();
        set_volume(if before > 1 { before - 1 } else { before + 1 });
        let got = hear.recv_timeout(std::time::Duration::from_secs(2));
        println!("heard after {:?}", then.elapsed());
        set_volume(before);
        assert!(got.is_ok());
    }

    #[test]
    #[ignore = "prints what this Mac has"]
    fn shows_what_is_there() {
        println!("volume {:?}, microphone {:?}, camera {}", volume(), listeners(), camera_on());
        for (input, w) in [true, false].into_iter().flat_map(|input| ways(input).into_iter().map(move |w| (input, w))) {
            println!("{} {} {} {} {} {:?}", if input { "in " } else { "out" }, w.name, w.icon, w.how, w.on, w.level);
        }
        println!("balance {:?}, microphone off {:?}, muted {}", balance(), mic_off(), muted());
        for p in players() {
            println!("{} {} {}", p.pid, p.bundle, p.playing);
        }
    }
}
