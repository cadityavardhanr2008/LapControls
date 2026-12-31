//! What Windows does in its own way for the parts that are the same everywhere: files, commands, sounds, what plays, servers and services.
use super::apps::short;
use super::com;
use crate::later::run;
use crate::media::{NEXT, PAUSE, PLAY, PREVIOUS, SEEK};
use crate::tools::home;
use base64::prelude::{BASE64_STANDARD, Engine};
use serde_json::{Map, Value, json};
use std::collections::BTreeMap;
use std::os::windows::process::CommandExt;
use std::path::{Path, PathBuf};
use std::process::{Child, Command};
use std::sync::atomic::{AtomicBool, Ordering::Relaxed};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};
use windows::Foundation::TypedEventHandler;
use windows::Media::Control::{GlobalSystemMediaTransportControlsSession as Session, GlobalSystemMediaTransportControlsSessionManager as Manager, GlobalSystemMediaTransportControlsSessionPlaybackStatus as Status};
use windows::Media::MediaPlaybackAutoRepeatMode as Repeat;
use windows::Storage::Streams::DataReader;
use windows::Win32::Foundation::{CloseHandle, HWND};
use windows::Win32::NetworkManagement::IpHelper::*;
use windows::Win32::Networking::WinSock::{AF_INET, AF_INET6};
use windows::Win32::System::Threading::WaitForSingleObject;
use windows::Win32::UI::Shell::{SEE_MASK_NOCLOSEPROCESS, SHELLEXECUTEINFOW, ShellExecuteExW};
use windows::Win32::UI::WindowsAndMessaging::SW_HIDE;
use windows::core::{HSTRING, PCWSTR, w};

/// Where LapControls keeps its files.
pub fn files() -> PathBuf {
    std::env::var_os("APPDATA").map(PathBuf::from).unwrap_or_else(|| home().join("AppData").join("Roaming")).join("LapControls")
}

/// Where the files are that come with the program: next to it.
pub fn inside(folder: &Path) -> PathBuf {
    folder.join("resources")
}

/// Shows a file in its folder.
pub fn reveal(file: &Path) {
    let _ = Command::new("explorer.exe").raw_arg(format!("/select,\"{}\"", file.display())).spawn();
}

/// Where programs are that the search path may leave out.
pub const PLACES: &[&str] = &[r"C:\Windows\System32", r"C:\Program Files\Docker\Docker\resources\bin", r"C:\Program Files\Git\cmd", r"C:\Program Files\nodejs"];

/// A command as the person writes it in a terminal.
pub fn shell(command: &str) -> Command {
    let mut shell = crate::later::quiet("cmd.exe");
    shell.raw_arg("/D /S /C").raw_arg(format!("\"{command}\"")); // cmd takes away the outer quotes, and leaves those of the command alone
    shell
}

/// `end_all` finds what a command started by itself.
pub fn apart(_: &mut Command) {}

/// Stops a command, with everything it started.
pub fn end_all(pid: u32) {
    let _ = run("taskkill.exe", &["/T", "/F", "/PID", &pid.to_string()], 10);
}

/// Traffic of this kind of card is real; that of a VPN or of containers would count the same data twice.
pub fn real_card(name: &str) -> bool {
    ["Ethernet", "Wi-Fi", "WLAN", "Mobile", "Cellular"].iter().any(|kind| name.starts_with(kind))
}

// ---- sounds
/// Those of Windows, by the name people see.
fn sound_files() -> BTreeMap<String, PathBuf> {
    let folder = PathBuf::from(std::env::var_os("SystemRoot").unwrap_or_else(|| r"C:\Windows".into())).join("Media");
    let all = std::fs::read_dir(folder).into_iter().flatten().flatten().map(|f| f.path()).filter(|f| f.extension().is_some_and(|e| e.eq_ignore_ascii_case("wav")));
    all.map(|f| (f.file_stem().unwrap_or_default().to_string_lossy().trim_start_matches("Windows ").to_string(), f)).collect()
}

pub fn sounds() -> Vec<String> {
    sound_files().into_keys().collect()
}

/// A sound that this laptop doesn't have, as from a set made on another, becomes the usual one.
pub fn sound_file(name: &str) -> PathBuf {
    let all = sound_files();
    let usual = all.get("Notify System Generic").or_else(|| all.values().next()).cloned();
    all.get(name).cloned().or(usual).unwrap_or_default()
}

// ---- what plays: every player tells Windows about itself in the same way
/// The player that is shown, so that taps go to the same one.
static SHOWN: Mutex<Option<Session>> = Mutex::new(None);

