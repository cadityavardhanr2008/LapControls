//! Brightness, dark mode, leaving, windows, internet radio and MIDI.
use super::x::{self, X, wayland};
use super::{Display, Point, Rect, bus, desktop, displays, inside_of, line, number, says, set_setting, setting, spot};
use crate::later::{program, run};
use gtk::gio::{Cancellable, DBusConnection, DBusConnectionFlags};
use gtk::prelude::*;
use std::ffi::{c_char, c_int, c_long, c_void};
use std::io::{BufRead, BufReader};
use std::process::{Child, Command, Stdio};
use std::sync::atomic::{AtomicBool, Ordering::Relaxed};
use std::sync::{Arc, Mutex};

/// Where the light of the built-in screen is. The chip's own way counts more than the makers' older ones.
fn light() -> Option<std::path::PathBuf> {
    let all = inside_of("/sys/class/backlight");
    all.iter().find(|l| line(l.join("type")).as_deref() == Some("raw")).or(all.first()).cloned()
}

/// 0 to 100, or nothing for a monitor that sets its own brightness.
pub fn brightness() -> Option<u8> {
    let light = light()?;
    Some((number(light.join("brightness"))? / number(light.join("max_brightness"))? * 100.0).round() as u8)
}

pub fn set_brightness(percent: u8) -> bool {
    let set = || {
        let light = light()?;
        let to = (number(light.join("max_brightness"))? * f64::from(percent.min(100)) / 100.0).round().max(1.0) as u32; // 0 is dark on many
        let what = ("backlight", light.file_name()?.to_str()?, to).to_variant();
        bus::ask(&bus::system()?, "org.freedesktop.login1", "/org/freedesktop/login1/session/auto", "org.freedesktop.login1.Session", "SetBrightness", Some(&what), 3).ok()
    };
    set().is_some()
}

const LOOK: &str = "org.gnome.desktop.interface";

pub fn dark() -> Option<bool> {
    if desktop().contains("KDE") {
        let name = run(program("kreadconfig6").or(program("kreadconfig5"))?, &["--file", "kdeglobals", "--group", "General", "--key", "ColorScheme"], 5).ok()?;
        return Some(name.to_lowercase().contains("dark"));
    }
    setting(LOOK, "color-scheme").map(|s| s.contains("dark")).or_else(|| Some(setting(LOOK, "gtk-theme")?.to_lowercase().contains("dark")))
}

pub fn set_dark(on: bool) -> bool {
    if desktop().contains("KDE") {
        return program("plasma-apply-colorscheme").is_some_and(|p| run(p, &[if on { "BreezeDark" } else { "BreezeLight" }], 10).is_ok());
    }
    set_setting(LOOK, "color-scheme", if on { "prefer-dark" } else { "default" })
}

const NIGHT: &str = "org.gnome.settings-daemon.plugins.color";

pub fn warm() -> Option<bool> {
    setting(NIGHT, "night-light-enabled").map(|s| s == "true")
}

pub fn set_warm(on: bool) -> bool {
    set_setting(NIGHT, "night-light-enabled", if on { "true" } else { "false" })
}

/// Locking, sleeping and leaving. GNOME and KDE ask first for the last three, so nobody loses unsaved work.
pub fn leave(what: &str) -> Result<(), String> {
    let gnome = |how: &str| program("gnome-session-quit").filter(|_| desktop().contains("GNOME")).map(|p| run(p, &[how], 60));
    let kde = |what: &str| bus::session().filter(|_| desktop().contains("KDE")).map(|on| bus::ask(&on, "org.kde.LogoutPrompt", "/LogoutPrompt", "org.kde.LogoutPrompt", what, None, 60).map(|_| String::new()));
    match what {
        "lock" => run("loginctl", &["lock-session"], 5),
        "screen" if wayland() => {
            let on = bus::session().ok_or("This desktop can’t switch its screen off")?;
            bus::set_property(&on, "org.gnome.Mutter.DisplayConfig", "/org/gnome/Mutter/DisplayConfig", "org.gnome.Mutter.DisplayConfig", "PowerSaveMode", &3i32.to_variant()).map(|_| String::new())
        }
        "screen" => run("xset", &["dpms", "force", "off"], 5),
        "sleep" => run("systemctl", &["suspend"], 10),
        "saver" => {
            let on = bus::session().ok_or("This desktop has no screen saver")?;
            bus::ask(&on, "org.freedesktop.ScreenSaver", "/org/freedesktop/ScreenSaver", "org.freedesktop.ScreenSaver", "SetActive", Some(&(true,).to_variant()), 5)
                .or_else(|_| bus::ask(&on, "org.gnome.ScreenSaver", "/org/gnome/ScreenSaver", "org.gnome.ScreenSaver", "SetActive", Some(&(true,).to_variant()), 5)).map(|_| String::new())
        }
        "restart" => gnome("--reboot").or_else(|| kde("promptReboot")).unwrap_or_else(|| run("systemctl", &["reboot"], 10)),
        "off" => gnome("--power-off").or_else(|| kde("promptShutDown")).unwrap_or_else(|| run("systemctl", &["poweroff"], 10)),
        "out" => gnome("--logout").or_else(|| kde("promptLogout")).unwrap_or_else(|| run("loginctl", &["terminate-session", &std::env::var("XDG_SESSION_ID").unwrap_or_default()], 10)),
        _ => Err(String::new()),
    }.map(drop)
}

