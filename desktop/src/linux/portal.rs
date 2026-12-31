//! With Wayland, only the desktop itself may press keys or show the screen for others. It asks the person once, and then gives both.
use super::bus::{self, plain};
use super::{Point, Rect};
use crate::settings;
use gtk::gio::{Cancellable, DBusCallFlags, DBusConnection, DBusSignalFlags, UnixFDList};
use gtk::glib::{MainContext, Variant};
use gtk::prelude::*;
use serde_json::Value;
use std::cell::RefCell;
use std::collections::HashMap;
use std::os::fd::OwnedFd;
use std::rc::Rc;
use std::sync::atomic::{AtomicBool, AtomicU32, Ordering::Relaxed};
use std::sync::{Mutex, Once};
use std::time::{Duration, Instant};

const WHO: &str = "org.freedesktop.portal.Desktop";
const PATH: &str = "/org/freedesktop/portal/desktop";
const REMOTE: &str = "org.freedesktop.portal.RemoteDesktop";
const CAST: &str = "org.freedesktop.portal.ScreenCast";

/// What the person allowed: a session, and its screens.
struct Leave {
    on: DBusConnection,
    session: String,
    /// the number of the picture, and where that screen is
    screens: Vec<(u32, Rect)>,
}
static LEAVE: Mutex<Option<Leave>> = Mutex::new(None);
/// Those of the extra screens, which only a device shows.
static EXTRAS: Mutex<Vec<(u32, Leave)>> = Mutex::new(vec![]);
/// Such a screen doesn't say where it is. It counts as standing out here, so that touches find it.
pub const FAR: f64 = 100_000.0;

type Options = HashMap<&'static str, Variant>;

/// Something the portal answers later, maybe after the person was asked.
fn request(on: &DBusConnection, of: &str, what: &str, with: impl FnOnce(Options) -> Variant, wait: Duration) -> Result<Value, String> {
    static COUNT: AtomicU32 = AtomicU32::new(0);
    let token = format!("lapcontrols{}", COUNT.fetch_add(1, Relaxed));
    let me = on.unique_name().map(|n| n.trim_start_matches(':').replace('.', "_")).unwrap_or_default();
    let path = format!("{PATH}/request/{me}/{token}");
    let place = MainContext::new();
    place.with_thread_default(|| {
        let got: Rc<RefCell<Option<Value>>> = Rc::default();
        let hear = got.clone();
        let _hearing = on.subscribe_to_signal(None, Some("org.freedesktop.portal.Request"), Some("Response"), Some(&path), None, DBusSignalFlags::NONE, move |s| *hear.borrow_mut() = Some(plain(s.parameters)));
        bus::ask(on, WHO, PATH, of, what, Some(&with(HashMap::from([("handle_token", token.to_variant())]))), 20)?;
        let end = Instant::now() + wait;
        while Instant::now() < end {
            while place.iteration(false) {}
            if let Some(mut answer) = got.take() {
                return if answer[0] == 0 { Ok(answer[1].take()) } else { Err("It wasn’t allowed".into()) };
            }
            std::thread::sleep(Duration::from_millis(20));
        }
        Err("Nobody answered the question".into())
    }).map_err(|e| e.to_string())?
}

/// So that the person is asked only once. It says which leave to renew, and is worth nothing to other programs.
fn kept() -> std::path::PathBuf {
    settings::folder().join("allowed")
}

const SCREENS: u32 = 1;
const EXTRA: u32 = 4;

