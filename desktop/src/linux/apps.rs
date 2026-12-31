//! Programs and their icons, the clipboard, and whether somebody is here. A program is known by the `.desktop` file that every menu shows it from.
use super::x::{self, X, wayland};
use super::{App, bare_name, bus};
use crate::later::run;
use gtk::prelude::*;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicIsize, Ordering::Relaxed};
use std::sync::{Arc, Mutex, Once, mpsc};
use std::time::{Duration, Instant};

#[derive(Debug, Default, PartialEq)]
struct Entry {
    file: String,
    name: String,
    /// the program it starts, without its folder
    program: String,
    icon: String,
    /// how its windows call themselves
    class: String,
    kinds: String,
    shown: bool,
}

/// Reads the part of the file that is about the program itself.
fn entry(file: &str, text: &str) -> Option<Entry> {
    let part = text.lines().skip_while(|l| l.trim() != "[Desktop Entry]").skip(1).take_while(|l| !l.starts_with('['));
    let mut e = Entry { file: file.into(), shown: true, ..Entry::default() };
    let mut kind = String::new();
    for (key, value) in part.filter_map(|l| l.split_once('=')).map(|(k, v)| (k.trim(), v.trim())) {
        match key {
            "Name" => e.name = value.into(),
            "Exec" => e.program = program_in(value),
            "Icon" => e.icon = value.into(),
            "StartupWMClass" => e.class = value.into(),
            "Categories" => e.kinds = value.into(),
            "Type" => kind = value.into(),
            "NoDisplay" | "Hidden" if value == "true" => e.shown = false,
            _ => {}
        }
    }
    (kind == "Application" && !e.name.is_empty()).then_some(e)
}

/// `env A=b "/opt/My App/app" --new %U` starts "app".
fn program_in(exec: &str) -> String {
    let (mut parts, mut now, mut quoted) = (vec![], String::new(), false);
    for c in exec.chars() {
        match c {
            '"' => quoted = !quoted,
            ' ' if !quoted => parts.push(std::mem::take(&mut now)),
            c => now.push(c),
        }
    }
    parts.push(now);
    let mut parts = parts.iter().filter(|p| !p.is_empty());
    let program = parts.find(|p| *p != "env" && !p.ends_with("/env") && !p.contains('=')).cloned().unwrap_or_default();
    let last = |of: &str| of.rsplit('/').next().unwrap_or_default().to_string();
    if last(&program) == "flatpak" {
        return exec.split("--command=").nth(1).and_then(|c| c.split(' ').next()).map(last).unwrap_or_default();
    }
    last(&program)
}

/// Every program in the menus, those of the person first, as these count more.
fn entries() -> Arc<Vec<Entry>> {
    static KNOWN: Mutex<Option<(Instant, Arc<Vec<Entry>>)>> = Mutex::new(None);
    let mut known = KNOWN.lock().unwrap_or_else(|broken| broken.into_inner());
    if let Some((at, all)) = known.as_ref().filter(|(at, _)| at.elapsed() < Duration::from_secs(10)) {
        let _ = at;
        return all.clone();
    }
    let home = crate::tools::home();
    let shared = std::env::var("XDG_DATA_DIRS").ok().filter(|d| !d.is_empty()).unwrap_or("/usr/local/share:/usr/share".into());
    let own = std::env::var_os("XDG_DATA_HOME").map_or(home.join(".local/share"), PathBuf::from);
    let mut folders = vec![own, home.join(".local/share/flatpak/exports/share")];
    folders.extend(shared.split(':').map(PathBuf::from));
    folders.extend(["/var/lib/flatpak/exports/share", "/var/lib/snapd/desktop", "/usr/share"].map(PathBuf::from));
    let mut all: Vec<Entry> = vec![];
    let mut seen = std::collections::HashSet::new();
    for folder in folders {
        let mut left = vec![(folder.join("applications"), 0)];
        while let Some((place, depth)) = left.pop() {
            for path in std::fs::read_dir(place).into_iter().flatten().flatten().map(|f| f.path()) {
                if path.is_dir() && depth < 2 {
                    left.push((path, depth + 1));
                } else if path.extension().is_some_and(|e| e == "desktop") && path.file_name().is_some_and(|n| seen.insert(n.to_owned())) {
                    all.extend(std::fs::read_to_string(&path).ok().and_then(|text| entry(&path.to_string_lossy(), &text)));
                }
            }
        }
    }
    let all = Arc::new(all);
    *known = Some((Instant::now(), all.clone()));
    all
}

fn stem(file: &str) -> &str {
    file.rsplit('/').next().unwrap_or_default().trim_end_matches(".desktop")
}