pub fn do_not_disturb() -> Result<(), String> {
    const PLACE: &str = "org.gnome.desktop.notifications";
    let on = setting(PLACE, "show-banners").ok_or("This desktop doesn’t let other programs switch Do Not Disturb")?;
    if set_setting(PLACE, "show-banners", if on == "true" { "false" } else { "true" }) { Ok(()) } else { Err("Do Not Disturb didn’t switch".into()) }
}

/// Apple's Shortcuts app has no counterpart here.
pub fn shortcuts() -> Vec<String> {
    vec![]
}

pub fn shortcut(_: &str) -> Result<(), String> {
    Err("Apple’s Shortcuts only work on a Mac. Use a command instead".into())
}

/// Where GNOME shows a call that comes in, whoever rings.
pub const BANNERS: &str = "gnome-shell";

/// Finds a button by its words in the windows of a program, and presses it if asked, the way screen readers do. Nothing but buttons is read.
pub fn button(app: &str, words: &[&str], press: bool) -> bool {
    const STATUS: &str = "org.a11y.Status";
    let (Some(on), Some(session)) = (readers(), bus::session()) else { return false };
    if let Some(done) = look(&on, app, words, press) {
        return done;
    }
    if !press {
        return false;
    }
    // programs made of web pages only tell what they show once somebody reads the screen, which costs them something, so not for longer than needed
    let tell = |yes: bool| bus::set_property(&session, "org.a11y.Bus", "/org/a11y/bus", STATUS, "ScreenReaderEnabled", &yes.to_variant()).is_ok();
    if bus::property(&session, "org.a11y.Bus", "/org/a11y/bus", STATUS, "ScreenReaderEnabled") == Some(true.into()) || !tell(true) {
        return false; // somebody really uses one, so there was nothing more to hear
    }
    std::thread::sleep(std::time::Duration::from_millis(900));
    let done = look(&on, app, words, press).unwrap_or(false);
    tell(false);
    done
}

/// The line on which programs describe their windows.
fn readers() -> Option<DBusConnection> {
    static LINE: Mutex<Option<DBusConnection>> = Mutex::new(None);
    let mut line = LINE.lock().unwrap_or_else(|broken| broken.into_inner());
    if line.as_ref().is_none_or(DBusConnection::is_closed) {
        let session = bus::session()?;
        let _ = bus::set_property(&session, "org.a11y.Bus", "/org/a11y/bus", "org.a11y.Status", "IsEnabled", &true.to_variant()); // programs that start from now on answer
        let place = bus::plain(&bus::ask(&session, "org.a11y.Bus", "/org/a11y/bus", "org.a11y.Bus", "GetAddress", None, 3).ok()?);
        let how = DBusConnectionFlags::AUTHENTICATION_CLIENT | DBusConnectionFlags::MESSAGE_BUS_CONNECTION;
        *line = DBusConnection::for_address_sync(place[0].as_str()?, how, None, None::<&Cancellable>).ok();
    }
    line.clone()
}

/// `None` if there is no such button.
fn look(on: &DBusConnection, app: &str, words: &[&str], press: bool) -> Option<bool> {
    const ONE: &str = "org.a11y.atspi.Accessible";
    let end = std::time::Instant::now() + std::time::Duration::from_millis(if press { 4000 } else { 400 });
    let children = |(who, path): &(String, String)| -> Vec<(String, String)> {
        let all = bus::ask(on, who, path, ONE, "GetChildren", None, 1).map(|v| bus::plain(&v)).unwrap_or_default();
        all[0].as_array().into_iter().flatten().filter_map(|c| Some((c[0].as_str()?.into(), c[1].as_str()?.into()))).collect()
    };
    let name = |(who, path): &(String, String)| bus::property(on, who, path, ONE, "Name").and_then(|v| Some(v.as_str()?.to_lowercase())).unwrap_or_default();
    let called = super::name_of(app).unwrap_or_default().to_lowercase();
    let root = ("org.a11y.atspi.Registry".to_string(), "/org/a11y/atspi/accessible/root".to_string());
    let mut left: std::collections::VecDeque<_> = children(&root).into_iter().filter(|a| { let n = name(a); !n.is_empty() && (n == app.to_lowercase() || n == called) }).collect();
    while let Some(one) = left.pop_front().filter(|_| std::time::Instant::now() < end) {
        let role = bus::ask(on, &one.0, &one.1, ONE, "GetRole", None, 1).map(|v| bus::plain(&v)).unwrap_or_default();
        // a button, one that stays pressed, a box to tick
        if [43, 62, 7].iter().any(|r| role[0] == *r) && says(&name(&one), words) {
            return Some(!press || bus::ask(on, &one.0, &one.1, "org.a11y.atspi.Action", "DoAction", Some(&(0i32,).to_variant()), 3).is_ok_and(|v| bus::plain(&v)[0] == true));
        }
        left.extend(children(&one));
    }
    None
}

