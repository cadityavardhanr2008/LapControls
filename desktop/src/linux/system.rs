//! What Linux does in its own way for the parts that are the same everywhere: files, commands, sounds, what plays, servers and services.
use super::apps::mine;
use super::bus::{self, plain, property};
use crate::later::{program, run};
use crate::media::{NEXT, PAUSE, PLAY, PREVIOUS, SEEK};
use crate::tools::home;
use base64::prelude::{BASE64_STANDARD, Engine};
use gtk::gio::{DBusConnection, DBusSignalFlags};
use gtk::glib::variant::ObjectPath;
use gtk::glib::{MainContext, Uri, Variant};
use gtk::prelude::*;
use serde_json::{Map, Value, json};
use std::cell::Cell;
use std::collections::{BTreeMap, HashMap};
use std::io::Read;
use std::path::{Path, PathBuf};
use std::process::{Child, Command};
use std::rc::Rc;
use std::sync::Mutex;
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

pub use super::sound::{player, say};

/// Where LapControls keeps its files.
pub fn files() -> PathBuf {
    std::env::var_os("XDG_CONFIG_HOME").map(PathBuf::from).filter(|p| p.is_absolute()).unwrap_or_else(|| home().join(".config")).join("lapcontrols")
}

/// Opens the program at login, without its window, or no longer.
pub fn at_login(program: Option<&Path>) -> std::io::Result<()> {
    let item = |program: &Path| {
        let mut path = program.to_string_lossy().replace('%', "%%");
        for sign in ["\\", "\"", "`", "$"] { // the backslash first: what comes after it adds more
            path = path.replace(sign, &format!("\\{sign}"));
        }
        path = path.replace('\\', "\\\\"); // the file itself wants every backslash twice
        format!("[Desktop Entry]\nType=Application\nName=LapControls\nIcon=app.lapcontrols\nExec=\"{path}\" --hidden\n")
    };
    let folder = files().parent().map(|p| p.join("autostart")).unwrap_or_default();
    super::keep_file(&folder.join("app.lapcontrols.desktop"), program.map(item).as_deref())
}

/// Where the files are that come with the program: next to it, or where a package puts them.
pub fn inside(folder: &Path) -> PathBuf {
    let shared = folder.join("../share/lapcontrols");
    if shared.is_dir() { shared } else { folder.join("resources") }
}

/// Shows a file in its folder.
pub fn reveal(file: &Path) {
    let address = gtk::glib::filename_to_uri(file, None).map(|u| u.to_string()).unwrap_or_default();
    let shown = bus::session().and_then(|on| bus::ask(&on, "org.freedesktop.FileManager1", "/org/freedesktop/FileManager1", "org.freedesktop.FileManager1", "ShowItems", Some(&(vec![address], "").to_variant()), 5).ok());
    if shown.is_none() && let Some(folder) = file.parent() {
        super::open(&folder.to_string_lossy());
    }
}

/// Where programs are that a desktop's search path may leave out.
pub const PLACES: &[&str] = &["/usr/local/bin", "/usr/bin", "/bin", "/usr/sbin", "/sbin", "/snap/bin", "/var/lib/flatpak/exports/bin", "/home/linuxbrew/.linuxbrew/bin"];

/// A command as the person writes it in a terminal.
pub fn shell(command: &str) -> Command {
    let mut shell = Command::new(std::env::var("SHELL").unwrap_or_else(|_| "/bin/sh".into()));
    shell.args(["-lc", command]);
    shell
}

/// So that `end_all` can stop all of it.
pub fn apart(command: &mut Command) {
    std::os::unix::process::CommandExt::process_group(command, 0);
}

/// Stops a command that was started `apart`, with everything it started.
pub fn end_all(pid: u32) {
    // SAFETY: only sends a signal, to the group that was made for this command
    unsafe { libc::kill(-(pid as i32), libc::SIGTERM) };
}

/// Traffic of this kind of card is real; that of a VPN or of containers would count the same data twice.
pub fn real_card(name: &str) -> bool {
    ["en", "eth", "wl", "ww", "usb"].iter().any(|kind| name.starts_with(kind))
}

