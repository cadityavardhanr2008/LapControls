//! Presses keys and moves the mouse: with X11 right away, with Wayland through the desktop, which asks the person once.
use super::portal;
use super::x::{self, X, wayland};
use super::{Point, combo, displays};
use std::os::raw::{c_int, c_uint};
use std::sync::Mutex;
use std::sync::atomic::{AtomicBool, Ordering::Relaxed};
use std::thread::sleep;
use std::time::{Duration, Instant};

pub fn can_press() -> bool {
    if wayland() { portal::ready() } else { x::with(|x| x.test.as_ref().map(drop)).is_some() }
}

/// Lets the desktop show its question. The person answers it; nothing here can.
pub fn ask_to_press() {
    if wayland() {
        portal::ask();
    }
}

/// With Wayland the desktop asks one question for the keys and the screen; with X11 none.
pub fn permits() -> Vec<(&'static str, bool)> {
    if wayland() { vec![("press", portal::ready())] } else { vec![] }
}

pub fn permit(_: &str) {
    ask_to_press();
}

pub fn may_press() -> Result<(), String> {
    static ASKED: Mutex<Option<Instant>> = Mutex::new(None);
    if can_press() {
        return Ok(());
    }
    if !wayland() {
        return Err("This desktop doesn’t let programs press keys".into());
    }
    let mut asked = ASKED.lock().unwrap_or_else(|broken| broken.into_inner());
    if asked.is_none_or(|at| at.elapsed().as_secs() >= 60) {
        *asked = Some(Instant::now());
        std::thread::spawn(ask_to_press);
    }
    Err("Your laptop asks whether LapControls may control it. Allow that, then try again".into())
}

/// One key goes down or up, by the number Linux has for it.
fn key(code: u16, down: bool) -> Result<(), String> {
    if wayland() {
        return portal::key(code, down);
    }
    fake(|x, test| {
        // SAFETY: plain numbers; X counts from 8
        unsafe { (test.XTestFakeKeyEvent)(x.on, c_uint::from(code) + 8, c_int::from(down), 0) };
    })
}

fn fake(work: impl FnOnce(&X, &x11_dl::xtest::Xf86vmode)) -> Result<(), String> {
    x::with(|x| {
        work(x, x.test.as_ref()?);
        Some(())
    }).ok_or("This desktop doesn’t let programs press keys".into())
}