fn status(s: &Session) -> Option<Status> {
    s.GetPlaybackInfo().ok()?.PlaybackStatus().ok()
}

/// The one that plays, or else the one Windows holds for the most important.
fn choose(all: &Manager) -> Option<Session> {
    let playing = all.GetSessions().ok()?.into_iter().find(|s| status(s) == Some(Status::Playing));
    playing.or_else(|| all.GetCurrentSession().ok()).filter(|s| status(s).is_some_and(|s| s != Status::Closed && s != Status::Stopped))
}

/// What a player says, in the names the helper for macOS has for it.
fn told(s: &Session) -> windows::core::Result<Map<String, Value>> {
    const TICKS: f64 = 10.0; // in a millionth of a second
    let (info, song, line) = (s.GetPlaybackInfo()?, s.TryGetMediaPropertiesAsync()?.join()?, s.GetTimelineProperties()?);
    let (can, app) = (info.Controls()?, s.SourceAppUserModelId()?.to_string());
    let commands = [(PLAY, can.IsPlayEnabled()), (PAUSE, can.IsPauseEnabled()), (NEXT, can.IsNextEnabled()), (PREVIOUS, can.IsPreviousEnabled()), (SEEK, can.IsPlaybackPositionEnabled())].map(|(id, on)| json!({ "id": id, "enabled": on.unwrap_or(false) }));
    // Windows counts from the year 1601, everybody else from 1970
    let at = line.LastUpdatedTime()?.UniversalTime as f64 / TICKS - 11_644_473_600e6;
    let now = SystemTime::now().duration_since(UNIX_EPOCH).map_or(0.0, |d| d.as_secs_f64() * 1e6);
    let all = json!({
        "title": song.Title()?.to_string(), "artist": song.Artist()?.to_string(), "album": song.AlbumTitle()?.to_string(),
        "durationMicros": (line.EndTime()?.Duration - line.StartTime()?.Duration) as f64 / TICKS, "elapsedTimeMicros": line.Position()?.Duration as f64 / TICKS,
        "timestampEpochMicros": if at > 0.0 { at } else { now },
        "playbackRate": info.PlaybackRate().and_then(|r| r.Value()).unwrap_or(1.0), "playing": info.PlaybackStatus()? == Status::Playing, "supportedCommands": commands, "bundleIdentifier": short(&app),
        "shuffleMode": match info.IsShuffleActive().and_then(|v| v.Value()) { Ok(true) => 3, Ok(false) => 1, _ => 0 },
        "repeatMode": match info.AutoRepeatMode().and_then(|v| v.Value()) { Ok(Repeat::None) => 1, Ok(Repeat::Track) => 2, Ok(Repeat::List) => 3, _ => 0 },
    });
    let mut all = if let Value::Object(all) = all { all } else { Map::new() };
    if let Some((kind, data)) = cover(&song) {
        all.extend([("artworkMimeType".to_string(), kind.into()), ("artworkData".to_string(), BASE64_STANDARD.encode(data).into())]);
    }
    Ok(all)
}

fn cover(song: &windows::Media::Control::GlobalSystemMediaTransportControlsSessionMediaProperties) -> Option<(String, Vec<u8>)> {
    let picture = song.Thumbnail().ok()?.OpenReadAsync().ok()?.join().ok()?;
    let size = picture.Size().ok().filter(|s| (1..6 << 20).contains(s))? as u32;
    let reader = DataReader::CreateDataReader(&picture).ok()?;
    let got = reader.LoadAsync(size).ok()?.join().ok()?;
    let mut bytes = vec![0; got as usize];
    reader.ReadBytes(&mut bytes).ok()?;
    let kind = match bytes.as_slice() { [0xff, 0xd8, ..] => "image/jpeg", [0x89, b'P', ..] => "image/png", [b'R', b'I', b'F', b'F', ..] => "image/webp", _ => return None };
    Some((kind.into(), bytes))
}

