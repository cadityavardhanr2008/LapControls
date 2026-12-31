//! Finds Android devices on USB, and hands the app on each one its own key and the way back to this computer.
use crate::hub::{Device, Hub, State, same};
use crate::wifi::{Door, hex, random};
use crate::{later, os, resource, settings};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use std::collections::{BTreeMap, HashMap};
use std::io::{Read, Write};
use std::path::{Path, PathBuf};
use std::process::{Child, Stdio};
use std::sync::{Arc, LazyLock, Mutex};
use std::time::Duration;

const APP: &str = "app.lapcontrols";
/// What its owner calls it, or else the name it is sold under. The model number is no name.
const NAME: &str = "n=$(settings get global device_name); case \"$n\" in ''|null) n=$(getprop ro.product.marketname);; esac; echo \"$n\"";

/// A device that has been set up, as it is kept between runs.
#[derive(Serialize, Deserialize)]
struct Known {
    name: String,
    key: String,
}

pub fn load(hub: &Hub) {
    let known: BTreeMap<String, Known> = settings::load("devices.json").unwrap_or_default();
    hub.change(&[], |s| s.devices.extend(known.into_iter().map(|(id, d)| (id, Device { name: d.name, state: "away", key: d.key, back: None, facts: Value::Null }))));
}

pub fn save(hub: &Hub) {
    let known: BTreeMap<String, Known> =
        hub.read().devices.iter().filter(|(_, d)| !d.key.is_empty() && d.state != "invited").map(|(id, d)| (id.clone(), Known { name: d.name.clone(), key: d.key.clone() })).collect();
    if let Err(e) = settings::save("devices.json", &known) {
        eprintln!("could not save the devices: {e}");
    }
}

/// A device shows a key. If a code brought it here for the first time it gets a name now. `was` is the key that the app on it had
/// for this computer before: then it is the same device, and stays one on the list.
pub fn arrived(hub: &Hub, key: &str, name: &str, was: &str) {
    let mut news = false;
    hub.change(&[], |s| {
        let with = |s: &State, key: &str| s.devices.iter().find(|(_, d)| !d.key.is_empty() && same(&d.key, key)).map(|(id, _)| id.clone());
        let Some(id) = with(s, key) else { return };
        let invited = s.devices[&id].state == "invited";
        if let Some(before) = with(s, was).filter(|before| *before != id && (invited || before.starts_with("web-"))) {
            news = true;
            s.drop_panel(was);
            // shortcut: a device that came by code and then by cable shows the first set again, move `settings.on` along once somebody misses it
            let gone = s.devices.remove(if invited { &id } else { &before });
            if let (true, Some(gone), Some(stays)) = (invited, gone, s.devices.get_mut(&before)) {
                (stays.key, stays.state) = (gone.key, "away");
            }
        } else if invited {
            news = true;
            let name: String = name.chars().filter(|c| !c.is_control()).take(40).collect();
            let taken = |name: &str| s.devices.iter().any(|(other, d)| *other != id && d.name == name);
            let name = (1..).map(|n| if n == 1 { name.clone() } else { format!("{name} {n}") }).find(|n| !taken(n)).unwrap_or_default();
            if let Some(d) = s.devices.get_mut(&id) {
                (d.name, d.state) = (name, "away");
            }
        }
    });
    if news {
        save(hub);
    }
}

/// From now on its key opens nothing. Plugging it in sets it up again.
pub fn forget(hub: &Hub, id: &str) {
    hub.change(&[], |s| {
        if let Some(device) = s.devices.remove(id) {
            s.drop_panel(&device.key);
        }
    });
    save(hub);
}

/// An app opened from Finder does not get the terminal's PATH, so look where adb is usually installed.
fn adb() -> Option<PathBuf> {
    let own = |folder: PathBuf| folder.join("platform-tools").join(os::ADB);
    let chosen = std::env::var_os("ANDROID_HOME").map(|sdk| own(sdk.into()));
    chosen.into_iter().chain(os::adb_places()).chain([own(settings::folder())]).find(|p| p.exists())
}