// ---- sounds
/// Those of the desktop's theme, by the name people see.
fn sound_files() -> BTreeMap<String, PathBuf> {
    let mut all = BTreeMap::new();
    for folder in ["/usr/share/sounds/freedesktop/stereo", "/usr/share/sounds/gnome/default/alerts", "/usr/share/sounds/ocean/stereo", "/usr/share/sounds/oxygen/stereo", "/usr/share/sounds/alsa"] {
        for file in super::inside_of(folder).into_iter().filter(|f| f.extension().is_some_and(|e| ["oga", "ogg", "wav"].iter().any(|k| e == *k))) {
            let words = file.file_stem().unwrap_or_default().to_string_lossy().replace(['-', '_'], " ");
            let name = words.chars().take(1).flat_map(char::to_uppercase).chain(words.chars().skip(1)).collect();
            all.entry(name).or_insert(file);
        }
    }
    all
}

pub fn sounds() -> Vec<String> {
    sound_files().into_keys().collect()
}

/// A sound that this laptop doesn't have, as from a set made on another, becomes the first one.
pub fn sound_file(name: &str) -> PathBuf {
    let all = sound_files();
    let usual = all.get("Complete").or_else(|| all.values().next()).cloned();
    all.get(name).cloned().or(usual).unwrap_or_default()
}

// ---- what plays: every player tells about itself in the same way, called MPRIS
const PLAYERS: &str = "org.mpris.MediaPlayer2.";
const AT: &str = "/org/mpris/MediaPlayer2";
const PLAYER: &str = "org.mpris.MediaPlayer2.Player";

/// The player that is shown, so that taps go to the same one.
static SHOWN: Mutex<String> = Mutex::new(String::new());

fn shown() -> std::sync::MutexGuard<'static, String> {
    SHOWN.lock().unwrap_or_else(|broken| broken.into_inner())
}

/// The one that plays, or else the one that did last.
fn choose(on: &DBusConnection) -> Option<(String, Value)> {
    let names = plain(&bus::ask(on, "org.freedesktop.DBus", "/org/freedesktop/DBus", "org.freedesktop.DBus", "ListNames", None, 3).ok()?)[0].take();
    let last = shown().clone();
    // a helper that repeats what other players say
    let all = names.as_array()?.iter().filter_map(Value::as_str).filter(|n| n.starts_with(PLAYERS) && !n.ends_with(".playerctld"));
    let about = |name: &str| bus::ask(on, name, AT, "org.freedesktop.DBus.Properties", "GetAll", Some(&(PLAYER,).to_variant()), 2).ok().map(|v| plain(&v)[0].take());
    let known: Vec<_> = all.filter_map(|n| Some((n.to_string(), about(n)?))).filter(|(_, p)| p["PlaybackStatus"] != "Stopped").collect();
    known.into_iter().max_by_key(|(n, p)| (p["PlaybackStatus"] == "Playing", *n == last))
}

/// What a player says, in the names the helper for macOS has for it.
fn told(p: &Value, app: &str, now: f64) -> Map<String, Value> {
    let song = &p["Metadata"];
    let artist = song["xesam:artist"].as_array().map(|a| a.iter().filter_map(Value::as_str).collect::<Vec<_>>().join(", ")).or_else(|| song["xesam:artist"].as_str().map(str::to_string));
    let can = |what: &str| p[what] == true;
    let commands = [(PLAY, can("CanPlay")), (PAUSE, can("CanPause")), (NEXT, can("CanGoNext")), (PREVIOUS, can("CanGoPrevious")), (SEEK, can("CanSeek"))].map(|(id, on)| json!({ "id": id, "enabled": on && can("CanControl") }));
    let title = song["xesam:title"].as_str().filter(|t| !t.is_empty()).or_else(|| song["xesam:url"].as_str()?.rsplit('/').next()).unwrap_or_default();
    let all = json!({
        "title": title, "artist": artist.unwrap_or_default(), "album": song["xesam:album"].as_str().unwrap_or_default(),
        "durationMicros": song["mpris:length"].as_f64().unwrap_or(0.0), "elapsedTimeMicros": p["Position"].as_f64().unwrap_or(0.0), "timestampEpochMicros": now * 1e6,
        "playbackRate": p["Rate"].as_f64().unwrap_or(1.0), "playing": p["PlaybackStatus"] == "Playing", "supportedCommands": commands, "bundleIdentifier": app,
        "shuffleMode": match p["Shuffle"].as_bool() { Some(true) => 3, Some(false) => 1, None => 0 },
        "repeatMode": match p["LoopStatus"].as_str() { Some("None") => 1, Some("Track") => 2, Some("Playlist") => 3, _ => 0 },
    });
    if let Value::Object(all) = all { all } else { Map::new() }
}

