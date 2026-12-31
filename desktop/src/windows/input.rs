//! Presses keys and moves the mouse. Windows needs no permission for it, but never lets anyone press keys in a program that runs as administrator.
use super::{Point, combo, displays};
use std::sync::Mutex;
use std::sync::atomic::{AtomicBool, Ordering::Relaxed};
use std::thread::sleep;
use std::time::Duration;
use windows::Win32::Foundation::POINT;
use windows::Win32::UI::Input::KeyboardAndMouse::*;
use windows::Win32::UI::WindowsAndMessaging::{GetCursorPos, GetSystemMetrics, SM_CXVIRTUALSCREEN, SM_CYVIRTUALSCREEN, SM_XVIRTUALSCREEN, SM_YVIRTUALSCREEN};

pub fn can_press() -> bool {
    true
}

pub fn ask_to_press() {}

/// Windows asks for nothing.
pub fn permits() -> Vec<(&'static str, bool)> {
    vec![]
}

pub fn permit(_: &str) {}

pub fn may_press() -> Result<(), String> {
    Ok(())
}

fn send(all: &[INPUT]) -> Result<(), String> {
    // SAFETY: the list outlives the call
    let sent = unsafe { SendInput(all, size_of::<INPUT>() as i32) };
    if sent as usize == all.len() { Ok(()) } else { Err("Windows didn’t let LapControls press that. Is the computer locked?".into()) }
}

