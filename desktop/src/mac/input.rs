//! Presses keys and moves the mouse. macOS allows that only after the person ticked LapControls under Accessibility.
use super::control::pointer;
use crate::later::run;
use objc2::{msg_send, runtime::AnyClass};
use objc2_core_foundation::{CFBoolean, CFDictionary, CFString, CGPoint};
use objc2_core_graphics::{CGDisplayBounds, CGEvent, CGEventField, CGEventFlags, CGEventTapLocation, CGEventType, CGGetDisplaysWithPoint, CGMouseButton, CGScrollEventUnit};
use std::ffi::c_void;
use std::ptr::null_mut;
use std::sync::{Mutex, Once};
use std::sync::atomic::{AtomicBool, Ordering::Relaxed};
use std::thread::sleep;
use std::time::Duration;

#[link(name = "ApplicationServices", kind = "framework")]
unsafe extern "C" {
    fn AXIsProcessTrustedWithOptions(options: Option<&CFDictionary>) -> u8;
}

pub fn can_press() -> bool {
    // SAFETY: no options is allowed
    unsafe { AXIsProcessTrustedWithOptions(None) != 0 }
}

/// Shows macOS's question, and the list where the answer is given. The person answers it; nothing here can.
pub fn ask_to_press() {
    if can_press() {
        return;
    }
    // what was allowed to an older build still looks ticked in the list, but no longer counts and stops macOS from asking
    static CLEARED: Once = Once::new(); // only once, or a second tap would take away what was just switched on
    CLEARED.call_once(|| {
        let _ = run("/usr/bin/tccutil", &["reset", "Accessibility", "app.lapcontrols"], 5);
    });
    let ask = CFDictionary::from_slices(&[&*CFString::from_static_str("AXTrustedCheckOptionPrompt")], &[CFBoolean::new(true)]);
    // SAFETY: a dictionary with the one option there is
    unsafe { AXIsProcessTrustedWithOptions(Some(ask.as_opaque())) };
    // macOS often keeps its question to itself, so the list opens too. LapControls is in it by now
    super::open("x-apple.systempreferences:com.apple.preference.security?Privacy_Accessibility");
}

// ---- everything macOS asks for
#[repr(C, packed(2))]
struct Whom {
    kind: u32,
    words: *mut c_void,
}

#[link(name = "CoreServices", kind = "framework")]
unsafe extern "C" {
    fn AECreateDesc(kind: u32, words: *const c_void, long: isize, whom: *mut Whom) -> i16;
    fn AEDeterminePermissionToAutomateTarget(whom: *const Whom, class: u32, event: u32, ask: u8) -> i32;
    fn AEDisposeDesc(whom: *mut Whom) -> i16;
}

const WHO: &str = "com.apple.systemevents";
const NOT_RUNNING: i32 = -600;

/// What macOS says about LapControls asking System Events for something, which is how a Mac is restarted: 0 is yes. With `ask` its question comes up, if nobody answered it yet, and this waits for the answer.
fn sending(ask: bool) -> i32 {
    let (bundle, any) = (u32::from_be_bytes(*b"bund"), u32::from_be_bytes(*b"****"));
    let mut whom = Whom { kind: 0, words: null_mut() };
    // SAFETY: the text is copied, and what was made is given back
    unsafe {
        if AECreateDesc(bundle, WHO.as_ptr().cast(), WHO.len() as isize, &mut whom) != 0 {
            return NOT_RUNNING;
        }
        let said = AEDeterminePermissionToAutomateTarget(&whom, any, any, ask.into());
        AEDisposeDesc(&mut whom);
        said
    }
}

/// System Events has no window, and ends by itself after a while. Without it macOS gives no answer at all.
fn wake() {
    let _ = run("/usr/bin/open", &["-gjb", WHO], 5);
    let _ = (0..30).find(|_| { std::thread::sleep(Duration::from_millis(100)); sending(false) != NOT_RUNNING });
}

/// Nothing while it can't be known.
fn may_send() -> Option<bool> {
    let mut said = sending(false);
    if said == NOT_RUNNING {
        static WOKEN: Once = Once::new();
        WOKEN.call_once(wake);
        said = sending(false);
    }
    (said != NOT_RUNNING).then_some(said == 0)
}

/// Brings up macOS's question, and says whether the answer is yes. An answer to an older LapControls counts for nothing and hides the question, so it is taken back first.
pub(super) fn ask_to_send() -> bool {
    if sending(false) == NOT_RUNNING {
        wake();
    }
    match sending(false) {
        0 => return true,
        -1743 => drop(run("/usr/bin/tccutil", &["reset", "AppleEvents", "app.lapcontrols"], 5)),
        _ => {}
    }
    sending(true) == 0
}