/// The program behind any of these names: of its window, its file, or what runs.
fn behind<'a>(all: &'a [Entry], names: &[&str]) -> Option<&'a Entry> {
    let names: Vec<&str> = names.iter().copied().filter(|n| !n.is_empty() && !["python3", "python", "sh", "bash", "electron", "java", "gjs", "gjs-console", "node", "wine"].contains(n)).collect();
    let is = |of: &str| !of.is_empty() && names.iter().any(|n| n.eq_ignore_ascii_case(of));
    let tail = |e: &Entry| stem(&e.file).rsplit('.').next().unwrap_or_default().to_string();
    let ways: [&dyn Fn(&Entry) -> bool; 4] = [&|e| is(&e.class), &|e| is(stem(&e.file)), &|e| is(&e.program), &|e| is(&tail(e)) || is(&e.name)];
    ways.iter().find_map(|way| all.iter().filter(|e| way(e)).max_by_key(|e| e.shown))
}

fn exe(pid: i32) -> String {
    std::fs::read_link(format!("/proc/{pid}/exe")).ok().and_then(|p| p.file_name().map(|n| n.to_string_lossy().trim_end_matches(" (deleted)").to_string())).unwrap_or_default()
}

fn about(x: &X, window: u64) -> Option<App> {
    let names = x.words(window, "WM_CLASS");
    let pid = x.numbers(window, "_NET_WM_PID").first().map_or(0, |p| *p as i32);
    let (instance, class) = (names.first()?.as_str(), names.last()?.as_str());
    let all = entries();
    Some(match behind(&all, &[class, instance, &exe(pid)]) {
        Some(e) => App { id: e.file.clone(), name: e.name.clone(), pid },
        None => App { id: class.into(), name: class.into(), pid },
    })
}

fn windows(x: &X) -> Vec<(u64, App)> {
    let skip = x.atom("_NET_WM_STATE_SKIP_TASKBAR");
    let all = x.numbers(x.root, "_NET_CLIENT_LIST").into_iter().filter(|w| !x.numbers(*w, "_NET_WM_STATE").contains(&skip));
    all.filter_map(|w| Some((w, about(x, w)?))).collect()
}

/// shortcut: with Wayland only older programs tell that they are in front; ask the desktop itself once GNOME and KDE agree on a way
pub fn front() -> Option<App> {
    x::with(|x| about(x, x.active()?))
}

/// The numbers of this person's processes.
pub(super) fn mine() -> Vec<i32> {
    use std::os::unix::fs::MetadataExt;
    // SAFETY: only asks who this is
    let me = unsafe { libc::getuid() };
    let all = std::fs::read_dir("/proc").into_iter().flatten().flatten().filter(|f| f.metadata().is_ok_and(|m| m.uid() == me));
    all.filter_map(|f| f.file_name().to_str()?.parse().ok()).collect()
}

/// Those with a window, and with Wayland those from the menus that run at all.
pub fn running() -> Vec<App> {
    let mut all: Vec<App> = vec![];
    let mut add = |app: App| if !all.iter().any(|a| a.id == app.id) { all.push(app) };
    x::with(|x| Some(windows(x))).into_iter().flatten().for_each(|(_, app)| add(app));
    if wayland() {
        let known = entries();
        for pid in mine() {
            let name = exe(pid);
            if let Some(e) = known.iter().find(|e| e.shown && !name.is_empty() && (e.program == name || e.class == name)).filter(|e| behind(&known, &[&name]).is_some_and(|b| b.file == e.file)) {
                add(App { id: e.file.clone(), name: e.name.clone(), pid });
            }
        }
    }
    all
}

/// The name of the program behind an identifier, which is its file, its process or the name of its windows.
pub fn name_of(id: &str) -> Option<String> {
    let all = entries();
    all.iter().find(|e| e.file == id).or_else(|| behind(&all, &[id])).map(|e| e.name.clone())
}

/// Its file, which is how the rest of LapControls knows it.
pub fn place_of(id: &str) -> Option<String> {
    let all = entries();
    all.iter().find(|e| e.file == id).or_else(|| behind(&all, &[id, bare_name(id)])).map(|e| e.file.clone())
}

/// Brings a program to the front, and only presses the keys once it really is there.
pub fn press_in(app: &str, keys: &str) -> Result<(), String> {
    let there = || front().is_some_and(|a| a.id == app);
    if !there() {
        open_app(app);
        (0..20).take_while(|_| !there()).for_each(|_| std::thread::sleep(Duration::from_millis(100)));
    }
    if there() { super::press(keys, None) } else { Err("The program didn’t come to the front".into()) }
}