/// Gets Google's own adb for a computer that has none. Only from a click, because Google's terms go with it.
pub fn fetch_adb(hub: &Hub) {
    hub.link("adb", "Getting it from Google…");
    let got = get_adb(os::ADB_FROM, &settings::folder());
    hub.link("adb", &got.err().unwrap_or_default());
}

fn get_adb(from: &str, to: &Path) -> Result<(), String> {
    let (new, words) = (to.join("adb.new"), |p: &Path| p.to_string_lossy().into_owned());
    let _ = std::fs::remove_dir_all(&new);
    std::fs::create_dir_all(&new).map_err(|e| e.to_string())?;
    let zip = words(&new.join("tools.zip"));
    let done = later::run("curl", &["-fsSL", "--proto-redir", "=https", "--max-filesize", "100000000", "-o", &zip, from], 600)
        .map_err(|_| "It couldn’t be fetched. Check the internet connection, then try again".to_string())
        .and_then(|_| os::unpack_adb(&zip, &new))
        .and_then(|_| {
            let _ = std::fs::remove_dir_all(to.join("platform-tools"));
            std::fs::rename(new.join("platform-tools"), to.join("platform-tools")).map_err(|e| e.to_string())
        });
    let _ = std::fs::remove_dir_all(&new);
    done
}

/// Tells builds apart (64-bit FNV-1a). For the Android app a device sends its own, see Device.kt.
pub fn sum(all: &[u8]) -> i64 {
    all.iter().fold(0xcbf2_9ce4_8422_2325_u64, |sum, b| (sum ^ u64::from(*b)).wrapping_mul(0x100_0000_01b3)) as i64
}

/// A device with another build of the app may draw the same pages differently.
pub fn old(facts: &Value) -> bool {
    static OURS: LazyLock<Option<String>> = LazyLock::new(|| std::fs::read(resource("LapControls.apk")).ok().map(|app| sum(&app).to_string()));
    let browser = facts.is_object() && facts["app"].is_null() && facts["heat"].is_null(); // it got its page from here a moment ago
    facts.is_object() && !browser && OURS.as_deref().is_some_and(|ours| facts["app"] != ours)
}

fn run(adb: &Path, serial: &str, args: &[&str], input: &str) -> Option<String> {
    let mut child = later::quiet(adb).args(["-s", serial]).args(args).stdin(Stdio::piped()).stdout(Stdio::piped()).stderr(Stdio::null()).spawn().ok()?;
    child.stdin.take()?.write_all(input.as_bytes()).ok()?;
    let out = child.wait_with_output().ok()?;
    out.status.success().then(|| String::from_utf8_lossy(&out.stdout).trim().to_string())
}

/// Phones and tablets on a cable, whatever runs on them: Android itself tells how full they are.
pub fn batteries() -> Vec<Value> {
    let Some(adb) = adb() else { return vec![] };
    let list = later::quiet(&adb).args(["devices", "-l"]).stdin(Stdio::null()).output().map(|o| String::from_utf8_lossy(&o.stdout).into_owned()).unwrap_or_default();
    let ready = parse(&list).into_iter().filter(|(_, (ready, _))| *ready);
    let level = |(id, (_, model)): (String, (bool, String))| {
        let said = run(&adb, &id, &["shell", &format!("dumpsys battery; echo name: $({NAME})")], "")?;
        let value = |name: &str| said.lines().find_map(|l| l.trim().strip_prefix(name)?.trim().parse::<u64>().ok());
        let name = said.lines().find_map(|l| l.strip_prefix("name: ")).filter(|n| *n != "null" && !n.is_empty()).unwrap_or(&model);
        Some(json!({ "name": name, "icon": "phone", "level": value("level:")?, "charging": value("status:") == Some(2) }))
    };
    ready.filter_map(level).collect()
}

