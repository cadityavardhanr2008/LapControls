//! What macOS does in its own way for the parts that are the same everywhere: files, commands, sounds, what plays, servers and services.
use crate::later::{self, program, run};
use crate::{media, os::tidy, resource, tools::home};
use objc2::AnyThread;
use objc2_app_kit::NSSound;
use objc2_foundation::NSString;
use serde_json::{Map, Value, json};
use std::collections::{BTreeMap, HashMap};
use std::io::{BufRead, BufReader};
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::sync::Mutex;
use std::time::Duration;

/// Where LapControls keeps its files.
pub fn files() -> PathBuf {
    home().join("Library/Application Support/LapControls")
}

/// Opens the program at login, without its window, or no longer. macOS shows it under Login Items, where the person can switch it off too.
pub fn at_login(program: Option<&Path>) -> std::io::Result<()> {
    // a download that was never moved runs from a place that is gone at the next login
    if program.is_some_and(|p| p.components().any(|c| c.as_os_str() == "AppTranslocation")) {
        return Ok(());
    }
    super::keep_file(&home().join("Library/LaunchAgents/app.lapcontrols.plist"), program.map(login_item).as_deref())
}

fn login_item(program: &Path) -> String {
    let program = program.to_string_lossy().replace('&', "&amp;").replace('<', "&lt;");
    format!(r#"<?xml version="1.0" encoding="UTF-8"?>
<!DOCTYPE plist PUBLIC "-//Apple//DTD PLIST 1.0//EN" "http://www.apple.com/DTDs/PropertyList-1.0.dtd">
<plist version="1.0"><dict>
<key>Label</key><string>app.lapcontrols</string>
<key>AssociatedBundleIdentifiers</key><string>app.lapcontrols</string>
<key>ProgramArguments</key><array><string>{program}</string><string>--hidden</string></array>
<key>RunAtLoad</key><true/>
<key>ProcessType</key><string>Interactive</string>
</dict></plist>
"#)
}

/// Where the files are that come with the program.
pub fn inside(folder: &Path) -> PathBuf {
    folder.join("../Resources")
}

/// Shows a file in its folder.
pub fn reveal(file: &Path) {
    let _ = Command::new("open").arg("-R").arg(file).status();
}

/// Where programs are that come from Homebrew, Docker and the like: a Mac app does not get the terminal's search path.
pub const PLACES: &[&str] = &["/opt/homebrew/bin", "/usr/local/bin", "/usr/bin", "/bin", "/usr/sbin", "/sbin", "/Applications/Docker.app/Contents/Resources/bin", "/opt/podman/bin"];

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

/// Traffic of this kind of card is real: "en" is Wi-Fi and cables, and a VPN's own card would count the same data twice.
pub fn real_card(name: &str) -> bool {
    name.starts_with("en")
}

/// A program that can have a volume of its own, rather than a helper nobody knows.
pub fn has_place(id: &str) -> bool {
    id.starts_with('/')
}

// ---- sounds
const SOUNDS: &str = "/System/Library/Sounds";

pub fn sounds() -> Vec<String> {
    std::fs::read_dir(SOUNDS).into_iter().flatten().flatten().filter_map(|f| f.path().file_stem().map(|n| n.to_string_lossy().into_owned())).collect()
}

pub fn sound_file(name: &str) -> PathBuf {
    Path::new(SOUNDS).join(format!("{}.aiff", if name.is_empty() { "Glass" } else { name }))
}

/// What plays a file, on these outputs at once or where everything plays. `loud` is 1 for as loud as it is.
pub fn player(file: &str, loud: f64, outs: &[String]) -> Vec<Command> {
    let mut player = Command::new("/usr/bin/afplay");
    if outs.is_empty() {
        player.args(["-v", &loud.to_string(), file]);
    } else {
        player = Command::new(std::env::current_exe().unwrap_or_default());
        player.args([PLAY_FILE, file, &loud.to_string()]).args(outs);
    }
    vec![player]
}

/// LapControls started like this only plays a file, because `afplay` can't be told where.
pub const PLAY_FILE: &str = "--play";

pub fn play_file(file: &str, loud: &str, outs: &[String]) -> i32 {
    tidy(|| {
        let start = |out: &String| {
            let one = NSSound::initWithContentsOfFile_byReference(NSSound::alloc(), &NSString::from_str(file), true)?;
            one.setPlaybackDeviceIdentifier(Some(&NSString::from_str(out)));
            one.setVolume(loud.parse().unwrap_or(1.0));
            one.play().then_some(one)
        };
        let all: Vec<_> = outs.iter().filter_map(start).collect();
        // it says that it has ended only to programs with a window, so its length has to do
        std::thread::sleep(Duration::from_secs_f64(all.iter().map(|one| one.duration()).fold(0.0, f64::max) + 0.2));
        i32::from(all.is_empty())
    })
}

pub fn say(text: &str) -> Result<(), String> {
    run("/usr/bin/say", &["--", text], 60).map(drop)
}

// ---- what plays, through the bundled mediaremote-adapter, because macOS has no public way
fn adapter() -> Command {
    let mut c = Command::new("/usr/bin/perl");
    c.arg(resource("mediaremote-adapter.pl")).arg(resource("MediaRemoteAdapter.framework")).stdin(Stdio::null());
    c
}

/// Calls `news` whenever something about what plays changed, until that ends. The names in it are those of the adapter.
pub fn watch_player(child: &Mutex<Option<Child>>, mut news: impl FnMut(&Map<String, Value>)) {
    let started = adapter().args(["stream", "--micros", "--debounce=80"]).stdout(Stdio::piped()).stderr(Stdio::null()).spawn();
    let Ok(mut running) = started else { return };
    let out = running.stdout.take().unwrap();
    *child.lock().unwrap() = Some(running);
    let mut known = Map::new();
    for line in BufReader::new(out).lines().map_while(Result::ok) {
        if media::merge(&mut known, &line).is_some() {
            news(&known);
        }
    }
    if let Some(mut ended) = child.lock().unwrap().take() {
        let _ = ended.wait();
    }
}

/// "seek" with microseconds, "shuffle" and "repeat" with a way, or "send" with the number of a command.
pub fn tell_player(what: &str, value: u64) -> bool {
    adapter().args([what, &value.to_string()]).output().is_ok_and(|o| o.status.success())
}

/// Runs a script in the browser, the way macOS lets programs talk to each other.
pub fn script(words: &[&str]) -> Result<String, String> {
    run("/usr/bin/osascript", &[&["-l", "JavaScript", "-e"], words].concat(), 60)
}

// ---- adb
/// Where adb usually is, besides Google's own folder.
pub fn adb_places() -> Vec<PathBuf> {
    [home().join("Library/Android/sdk/platform-tools/adb"), "/opt/homebrew/bin/adb".into(), "/usr/local/bin/adb".into()].into()
}
pub const ADB: &str = "adb";
pub const ADB_FROM: &str = "https://dl.google.com/android/repository/platform-tools-latest-darwin.zip";

/// Unpacks Google's file. Nothing is used unless Google signed it.
pub fn unpack_adb(zip: &str, to: &Path) -> Result<(), String> {
    let adb = to.join("platform-tools/adb");
    later::run("/usr/bin/ditto", &["-xk", zip, &to.to_string_lossy()], 60)?;
    later::run("/usr/bin/codesign", &["--verify", "--strict", "-R=anchor apple generic and certificate leaf[subject.OU] = EQHXZ8M8AV", &adb.to_string_lossy()], 60)
        .map(drop)
        .map_err(|_| "What came isn’t from Google, so it was thrown away".into())
}

// ---- development servers
/// What listens for this user: its number, where its program is, the folder it runs in, and its ports.
pub fn servers() -> Result<Vec<(u32, String, String, Vec<u16>)>, String> {
    // it ends with an error when there is nothing to list
    // SAFETY: only asks who this is
    let mine = unsafe { libc::getuid() }.to_string();
    let text = run("/usr/sbin/lsof", &["-nP", "-a", "-u", &mine, "-iTCP", "-sTCP:LISTEN", "-F", "pcn"], 10).unwrap_or_default();
    let all = listening(&text);
    let pids = all.keys().map(u32::to_string).collect::<Vec<_>>().join(",");
    if pids.is_empty() {
        return Ok(vec![]);
    }
    let paths = run("/bin/ps", &["-o", "pid=,comm=", "-p", &pids], 10)?;
    let paths: HashMap<u32, &str> = paths.lines().filter_map(|l| l.trim().split_once(' ')).filter_map(|(pid, path)| Some((pid.parse().ok()?, path.trim()))).collect();
    let places = run("/usr/sbin/lsof", &["-a", "-d", "cwd", "-p", &pids, "-F", "pn"], 10).unwrap_or_default();
    let (mut folders, mut pid) = (HashMap::new(), 0);
    for line in places.lines() {
        match line.split_at_checked(1) {
            Some(("p", value)) => pid = value.parse().unwrap_or_default(),
            Some(("n", value)) => drop(folders.insert(pid, value.to_string())),
            _ => {}
        }
    }
    let one = |(pid, (name, ports)): (u32, (String, Vec<u16>))| {
        let path = paths.get(&pid).map(ToString::to_string).filter(|p| !p.is_empty() && !p.ends_with('/')).unwrap_or(name);
        (pid, path, folders.remove(&pid).unwrap_or_default(), ports)
    };
    Ok(all.into_iter().map(one).collect())
}

/// Whether something in this folder is a person's own project: what belongs to an app or to the system isn't.
pub fn is_project(path: &str, folder: &str) -> bool {
    !folder.contains("/Library/") && !path.contains(".app/")
}

/// `lsof -F pcn` writes a letter and a value on each line: p begins a process, n is one place it listens at.
fn listening(text: &str) -> BTreeMap<u32, (String, Vec<u16>)> {
    let (mut all, mut pid) = (BTreeMap::<u32, (String, Vec<u16>)>::new(), 0);
    for line in text.lines().filter(|l| l.is_char_boundary(1)) {
        let (what, value) = line.split_at(1);
        match what {
            "p" => pid = value.parse().unwrap_or_default(),
            "c" => all.entry(pid).or_default().0 = value.into(),
            "n" => if let Some(port) = value.rsplit(':').next().and_then(|p| p.parse().ok()) {
                let ports = &mut all.entry(pid).or_default().1;
                if !ports.contains(&port) { ports.push(port) }
            },
            _ => {}
        }
    }
    all.retain(|pid, (_, ports)| *pid > 0 && !ports.is_empty());
    all
}

// ---- services
/// Those of Homebrew, and the ones of macOS' own list that the person named.
pub fn services(wanted: &[&str]) -> Result<Vec<Value>, String> {
    let brew = program("brew").and_then(|brew| run(brew, &["services", "list", "--json"], 20).ok()).and_then(|text| serde_json::from_str::<Value>(&text).ok());
    let mut list: Vec<Value> = brew.iter().filter_map(Value::as_array).flatten().map(|s| json!({ "name": s["name"], "on": (s["status"] == "started" || s["status"] == "scheduled"), "failed": s["status"] == "error", "from": "Homebrew" })).collect();
    if !wanted.is_empty() {
        let text = run("/bin/launchctl", &["list"], 10)?;
        let running: HashMap<&str, (&str, &str)> = text.lines().skip(1).filter_map(|l| { let mut p = l.split('\t'); let (pid, status) = (p.next()?, p.next()?); Some((p.next()?, (pid, status))) }).collect();
        list.extend(wanted.iter().map(|name| { let is = running.get(name); json!({ "name": name, "on": is.is_some_and(|(pid, _)| *pid != "-"), "failed": is.is_some_and(|(pid, status)| *pid == "-" && !["0", "-15"].contains(status)), "from": if is.is_some() { "macOS" } else { "" } }) }));
    }
    Ok(list)
}

/// "start", "stop" or "restart", for one that `services` gave.
pub fn service(name: &str, from: &Value, what: &str) -> Result<(), String> {
    if from == "Homebrew" {
        return run(program("brew").ok_or("Homebrew isn’t installed")?, &["services", what, name], 60).map(drop);
    }
    // SAFETY: only asks who this is
    let label = format!("gui/{}/{name}", unsafe { libc::getuid() });
    match what { "stop" => run("/bin/launchctl", &["kill", "SIGTERM", &label], 20), "restart" => run("/bin/launchctl", &["kickstart", "-k", &label], 20), _ => run("/bin/launchctl", &["kickstart", &label], 20) }.map(drop)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Run by hand. Plays with no volume at all, on every output there is at once.
    #[test]
    #[ignore = "needs an output"]
    fn a_sound_plays_on_every_output_that_was_chosen() {
        let outs: Vec<String> = super::super::ways(false).into_iter().map(|w| w.uid).collect();
        let file = sound_file("Glass").to_string_lossy().into_owned();
        let start = std::time::Instant::now();
        assert_eq!(play_file(&file, "0", &outs), 0);
        assert!(start.elapsed() > Duration::from_millis(500), "it played to its end: {:?}", start.elapsed());
        println!("{} outputs, {:?}", outs.len(), start.elapsed());
        assert_eq!(play_file("/nothing.aiff", "0", &outs), 1);
    }

    #[test]
    fn servers_are_found_by_their_ports() {
        let all = listening("p12\ncnode\nf3\nn*:5173\nf4\nn[::1]:5173\nf5\nn127.0.0.1:24678\np90\ncquiet\np91\n");
        assert_eq!(all.into_iter().collect::<Vec<_>>(), [(12, ("node".to_string(), vec![5173, 24678]))]);
    }

    #[test]
    fn a_tool_that_google_did_not_sign_is_refused() {
        let here = std::env::temp_dir().join(format!("lap-adb-{}", std::process::id()));
        std::fs::create_dir_all(here.join("platform-tools")).unwrap();
        std::fs::copy("/usr/bin/true", here.join("platform-tools/adb")).unwrap();
        let zip = here.join("t.zip").to_string_lossy().into_owned();
        run("/usr/bin/ditto", &["-ck", "--keepParent", &here.join("platform-tools").to_string_lossy(), &zip], 20).unwrap();
        assert!(unpack_adb(&zip, &here.join("to")).unwrap_err().contains("isn’t from Google"));
        std::fs::remove_dir_all(here).unwrap();
    }

    #[test]
    fn macos_understands_what_opens_it_at_login() {
        let file = std::env::temp_dir().join(format!("lapcontrols-login-{}.plist", std::process::id()));
        std::fs::write(&file, login_item(Path::new("/Applications/A & <B>.app/Contents/MacOS/LapControls"))).unwrap();
        let said = run("/usr/bin/plutil", &["-extract", "ProgramArguments", "json", "-o", "-", &file.to_string_lossy()], 20).unwrap();
        std::fs::remove_file(file).unwrap();
        assert_eq!(serde_json::from_str::<Value>(&said).unwrap(), serde_json::json!(["/Applications/A & <B>.app/Contents/MacOS/LapControls", "--hidden"]));
    }
}