// ---- windows
/// Puts the window in front somewhere: "left", "top right", "centre", "next" for the next screen, and so on.
pub fn place_window(place: &str) -> Result<(), String> {
    let part = spot(place).ok_or("Choose a place in the settings")?;
    let none = if wayland() { "With Wayland, only the desktop itself may move windows" } else { "The program in front has no window that can be moved" };
    let screens: Vec<Rect> = displays().iter().map(|d: &Display| d.place).collect();
    x::with(|x| {
        let window = x.active()?;
        let (now, frame) = (outer(x, window)?, frame(x, window));
        let middle = Point { x: now.origin.x + now.size.width / 2.0, y: now.origin.y + now.size.height / 2.0 };
        let at = screens.iter().position(|s| s.has(middle)).unwrap_or(0);
        let room = room(x, screens.get(if place == "next" { (at + 1) % screens.len().max(1) } else { at })?);
        let to = Rect::new(room.origin.x + part[0] * room.size.width, room.origin.y + part[1] * room.size.height, part[2] * room.size.width, part[3] * room.size.height);
        let full = ["_NET_WM_STATE_MAXIMIZED_VERT", "_NET_WM_STATE_MAXIMIZED_HORZ"].map(|n| x.atom(n) as c_long);
        x.tell(window, "_NET_WM_STATE", [0, full[0], full[1], 2, 0]); // what fills the screen can't be moved
        let [left, right, top, bottom] = frame;
        // the numbers after the flags are the frame's corner and the size without it
        let size = [to.size.width - left - right, to.size.height - top - bottom].map(|v| v.max(1.0) as c_long);
        x.tell(window, "_NET_MOVERESIZE_WINDOW", [(0xf << 8) | (2 << 12) | 1, to.origin.x as c_long, to.origin.y as c_long, size[0], size[1]]);
        Some(())
    }).ok_or(none.into())
}

/// How much the frame adds: left, right, top, bottom. Programs that draw their own shadow count it as theirs, so there it is less than nothing.
fn frame(x: &X, window: u64) -> [f64; 4] {
    let of = |name| <[u64; 4]>::try_from(x.numbers(window, name)).ok();
    of("_NET_FRAME_EXTENTS").map(|e| e.map(|v| v as f64)).or_else(|| of("_GTK_FRAME_EXTENTS").map(|e| e.map(|v| -(v as f64)))).unwrap_or_default()
}

fn outer(x: &X, window: u64) -> Option<Rect> {
    let (mut root, mut child, mut a, mut b, mut w, mut h, mut edge, mut deep) = (0, 0, 0, 0, 0, 0, 0, 0);
    // SAFETY: everything that is filled in outlives the calls
    unsafe {
        if (x.lib.XGetGeometry)(x.on, window, &mut root, &mut a, &mut b, &mut w, &mut h, &mut edge, &mut deep) == 0 {
            return None;
        }
        (x.lib.XTranslateCoordinates)(x.on, window, x.root, 0, 0, &mut a, &mut b, &mut child);
    }
    let [left, right, top, bottom] = frame(x, window);
    Some(Rect::new(f64::from(a) - left, f64::from(b) - top, f64::from(w) + left + right, f64::from(h) + top + bottom))
}

/// A screen without the bars of the desktop.
fn room(x: &X, screen: &Rect) -> Rect {
    let Some([l, t, w, h]) = x.numbers(x.root, "_NET_WORKAREA").get(..4).and_then(|a| <[u64; 4]>::try_from(a).ok()).map(|a| a.map(|v| v as f64)) else { return *screen };
    let (s, z) = (screen.origin, screen.size);
    let (left, top) = (s.x.max(l), s.y.max(t));
    let (right, bottom) = ((s.x + z.width).min(l + w), (s.y + z.height).min(t + h));
    if right > left && bottom > top { Rect::new(left, top, right - left, bottom - top) } else { *screen }
}