fn key_input(scan: u16, how: KEYBD_EVENT_FLAGS) -> INPUT {
    INPUT { r#type: INPUT_KEYBOARD, Anonymous: INPUT_0 { ki: KEYBDINPUT { wVk: VIRTUAL_KEY(0), wScan: scan, dwFlags: how, time: 0, dwExtraInfo: 0 } } }
}

/// The number a PC keyboard has for a key, and whether it is one of those that came later.
fn scan(code: u16) -> (u16, bool) {
    match code {
        96 => (0x1c, true),
        98 => (0x35, true),
        99 => (0x37, true),
        102 => (0x47, true),
        103 => (0x48, true),
        104 => (0x49, true),
        105 => (0x4b, true),
        106 => (0x4d, true),
        107 => (0x4f, true),
        108 => (0x50, true),
        109 => (0x51, true),
        110 => (0x52, true),
        111 => (0x53, true),
        117 => (0x59, false),
        125 => (0x5b, true),
        183..=190 => (code - 183 + 0x64, false), // F13 to F20
        _ => (code, false),
    }
}

/// The numbers and the point of the number pad. By their place on the keyboard they would be Home, End and arrows while Num Lock is off.
fn on_pad(code: u16) -> Option<VIRTUAL_KEY> {
    const PAD: [u16; 11] = [82, 79, 80, 81, 75, 76, 77, 71, 72, 73, 83];
    PAD.iter().position(|c| *c == code).map(|n| VIRTUAL_KEY(if n == 10 { 0x6e } else { 0x60 + n as u16 }))
}

fn key(code: u16, down: bool) -> Result<(), String> {
    if let Some(number) = on_pad(code) {
        let mut one = key_input(scan(code).0, if down { KEYBD_EVENT_FLAGS(0) } else { KEYEVENTF_KEYUP });
        one.Anonymous.ki.wVk = number;
        return send(&[one]);
    }
    let (scan, later) = scan(code);
    let mut how = KEYEVENTF_SCANCODE;
    if later { how |= KEYEVENTF_EXTENDEDKEY }
    if !down { how |= KEYEVENTF_KEYUP }
    send(&[key_input(scan, how)])
}

/// A key without a meaning.
pub(super) fn nothing_key() {
    let one = |how| INPUT { r#type: INPUT_KEYBOARD, Anonymous: INPUT_0 { ki: KEYBDINPUT { wVk: VIRTUAL_KEY(0xe8), wScan: 0, dwFlags: how, time: 0, dwExtraInfo: 0 } } };
    let _ = send(&[one(KEYBD_EVENT_FLAGS(0)), one(KEYEVENTF_KEYUP)]);
}

/// Presses keys and lets go. With `down` it does only one of the two, for a key that is held.
pub fn press(keys: &str, down: Option<bool>) -> Result<(), String> {
    let (held, last) = combo(keys).ok_or("Choose the keys in the settings")?;
    if down != Some(false) {
        held.iter().chain([&last]).try_for_each(|k| key(*k, true))?;
        sleep(Duration::from_millis(8));
    }
    if down != Some(true) {
        [&last].into_iter().chain(held.iter().rev()).try_for_each(|k| key(*k, false))?;
        sleep(Duration::from_millis(4));
    }
    Ok(())
}

/// Types any text into the program in front, whatever the keyboard's language.
pub fn write(text: &str) -> Result<(), String> {
    for c in text.chars() {
        match c {
            '\n' => press("Enter", None)?,
            '\t' => press("Tab", None)?,
            c => {
                let mut two = [0; 2];
                let all: Vec<_> = c.encode_utf16(&mut two).iter().flat_map(|u| [key_input(*u, KEYEVENTF_UNICODE), key_input(*u, KEYEVENTF_UNICODE | KEYEVENTF_KEYUP)]).collect();
                send(&all)?;
            }
        }
        sleep(Duration::from_millis(4));
    }
    Ok(())
}

fn mouse(dx: i32, dy: i32, wheel: i32, how: MOUSE_EVENT_FLAGS) -> Result<(), String> {
    send(&[INPUT { r#type: INPUT_MOUSE, Anonymous: INPUT_0 { mi: MOUSEINPUT { dx, dy, mouseData: wheel as u32, dwFlags: how, time: 0, dwExtraInfo: 0 } } }])
}

/// What is less than a whole step waits for the next one.
fn whole(part: &Mutex<(f64, f64)>, dx: f64, dy: f64) -> (f64, f64) {
    let mut part = part.lock().unwrap_or_else(|broken| broken.into_inner());
    let (x, y) = (part.0 + dx, part.1 + dy);
    *part = (x.fract(), y.fract());
    (x.trunc(), y.trunc())
}

pub fn move_by(dx: f64, dy: f64) -> Result<(), String> {
    static PART: Mutex<(f64, f64)> = Mutex::new((0.0, 0.0));
    let (x, y) = whole(&PART, dx.clamp(-2000.0, 2000.0), dy.clamp(-2000.0, 2000.0));
    let mut at = POINT::default();
    // SAFETY: only asks
    unsafe { GetCursorPos(&mut at) }.map_err(|_| "Windows didn’t say where the mouse is. Is the computer locked?")?;
    let from = Point { x: at.x.into(), y: at.y.into() };
    let (to, screens) = (Point { x: from.x + x, y: from.y + y }, displays());
    let to = if screens.iter().any(|s| s.place.has(to)) { to } else { screens.iter().find(|s| s.place.has(from)).map_or(from, |s| s.place.keep(to)) };
    move_to((to.x, to.y))
}

/// Puts the pointer somewhere, with what it drags.
pub fn move_to((x, y): (f64, f64)) -> Result<(), String> {
    // SAFETY: only asks how far all screens together reach
    let [left, top, wide, high] = unsafe { [SM_XVIRTUALSCREEN, SM_YVIRTUALSCREEN, SM_CXVIRTUALSCREEN, SM_CYVIRTUALSCREEN].map(|n| f64::from(GetSystemMetrics(n))) };
    // Windows wants a part of 65536, in the middle of the pixel
    let part = |v: f64, from: f64, long: f64| ((v.trunc() - from + 0.5) * 65536.0 / long.max(1.0)) as i32;
    mouse(part(x, left, wide), part(y, top, high), 0, MOUSEEVENTF_MOVE | MOUSEEVENTF_ABSOLUTE | MOUSEEVENTF_VIRTUALDESK)
}

/// "left", "double", "right", "middle", or "down" and "up" around a drag: where the pointer is, or somewhere else.
pub fn click(what: &str, at: Option<(f64, f64)>) -> Result<(), String> {
    static HELD: AtomicBool = AtomicBool::new(false);
    if let Some(at) = at {
        move_to(at)?;
    }
    let (down, up) = match what { "right" => (MOUSEEVENTF_RIGHTDOWN, MOUSEEVENTF_RIGHTUP), "middle" => (MOUSEEVENTF_MIDDLEDOWN, MOUSEEVENTF_MIDDLEUP), _ => (MOUSEEVENTF_LEFTDOWN, MOUSEEVENTF_LEFTUP) };
    for _ in 0..if what == "double" { 2 } else { 1 } {
        if what != "up" { mouse(0, 0, 0, down)? }
        if what != "down" && (what != "up" || HELD.load(Relaxed)) { mouse(0, 0, 0, up)? }
    }
    HELD.store(what == "down", Relaxed);
    Ok(())
}

pub fn scroll(dx: f64, dy: f64) -> Result<(), String> {
    /// One click of a wheel is 120 to Windows, and moves most pages by about 50 points.
    const EACH: f64 = 120.0 / 50.0;
    static PART: Mutex<(f64, f64)> = Mutex::new((0.0, 0.0));
    let (x, y) = whole(&PART, dx.clamp(-2000.0, 2000.0) * EACH, dy.clamp(-2000.0, 2000.0) * EACH);
    if y != 0.0 { mouse(0, 0, y as i32, MOUSEEVENTF_WHEEL)? }
    if x != 0.0 { mouse(0, 0, -x as i32, MOUSEEVENTF_HWHEEL)? }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn keys_have_the_numbers_windows_knows() {
        assert_eq!([scan(30), scan(88), scan(105), scan(125), scan(183), scan(190)], [(30, false), (88, false), (0x4b, true), (0x5b, true), (0x64, false), (0x6b, false)]);
        let pad = |name: &str| on_pad(crate::common::key_code(name).unwrap()).map(|v| v.0);
        assert_eq!([pad("Numpad0"), pad("Numpad7"), pad("NumpadDecimal"), pad("KeyA"), pad("NumpadEnter")], [Some(0x60), Some(0x67), Some(0x6e), None, None]);
    }
}