/// "serial state key:value…" lines, as `adb track-devices -l` sends them.
fn parse(list: &str) -> HashMap<String, (bool, String)> {
    let devices = list.lines().filter_map(|line| {
        let mut words = line.split_whitespace();
        let (serial, state) = (words.next()?, words.next()?);
        let model = words.find_map(|w| w.strip_prefix("model:")).unwrap_or("Android device").replace('_', " ");
        matches!(state, "device" | "unauthorized").then(|| (serial.to_string(), (state == "device", model)))
    });
    devices.collect()
}

fn next_list(from: &mut impl Read) -> Option<String> {
    let mut size = [0; 4];
    from.read_exact(&mut size).ok()?;
    let mut list = vec![0; usize::from_str_radix(std::str::from_utf8(&size).ok()?, 16).ok()?];
    from.read_exact(&mut list).ok()?;
    String::from_utf8(list).ok()
}

pub fn watch(hub: Arc<Hub>, door: Arc<Door>, child: Arc<Mutex<Option<Child>>>) {
    loop {
        let adb = adb();
        if hub.read().no_adb != adb.is_none() {
            hub.change(&[], |s| s.no_adb = adb.is_none());
        }
        if let Some(adb) = adb
            && let Ok(mut running) = later::quiet(&adb).args(["track-devices", "-l"]).stdin(Stdio::null()).stdout(Stdio::piped()).stderr(Stdio::null()).spawn()
        {
            let mut out = running.stdout.take().unwrap();
            *child.lock().unwrap() = Some(running);
            while let Some(list) = next_list(&mut out) {
                follow(&hub, &adb, &door, parse(&list));
            }
            if let Some(mut ended) = child.lock().unwrap().take() {
                let _ = ended.kill();
                let _ = ended.wait();
            }
            follow(&hub, &adb, &door, HashMap::new());
        }
        std::thread::sleep(Duration::from_secs(3));
    }
}

fn follow(hub: &Arc<Hub>, adb: &Path, door: &Arc<Door>, found: HashMap<String, (bool, String)>) {
    let mut ready = Vec::new();
    hub.change(&[], |s| {
        let gone: Vec<_> = s.devices.keys().filter(|id| !found.contains_key(*id)).cloned().collect();
        for id in gone {
            s.unplugged(&id);
        }
        for (id, (allowed, name)) in found {
            let device = s.devices.entry(id.clone()).or_insert(Device { name: String::new(), state: "away", key: String::new(), back: None, facts: Value::Null });
            if device.name.is_empty() {
                device.name = name; // only its model, until the device says what its owner calls it
            }
            if !allowed {
                device.state = "permission";
            } else if matches!(device.state, "permission" | "away" | "wifi") {
                ready.push(id);
            }
        }
    });
    for id in ready {
        let (hub, adb, door) = (hub.clone(), adb.to_path_buf(), door.clone());
        std::thread::spawn(move || connect(&hub, &adb, &id, &door, true));
    }
}

fn set(hub: &Hub, id: &str, state: &'static str) {
    hub.change(&[], |s| {
        if let Some(d) = s.devices.get_mut(id) {
            d.state = state;
        }
    });
}