/// Presses keys and lets go. With `down` it does only one of the two, for a key that is held.
pub fn press(keys: &str, down: Option<bool>) -> Result<(), String> {
    let (held, last) = combo(keys).ok_or("Choose the keys in the settings")?;
    may_press()?;
    // while Num Lock is off, the number pad's own keys would be Home, End, arrows and Delete
    // shortcut: the point is always “.”, until somebody needs the comma of their country
    if let (None, true, false, Some(number)) = (down, held.is_empty(), num_lock(), keys.strip_prefix("Numpad").map(|n| if n == "Decimal" { "." } else { n }).filter(|n| n.len() == 1)) {
        return write(number);
    }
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

/// The number X has for a letter or sign.
fn sign(c: char) -> u32 {
    match c {
        '\t' => 0xff09,
        c if u32::from(c) < 0x100 => c.into(),
        c => 0x0100_0000 + u32::from(c),
    }
}

/// Types any text into the program in front, whatever the keyboard's language.
pub fn write(text: &str) -> Result<(), String> {
    may_press()?;
    for (n, line) in text.split('\n').enumerate() {
        if n > 0 {
            press("Enter", None)?;
        }
        for c in line.chars() {
            if wayland() { portal::letter(sign(c))? } else { letter(sign(c))? }
            sleep(Duration::from_millis(4));
        }
    }
    Ok(())
}

/// Types a letter with X. One that this keyboard doesn't have is put on a key that means nothing, just for this moment.
fn letter(sign: u32) -> Result<(), String> {
    const SHIFT: c_uint = 50;
    let sign = u64::from(sign);
    let strike = |x: &X, test: &x11_dl::xtest::Xf86vmode, key: c_uint, shift: bool| {
        let all = [(SHIFT, 1, shift), (key, 1, true), (key, 0, true), (SHIFT, 0, shift)];
        // SAFETY: plain numbers
        all.iter().filter(|(.., on)| *on).for_each(|(key, down, _)| unsafe { _ = (test.XTestFakeKeyEvent)(x.on, *key, *down, 0) });
    };
    let known = x::with(|x| {
        // SAFETY: X only looks these up
        let key = unsafe { (x.lib.XKeysymToKeycode)(x.on, sign) };
        let level = (0..2).find(|l| key != 0 && unsafe { (x.lib.XkbKeycodeToKeysym)(x.on, key, 0, *l) } == sign)?;
        strike(x, x.test.as_ref()?, key.into(), level == 1);
        Some(())
    });
    if known.is_some() {
        return Ok(());
    }
    // a place without a meaning
    let spare = x::with(|x| {
        let (mut from, mut to, mut each) = (0, 0, 0);
        // SAFETY: the list has `each` signs for every key between the two, and X gets it back
        unsafe {
            (x.lib.XDisplayKeycodes)(x.on, &mut from, &mut to);
            let all = (x.lib.XGetKeyboardMapping)(x.on, from as u8, to - from + 1, &mut each);
            if all.is_null() { return None }
            let free = (0..=to - from).rev().find(|k| (0..each).all(|n| *all.offset((k * each + n) as isize) == 0));
            (x.lib.XFree)(all.cast());
            let key = from + free?;
            (x.lib.XChangeKeyboardMapping)(x.on, key, 1, &mut { sign }, 1);
            Some(key)
        }
    }).ok_or("This keyboard has no room for this sign")?;
    sleep(Duration::from_millis(30)); // programs have to hear of the new key first
    fake(|x, test| strike(x, test, spare as c_uint, false))?;
    sleep(Duration::from_millis(30));
    fake(|x, _| {
        // SAFETY: as above
        unsafe { (x.lib.XChangeKeyboardMapping)(x.on, spare, 1, &mut 0, 1) };
    })
}

fn pointer() -> Option<Point> {
    pointer_and_held().map(|(at, _)| at)
}

/// Whether Num Lock is known to be on. Wayland doesn't say.
fn num_lock() -> bool {
    !wayland() && pointer_and_held().is_some_and(|(_, held)| held & x11_dl::xlib::Mod2Mask != 0)
}

/// Where the pointer is, and which keys such as Shift and Num Lock are on.
fn pointer_and_held() -> Option<(Point, c_uint)> {
    x::with(|x| {
        let (mut root, mut child, mut a, mut b, mut c, mut d, mut held) = (0, 0, 0, 0, 0, 0, 0);
        // SAFETY: everything that is filled in outlives the call
        unsafe { (x.lib.XQueryPointer)(x.on, x.root, &mut root, &mut child, &mut a, &mut b, &mut c, &mut d, &mut held) };
        Some((Point { x: a.into(), y: b.into() }, held))
    })
}

pub fn move_by(dx: f64, dy: f64) -> Result<(), String> {
    may_press()?;
    let (dx, dy) = (dx.clamp(-2000.0, 2000.0), dy.clamp(-2000.0, 2000.0));
    if wayland() {
        return portal::move_by(dx, dy);
    }
    static PART: Mutex<(f64, f64)> = Mutex::new((0.0, 0.0)); // slow moves are less than a point at a time
    let (x, y) = {
        let mut part = PART.lock().unwrap_or_else(|broken| broken.into_inner());
        let (x, y) = (part.0 + dx, part.1 + dy);
        *part = (x.fract(), y.fract());
        (x.trunc(), y.trunc())
    };
    let from = pointer().ok_or("This desktop doesn’t let programs move the mouse")?;
    let (to, screens) = (Point { x: from.x + x, y: from.y + y }, displays());
    let to = if screens.iter().any(|s| s.place.has(to)) { to } else { screens.iter().find(|s| s.place.has(from)).map_or(from, |s| s.place.keep(to)) };
    move_to((to.x, to.y))
}

/// Puts the pointer somewhere, with what it drags.
pub fn move_to((x, y): (f64, f64)) -> Result<(), String> {
    may_press()?;
    if wayland() {
        return portal::move_to(x, y);
    }
    fake(|on, test| {
        // SAFETY: plain numbers; -1 is the screen the pointer is on
        unsafe { (test.XTestFakeMotionEvent)(on.on, -1, x as c_int, y as c_int, 0) };
    })
}

/// The buttons of a mouse: 1 left, 2 middle, 3 right, 4 to 7 the wheel.
fn button(n: u32, down: bool) -> Result<(), String> {
    if wayland() {
        return portal::button(n, down);
    }
    fake(|x, test| {
        // SAFETY: plain numbers
        unsafe { (test.XTestFakeButtonEvent)(x.on, n, c_int::from(down), 0) };
    })
}

/// "left", "double", "right", "middle", or "down" and "up" around a drag: where the pointer is, or somewhere else.
pub fn click(what: &str, at: Option<(f64, f64)>) -> Result<(), String> {
    static HELD: AtomicBool = AtomicBool::new(false);
    may_press()?;
    if let Some(at) = at {
        move_to(at)?;
    }
    let n = match what { "right" => 3, "middle" => 2, _ => 1 };
    for _ in 0..if what == "double" { 2 } else { 1 } {
        if what != "up" { button(n, true)? }
        if what != "down" && (what != "up" || HELD.load(Relaxed)) { button(n, false)? }
    }
    HELD.store(what == "down", Relaxed);
    Ok(())
}

pub fn scroll(dx: f64, dy: f64) -> Result<(), String> {
    /// So far does one click of a wheel move most pages.
    const CLICK: f64 = 50.0;
    may_press()?;
    let (dx, dy) = (dx.clamp(-2000.0, 2000.0), dy.clamp(-2000.0, 2000.0));
    if wayland() {
        return portal::scroll(-dx, -dy); // there, more is further down
    }
    static PART: Mutex<(f64, f64)> = Mutex::new((0.0, 0.0));
    let (x, y) = {
        let mut part = PART.lock().unwrap_or_else(|broken| broken.into_inner());
        let (x, y) = (part.0 + dx / CLICK, part.1 + dy / CLICK);
        *part = (x.fract(), y.fract());
        (x.trunc(), y.trunc())
    };
    for (far, more, less) in [(y, 4, 5), (x, 6, 7)] {
        for _ in 0..far.abs() as u32 {
            let n = if far > 0.0 { more } else { less };
            button(n, true)?;
            button(n, false)?;
        }
    }
    Ok(())
}