/// The picture a player points at: a file here, or an address on the server of that player's own shop.
fn cover(address: &str) -> Option<(String, String)> {
    const MOST: u64 = 6 << 20;
    static LAST: Mutex<(String, Option<(String, String)>)> = Mutex::new((String::new(), None));
    let mut last = LAST.lock().unwrap_or_else(|broken| broken.into_inner());
    if last.0 == address {
        return last.1.clone();
    }
    let read = || {
        let mut bytes = vec![];
        if let Some(file) = address.strip_prefix("file://") {
            std::fs::File::open(Uri::unescape_string(file, None)?.as_str()).ok()?.take(MOST).read_to_end(&mut bytes).ok()?;
        } else if address.starts_with("https://") {
            let config = ureq::Agent::config_builder().timeout_global(Some(Duration::from_secs(6))).https_only(true).build();
            bytes = ureq::Agent::new_with_config(config).get(address).call().ok()?.body_mut().with_config().limit(MOST).read_to_vec().ok()?;
        } else if let Some(data) = address.strip_prefix("data:image/") {
            let (kind, data) = data.split_once(";base64,")?;
            return Some((format!("image/{kind}"), data.to_string()));
        }
        let kind = match bytes.as_slice() { [0xff, 0xd8, ..] => "image/jpeg", [0x89, b'P', ..] => "image/png", [b'R', b'I', b'F', b'F', ..] => "image/webp", _ => return None };
        Some((kind.to_string(), BASE64_STANDARD.encode(bytes)))
    };
    *last = (address.into(), read());
    last.1.clone()
}

/// Calls `news` whenever something about what plays changed, until the connection ends.
pub fn watch_player(_: &Mutex<Option<Child>>, mut news: impl FnMut(&Map<String, Value>)) {
    let Some(on) = bus::session() else { return };
    let place = MainContext::new();
    let _ = place.with_thread_default(|| {
        let changed = Rc::new(Cell::new(true));
        let hear = |of: &str, what: &str, path: Option<&str>, name: Option<&str>, flags| {
            let changed = changed.clone();
            on.subscribe_to_signal(None, Some(of), Some(what), path, name, flags, move |_| changed.set(true))
        };
        let _hearing = [
            hear("org.freedesktop.DBus.Properties", "PropertiesChanged", Some(AT), None, DBusSignalFlags::NONE),
            hear(PLAYER, "Seeked", Some(AT), None, DBusSignalFlags::NONE),
            hear("org.freedesktop.DBus", "NameOwnerChanged", None, Some(PLAYERS.trim_end_matches('.')), DBusSignalFlags::MATCH_ARG0_NAMESPACE),
        ];
        let mut before = Map::new();
        let mut asked = Instant::now();
        while !on.is_closed() {
            // some players never tell that somebody moved within the song
            if !changed.take() && asked.elapsed() < Duration::from_secs(5) {
                place.iteration(false);
                std::thread::sleep(Duration::from_millis(40));
                continue;
            }
            asked = Instant::now();
            let now = SystemTime::now().duration_since(UNIX_EPOCH).map_or(0.0, |d| d.as_secs_f64());
            let mut all = Map::new();
            if let Some((name, p)) = choose(&on) {
                let about = |what: &str| property(&on, &name, AT, "org.mpris.MediaPlayer2", what).and_then(|v| v.as_str().map(str::to_string)).filter(|v| !v.is_empty());
                let app = about("DesktopEntry").or_else(|| about("Identity")).unwrap_or_else(|| name.trim_start_matches(PLAYERS).split('.').next().unwrap_or_default().to_string());
                all = told(&p, &app, now);
                *shown() = name;
                if let Some((kind, data)) = p["Metadata"]["mpris:artUrl"].as_str().and_then(cover) {
                    all.extend([("artworkMimeType".to_string(), kind.into()), ("artworkData".to_string(), data.into())]);
                }
            }
            if !same(&before, &all) {
                news(&all);
                before = all;
            }
        }
    });
}

/// Nothing new, apart from the time that went by.
fn same(before: &Map<String, Value>, now: &Map<String, Value>) -> bool {
    let of = |m: &Map<String, Value>, k: &str| m.get(k).and_then(Value::as_f64).unwrap_or(0.0);
    let passed = if before.get("playing") == Some(&json!(true)) { (of(now, "timestampEpochMicros") - of(before, "timestampEpochMicros")) * of(before, "playbackRate") } else { 0.0 };
    let moved = of(now, "elapsedTimeMicros") - of(before, "elapsedTimeMicros") - passed;
    let rest = |m: &Map<String, Value>| m.iter().filter(|(k, _)| !["elapsedTimeMicros", "timestampEpochMicros"].contains(&k.as_str())).map(|(k, v)| (k.clone(), v.clone())).collect::<HashMap<_, _>>();
    moved.abs() < 700_000.0 && rest(before) == rest(now)
}

