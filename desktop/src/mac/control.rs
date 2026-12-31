//! The Mac's own switches: brightness, dark mode, Night Shift, the lock, and where windows are.
use super::{front, spot};
use crate::later::run;
use objc2::encode::{Encode, Encoding, RefEncode};
use objc2::rc::Retained;
use objc2::runtime::{AnyClass, AnyObject, Bool};
use objc2::{MainThreadMarker, msg_send};
use objc2_app_kit::NSScreen;
use objc2_core_foundation::{CFArray, CFBoolean, CFRetained, CFString, CFType, CGPoint, CGRect, CGSize};
use objc2_core_graphics::{CGEvent, CGMainDisplayID};
use objc2_foundation::{NSString, NSURL};
use std::ffi::{CStr, CString, c_void};
use std::ptr::{NonNull, null_mut};
use std::sync::Mutex;

/// A function macOS has but does not promise, or that older versions lack. T has to be its true type.
pub(super) unsafe fn hidden<T: Copy>(framework: &str, name: &CStr) -> Option<T> {
    const { assert!(size_of::<T>() == size_of::<*mut c_void>()) };
    let path = CString::new(framework).ok()?;
    // SAFETY: opening a system framework twice is harmless, and the caller vouches for the type
    unsafe {
        let library = libc::dlopen(path.as_ptr(), libc::RTLD_LAZY);
        let found = if library.is_null() { null_mut() } else { libc::dlsym(library, name.as_ptr()) };
        (!found.is_null()).then(|| std::mem::transmute_copy(&found))
    }
}

macro_rules! private {
    ($library:literal, $name:literal as $kind:ty) => {
        // SAFETY: the types are those the system's own programs use
        unsafe { hidden::<$kind>(concat!("/System/Library/PrivateFrameworks/", $library, ".framework/", $library), $name) }
    };
}

pub fn pointer() -> CGPoint {
    CGEvent::location(CGEvent::new(None).as_deref())
}

/// 0 to 100, or nothing for a monitor that sets its own brightness.
pub fn brightness() -> Option<u8> {
    let get = private!("DisplayServices", c"DisplayServicesGetBrightness" as unsafe extern "C" fn(u32, *mut f32) -> i32)?;
    let mut level = 0f32;
    // SAFETY: `level` outlives the call
    (unsafe { get(CGMainDisplayID(), &mut level) } == 0).then(|| (level * 100.0).round() as u8)
}

pub fn set_brightness(percent: u8) -> bool {
    let set = private!("DisplayServices", c"DisplayServicesSetBrightness" as unsafe extern "C" fn(u32, f32) -> i32);
    // SAFETY: takes plain numbers
    set.is_some_and(|set| unsafe { set(CGMainDisplayID(), f32::from(percent.min(100)) / 100.0) == 0 })
}

pub fn dark() -> Option<bool> {
    let get = private!("SkyLight", c"SLSGetAppearanceThemeLegacy" as unsafe extern "C" fn() -> u8)?;
    // SAFETY: takes nothing
    Some(unsafe { get() } != 0)
}

pub fn set_dark(on: bool) -> bool {
    let Some(set) = private!("SkyLight", c"SLSSetAppearanceThemeLegacy" as unsafe extern "C" fn(u8)) else { return false };
    // SAFETY: takes a truth value
    unsafe { set(on.into()) };
    true
}

/// What Night Shift says about itself.
#[repr(C)]
#[derive(Default)]
struct Warmth {
    active: bool,
    enabled: bool,
    sun: bool,
    mode: i32,
    schedule: [i32; 4],
    off: u64,
    available: bool,
}

// SAFETY: the shape the system gives for it, checked against the method when LapControls was written
unsafe impl Encode for Warmth {
    const ENCODING: Encoding = {
        const TIME: Encoding = Encoding::Struct("?", &[Encoding::Int, Encoding::Int]);
        Encoding::Struct("?", &[Encoding::Bool, Encoding::Bool, Encoding::Bool, Encoding::Int, Encoding::Struct("?", &[TIME, TIME]), Encoding::ULongLong, Encoding::Bool])
    };
}
// SAFETY: as above
unsafe impl RefEncode for Warmth {
    const ENCODING_REF: Encoding = Encoding::Pointer(&Self::ENCODING);
}