/// Calls `news` whenever something about what plays changed.
pub fn watch_player(_: &Mutex<Option<Child>>, mut news: impl FnMut(&Map<String, Value>)) {
    com();
    let Ok(all) = Manager::RequestAsync().and_then(|m| m.join()) else { return };
    let changed = Arc::new(AtomicBool::new(true));
    macro_rules! hear { () => {{ let changed = changed.clone(); TypedEventHandler::new(move |_, _| { changed.store(true, Relaxed); Ok(()) }) }} }
    let _ = (all.SessionsChanged(&hear!()), all.CurrentSessionChanged(&hear!()));
    let (mut heard, mut before, mut asked) = (vec![], Map::new(), Instant::now());
    loop {
        if !changed.swap(false, Relaxed) && asked.elapsed() < Duration::from_secs(5) {
            std::thread::sleep(Duration::from_millis(40));
            continue;
        }
        asked = Instant::now();
        // each player is listened to once; one that is gone is forgotten
        let players: Vec<Session> = all.GetSessions().into_iter().flatten().collect();
        heard.retain(|s| players.contains(s));
        for s in &players {
            if !heard.contains(s) {
                let _ = (s.MediaPropertiesChanged(&hear!()), s.PlaybackInfoChanged(&hear!()), s.TimelinePropertiesChanged(&hear!()));
                heard.push(s.clone());
            }
        }
        let one = choose(&all);
        let now = one.as_ref().and_then(|s| told(s).ok()).unwrap_or_default();
        *SHOWN.lock().unwrap_or_else(|broken| broken.into_inner()) = one;
        if now != before {
            news(&now);
            before = now;
        }
    }
}

/// "seek" with microseconds, "shuffle" and "repeat" with a way, or "send" with the number of a command.
pub fn tell_player(what: &str, value: u64) -> bool {
    com();
    let Some(s) = SHOWN.lock().unwrap_or_else(|broken| broken.into_inner()).clone() else { return false };
    let done = match (what, value) {
        ("seek", to) => s.TryChangePlaybackPositionAsync(to as i64 * 10),
        ("shuffle", way) => s.TryChangeShuffleActiveAsync(way != 1),
        ("repeat", way) => s.TryChangeAutoRepeatModeAsync(match way { 2 => Repeat::Track, 3 => Repeat::List, _ => Repeat::None }),
        (_, PLAY) => s.TryPlayAsync(),
        (_, PAUSE) => s.TryPauseAsync(),
        (_, 2) => s.TryTogglePlayPauseAsync(),
        (_, NEXT) => s.TrySkipNextAsync(),
        (_, PREVIOUS) => s.TrySkipPreviousAsync(),
        _ => return false,
    };
    done.and_then(|d| d.join()).unwrap_or(false)
}

// ---- adb
/// Where adb usually is, besides Google's own folder.
pub fn adb_places() -> Vec<PathBuf> {
    [home().join(r"AppData\Local\Android\Sdk\platform-tools\adb.exe"), r"C:\platform-tools\adb.exe".into()].into()
}

pub const ADB: &str = "adb.exe";
pub const ADB_FROM: &str = "https://dl.google.com/android/repository/platform-tools-latest-windows.zip";

/// Unpacks Google's file with Windows' own tar. That it came encrypted from Google's own server has to do.
pub fn unpack_adb(zip: &str, to: &Path) -> Result<(), String> {
    std::fs::create_dir_all(to).map_err(|e| e.to_string())?;
    run(r"C:\Windows\System32\tar.exe", &["-xf", zip, "-C", &to.to_string_lossy()], 60).map(drop)
}

// ---- development servers
/// Which process waits for somebody at which port.
fn listening() -> Vec<(u32, u16)> {
    let mut all = vec![];
    // SAFETY: first asks how long the list is; it says itself how many there are
    unsafe {
        for family in [AF_INET, AF_INET6] {
            let mut size = 0;
            GetExtendedTcpTable(None, &mut size, false, family.0.into(), TCP_TABLE_OWNER_PID_LISTENER, 0);
            let mut list = vec![0u64; size as usize / 8 + 64];
            size = list.len() as u32 * 8;
            if GetExtendedTcpTable(Some(list.as_mut_ptr().cast()), &mut size, false, family.0.into(), TCP_TABLE_OWNER_PID_LISTENER, 0) != 0 { continue }
            let port = |p: u32| u16::from_be(p as u16);
            if family == AF_INET {
                let t = list.as_ptr().cast::<MIB_TCPTABLE_OWNER_PID>();
                all.extend(std::slice::from_raw_parts((&raw const (*t).table).cast::<MIB_TCPROW_OWNER_PID>(), (*t).dwNumEntries as usize).iter().map(|r| (r.dwOwningPid, port(r.dwLocalPort))));
            } else {
                let t = list.as_ptr().cast::<MIB_TCP6TABLE_OWNER_PID>();
                all.extend(std::slice::from_raw_parts((&raw const (*t).table).cast::<MIB_TCP6ROW_OWNER_PID>(), (*t).dwNumEntries as usize).iter().map(|r| (r.dwOwningPid, port(r.dwLocalPort))));
            }
        }
    }
    all
}