/// "seek" with microseconds, "shuffle" and "repeat" with a way, or "send" with the number of a command.
pub fn tell_player(what: &str, value: u64) -> bool {
    let name = shown().clone();
    let Some(on) = bus::session().filter(|_| !name.is_empty()) else { return false };
    let ask = |what: &str, with: Option<&Variant>| bus::ask(&on, &name, AT, PLAYER, what, with, 3).is_ok();
    let set = |what: &str, to: Variant| bus::set_property(&on, &name, AT, PLAYER, what, &to).is_ok();
    match (what, value) {
        ("seek", to) => {
            let song = property(&on, &name, AT, PLAYER, "Metadata").and_then(|m| m["mpris:trackid"].as_str().map(str::to_string));
            let there = song.and_then(|s| ObjectPath::try_from(s).ok()).filter(|s| !s.as_str().ends_with("/NoTrack"));
            // Chrome and others have no name for the song, so they are told how far to go
            there.is_some_and(|song| ask("SetPosition", Some(&(song, to as i64).to_variant()))) || {
                let now = property(&on, &name, AT, PLAYER, "Position").and_then(|p| p.as_i64()).unwrap_or(0);
                ask("Seek", Some(&(to as i64 - now,).to_variant()))
            }
        }
        ("shuffle", way) => set("Shuffle", (way != 1).to_variant()),
        ("repeat", way) => set("LoopStatus", match way { 2 => "Track", 3 => "Playlist", _ => "None" }.to_variant()),
        (_, PLAY) => ask("Play", None),
        (_, PAUSE) => ask("Pause", None),
        (_, 2) => ask("PlayPause", None),
        (_, NEXT) => ask("Next", None),
        (_, PREVIOUS) => ask("Previous", None),
        _ => false,
    }
}

// ---- adb
/// Where adb usually is, besides Google's own folder.
pub fn adb_places() -> Vec<PathBuf> {
    [home().join("Android/Sdk/platform-tools/adb"), "/usr/bin/adb".into(), "/usr/local/bin/adb".into(), "/snap/bin/adb".into()].into()
}
pub const ADB: &str = "adb";
pub const ADB_FROM: &str = "https://dl.google.com/android/repository/platform-tools-latest-linux.zip";

/// Unpacks Google's file. Google signs nothing for Linux; that it came encrypted from Google's own server has to do.
pub fn unpack_adb(zip: &str, to: &Path) -> Result<(), String> {
    if cfg!(not(target_arch = "x86_64")) {
        return Err("Google has no adb for this processor. Install it with your package manager: it is often called adb or android-tools".into());
    }
    let to = to.to_string_lossy();
    match program("unzip") {
        Some(unzip) => run(unzip, &["-q", "-o", zip, "-d", &to], 60),
        None => run(program("python3").ok_or("Install unzip on your laptop first")?, &["-I", "-m", "zipfile", "-e", zip, &to], 60),
    }?;
    // Python forgets who may run it
    let adb = Path::new(&*to).join("platform-tools/adb");
    std::os::unix::fs::PermissionsExt::set_mode(&mut std::fs::metadata(&adb).map_err(|e| e.to_string())?.permissions(), 0o755);
    std::fs::set_permissions(&adb, std::os::unix::fs::PermissionsExt::from_mode(0o755)).map_err(|e| e.to_string())
}

// ---- development servers
/// The ports in /proc/net/tcp that wait for somebody, by the number of their socket.
fn listening(text: &str) -> HashMap<String, u16> {
    let one = |line: &str| {
        let parts: Vec<&str> = line.split_whitespace().collect();
        let port = u16::from_str_radix(parts.get(1)?.rsplit(':').next()?, 16).ok()?;
        (*parts.get(3)? == "0A").then(|| Some((parts.get(9)?.to_string(), port)))?
    };
    text.lines().skip(1).filter_map(one).collect()
}