fn night_shift() -> Option<Retained<AnyObject>> {
    // SAFETY: only loads the framework; the class answers to `new` like any other
    unsafe {
        let _: *mut c_void = hidden("/System/Library/PrivateFrameworks/CoreBrightness.framework/CoreBrightness", c"OBJC_CLASS_$_CBBlueLightClient")?;
        msg_send![AnyClass::get(c"CBBlueLightClient")?, new]
    }
}

pub fn warm() -> Option<bool> {
    let mut now = Warmth::default();
    // SAFETY: `now` outlives the call and has the shape that is filled in
    let known: Bool = unsafe { msg_send![&*night_shift()?, getBlueLightStatus: &mut now] };
    (known.as_bool() && now.available).then_some(now.enabled)
}

pub fn set_warm(on: bool) -> bool {
    // SAFETY: takes a truth value
    night_shift().is_some_and(|c| unsafe { msg_send![&*c, setEnabled: on] })
}

/// Locking, sleeping and leaving. The last two ask System Events, which lets programs keep unsaved work.
pub fn leave(what: &str) -> Result<(), String> {
    let events = |verb: &str| {
        if !super::input::ask_to_send() {
            return Err("Allow LapControls to ask System Events, in the question on your Mac. Then try again".into());
        }
        run("/usr/bin/osascript", &["-e", &format!("tell application \"System Events\" to {verb}")], 60).map(drop)
    };
    match what {
        "lock" => {
            let lock = private!("login", c"SACLockScreenImmediate" as unsafe extern "C" fn() -> i32).ok_or("This macOS can’t be locked from here")?;
            // SAFETY: takes nothing
            if unsafe { lock() } == 0 { Ok(()) } else { Err("The Mac didn’t lock".into()) }
        }
        "screen" => run("/usr/bin/pmset", &["displaysleepnow"], 5).map(drop),
        "sleep" => run("/usr/bin/pmset", &["sleepnow"], 5).map(drop),
        "saver" => run("/usr/bin/open", &["-a", "ScreenSaverEngine"], 5).map(drop),
        "restart" => events("restart"),
        "off" => events("shut down"),
        "out" => events("log out"),
        _ => Err(String::new()),
    }
}

/// What the person made in Apple's Shortcuts app.
/// macOS lets programs switch this only with its own keys, and these are chosen by the person: number 175 in its list.
pub fn do_not_disturb() -> Result<(), String> {
    let list = std::path::PathBuf::from(std::env::var_os("HOME").unwrap_or_default()).join("Library/Preferences/com.apple.symbolichotkeys.plist");
    let chosen = run("/usr/bin/plutil", &["-extract", "AppleSymbolicHotKeys.175", "json", "-o", "-", &list.to_string_lossy()], 5).ok().and_then(|text| hotkey(&text));
    let Some((key, flags)) = chosen else {
        super::open("x-apple.systempreferences:com.apple.Keyboard-Settings.extension?Shortcuts");
        return Err("Once, on your Mac: Keyboard Shortcuts, Mission Control, give “Turn Do Not Disturb On/Off” a shortcut. Then this key works".into());
    };
    super::input::press_code(key, flags)
}

/// The key and what is held with it, when the shortcut is there and switched on.
fn hotkey(text: &str) -> Option<(u16, u64)> {
    let all: serde_json::Value = serde_json::from_str(text).ok()?;
    let on = all["enabled"] == true || all["enabled"] == 1;
    let of = |n: usize| all["value"]["parameters"][n].as_u64();
    of(1).zip(of(2)).filter(|(key, _)| on && *key < 128).map(|(key, flags)| (key as u16, flags))
}