/// 0 while nobody was asked, 2 for no, 3 for yes.
pub(super) fn may_bluetooth() -> isize {
    // SAFETY: loads a system framework and reads a number
    unsafe {
        let _: Option<*mut c_void> = super::control::hidden("/System/Library/Frameworks/CoreBluetooth.framework/CoreBluetooth", c"OBJC_CLASS_$_CBManager");
        AnyClass::get(c"CBManager").map_or(3, |c| msg_send![c, authorization])
    }
}

/// What the person is asked for, and whether it is given. Seeing the screen comes last, because macOS wants LapControls to start again after it.
pub fn permits() -> Vec<(&'static str, bool)> {
    static SENDS: AtomicBool = AtomicBool::new(false);
    if let Some(may) = may_send() {
        SENDS.store(may, Relaxed);
    }
    let mut all = vec![("press", can_press()), ("bluetooth", may_bluetooth() == 3), ("send", SENDS.load(Relaxed))];
    if super::can_hear() {
        all.push(("hear", super::may_hear() == Some(true)));
    }
    all.push(("see", super::may_see()));
    all
}

/// Shows macOS's question, or the list where a no can be turned into a yes.
pub fn permit(id: &str) {
    let list = |name: &str| _ = super::open(&format!("x-apple.systempreferences:com.apple.preference.security?Privacy_{name}"));
    match id {
        "press" => ask_to_press(),
        "see" => super::ask_to_see(),
        // as above: a no can be the answer to an older build, and then macOS asks nobody
        "hear" => {
            if super::may_hear() == Some(false) {
                let _ = run("/usr/bin/tccutil", &["reset", "AudioCapture", "app.lapcontrols"], 5);
            }
            drop(super::ask_to_hear(|_| ()));
        }
        "send" => if !ask_to_send() { list("Automation") },
        "bluetooth" => {
            if may_bluetooth() != 0 && run("/usr/bin/tccutil", &["reset", "BluetoothAlways", "app.lapcontrols"], 5).is_err() {
                return list("Bluetooth");
            }
            drop(std::env::current_exe().map(|me| run(me, &["--bluetooth", "ask", ""], 120)));
        }
        _ => {}
    }
}

/// May LapControls press keys? If not, the question appears on the Mac, but only the first time: a finger on the trackpad must not open System Settings again and again. The reason goes to the panel.
pub fn may_press() -> Result<(), String> {
    static ASKED: Once = Once::new();
    if can_press() {
        return Ok(());
    }
    let mut why = "On your Mac, open LapControls, then Devices, and press Allow";
    ASKED.call_once(|| {
        std::thread::spawn(ask_to_press);
        why = "On your Mac, find LapControls in the list that just opened and allow it";
    });
    Err(why.into())
}

/// Where a key is, by the name browsers give that place. The letters are where a US keyboard has them, as in the browser.
fn code(name: &str) -> Option<u16> {
    const LETTERS: [u16; 26] = [0, 11, 8, 2, 14, 3, 5, 4, 34, 38, 40, 37, 46, 45, 31, 35, 12, 15, 1, 17, 32, 9, 13, 7, 16, 6];
    const DIGITS: [u16; 10] = [29, 18, 19, 20, 21, 23, 22, 26, 28, 25];
    const F: [u16; 20] = [122, 120, 99, 118, 96, 97, 98, 100, 101, 109, 103, 111, 105, 107, 113, 106, 64, 79, 80, 90];
    const PAD: [u16; 10] = [82, 83, 84, 85, 86, 87, 88, 89, 91, 92];
    let one = |rest: &str| rest.bytes().next().filter(|_| rest.len() == 1);
    if let Some(c) = name.strip_prefix("Key").and_then(one).filter(u8::is_ascii_uppercase) {
        return Some(LETTERS[usize::from(c - b'A')]);
    }
    if let Some(c) = name.strip_prefix("Digit").and_then(one).filter(u8::is_ascii_digit) {
        return Some(DIGITS[usize::from(c - b'0')]);
    }
    if let Some(c) = name.strip_prefix("Numpad").and_then(one).filter(u8::is_ascii_digit) {
        return Some(PAD[usize::from(c - b'0')]);
    }
    if let Some(n) = name.strip_prefix('F').and_then(|n| n.parse::<usize>().ok()) {
        return F.get(n.checked_sub(1)?).copied();
    }
    Some(match name {
        "Enter" => 36, "Tab" => 48, "Space" => 49, "Backspace" => 51, "Escape" => 53, "Delete" => 117,
        "ArrowLeft" => 123, "ArrowRight" => 124, "ArrowDown" => 125, "ArrowUp" => 126,
        "Home" => 115, "End" => 119, "PageUp" => 116, "PageDown" => 121,
        "Minus" => 27, "Equal" => 24, "BracketLeft" => 33, "BracketRight" => 30, "Backslash" => 42, "Semicolon" => 41, "Quote" => 39,
        "Comma" => 43, "Period" => 47, "Slash" => 44, "Backquote" => 50, "IntlBackslash" => 10,
        "NumpadDecimal" => 65, "NumpadMultiply" => 67, "NumpadAdd" => 69, "NumpadDivide" => 75, "NumpadEnter" => 76, "NumpadSubtract" => 78, "NumpadEqual" => 81,
        _ => return None,
    })
}