// ---- internet radio
/// The address, what plays it, and whether it is heard yet.
static RADIO: Mutex<Option<(String, Child, Arc<AtomicBool>)>> = Mutex::new(None);

/// Plays an address here, or stops with `None`.
pub fn radio(address: Option<&str>) -> bool {
    let mut radio = RADIO.lock().unwrap_or_else(|broken| broken.into_inner());
    if let Some((_, mut old, _)) = radio.take() {
        let _ = old.kill();
        let _ = old.wait();
    }
    let Some(address) = address.filter(|a| a.starts_with("http://") || a.starts_with("https://")) else { return false };
    let started = Command::new("gst-launch-1.0").args(["playbin", &format!("uri={address}"), "flags=2"]).stdin(Stdio::null()).stdout(Stdio::piped()).stderr(Stdio::null()).spawn();
    let Ok(mut player) = started else { return false };
    let heard = Arc::new(AtomicBool::new(false));
    if let Some(out) = player.stdout.take() {
        let heard = heard.clone();
        std::thread::spawn(move || BufReader::new(out).lines().map_while(Result::ok).filter(|l| l.contains("to PLAYING") || l.contains("New clock")).for_each(|_| heard.store(true, Relaxed)));
    }
    *radio = Some((address.into(), player, heard));
    true
}

/// The address that plays here, and whether it is heard yet. A station that failed is let go.
pub fn on_air() -> Option<(String, bool)> {
    let mut radio = RADIO.lock().unwrap_or_else(|broken| broken.into_inner());
    let (address, player, heard) = radio.as_mut()?;
    if !matches!(player.try_wait(), Ok(None)) {
        *radio = None;
        return None;
    }
    Some((address.clone(), heard.load(Relaxed)))
}

// ---- notes for instruments and other programs
/// Sends three bytes from a MIDI source called LapControls, which music programs can listen to.
pub fn midi(bytes: [u8; 3]) -> Result<(), String> {
    type Open = unsafe extern "C" fn(*mut *mut c_void, *mut *mut c_void, *const c_char, c_int) -> c_int;
    type Write = unsafe extern "C" fn(*mut c_void, *const c_void, usize) -> isize;
    type Drain = unsafe extern "C" fn(*mut c_void) -> c_int;
    static SOURCE: Mutex<usize> = Mutex::new(0);
    let why = "MIDI doesn’t work on this laptop";
    let mut known = SOURCE.lock().unwrap_or_else(|broken| broken.into_inner());
    // SAFETY: the types are those of ALSA's header rawmidi.h, and what they point to outlives the calls
    unsafe {
        let alsa = libc::dlopen(c"libasound.so.2".as_ptr(), libc::RTLD_LAZY);
        let find = |name: &std::ffi::CStr| Some(libc::dlsym(alsa, name.as_ptr())).filter(|f| !alsa.is_null() && !f.is_null()).ok_or(why);
        let open: Open = std::mem::transmute(find(c"snd_rawmidi_open")?);
        let write: Write = std::mem::transmute(find(c"snd_rawmidi_write")?);
        let drain: Drain = std::mem::transmute(find(c"snd_rawmidi_drain")?);
        if *known == 0 {
            let mut out = std::ptr::null_mut();
            if open(std::ptr::null_mut(), &mut out, c"virtual".as_ptr(), 0) < 0 {
                return Err(why.into());
            }
            *known = out as usize;
            std::thread::sleep(std::time::Duration::from_millis(150)); // programs need a moment to notice it
        }
        let out = *known as *mut c_void;
        if write(out, bytes.as_ptr().cast(), if bytes[0] & 0xE0 == 0xC0 { 2 } else { 3 }) < 0 { return Err(why.into()) }
        drain(out);
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Run in a desktop of its own: `cargo test a_button_of_another_program -- --ignored`
    #[test]
    #[ignore = "opens a window, and needs zenity"]
    fn a_button_of_another_program_is_found_and_pressed() {
        assert!(!button("zenity", &["answer"], false));
        let mut call = Command::new("zenity").args(["--question", "--text=Ann is calling", "--ok-label=Answer", "--cancel-label=Decline"]).spawn().unwrap();
        let there = (0..60).any(|_| { std::thread::sleep(std::time::Duration::from_millis(100)); button("zenity", &["answer"], false) });
        assert!(there && !button("zenity", &["leave"], false) && !button("another", &["answer"], false));
        assert!(button("zenity", &["answer", "accept"], true));
        assert_eq!(call.wait().unwrap().code(), Some(0), "that was Answer, not Decline");
    }
}