pub fn shortcuts() -> Vec<String> {
    run("/usr/bin/shortcuts", &["list"], 15).unwrap_or_default().lines().map(str::to_string).filter(|l| !l.is_empty()).collect()
}

pub fn shortcut(name: &str) -> Result<(), String> {
    if name.is_empty() || name.starts_with('-') {
        return Err("Choose a shortcut in the settings".into());
    }
    run("/usr/bin/shortcuts", &["run", name], 60).map(drop)
}

// ---- windows
#[link(name = "ApplicationServices", kind = "framework")]
unsafe extern "C" {
    fn AXUIElementCreateApplication(pid: i32) -> *mut CFType;
    fn AXUIElementCopyAttributeValue(of: &CFType, name: &CFString, value: *mut *mut CFType) -> i32;
    fn AXUIElementSetAttributeValue(of: &CFType, name: &CFString, value: &CFType) -> i32;
    fn AXUIElementPerformAction(on: &CFType, name: &CFString) -> i32;
    fn AXUIElementSetMessagingTimeout(of: &CFType, seconds: f32) -> i32;
    fn AXValueCreate(kind: u32, value: *const c_void) -> *mut CFType;
    fn AXValueGetValue(value: &CFType, kind: u32, to: *mut c_void) -> u8;
}
const POINT: u32 = 1;
const SIZE: u32 = 2;

fn attribute(of: &CFType, name: &'static str) -> Option<CFRetained<CFType>> {
    let mut value = null_mut();
    // SAFETY: what is copied belongs to us
    unsafe {
        let status = AXUIElementCopyAttributeValue(of, &CFString::from_static_str(name), &mut value);
        NonNull::new(value).filter(|_| status == 0).map(|v| CFRetained::from_raw(v))
    }
}


/// Where macOS shows a call that comes in, whoever rings.
pub const BANNERS: &str = "com.apple.notificationcenterui";

/// Finds a button by its words in the windows of a program, and presses it if asked. Nothing but buttons is read.
pub fn button(bundle: &str, words: &[&str], press: bool) -> bool {
    let Some(pid) = super::pid_of(bundle) else { return false };
    // SAFETY: the kinds given fit the values, which outlive the calls
    unsafe {
        let Some(app) = NonNull::new(AXUIElementCreateApplication(pid)).map(|a| CFRetained::from_raw(a)) else { return false };
        AXUIElementSetMessagingTimeout(&app, 0.4);
        let name = |of: &CFType, what| attribute(of, what).and_then(|v| v.downcast_ref::<CFString>().map(ToString::to_string)).unwrap_or_default();
        let children = |of: &CFType, what| attribute(of, what).and_then(|v| v.downcast::<CFArray>().ok()).map(|all| all.cast_unchecked::<CFType>().to_vec()).unwrap_or_default();
        let look = |most: usize| {
            let mut left: std::collections::VecDeque<_> = children(&app, "AXWindows").into();
            for _ in 0..most {
                let Some(one) = left.pop_front() else { break };
                let role = name(&one, "AXRole");
                if ["AXButton", "AXCheckBox", "AXMenuButton"].contains(&&*role) && ["AXTitle", "AXDescription"].iter().any(|w| super::says(&name(&one, w), words)) {
                    return Some(!press || AXUIElementPerformAction(&one, &CFString::from_static_str("AXPress")) == 0);
                }
                left.extend(children(&one, "AXChildren"));
            }
            None
        };
        if let Some(done) = look(if press { 6000 } else { 400 }) {
            return done;
        }
        if !press {
            return false;
        }
        // programs made of web pages only tell what they show once they are asked to, which costs them something, so not for longer than needed
        const TELL: &str = "AXManualAccessibility";
        let tell = |on: bool| AXUIElementSetAttributeValue(&app, &CFString::from_static_str(TELL), CFBoolean::new(on)) == 0;
        if !tell(true) {
            return false;
        }
        std::thread::sleep(std::time::Duration::from_millis(700));
        let done = look(6000).unwrap_or(false);
        tell(false);
        done
    }
}