/// `kind` is what it shows, and `file` where the leave to do it again is kept.
fn begin(on: DBusConnection, kind: u32, file: &str) -> Result<Leave, String> {
    let made = request(&on, REMOTE, "CreateSession", |mut o| { o.insert("session_handle_token", format!("lapcontrols{file}").replace('-', "_").to_variant()); (o,).to_variant() }, Duration::from_secs(10))?;
    let session = made["session_handle"].as_str().ok_or("This desktop can’t be controlled")?.to_string();
    let path = gtk::glib::variant::ObjectPath::try_from(session.clone()).map_err(|e| e.to_string())?;
    request(&on, REMOTE, "SelectDevices", |mut o| {
        o.insert("types", 3u32.to_variant()); // keyboard and mouse
        o.insert("persist_mode", 2u32.to_variant());
        if let Ok(token) = std::fs::read_to_string(settings::folder().join(file)) { o.insert("restore_token", token.to_variant()); }
        (&path, o).to_variant()
    }, Duration::from_secs(10))?;
    // a desktop that can't show its screen may still let keys be pressed
    let shows = request(&on, CAST, "SelectSources", |mut o| {
        o.insert("types", kind.to_variant());
        o.insert("multiple", (kind == SCREENS).to_variant());
        o.insert("cursor_mode", 2u32.to_variant()); // with the pointer in the picture
        (&path, o).to_variant()
    }, Duration::from_secs(10));
    if kind == EXTRA && shows.is_err() {
        return Err("This desktop can’t have one more screen. GNOME and KDE Plasma with Wayland can".into());
    }
    let mut given = request(&on, REMOTE, "Start", |o| (&path, "", o).to_variant(), Duration::from_secs(120))?;
    if let Some(token) = given["restore_token"].as_str() {
        let _ = settings::write(file, token.as_bytes());
    }
    let screens = screens(&given["streams"].take());
    Ok(Leave { on, session, screens })
}

fn screens(streams: &Value) -> Vec<(u32, Rect)> {
    let number = |v: &Value, n: usize| v[n].as_f64().unwrap_or(0.0);
    streams.as_array().into_iter().flatten().filter_map(|s| {
        let (at, size) = (&s[1]["position"], &s[1]["size"]);
        Some((s[0].as_u64()? as u32, Rect::new(number(at, 0), number(at, 1), number(size, 0), number(size, 1))))
    }).collect()
}

/// Asks the person, unless that was answered already. Takes as long as the person does.
pub fn ask() {
    static ASKING: AtomicBool = AtomicBool::new(false);
    if ASKING.swap(true, Relaxed) {
        return;
    }
    let new = bus::session().ok_or(String::new()).and_then(|on| begin(on, SCREENS, "allowed"));
    if let Ok(new) = new {
        *leave() = Some(new);
    }
    ASKING.store(false, Relaxed);
}

fn leave() -> std::sync::MutexGuard<'static, Option<Leave>> {
    LEAVE.lock().unwrap_or_else(|broken| broken.into_inner())
}

/// Did the person allow it? What was allowed before is renewed by itself, without another question.
pub fn ready() -> bool {
    static BEFORE: Once = Once::new();
    BEFORE.call_once(|| if kept().is_file() { std::thread::spawn(ask); });
    leave().is_some()
}

/// The screens that may be shown.
pub fn places() -> Vec<(u32, Rect)> {
    leave().as_ref().map(|l| l.screens.clone()).unwrap_or_default()
}

fn extras() -> std::sync::MutexGuard<'static, Vec<(u32, Leave)>> {
    EXTRAS.lock().unwrap_or_else(|broken| broken.into_inner())
}

/// Makes one more screen, after the person was asked, and gives the number of its picture. Takes as long as the person does.
pub fn extra(number: u32) -> Result<u32, String> {
    let on = bus::session().ok_or("This desktop can’t be asked")?;
    let mut new = begin(on, EXTRA, &format!("allowed-{number}"))?;
    let (picture, place) = new.screens.first_mut().ok_or("This desktop can’t have one more screen")?;
    let picture = *picture;
    place.origin.x = FAR + f64::from(picture) * FAR;
    let mut all = extras();
    all.retain(|(n, _)| *n != number);
    all.push((number, new));
    Ok(picture)
}

/// The screen goes when the session that made it ends.
pub fn no_extra(number: u32) {
    let mut all = extras();
    for (_, gone) in all.extract_if(.., |(n, _)| *n == number) {
        let _ = bus::ask(&gone.on, WHO, &gone.session, "org.freedesktop.portal.Session", "Close", None, 2);
    }
}