/// What listens for this user: its number, where its program is, the folder it runs in, and its ports.
pub fn servers() -> Result<Vec<(u32, String, String, Vec<u16>)>, String> {
    let waiting: HashMap<String, u16> = ["/proc/net/tcp", "/proc/net/tcp6"].iter().filter_map(|f| std::fs::read_to_string(f).ok()).flat_map(|t| listening(&t)).collect();
    let link = |path: String| std::fs::read_link(path).map(|p| p.to_string_lossy().into_owned()).unwrap_or_default();
    let mut all = vec![];
    for pid in mine() {
        let sockets = std::fs::read_dir(format!("/proc/{pid}/fd")).into_iter().flatten().flatten().filter_map(|f| std::fs::read_link(f.path()).ok());
        let mut ports: Vec<u16> = sockets.filter_map(|to| waiting.get(to.to_str()?.strip_prefix("socket:[")?.trim_end_matches(']')).copied()).collect();
        ports.sort_unstable();
        ports.dedup();
        if !ports.is_empty() {
            all.push((pid as u32, link(format!("/proc/{pid}/exe")), link(format!("/proc/{pid}/cwd")), ports));
        }
    }
    all.sort_by_key(|s| s.0);
    Ok(all)
}

/// Whether something in this folder is a person's own project: what a program keeps for itself isn't.
pub fn is_project(_: &str, folder: &str) -> bool {
    !folder[home().to_string_lossy().len().min(folder.len())..].split('/').any(|part| part.starts_with('.') || part == "snap")
}

// ---- services
/// The ones that the person named: their own first, then those of the system.
pub fn services(wanted: &[&str]) -> Result<Vec<Value>, String> {
    let state = |name: &str, own: bool| {
        let mut words = vec!["show", "--property=LoadState,ActiveState", "--", name];
        if own { words.insert(0, "--user") }
        run("systemctl", &words, 10).ok().filter(|t| t.contains("LoadState=loaded"))
    };
    Ok(wanted.iter().map(|name| {
        let (text, from) = state(name, true).map(|t| (t, "you")).or_else(|| state(name, false).map(|t| (t, "Linux"))).unwrap_or_default();
        json!({ "name": name, "on": text.contains("ActiveState=active"), "failed": text.contains("ActiveState=failed"), "from": from })
    }).collect())
}

/// "start", "stop" or "restart", for one that `services` gave. For those of the system, Linux asks for the password itself.
pub fn service(name: &str, from: &Value, what: &str) -> Result<(), String> {
    let mut words = vec![if ["stop", "restart"].contains(&what) { what } else { "start" }, "--", name];
    if from == "you" { words.insert(0, "--user") }
    run("systemctl", &words, 60).map(drop)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ports_are_read() {
        let text = "  sl  local_address rem_address   st tx_queue rx_queue tr tm->when retrnsmt   uid  timeout inode\n   0: 0100007F:1435 00000000:0000 0A 00000000:00000000 00:00000000 00000000  1000        0 21456 1\n   1: 0100007F:1436 0100007F:9999 01 00000000:00000000 00:00000000 00000000  1000        0 21457 1\n";
        assert_eq!(listening(text), HashMap::from([("21456".to_string(), 5173)]));
        assert!(is_project("", &format!("{}/shop", home().display())) && !is_project("", &format!("{}/.config/x", home().display())));
    }

    #[test]
    fn a_player_is_understood() {
        let p = json!({ "PlaybackStatus": "Playing", "Position": 5_000_000, "Rate": 1.0, "CanControl": true, "CanPlay": true, "CanGoNext": true, "CanSeek": false, "Shuffle": false, "LoopStatus": "Playlist",
            "Metadata": { "xesam:title": "Song", "xesam:artist": ["Ann", "Bo"], "mpris:length": 60_000_000 } });
        let one = told(&p, "firefox", 100.0);
        assert_eq!((one["title"].as_str(), one["artist"].as_str(), one["repeatMode"].as_u64(), one["shuffleMode"].as_u64()), (Some("Song"), Some("Ann, Bo"), Some(3), Some(1)));
        let mut later = told(&json!({ "PlaybackStatus": "Playing", "Position": 8_100_000, "Rate": 1.0, "CanControl": true, "CanPlay": true, "CanGoNext": true, "CanSeek": false, "Shuffle": false, "LoopStatus": "Playlist", "Metadata": p["Metadata"] }), "firefox", 103.0);
        assert!(same(&one, &later), "only time went by");
        later.insert("elapsedTimeMicros".into(), json!(20_000_000));
        assert!(!same(&one, &later), "somebody moved within the song");
    }
}