/// The room for windows on each screen, without the menu bar and the Dock, measured from the top left of the first one.
fn rooms() -> Vec<CGRect> {
    // SAFETY: only reads the list of screens, which AppKit keeps ready for every thread
    let screens = NSScreen::screens(unsafe { MainThreadMarker::new_unchecked() });
    let Some(tall) = screens.iter().next().map(|s| s.frame().size.height) else { return vec![] };
    let flip = |r: CGRect| CGRect::new(CGPoint::new(r.origin.x, tall - r.origin.y - r.size.height), r.size);
    screens.iter().map(|s| flip(s.visibleFrame())).collect()
}

/// Puts the window in front somewhere: "left", "top right", "centre", "next" for the next screen, and so on.
pub fn place_window(place: &str) -> Result<(), String> {
    let part = spot(place).ok_or("Choose a place in the settings")?;
    super::may_press()?;
    let none = "The program in front has no window that can be moved";
    let app = front().ok_or(none)?;
    // SAFETY: the kinds given fit the values, which outlive the calls
    unsafe {
        let app = NonNull::new(AXUIElementCreateApplication(app.pid)).map(|a| CFRetained::from_raw(a)).ok_or(none)?;
        let window = attribute(&app, "AXFocusedWindow").ok_or(none)?;
        let (mut at, mut size) = (CGPoint::ZERO, CGSize::ZERO);
        AXValueGetValue(&*attribute(&window, "AXPosition").ok_or(none)?, POINT, (&raw mut at).cast());
        AXValueGetValue(&*attribute(&window, "AXSize").ok_or(none)?, SIZE, (&raw mut size).cast());
        let (rooms, middle) = (rooms(), CGPoint::new(at.x + size.width / 2.0, at.y + size.height / 2.0));
        let inside = |r: &CGRect| middle.x >= r.origin.x && middle.x < r.origin.x + r.size.width && middle.y >= r.origin.y - 40.0 && middle.y < r.origin.y + r.size.height + 90.0;
        let now = rooms.iter().position(inside).unwrap_or(0);
        let room = rooms.get(if place == "next" { (now + 1) % rooms.len().max(1) } else { now }).ok_or(none)?;
        let to = CGPoint::new(room.origin.x + part[0] * room.size.width, room.origin.y + part[1] * room.size.height);
        let big = CGSize::new(part[2] * room.size.width, part[3] * room.size.height);
        let set = |name, kind, value: *const c_void| NonNull::new(AXValueCreate(kind, value)).is_some_and(|v| AXUIElementSetAttributeValue(&window, &CFString::from_static_str(name), &CFRetained::from_raw(v)) == 0);
        // smaller first, so it fits where it goes; then once more, for screens of another size
        set("AXSize", SIZE, (&raw const big).cast());
        let moved = set("AXPosition", POINT, (&raw const to).cast());
        set("AXSize", SIZE, (&raw const big).cast());
        if moved { Ok(()) } else { Err(none.into()) }
    }
}

// ---- internet radio
struct Station(Retained<AnyObject>);
// SAFETY: AVPlayer may be used from any thread, one at a time; the lock around it sees to that
unsafe impl Send for Station {}
static RADIO: Mutex<Option<(String, Station)>> = Mutex::new(None);

/// Plays an address on the Mac, or stops with `None`.
pub fn radio(address: Option<&str>) -> bool {
    let mut radio = RADIO.lock().unwrap_or_else(|broken| broken.into_inner());
    // SAFETY: loads the framework, then sends its player messages it has had since macOS 10.7
    unsafe {
        if let Some((_, old)) = radio.take() {
            let _: () = msg_send![&*old.0, pause];
        }
        let Some(address) = address.filter(|a| a.starts_with("http://") || a.starts_with("https://")) else { return false };
        let new = || {
            let _: *mut c_void = hidden("/System/Library/Frameworks/AVFoundation.framework/AVFoundation", c"OBJC_CLASS_$_AVPlayer")?;
            let url = NSURL::URLWithString(&NSString::from_str(address))?;
            let player: Option<Retained<AnyObject>> = msg_send![AnyClass::get(c"AVPlayer")?, playerWithURL: &*url];
            player
        };
        let Some(player) = new() else { return false };
        let _: () = msg_send![&*player, play];
        *radio = Some((address.into(), Station(player)));
        true
    }
}