/// What listens for this user: its number, where its program is, the folder it runs in, and its ports.
pub fn servers() -> Result<Vec<(u32, String, String, Vec<u16>)>, String> {
    use sysinfo::{Pid, ProcessRefreshKind, ProcessesToUpdate, System, UpdateKind};
    let mut ports: BTreeMap<u32, Vec<u16>> = BTreeMap::new();
    listening().into_iter().for_each(|(pid, port)| ports.entry(pid).or_default().push(port));
    let (pids, mut system): (Vec<Pid>, _) = (ports.keys().map(|p| Pid::from_u32(*p)).collect(), System::new().map_err(|e| e.to_string())?);
    system.refresh_processes_specifics(ProcessesToUpdate::Some(&pids), true, ProcessRefreshKind::nothing().with_exe(UpdateKind::Always).with_cwd(UpdateKind::Always));
    let words = |p: Option<&Path>| p.map(|p| p.to_string_lossy().trim_end_matches('\\').to_string()).unwrap_or_default();
    // what belongs to Windows or to somebody else doesn't say where it runs
    Ok(ports.into_iter().filter_map(|(pid, mut ports)| {
        let p = system.process(Pid::from_u32(pid))?;
        ports.sort_unstable();
        ports.dedup();
        Some((pid, words(p.exe()), words(p.cwd()), ports)).filter(|s| !s.2.is_empty())
    }).collect())
}

/// Whether something in this folder is a person's own project: what a program keeps for itself isn't.
pub fn is_project(_: &str, folder: &str) -> bool {
    let folder = folder.to_lowercase();
    !["\\appdata\\", "\\program files", "\\windows\\", "\\programdata\\", "\\."].iter().any(|part| format!("{folder}\\").contains(part))
}

// ---- services
fn state(text: &str) -> Option<&str> {
    // STATE is a word in other languages too, but the number behind it is the same everywhere
    text.lines().filter_map(|l| l.split_once(": ")).filter_map(|(_, v)| v.trim().split_once(' ')).find(|(n, rest)| n.len() == 1 && rest.trim().chars().all(|c| c.is_ascii_uppercase() || c == '_' || c == ' ') && !rest.contains("WIN32")).map(|(n, _)| n)
}

pub fn services(wanted: &[&str]) -> Result<Vec<Value>, String> {
    Ok(wanted.iter().map(|name| {
        let text = run("sc.exe", &["query", name], 10).unwrap_or_default();
        json!({ "name": name, "on": state(&text) == Some("4"), "failed": false, "from": state(&text).map(|_| "Windows") })
    }).collect())
}

/// "start", "stop" or "restart". Windows asks for the permission itself.
pub fn service(name: &str, _: &Value, what: &str) -> Result<(), String> {
    if !name.chars().all(|c| c.is_alphanumeric() || " _-.$".contains(c)) {
        return Err("This is no name of a service".into());
    }
    let verb = |v: &str| format!("{v}-Service -Name '{name}'");
    let words = HSTRING::from(format!("-NoProfile -Command \"$ErrorActionPreference='Stop'; {}\"", verb(match what { "stop" => "Stop", "restart" => "Restart", _ => "Start" })));
    let mut wish = SHELLEXECUTEINFOW { cbSize: size_of::<SHELLEXECUTEINFOW>() as u32, fMask: SEE_MASK_NOCLOSEPROCESS, hwnd: HWND::default(), lpVerb: w!("runas"), lpFile: w!("powershell.exe"), lpParameters: PCWSTR(words.as_ptr()), nShow: SW_HIDE.0, ..Default::default() };
    com();
    // SAFETY: the words outlive the call, and the process is let go
    unsafe {
        ShellExecuteExW(&mut wish).map_err(|_| "Windows wasn’t allowed to do that")?;
        WaitForSingleObject(wish.hProcess, 60_000);
        let mut code = 1;
        let _ = windows::Win32::System::Threading::GetExitCodeProcess(wish.hProcess, &mut code);
        let _ = CloseHandle(wish.hProcess);
        if code == 0 { Ok(()) } else { Err("The service didn’t do that".into()) }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn services_and_projects_are_understood() {
        let text = "\r\nSERVICE_NAME: Spooler \r\n        TYPE               : 110  WIN32_OWN_PROCESS  (interactive)\r\n        STATE              : 4  RUNNING \r\n                                (STOPPABLE, NOT_PAUSABLE)\r\n        WIN32_EXIT_CODE    : 0  (0x0)\r\n";
        assert_eq!((state(text), state("[SC] EnumQueryServicesStatus:OpenService FAILED 1060:")), (Some("4"), None));
        assert!(is_project("", r"C:\Users\Ann\shop") && !is_project("", r"C:\Users\Ann\AppData\Local\x") && !is_project("", r"C:\Program Files\x"));
    }
}