fn listed(wanted: impl Fn(&Entry) -> bool) -> Vec<App> {
    let mut all: Vec<App> = entries().iter().filter(|e| e.shown && wanted(e)).map(|e| App { id: e.file.clone(), name: e.name.clone(), pid: 0 }).collect();
    all.sort_by_cached_key(|a| a.name.to_lowercase());
    all
}

/// Everything in the menus, by name.
pub fn installed() -> Vec<App> {
    listed(|_| true)
}

/// Installed programs that call themselves a game. The launchers of game shops do too, so they stay.
pub fn games() -> Vec<App> {
    listed(|e| e.kinds.split(';').any(|k| k == "Game"))
}

/// Does something on the thread that GTK belongs to, and waits for it.
pub(super) fn on_main<T: Send + 'static>(work: impl FnOnce() -> T + Send + 'static) -> Option<T> {
    if !gtk::is_initialized() {
        return None;
    }
    if gtk::is_initialized_main_thread() {
        return Some(work());
    }
    let (say, hear) = mpsc::channel();
    gtk::glib::MainContext::default().invoke(move || drop(say.send(work())));
    hear.recv_timeout(Duration::from_secs(4)).ok()
}

pub fn icons(ids: &[String]) -> Vec<Option<Vec<u8>>> {
    ids.iter().map(|id| icon(id)).collect()
}

/// The theme that all icons come from.
pub fn style() -> String {
    on_main(|| gtk::Settings::default().map(|s| gtk::glib::prelude::ObjectExt::property::<Option<String>>(&s, "gtk-icon-theme-name"))).flatten().flatten().unwrap_or_default()
}

/// A program's icon as a PNG of 128 by 128, from the icons this desktop uses.
pub fn icon(id: &str) -> Option<Vec<u8>> {
    const SIDE: i32 = 128;
    let file = place_of(id)?;
    let name = entries().iter().find(|e| e.file == file).map(|e| e.icon.clone()).filter(|i| !i.is_empty())?;
    let file = if name.starts_with('/') { PathBuf::from(name) } else {
        // some write the ending of the file behind the name, which the theme doesn't know
        let plain = [".png", ".svg", ".xpm"].iter().find_map(|e| name.strip_suffix(e)).unwrap_or(&name).to_string();
        on_main(move || gtk::IconTheme::default()?.lookup_icon(&plain, SIDE, gtk::IconLookupFlags::FORCE_SIZE)?.filename()).flatten()
            .or_else(|| ["png", "svg", "xpm"].iter().map(|e| PathBuf::from(format!("/usr/share/pixmaps/{name}.{e}"))).find(|p| p.is_file()))?
    };
    gtk::gdk_pixbuf::Pixbuf::from_file_at_scale(file, SIDE, SIDE, true).ok()?.save_to_bufferv("png", &[]).ok()
}

/// Starts a program, or brings it to the front.
pub fn open_app(id: &str) -> bool {
    let Some(id) = &place_of(id) else { return false };
    let there = x::with(|x| {
        let (window, _) = windows(x).into_iter().rev().find(|(_, app)| app.id == *id)?;
        x.tell(window, "_NET_ACTIVE_WINDOW", [2, 0, 0, 0, 0]); // 2: somebody asked for it, so it may come to the front
        Some(())
    });
    there.is_some() || run("gio", &["launch", id], 10).is_ok()
}

/// Asks a program to quit by closing its windows: it may still ask about unsaved work.
pub fn quit_app(id: &str) -> bool {
    let closed = x::with(|x| {
        let own: Vec<_> = windows(x).into_iter().filter(|(_, app)| app.id == id).collect();
        own.iter().for_each(|(w, _)| x.tell(*w, "_NET_CLOSE_WINDOW", [0, 2, 0, 0, 0]));
        (!own.is_empty()).then_some(())
    });
    // SAFETY: only sends the signal that asks a program to end
    closed.is_some() || running().iter().filter(|a| a.id == id && a.pid > 1).map(|a| unsafe { libc::kill(a.pid, libc::SIGTERM) }).any(|sent| sent == 0)
}

/// How long nobody has touched mouse or keyboard, in seconds.
pub fn idle() -> f64 {
    let gnome = || bus::ask(&bus::session()?, "org.gnome.Mutter.IdleMonitor", "/org/gnome/Mutter/IdleMonitor/Core", "org.gnome.Mutter.IdleMonitor", "GetIdletime", None, 2).ok().map(|v| bus::plain(&v)[0].as_f64());
    if wayland() && let Some(Some(ms)) = gnome() {
        return ms / 1000.0;
    }
    x::with(|x| {
        let saver = x.saver.as_ref()?;
        // SAFETY: X makes the structure, fills it and gets it back
        unsafe {
            let about = (saver.XScreenSaverAllocInfo)();
            let known = !about.is_null() && (saver.XScreenSaverQueryInfo)(x.on, x.root, about) != 0;
            let idle = known.then(|| (*about).idle as f64 / 1000.0);
            if !about.is_null() { (x.lib.XFree)(about.cast()); }
            idle
        }
    }).unwrap_or(0.0)
}