/// A device that was set up once gets a newer app by itself. Any other one is only asked about, and `may` is false right after an install.
fn connect(hub: &Hub, adb: &Path, id: &str, door: &Door, may: bool) {
    set(hub, id, "connecting");
    if let Some(name) = run(adb, id, &["shell", NAME], "").filter(|n| !n.is_empty() && n != "null") {
        hub.change(&[], |s| {
            if let Some(d) = s.devices.get_mut(id) {
                d.name = name;
            }
        });
    }
    // shortcut: any other copy counts as old, even a newer one; compare version numbers once there are public releases
    let ours = std::fs::read(resource("LapControls.apk")).unwrap_or_default();
    let theirs = run(adb, id, &["shell", "pm", "path", "--user", "current", APP], "").and_then(|path| run(adb, id, &["exec-out", "cat", path.strip_prefix("package:")?], ""));
    if theirs.is_none_or(|app| app != String::from_utf8_lossy(&ours).trim()) {
        let known = hub.read().devices.get(id).is_some_and(|d| !d.key.is_empty());
        if known && may && !ours.is_empty() {
            return install(hub, id, door);
        }
        hub.read().greet |= !known;
        return set(hub, id, "missing");
    }
    close(hub, adb, id);
    let Some(new) = random() else { return set(hub, id, "problem") };
    let Some(key) = hub.read().devices.get_mut(id).map(|d| {
        if d.key.is_empty() {
            d.key = new;
        }
        d.key.clone()
    }) else {
        return;
    };
    save(hub);
    let Some(there) = run(adb, id, &["reverse", "tcp:0", &format!("tcp:{}", door.cable)], "").filter(|p| p.parse::<u16>().is_ok()) else {
        return set(hub, id, "problem");
    };
    hub.change(&[], |s| {
        if let Some(d) = s.devices.get_mut(id) {
            d.back = Some(there.clone());
        }
    });
    let who = door.who();
    let address = Door::address().map(|a| a.to_string()).unwrap_or_default();
    // through the shell's input, because other programs can read a command's arguments
    let hand_over = format!(
        "am start -n {APP}/.Link --ei cable {there} --es key {key} --es cert {} --es name {} --ei port {} --es address '{address}' 2>&1\n",
        hex(&who.cert), who.name, who.port
    );
    let started = run(adb, id, &["shell"], &hand_over);
    if started.is_none_or(|said| said.contains("Error") || said.contains("Exception")) {
        set(hub, id, "problem");
    }
}

/// Closes the device's way back to this computer. Only ours: other programs may have their own.
fn close(hub: &Hub, adb: &Path, id: &str) {
    let back = hub.read().devices.get_mut(id).and_then(|d| d.back.take());
    if let Some(port) = back {
        run(adb, id, &["reverse", "--remove", &format!("tcp:{port}")], "");
    }
}

pub fn close_all(hub: &Hub) {
    let ids: Vec<_> = hub.read().devices.keys().cloned().collect();
    if let Some(adb) = adb() {
        ids.iter().for_each(|id| close(hub, &adb, id));
    }
}

/// Puts the app that is inside this one on a device: the first time from a click in the settings window, later whenever it has another build.
pub fn install(hub: &Hub, id: &str, door: &Door) {
    let Some(adb) = adb().filter(|_| hub.read().devices.contains_key(id)) else { return };
    set(hub, id, "installing");
    // for the person using it only: Samsung's Secure Folder is another user, which adb may not touch
    match run(&adb, id, &["install", "-r", "--user", "current", &resource("LapControls.apk").to_string_lossy()], "") {
        Some(said) if said.contains("Success") => connect(hub, &adb, id, door, false),
        _ => set(hub, id, "refused"),
    }
}