/// "cmd+shift+KeyS" is the key S with two others held.
fn combo(text: &str) -> Option<(u16, CGEventFlags)> {
    let mut parts: Vec<&str> = text.split('+').collect();
    let name = parts.pop()?;
    let mut flags = CGEventFlags::empty();
    for held in parts {
        flags |= match held {
            "cmd" | "win" => CGEventFlags::MaskCommand, // the key with the logo, in a set from another system
            "shift" => CGEventFlags::MaskShift,
            "alt" => CGEventFlags::MaskAlternate,
            "ctrl" => CGEventFlags::MaskControl,
            _ => return None,
        };
    }
    // the system's own shortcuts, such as the one to change desktops, look for this mark on these keys
    if name.starts_with("Arrow") || name.starts_with('F') || ["Home", "End", "PageUp", "PageDown", "Delete"].contains(&name) {
        flags |= CGEventFlags::MaskSecondaryFn;
    }
    if name.starts_with("Arrow") || name.starts_with("Numpad") {
        flags |= CGEventFlags::MaskNumericPad;
    }
    Some((code(name)?, flags))
}

fn post(event: &CGEvent) {
    CGEvent::post(CGEventTapLocation::HIDEventTap, Some(event));
}

/// Presses keys and lets go. With `down` it does only one of the two, for a key that is held.
pub fn press(keys: &str, down: Option<bool>) -> Result<(), String> {
    let (key, flags) = combo(keys).ok_or("Choose the keys in the settings")?;
    strike(key, flags, down)
}

/// The same for a key by its number, as macOS keeps its own shortcuts.
pub(super) fn press_code(key: u16, flags: u64) -> Result<(), String> {
    strike(key, CGEventFlags(flags), None)
}

fn strike(key: u16, flags: CGEventFlags, down: Option<bool>) -> Result<(), String> {
    may_press()?;
    for down in [true, false].into_iter().filter(|d| down.is_none_or(|only| only == *d)) {
        let event = CGEvent::new_keyboard_event(None, key, down).ok_or("macOS refused the key")?;
        CGEvent::set_flags(Some(&event), flags);
        post(&event);
        sleep(Duration::from_millis(8));
    }
    Ok(())
}

/// Types any text into the program in front, whatever the keyboard's language.
pub fn write(text: &str) -> Result<(), String> {
    may_press()?;
    for (n, line) in text.split('\n').enumerate() {
        if n > 0 {
            press("Enter", None)?;
        }
        let units: Vec<u16> = line.encode_utf16().collect();
        let mut rest = &units[..];
        while !rest.is_empty() {
            let mut end = rest.len().min(16);
            if end < rest.len() && (0xD800..0xDC00).contains(&rest[end - 1]) {
                end -= 1; // never half an emoji
            }
            for down in [true, false] {
                let event = CGEvent::new_keyboard_event(None, 0, down).ok_or("macOS refused the text")?;
                CGEvent::set_flags(Some(&event), CGEventFlags::empty());
                // SAFETY: the length is that of the text, which outlives the call
                unsafe { CGEvent::keyboard_set_unicode_string(Some(&event), end as _, rest.as_ptr()) };
                post(&event);
            }
            rest = &rest[end..];
            sleep(Duration::from_millis(4));
        }
    }
    Ok(())
}

/// The button that is held down for dragging.
static HELD: AtomicBool = AtomicBool::new(false);

fn mouse(kind: CGEventType, at: CGPoint, button: CGMouseButton, field: &[(CGEventField, i64)]) {
    if let Some(event) = CGEvent::new_mouse_event(None, kind, at, button) {
        for (name, value) in field {
            CGEvent::set_integer_value_field(Some(&event), *name, *value);
        }
        post(&event);
    }
}