/// The screen is locked, so nobody has said who they are.
pub fn locked() -> bool {
    bus::system().and_then(|on| bus::property(&on, "org.freedesktop.login1", "/org/freedesktop/login1/session/auto", "org.freedesktop.login1.Session", "LockedHint")).is_some_and(|v| v == true)
}

/// Its screen is dark, locked or not.
pub fn asleep() -> bool {
    if wayland() {
        return bus::session().and_then(|on| bus::property(&on, "org.gnome.Mutter.DisplayConfig", "/org/gnome/Mutter/DisplayConfig", "org.gnome.Mutter.DisplayConfig", "PowerSaveMode")).is_some_and(|v| v.as_i64().is_some_and(|m| m > 0));
    }
    x::with(|x| {
        let dpms = x11_dl::dpms::Xext::open().ok()?;
        let (mut level, mut on, mut a, mut b) = (0, 0, 0, 0);
        // SAFETY: the numbers outlive the calls
        unsafe { ((dpms.DPMSQueryExtension)(x.on, &mut a, &mut b) != 0 && (dpms.DPMSInfo)(x.on, &mut level, &mut on) != 0).then_some(on != 0 && level != 0) }
    }).unwrap_or(false)
}

/// What was copied, if that is new since `seen`. Password managers mark what nobody should keep.
pub fn copied(seen: &mut isize) -> Option<String> {
    static CHANGES: AtomicIsize = AtomicIsize::new(1);
    static HEARING: Once = Once::new();
    let board = || gtk::Clipboard::get(&gtk::gdk::SELECTION_CLIPBOARD);
    HEARING.call_once(|| drop(on_main(move || board().connect_owner_change(|_, _| _ = CHANGES.fetch_add(1, Relaxed)))));
    let now = CHANGES.load(Relaxed);
    if std::mem::replace(seen, now) == now {
        return None;
    }
    let (say, hear) = mpsc::channel();
    on_main(move || board().request_contents(&gtk::gdk::Atom::intern("TARGETS"), move |board, targets| {
        if targets.targets().is_some_and(|all| all.iter().any(|t| t.name() == "x-kde-passwordManagerHint")) {
            return;
        }
        let say = say.clone();
        board.request_text(move |_, text| _ = say.send(text.map(str::to_string)));
    }))?;
    hear.recv_timeout(Duration::from_secs(1)).ok()?.filter(|s| !s.trim().is_empty())
}

pub fn copy(text: &str) -> bool {
    let text = text.to_string();
    on_main(move || gtk::Clipboard::get(&gtk::gdk::SELECTION_CLIPBOARD).set_text(&text)).is_some()
}

/// Whether this is a file from the menus, rather than the bare name of a window.
pub fn has_place(id: &str) -> bool {
    id.ends_with(".desktop") && Path::new(id).is_absolute()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn programs_are_known_by_their_files() {
        let fox = entry("/a/firefox.desktop", "[Desktop Entry]\nType=Application\nName=Firefox\nName[de]=Feuerfuchs\nExec=/usr/lib/firefox/firefox %u\nIcon=firefox\nStartupWMClass=firefox-esr\nCategories=Network;WebBrowser;\n[Desktop Action new]\nName=New\nExec=other\n").unwrap();
        assert_eq!((fox.name.as_str(), fox.program.as_str(), fox.shown), ("Firefox", "firefox", true));
        let flat = entry("/a/org.gimp.GIMP.desktop", "[Desktop Entry]\nType=Application\nName=GIMP\nExec=/usr/bin/flatpak run --command=gimp-2.10 org.gimp.GIMP @@u %U @@\nNoDisplay=true\n").unwrap();
        assert_eq!((flat.program.as_str(), flat.shown), ("gimp-2.10", false));
        assert_eq!(program_in("env A=b \"/opt/My App/app\" --new %U"), "app");
        assert!(entry("/a/x.desktop", "[Desktop Entry]\nType=Link\nName=x\n").is_none());
        let all = [fox, flat];
        let name = |names: &[&str]| behind(&all, names).map(|e| e.name.as_str());
        assert_eq!([name(&["Firefox-esr"]), name(&["GIMP"]), name(&["gimp-2.10"]), name(&["python3", ""]), name(&["firefox"])], [Some("Firefox"), Some("GIMP"), Some("GIMP"), None, Some("Firefox")]);
    }
}