/// The address that plays on the Mac, and whether it is heard yet. A station that failed is let go.
pub fn on_air() -> Option<(String, bool)> {
    let mut radio = RADIO.lock().unwrap_or_else(|broken| broken.into_inner());
    let (address, player) = radio.as_ref()?;
    // SAFETY: both only read a number; the item is there as long as the player is
    let (now, item): (isize, isize) = unsafe {
        let item: Option<Retained<AnyObject>> = msg_send![&*player.0, currentItem];
        (msg_send![&*player.0, timeControlStatus], item.map_or(2, |item| msg_send![&*item, status]))
    };
    let known = (address.clone(), now == 2);
    if item == 2 {
        *radio = None;
        return None;
    }
    Some(known)
}

// ---- notes for instruments and other programs
type Midi = (unsafe extern "C" fn(&CFString, *const c_void, *mut c_void, *mut u32) -> i32, unsafe extern "C" fn(u32, &CFString, *mut u32) -> i32, unsafe extern "C" fn(u32, *const Packets) -> i32);

/// One MIDI message, the way CoreMIDI packs it.
#[repr(C, packed(4))]
struct Packets {
    count: u32,
    time: u64,
    length: u16,
    data: [u8; 256],
}

/// Sends three bytes from a MIDI source called LapControls, which music programs can listen to.
pub fn midi(bytes: [u8; 3]) -> Result<(), String> {
    static SOURCE: Mutex<u32> = Mutex::new(0);
    const MIDI: &str = "/System/Library/Frameworks/CoreMIDI.framework/CoreMIDI";
    let why = "MIDI doesn’t work on this Mac";
    // SAFETY: the types are those of CoreMIDI's headers, and what they point to outlives the calls
    unsafe {
        let (client, source, send): Midi = (hidden(MIDI, c"MIDIClientCreate").ok_or(why)?, hidden(MIDI, c"MIDISourceCreate").ok_or(why)?, hidden(MIDI, c"MIDIReceived").ok_or(why)?);
        let mut known = SOURCE.lock().unwrap_or_else(|broken| broken.into_inner());
        if *known == 0 {
            let (name, mut me) = (CFString::from_static_str("LapControls"), 0);
            if client(&name, std::ptr::null(), null_mut(), &mut me) != 0 || source(me, &name, &mut *known) != 0 {
                return Err(why.into());
            }
            std::thread::sleep(std::time::Duration::from_millis(150)); // programs need a moment to notice it
        }
        let mut data = [0; 256];
        data[..3].copy_from_slice(&bytes);
        if send(*known, &Packets { count: 1, time: 0, length: 3, data }) == 0 { Ok(()) } else { Err(why.into()) }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn do_not_disturb_needs_a_shortcut_that_is_on() {
        assert_eq!(hotkey(r#"{"enabled":true,"value":{"parameters":[65535,111,1048576],"type":"standard"}}"#), Some((111, 1048576)));
        assert!([r#"{"enabled":false,"value":{"parameters":[65535,111,0]}}"#, r#"{"enabled":true}"#, r#"{"enabled":true,"value":{"parameters":[65535,65535,0]}}"#, "", "Could not extract"].iter().all(|t| hotkey(t).is_none()));
    }

    #[test]
    fn this_mac_tells_its_switches() {
        assert!(dark().is_some());
        println!("brightness {:?}, dark {:?}, warm {:?}, pointer {:?}, rooms {:?}", brightness(), dark(), warm(), pointer(), rooms());
        assert!(rooms().iter().all(|r| r.size.width > 0.0));
        assert!(leave("nonsense").is_err() && shortcut("-x").is_err() && place_window("nowhere").is_err());
    }

}