pub fn move_by(dx: f64, dy: f64) -> Result<(), String> {
    may_press()?;
    static PART: Mutex<(f64, f64)> = Mutex::new((0.0, 0.0)); // slow moves are less than a point at a time
    let (x, y) = {
        let mut part = PART.lock().unwrap_or_else(|broken| broken.into_inner());
        let (x, y) = (part.0 + dx.clamp(-2000.0, 2000.0), part.1 + dy.clamp(-2000.0, 2000.0));
        *part = (x.fract(), y.fract());
        (x.trunc(), y.trunc())
    };
    let from = pointer();
    let mut to = CGPoint::new(from.x + x, from.y + y);
    let display = |p: CGPoint| {
        let (mut id, mut count) = (0, 0);
        // SAFETY: there is room for the one display that is asked for
        unsafe { CGGetDisplaysWithPoint(p, 1, &mut id, &mut count) };
        (count > 0).then_some(id)
    };
    if display(to).is_none() {
        let edge = CGDisplayBounds(display(from).unwrap_or_else(objc2_core_graphics::CGMainDisplayID));
        to.x = to.x.clamp(edge.origin.x, edge.origin.x + edge.size.width - 1.0);
        to.y = to.y.clamp(edge.origin.y, edge.origin.y + edge.size.height - 1.0);
    }
    let kind = if HELD.load(Relaxed) { CGEventType::LeftMouseDragged } else { CGEventType::MouseMoved };
    mouse(kind, to, CGMouseButton::Left, &[(CGEventField::MouseEventDeltaX, x as i64), (CGEventField::MouseEventDeltaY, y as i64)]);
    Ok(())
}

/// Puts the pointer somewhere, with what it drags.
pub fn move_to((x, y): (f64, f64)) -> Result<(), String> {
    may_press()?;
    mouse(if HELD.load(Relaxed) { CGEventType::LeftMouseDragged } else { CGEventType::MouseMoved }, CGPoint::new(x, y), CGMouseButton::Left, &[]);
    Ok(())
}

/// "left", "double", "right", "middle", or "down" and "up" around a drag: where the pointer is, or somewhere else.
pub fn click(what: &str, at: Option<(f64, f64)>) -> Result<(), String> {
    may_press()?;
    if let Some(at) = at {
        move_to(at)?; // a program sees the pointer come before it is clicked
    }
    let at = at.map_or_else(pointer, |(x, y)| CGPoint::new(x, y));
    let (down, up, button) = match what {
        "right" => (CGEventType::RightMouseDown, CGEventType::RightMouseUp, CGMouseButton::Right),
        "middle" => (CGEventType::OtherMouseDown, CGEventType::OtherMouseUp, CGMouseButton::Center),
        _ => (CGEventType::LeftMouseDown, CGEventType::LeftMouseUp, CGMouseButton::Left),
    };
    if what != "up" {
        for n in 1..=if what == "double" { 2 } else { 1 } {
            mouse(down, at, button, &[(CGEventField::MouseEventClickState, n)]);
            if what != "down" {
                mouse(up, at, button, &[(CGEventField::MouseEventClickState, n)]);
            }
        }
    } else {
        mouse(up, at, button, &[]);
    }
    HELD.store(what == "down", Relaxed);
    Ok(())
}

pub fn scroll(dx: f64, dy: f64) -> Result<(), String> {
    may_press()?;
    let (dx, dy) = (dx.clamp(-2000.0, 2000.0) as i32, dy.clamp(-2000.0, 2000.0) as i32);
    let event = CGEvent::new_scroll_wheel_event2(None, CGScrollEventUnit::Pixel, 2, dy, dx, 0).ok_or("macOS refused to scroll")?;
    post(&event);
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn keys_have_their_places() {
        assert_eq!(combo("cmd+shift+KeyS"), Some((1, CGEventFlags::MaskCommand | CGEventFlags::MaskShift)));
        assert_eq!(combo("ctrl+ArrowLeft").unwrap().0, 123);
        assert!(combo("ctrl+ArrowLeft").unwrap().1.contains(CGEventFlags::MaskSecondaryFn));
        assert_eq!([code("Digit0"), code("F1"), code("F20"), code("Numpad9"), code("Slash")], [Some(29), Some(122), Some(90), Some(92), Some(44)]);
        for wrong in ["", "cmd", "hyper+KeyA", "Keya", "KeyAB", "F0", "F21", "cmd+", "Digit12"] {
            assert_eq!(combo(wrong), None, "{wrong}");
        }
    }
}