/// Opens the app on a device again.
pub fn open(hub: &Hub, id: &str, door: &Door) {
    if let Some(adb) = adb().filter(|_| hub.read().devices.contains_key(id)) {
        connect(hub, &adb, id, door, true);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_device_that_comes_by_code_gets_a_name_and_is_never_on_the_list_twice() {
        // SAFETY: every test sets the same value, before anything here reads it
        unsafe { std::env::set_var("LAPCONTROLS_HOME", std::env::temp_dir().join(format!("lapcontrols-cargo-test-{}", std::process::id()))) };
        let hub = Hub::new(settings::Settings::default(), || {});
        let add = |id: &str, name: &str, state, key: &str| hub.change(&[], |s| drop(s.devices.insert(id.into(), Device { name: name.into(), state, key: key.into(), back: None, facts: Value::Null })));
        let list = || hub.read().devices.iter().map(|(id, d)| (id.clone(), d.name.clone(), d.key.clone())).collect::<Vec<_>>();
        let is = |all: &[(&str, &str, &str)]| all.iter().map(|(a, b, c)| (a.to_string(), b.to_string(), c.to_string())).collect::<Vec<_>>();
        add("cable", "Tablet", "away", "one");
        add("web-1", "", "invited", "two");
        arrived(&hub, "two", "Tablet\n", "");
        assert_eq!(list(), is(&[("cable", "Tablet", "one"), ("web-1", "Tablet 2", "two")]));
        add("web-2", "", "invited", "three");
        arrived(&hub, "three", "Tablet", "one"); // the one from the cable scanned a code
        assert_eq!(list(), is(&[("cable", "Tablet", "three"), ("web-1", "Tablet 2", "two")]));
        arrived(&hub, "three", "Tablet", "two"); // the one from a code was plugged in
        assert_eq!(list(), is(&[("cable", "Tablet", "three")]));
        add("other", "Phone", "away", "four");
        arrived(&hub, "three", "Tablet", "four"); // two that came by cable are two
        arrived(&hub, "wrong", "Tablet", "three");
        assert_eq!(list().len(), 2);
    }

    #[test]
    fn a_build_has_the_same_print_here_and_on_android() {
        assert_eq!(sum(b""), -3750763034362895579); // where Device.kt starts too
        assert_eq!(sum(b"foobar"), -8821353812377114648); // the published one, 85944171f73967e8
    }

    #[test]
    #[cfg(target_os = "macos")]
    fn a_tool_that_google_did_not_sign_is_thrown_away() {
        let here = std::env::temp_dir().join(format!("lap-adb-{}", std::process::id()));
        std::fs::create_dir_all(here.join("platform-tools")).unwrap();
        std::fs::copy("/usr/bin/true", here.join("platform-tools/adb")).unwrap();
        let zip = here.join("t.zip");
        later::run("/usr/bin/ditto", &["-ck", "--keepParent", &here.join("platform-tools").to_string_lossy(), &zip.to_string_lossy()], 20).unwrap();
        let to = here.join("to");
        assert!(get_adb(&format!("file://{}", zip.display()), &to).unwrap_err().contains("isn’t from Google"));
        assert!(get_adb("file:///nothing/here.zip", &to).unwrap_err().contains("fetched"));
        assert_eq!(std::fs::read_dir(&to).unwrap().count(), 0);
        std::fs::remove_dir_all(here).unwrap();
    }

    /// With this computer's own copy of Google's tool: `LAP_ADB=…/platform-tools cargo test signed_by_google -- --ignored`
    #[test]
    #[ignore]
    #[cfg(target_os = "macos")]
    fn a_tool_signed_by_google_is_used() {
        let here = std::env::temp_dir().join(format!("lap-adb-ok-{}", std::process::id()));
        std::fs::create_dir_all(&here).unwrap();
        let zip = here.join("t.zip");
        later::run("/usr/bin/ditto", &["-ck", "--keepParent", &std::env::var("LAP_ADB").unwrap(), &zip.to_string_lossy()], 60).unwrap();
        get_adb(&format!("file://{}", zip.display()), &here).unwrap();
        assert!(later::run(here.join("platform-tools/adb"), &["version"], 20).unwrap().contains("Android Debug Bridge"));
        std::fs::remove_dir_all(here).unwrap();
    }

    #[test]
    fn reads_the_device_list() {
        let got = parse("abc123  device usb:1-1 product:pipa model:Xiaomi_Pad_6 device:pipa\nxyz unauthorized usb:1-2\ngone offline\n\n");
        assert_eq!(got.len(), 2);
        assert_eq!(got["abc123"], (true, "Xiaomi Pad 6".into()));
        assert_eq!(got["xyz"], (false, "Android device".into()));
        let mut stream = &b"0003a b0000zz"[..];
        assert_eq!((next_list(&mut stream), next_list(&mut stream), next_list(&mut stream)), (Some("a b".into()), Some(String::new()), None));
    }
}