/// How large an extra screen is comes from who shows it.
pub fn resize(number: u32, size: (u32, u32)) -> Option<Rect> {
    let mut all = extras();
    let (_, place) = all.iter_mut().find(|(n, _)| *n == number)?.1.screens.first_mut()?;
    (place.size.width, place.size.height) = (size.0.into(), size.1.into());
    Some(*place)
}

/// The way to the picture with this number, for one that shows it.
pub fn pictures(id: u32) -> Option<OwnedFd> {
    let (leave, extras) = (leave(), extras());
    let l = leave.iter().chain(extras.iter().map(|(_, l)| l)).find(|l| l.screens.iter().any(|(n, _)| *n == id))?;
    let session = gtk::glib::variant::ObjectPath::try_from(l.session.clone()).ok()?;
    let (answer, files) = l.on.call_with_unix_fd_list_sync(Some(WHO), PATH, CAST, "OpenPipeWireRemote", Some(&(session, Options::new()).to_variant()), None, DBusCallFlags::NONE, 5000, None::<&UnixFDList>, None::<&Cancellable>).ok()?;
    files?.get(answer.child_value(0).get::<gtk::glib::variant::Handle>()?.0).ok()
}

/// Tells the desktop what a finger did. Once the desktop took its leave back, the next one asks again.
fn tell(what: &str, with: impl FnOnce(gtk::glib::variant::ObjectPath, Options, &Leave) -> Option<Variant>) -> Result<(), String> {
    let mut leave = leave();
    let done = leave.as_ref().and_then(|l| {
        let with = with(gtk::glib::variant::ObjectPath::try_from(l.session.clone()).ok()?, Options::new(), l)?;
        Some(bus::ask(&l.on, WHO, PATH, REMOTE, what, Some(&with), 2).map(drop))
    }).unwrap_or(Err("Allow LapControls to control this laptop first".into()));
    if done.is_err() {
        *leave = None;
    }
    done
}

pub fn key(code: u16, down: bool) -> Result<(), String> {
    tell("NotifyKeyboardKeycode", |s, o, _| Some((s, o, i32::from(code), u32::from(down)).to_variant()))
}

pub fn letter(sign: u32) -> Result<(), String> {
    [1u32, 0].into_iter().try_for_each(|down| tell("NotifyKeyboardKeysym", |s, o, _| Some((s, o, sign as i32, down).to_variant())))
}

pub fn move_by(dx: f64, dy: f64) -> Result<(), String> {
    tell("NotifyPointerMotion", |s, o, _| Some((s, o, dx, dy).to_variant()))
}

pub fn move_to(x: f64, y: f64) -> Result<(), String> {
    if x >= FAR {
        let extras = extras();
        let (l, stream, place) = extras.iter().flat_map(|(_, l)| l.screens.iter().map(move |(n, place)| (l, *n, place))).find(|(.., place)| place.has(Point { x, y })).ok_or("This screen is gone")?;
        let session = gtk::glib::variant::ObjectPath::try_from(l.session.clone()).map_err(|e| e.to_string())?;
        return bus::ask(&l.on, WHO, PATH, REMOTE, "NotifyPointerMotionAbsolute", Some(&(session, Options::new(), stream, x - place.origin.x, y - place.origin.y).to_variant()), 2).map(drop);
    }
    tell("NotifyPointerMotionAbsolute", |s, o, l| {
        let (stream, place) = l.screens.iter().find(|(_, place)| place.has(Point { x, y }))?;
        Some((s, o, *stream, x - place.origin.x, y - place.origin.y).to_variant())
    })
}

pub fn button(n: u32, down: bool) -> Result<(), String> {
    const LEFT: i32 = 0x110;
    let button = LEFT + match n { 3 => 1, 2 => 2, _ => 0 };
    tell("NotifyPointerButton", |s, o, _| Some((s, o, button, u32::from(down)).to_variant()))
}

pub fn scroll(dx: f64, dy: f64) -> Result<(), String> {
    tell("NotifyPointerAxis", |s, o, _| Some((s, o, dx, dy).to_variant()))
}
