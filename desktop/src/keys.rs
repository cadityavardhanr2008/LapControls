//! Keys and what they do. The steps are in the tile's secret part: the panel sees only a face for each key, and says which one was touched.
use crate::hub::Hub;
use crate::later::finish;
use crate::settings::Tile;
use crate::{audio, home, live, media, mqtt, net, os};
use serde_json::{Value, json};
use std::collections::HashMap;
use std::net::UdpSocket;
use std::process::Command;
use std::sync::atomic::{AtomicBool, Ordering::Relaxed};
use std::sync::mpsc::{RecvTimeoutError, channel};
use std::sync::{Arc, LazyLock, Mutex, MutexGuard};
use std::thread::sleep;
use std::time::{Duration, Instant};

pub const STOPPED: &str = "Stopped";
const NONE: &Vec<Value> = &Vec::new();

/// What is known about keys while the program runs. A key is `tile id:0.2`, the third key of the first folder.
#[derive(Default)]
struct Known {
    running: HashMap<String, Arc<AtomicBool>>,
    on: HashMap<String, bool>,
    /// how far a key that takes one step at a time has come, and where a slider was left
    at: HashMap<String, f64>,
    /// keys and microphones that are held for a device, to be let go should it vanish
    held: Vec<(String, Held)>,
}

#[derive(Clone, PartialEq)]
enum Held {
    Keys(String),
    Mic,
    /// the mouse button, while something is dragged
    Button,
}

impl Held {
    fn let_go(&self) {
        match self {
            Held::Keys(keys) => drop(os::press(keys, Some(false))),
            Held::Mic => drop(os::set_mic(true)),
            Held::Button => drop(os::click("up", None)),
        }
    }
}

fn known() -> MutexGuard<'static, Known> {
    static KNOWN: LazyLock<Mutex<Known>> = LazyLock::new(Default::default);
    KNOWN.lock().unwrap_or_else(|broken| broken.into_inner())
}

/// A device went away with a finger on a key, or the computer was locked under it.
pub fn let_go(hub: &Hub) {
    let barred = hub.read().barred();
    let mut known = known();
    let (stay, gone): (Vec<_>, _) = std::mem::take(&mut known.held).into_iter().partition(|(device, _)| !barred && hub.has(device));
    known.held = stay;
    drop(known);
    gone.iter().for_each(|(_, held)| held.let_go());
}

/// LapControls quits: nothing stays pressed, and a microphone it silenced can hear again.
pub fn let_all_go() {
    let held = std::mem::take(&mut known().held);
    held.iter().for_each(|(_, held)| held.let_go());
    os::free_mic();
}

/// A click of the trackpad. "down" lasts until "up", or until the device is gone.
pub fn click(device: &str, what: &str, at: Option<(f64, f64)>) -> Result<(), String> {
    if ["down", "up"].contains(&what) {
        let mut all = known();
        all.held.retain(|(d, held)| d != device || *held != Held::Button);
        if what == "down" {
            all.held.push((device.into(), Held::Button));
        }
    }
    os::click(what, at)
}

/// Push to talk: the microphone hears only as long as the finger stays.
pub fn talk(device: &str, on: bool) -> bool {
    let mut all = known();
    all.held.retain(|(d, held)| d != device || *held != Held::Mic);
    if on {
        all.held.push((device.into(), Held::Mic));
    }
    drop(all);
    os::set_mic(!on)
}

fn list<'a>(from: &'a Value, name: &str) -> &'a Vec<Value> {
    from[name].as_array().unwrap_or(NONE)
}

fn text<'a>(from: &'a Value, name: &str) -> &'a str {
    from[name].as_str().unwrap_or_default()
}

/// Finds "0.2": the third key in the folder that is the first key.
fn find<'a>(keys: &'a Value, path: &str) -> Option<&'a Value> {
    let mut at = keys;
    for (deep, n) in path.split('.').enumerate() {
        at = if deep == 0 { at } else { &at["keys"] }.get(n.parse::<usize>().ok()?)?;
    }
    Some(at)
}

// ---- what a panel sees
pub fn reading(hub: &Hub, tile: &Tile) -> Value {
    let keys = tile.secret.get("keys").cloned().unwrap_or_default();
    if keys.as_array().is_none_or(Vec::is_empty) {
        return json!({ "problem": "Add keys to this tile in the settings" });
    }
    let front = os::front();
    json!({ "keys": faces(hub, &tile.id, &keys, "", front.as_ref()) })
}

fn faces(hub: &Hub, tile: &str, keys: &Value, before: &str, front: Option<&os::App>) -> Vec<Value> {
    let mut all = vec![];
    for (n, key) in keys.as_array().unwrap_or(NONE).iter().enumerate() {
        // some keys are there only while their program is in front
        if !text(key, "only").is_empty() && !front.is_some_and(|f| os::means(text(key, "only"), f)) {
            continue;
        }
        let path = format!("{before}{n}");
        let (id, step, kind) = (format!("{tile}:{path}"), &key["steps"][0], text(key, "kind"));
        let app = Some(text(step, "app")).filter(|a| !a.is_empty() && ["open", "quit"].contains(&text(step, "do")));
        let sure = key["twice"] == true || risky(key); // then the second tap only says yes to the first
        let title = Some(text(key, "title")).filter(|t| !t.is_empty()).map(str::to_string).or_else(|| app.and_then(os::name_of));
        let mut face = json!({ "n": path, "kind": kind, "title": title, "icon": key["icon"], "image": key["image"], "color": key["color"], "app": app, "does": step["do"], "twice": sure, "more": !list(key, "long").is_empty(), "second": !sure && !list(key, "second").is_empty() });
        match kind {
            "folder" => face["keys"] = faces(hub, tile, &key["keys"], &format!("{path}."), front).into(),
            "slide" => face["value"] = json!(level(hub, step).or_else(|| known().at.get(&id).copied())),
            _ => face["on"] = json!(state(hub, step).or_else(|| (kind == "switch").then(|| known().on.get(&id) == Some(&true)))),
        }
        face["runs"] = json!(known().running.contains_key(&id));
        if let Some(face) = face.as_object_mut() {
            face.retain(|_, v| !v.is_null() && *v != json!("") && *v != json!(false));
        }
        if kind == "switch" && face["on"].is_null() {
            face["on"] = false.into();
        }
        all.push(face);
    }
    all
}

/// Restarting or shutting down is never done by one careless touch.
fn risky(key: &Value) -> bool {
    let bad = |s: &Value| text(s, "do") == "power" && ["restart", "off", "out"].contains(&text(s, "what"));
    ["steps", "off"].iter().any(|part| list(key, part).iter().any(bad))
}

/// Is what this step does in force right now? Nothing when that can't be told.
fn state(hub: &Hub, step: &Value) -> Option<bool> {
    let toggles = ["", "toggle"].contains(&text(step, "how"));
    match text(step, "do") {
        "home" if text(step, "how") != "set" => live::get(&format!("home:{}", text(step, "entity"))).map(|v| live::is_on(&v["state"]) != (text(step, "how") == "off")),
        // it is on when the topic says what this key would send
        "mqtt" if !text(step, "state").is_empty() => live::get(&format!("mqtt:{}", text(step, "state"))).map(|v| {
            let (is, want) = (live::say(&live::plain(&v, text(step, "field"))), text(step, "text"));
            is.eq_ignore_ascii_case(want.trim()) || serde_json::from_str::<Value>(want).is_ok_and(|w| w.is_object() && live::plain(&w, if text(step, "field").is_empty() { "state" } else { text(step, "field") }) == live::plain(&v, text(step, "field")))
        }),
        "mic" => os::mic_off().map(|off| off != (text(step, "how") == "on")),
        "volume" if ["mute", "toggle"].contains(&text(step, "how")) => Some(os::muted()),
        "look" if toggles || text(step, "how") == "on" => if text(step, "what") == "warm" { os::warm() } else { os::dark() },
        "output" => os::ways(false).iter().find(|w| w.uid == text(step, "to")).map(|w| w.on),
        "input" => os::ways(true).iter().find(|w| w.uid == text(step, "to")).map(|w| w.on),
        "media" => match text(step, "what") {
            "toggle" => Some(hub.read().media.playing),
            "shuffle" => hub.read().media.json()["shuffle"].as_u64().filter(|m| *m > 0).map(|m| m > 1),
            "repeat" => hub.read().media.json()["repeat"].as_u64().filter(|m| *m > 0).map(|m| m > 1),
            _ => None,
        },
        _ => None,
    }
}

/// Where a slider that does this step stands.
fn level(hub: &Hub, step: &Value) -> Option<f64> {
    let what = match text(step, "do") {
        "volume" => "volume",
        "bright" => "bright",
        "app" => "app",
        "home" => return home::level(text(step, "entity")),
        "mqtt" => return Some(live::plain(&live::get(&format!("mqtt:{}", text(step, "state")))?, text(step, "field")).as_f64()? * 100.0 / top(step)),
        _ => return None,
    };
    level_of(hub, what, text(step, "app"))
}

/// What a full slider sends over MQTT.
fn top(step: &Value) -> f64 {
    step["top"].as_f64().filter(|t| *t > 0.0).unwrap_or(100.0)
}

/// Things that go from 0 to 100, for sliders and dials.
pub fn level_of(hub: &Hub, what: &str, app: &str) -> Option<f64> {
    match what {
        "volume" => hub.read().media.volume.map(f64::from),
        "bright" => os::brightness().map(f64::from),
        "mic" => os::ways(true).iter().find(|w| w.on).and_then(|w| w.level).map(f64::from),
        "balance" => os::balance().map(|b| f64::from(b) / 2.0 + 50.0),
        "app" => Some(f64::from(audio::app_level(app))),
        _ => None,
    }
}

pub fn set_level(hub: &Arc<Hub>, what: &str, app: &str, value: f64) -> Result<(), String> {
    let percent = value.clamp(0.0, 100.0) as u8;
    let done = match what {
        "volume" => media::act(hub, "volume", f64::from(percent)),
        "bright" => os::set_brightness(percent),
        "mic" => os::ways(true).iter().find(|w| w.on).is_some_and(|w| os::set_way(&w.uid, true, percent)),
        "balance" => os::set_balance(i32::from(percent) * 2 - 100),
        "app" => return audio::set_app(hub, app, value),
        _ => false,
    };
    if done { Ok(()) } else { Err("Your Mac can’t change this right now".into()) }
}

// ---- a touch
/// `touch` is {n, down?, value?, long?}. A key that takes its time goes on by itself; what goes wrong then is told later.
pub fn touch(hub: &Arc<Hub>, device: &str, tile: &Tile, touch: &Value) -> Result<Value, String> {
    let path = text(touch, "n");
    let keys = tile.secret.get("keys").unwrap_or(&Value::Null);
    let key = find(keys, path).ok_or("This key is no longer in the settings")?.clone();
    let id = format!("{}:{path}", tile.id);
    let mut at = None;
    let steps = match text(&key, "kind") {
        _ if touch["long"] == true => key["long"].clone(),
        _ if touch["second"] == true => key["second"].clone(),
        "hold" => {
            let down = touch["down"] == true;
            hold(device, &key, down)?;
            if down { without_presses(&key["steps"]) } else { key["off"].clone() }
        }
        "slide" => {
            let value = touch["value"].as_f64().unwrap_or(0.0).clamp(0.0, 100.0);
            known().at.insert(id.clone(), value);
            at = Some(value);
            key["steps"].clone()
        }
        "switch" => {
            let on = state(hub, &key["steps"][0]).unwrap_or_else(|| known().on.get(&id) == Some(&true));
            known().on.insert(id.clone(), !on);
            if on { key["off"].clone() } else { key["steps"].clone() }
        }
        "cycle" => {
            let steps = list(&key, "steps");
            let mut known = known();
            let next = known.at.entry(id.clone()).or_insert(0.0);
            let now = *next as usize % steps.len().max(1);
            *next = (now + 1) as f64;
            json!([steps.get(now)])
        }
        _ => key["steps"].clone(),
    };
    let stop = {
        let mut known = known();
        // a second touch stops what still runs; sliders and held keys overtake themselves instead
        if at.is_none() && text(&key, "kind") != "hold"
            && let Some(stop) = known.running.get(&id)
        {
            stop.store(true, Relaxed);
            return Ok(Value::Null);
        }
        known.running.entry(id.clone()).or_default().clone()
    };
    let (say, hear) = channel();
    let (hub2, device2) = (hub.clone(), device.to_string());
    let outs: Vec<String> = list(&json!(tile.secret), "out").iter().filter_map(|o| o.as_str().map(str::to_string)).collect();
    std::thread::spawn(move || {
        let all = Run { hub: &hub2, devices: std::slice::from_ref(&device2), value: at, outs: &outs, stop: &stop, end: Instant::now() + MOST };
        let done = walk(&steps, &all, 0);
        known().running.remove(&id);
        hub2.hurry();
        // when nobody waits for the answer any more, a problem is told as a note
        if let Err(unheard) = say.send(done)
            && let Err(why) = unheard.0
            && why != STOPPED
        {
            hub2.whisper(&device2, &json!({ "note": { "text": why } }));
        }
    });
    match hear.recv_timeout(Duration::from_secs(3)) {
        Ok(Err(why)) if why != STOPPED => Err(why),
        Err(RecvTimeoutError::Disconnected) => Err("This key has a problem".into()),
        _ => Ok(Value::Null),
    }
}

/// Steps that no finger has started: those of a rule.
pub fn perform(hub: &Arc<Hub>, devices: &[String], steps: &Value, stop: &AtomicBool) -> Result<(), String> {
    let done = walk(steps, &Run { hub, devices, value: None, outs: &[], stop, end: Instant::now() + MOST }, 0);
    hub.hurry();
    done
}

/// The keyboard keys of a held key go down with the finger and come up with it, whatever else happens.
fn hold(device: &str, key: &Value, down: bool) -> Result<(), String> {
    for step in list(key, "steps") {
        let held = match text(step, "do") {
            "press" => Held::Keys(text(step, "keys").into()),
            "mic" if text(step, "how") == "on" => Held::Mic,
            _ => continue,
        };
        known().held.retain(|(d, h)| d != device || *h != held);
        if !down {
            held.let_go();
            continue;
        }
        match &held {
            Held::Keys(keys) => os::press(keys, Some(true))?,
            _ => drop(os::set_mic(false)),
        }
        known().held.push((device.into(), held));
    }
    Ok(())
}

fn without_presses(steps: &Value) -> Value {
    steps.as_array().unwrap_or(NONE).iter().filter(|s| text(s, "do") != "press" && !(text(s, "do") == "mic" && text(s, "how") == "on")).cloned().collect()
}

// ---- steps
const MOST: Duration = Duration::from_secs(90);

struct Run<'a> {
    hub: &'a Arc<Hub>,
    /// the devices that turn a page or say something: the one that was touched, or those of a rule
    devices: &'a [String],
    /// where the slider is
    value: Option<f64>,
    /// where sounds play, if not where everything does
    outs: &'a [String],
    stop: &'a AtomicBool,
    end: Instant,
}

/// What a macro needs from the world, so that a test can stand in for it.
trait World {
    fn go_on(&self) -> Result<(), String>;
    fn step(&self, step: &Value) -> Result<(), String>;
    fn is(&self, what: &Value) -> bool;
}

fn walk(steps: &Value, world: &impl World, deep: u8) -> Result<(), String> {
    if deep > 8 {
        return Err("These steps are nested too deeply".into());
    }
    for step in steps.as_array().unwrap_or(NONE) {
        world.go_on()?;
        match text(step, "do") {
            "if" => walk(&step[if world.is(step) != (step["not"] == true) { "then" } else { "other" }], world, deep + 1)?,
            "repeat" => {
                for _ in 0..step["times"].as_u64().unwrap_or(2).clamp(1, 100) {
                    walk(&step["steps"], world, deep + 1)?;
                }
            }
            "wait" => {
                let end = Instant::now() + Duration::from_secs_f64(step["seconds"].as_f64().unwrap_or(0.5).clamp(0.0, 60.0));
                while let Some(left) = end.checked_duration_since(Instant::now()).filter(|l| !l.is_zero()) {
                    world.go_on()?;
                    sleep(left.min(Duration::from_millis(50)));
                }
            }
            _ => world.step(step)?,
        }
    }
    Ok(())
}

impl World for Run<'_> {
    fn go_on(&self) -> Result<(), String> {
        match () {
            _ if self.stop.load(Relaxed) => Err(STOPPED.into()),
            _ if Instant::now() > self.end => Err("This took longer than a minute and a half, so it was stopped".into()),
            _ => Ok(()),
        }
    }

    fn is(&self, what: &Value) -> bool {
        holds(self.hub, what)
    }

    fn step(&self, s: &Value) -> Result<(), String> {
        let hub = self.hub;
        let words = |name: &str| self.value.map_or_else(|| text(s, name).to_string(), |v| text(s, name).replace("{value}", &format!("{}", v.round())));
        let told = |name: &str| live::words(&words(name)); // also with what came from outside
        let everywhere = |news: Value| {
            self.devices.iter().for_each(|d| hub.whisper(d, &news));
            Ok(())
        };
        let number = |name: &str| self.value.or_else(|| s[name].as_f64()).unwrap_or(0.0);
        let done = |ok: bool, why: &str| if ok { Ok(()) } else { Err(why.to_string()) };
        let how = text(s, "how");
        match text(s, "do") {
            "open" => done(os::open_app(text(s, "app")), "Choose a program in the settings"),
            "quit" => done(os::quit_app(text(s, "app")), "This program isn’t running"),
            "address" => {
                let to = words("to");
                let home = crate::tools::home().to_string_lossy().into_owned();
                let to = to.strip_prefix('~').map_or(to.clone(), |rest| home + rest);
                done(!to.is_empty() && os::open(&to), "Your Mac couldn’t open this")
            }
            "press" => {
                let app = text(s, "app");
                if !app.is_empty() && os::front().is_none_or(|a| !os::means(app, &a)) {
                    done(os::open_app(app), "Your Mac couldn’t open this program")?;
                    let end = Instant::now() + Duration::from_secs(4);
                    while os::tidy(os::front).is_none_or(|a| !os::means(app, &a)) {
                        self.go_on()?;
                        done(Instant::now() < end, "The program didn’t come to the front")?;
                        sleep(Duration::from_millis(40));
                    }
                    sleep(Duration::from_millis(120));
                }
                let keys = text(s, "keys");
                done(!keys.is_empty(), "Choose the keys in the settings")?;
                keys.split_whitespace().try_for_each(|keys| os::press(keys, None))
            }
            "type" => os::write(&told("text")),
            "command" => {
                let mut shell = os::shell(&live::numbers(&words("command")));
                shell.current_dir(crate::tools::home());
                finish(shell, 60).map(drop)
            }
            "shortcut" => os::shortcut(text(s, "name")),
            "request" => {
                let headers = text(s, "headers").lines().filter_map(|l| l.split_once(':')).map(|(k, v)| (k.trim().to_string(), json!(v.trim()))).collect::<serde_json::Map<_, _>>();
                let body = told("body");
                net::fetch(&json!({ "url": told("url"), "method": s["method"], "headers": headers, "body": if body.is_empty() { Value::Null } else { serde_json::from_str(&body).unwrap_or(body.into()) }, "as": "text" })).map(drop)
            }
            "media" => done(media::does(hub, text(s, "what")), "Nothing that plays can do this"),
            "volume" => match how {
                "mute" => done(os::mute(true), "This output can’t be muted"),
                "unmute" => done(os::mute(false), "This output can’t be muted"),
                "toggle" if self.value.is_none() => done(os::mute(!os::muted()), "This output can’t be muted"),
                "up" | "down" if self.value.is_none() => {
                    let by = s["value"].as_f64().unwrap_or(6.0) * if how == "up" { 1.0 } else { -1.0 };
                    set_level(hub, "volume", "", os::volume().map_or(0.0, f64::from) + by)
                }
                _ => set_level(hub, "volume", "", number("value")),
            },
            "app" => audio::set_app(hub, text(s, "app"), number("value")),
            "mic" => done(os::set_mic(match how { "on" => false, "off" => true, _ => os::mic_off() != Some(true) }), "Your Mac has no microphone that can be switched off"),
            "output" | "input" => done(os::choose_way(text(s, "to"), text(s, "do") == "input"), "This isn’t connected to your Mac"),
            "sound" => {
                let file = if text(s, "path").is_empty() { words("file") } else { words("path") };
                let home = crate::tools::home().to_string_lossy().into_owned();
                let file = if file.contains(['/', '\\']) { file.strip_prefix('~').map_or(file.clone(), |rest| home + rest) } else { os::sound_file(&file).to_string_lossy().into_owned() };
                done(std::path::Path::new(&file).is_file(), "This sound file isn’t there")?;
                let there: Vec<String> = os::ways(false).into_iter().map(|w| w.uid).filter(|uid| self.outs.contains(uid)).collect();
                // better silent than loud in the wrong room
                done(self.outs.is_empty() || !there.is_empty(), "None of the outputs chosen for these sounds is connected")?;
                self.wait_for(os::player(&file, s["loud"].as_f64().unwrap_or(100.0) / 100.0, &there))
            }
            "bright" => set_level(hub, "bright", "", number("value")),
            "look" => {
                let warm = text(s, "what") == "warm";
                let on = match how { "on" => true, "off" => false, _ => (if warm { os::warm() } else { os::dark() }) != Some(true) };
                done(if warm { os::set_warm(on) } else { os::set_dark(on) }, "Your Mac can’t change this")
            }
            "power" => os::leave(text(s, "what")),
            "quiet" => os::do_not_disturb(),
            "window" => os::place_window(text(s, "place")),
            "page" => everywhere(json!({ "page": s["page"] })),
            "set" if text(s, "set").is_empty() => Err("Choose a set for this step first".into()),
            "set" => self.devices.iter().try_for_each(|d| hub.show_set(d, text(s, "set"))),
            "tell" => everywhere(json!({ "note": { "text": told("text"), "speak": s["speak"], "ring": s["ring"] } })),
            "night" => {
                self.devices.iter().for_each(|d| hub.night(d, match how { "on" => Some(true), "off" => Some(false), _ => None }));
                Ok(())
            }
            "mqtt" => {
                let sent = self.value.map_or_else(|| text(s, "text").to_string(), |v| text(s, "text").replace("{value}", &live::say(&json!(v * top(s) / 100.0))));
                mqtt::publish(&told("topic"), &live::words(&sent), s["keep"] == true)
            }
            "home" => home::act(hub, text(s, "entity"), if self.value.is_some() { "set" } else { how }, number("value")),
            "say" => os::say(&told("text")),
            "sleep" => {
                audio::sleep(number("value"));
                Ok(())
            }
            "wake" => wake(text(s, "mac")),
            "osc" => osc(text(s, "to"), &words("path"), &told("value")),
            "midi" => {
                let part = |name: &str, most: f64| s[name].as_f64().unwrap_or(0.0).clamp(0.0, most) as u8;
                let (channel, note) = (part("channel", 16.0).max(1) - 1, part("note", 127.0));
                let strong = self.value.map_or_else(|| part("strong", 127.0), |v| (v * 1.27) as u8);
                match text(s, "what") {
                    "control" => os::midi([0xB0 | channel, note, strong]),
                    "program" => os::midi([0xC0 | channel, note, 0]),
                    _ => {
                        os::midi([0x90 | channel, note, strong])?;
                        sleep(Duration::from_millis(120));
                        os::midi([0x80 | channel, note, 0])
                    }
                }
            }
            "" => Ok(()), // an empty step does nothing
            other => Err(format!("This version of LapControls can’t do “{other}”")),
        }
    }
}

impl Run<'_> {
    /// Waits for a program, and ends it when the key is touched again.
    fn wait_for(&self, programs: Vec<Command>) -> Result<(), String> {
        let mut all = programs.into_iter().map(|mut p| p.spawn().map_err(|e| e.to_string())).collect::<Result<Vec<_>, _>>()?;
        while all.iter_mut().any(|child| matches!(child.try_wait(), Ok(None))) {
            if let Err(why) = self.go_on() {
                for child in &mut all {
                    let _ = child.kill();
                    let _ = child.wait();
                }
                return Err(why);
            }
            sleep(Duration::from_millis(40));
        }
        Ok(())
    }
}

/// Is this so right now? For steps that depend on something, and for rules.
pub fn holds(hub: &Hub, what: &Value) -> bool {
    let app = text(what, "app");
    match text(what, "is") {
        "runs" => os::running().iter().any(|a| os::means(app, a)),
        "front" => os::front().is_some_and(|a| os::means(app, &a)),
        "muted" => os::muted(),
        "mic off" => os::mic_off() == Some(true),
        "mic used" => !os::listeners().is_empty(),
        "camera" => os::camera_on(),
        "call" | "rings" => crate::calls::holds(text(what, "is")),
        "plays" => hub.read().media.playing,
        "dark" => os::dark() == Some(true),
        "away" => hub.read().away,
        "plugged" => live::get("mac:battery").is_none_or(|b| b["plugged"] == true), // a Mac without a battery always is
        "device" => !hub.keys_of(&Some(text(what, "device")).filter(|d| !d.is_empty()).into_iter().collect::<Vec<_>>()).iter().all(|key| !hub.has(key)),
        "time" => {
            let now = os::now();
            let days = list(what, "days");
            (days.is_empty() || days.iter().any(|d| *d == now.weekday.to_string())) && between(now.minute, text(what, "from"), text(what, "to"))
        }
        "value" => live::get(&format!("{}:{}", text(what, "from"), text(what, "name"))).is_some_and(|v| compare(&live::plain(&v, text(what, "field")), text(what, "how"), text(what, "value").trim())),
        _ => false,
    }
}

/// Numbers are compared as numbers, everything else as words.
fn compare(is: &Value, how: &str, with: &str) -> bool {
    let (says, both) = (live::say(is), is.as_f64().zip(with.parse::<f64>().ok()));
    match how {
        "above" => both.is_some_and(|(a, b)| a > b),
        "below" => both.is_some_and(|(a, b)| a < b),
        "is" | "is not" => both.map_or_else(|| says.eq_ignore_ascii_case(with), |(a, b)| a == b) == (how == "is"),
        "contains" => says.to_lowercase().contains(&with.to_lowercase()),
        _ => live::is_on(is),
    }
}

/// Is `minute` of the day from "22:00" until "07:00"?
fn between(minute: u32, from: &str, to: &str) -> bool {
    let of = |t: &str| t.split_once(':').and_then(|(h, m)| Some(h.parse::<u32>().ok()? * 60 + m.parse::<u32>().ok()?));
    let (Some(from), Some(to)) = (of(from), of(to)) else { return false };
    if from <= to { (from..to).contains(&minute) } else { minute >= from || minute < to }
}

/// Wakes a computer in the same network that allows it.
fn wake(mac: &str) -> Result<(), String> {
    let bytes: Vec<u8> = mac.split([':', '-']).filter_map(|p| u8::from_str_radix(p, 16).ok()).collect();
    if bytes.len() != 6 {
        return Err("Write the other computer’s network address like 3c:22:fb:01:02:03".into());
    }
    let packet: Vec<u8> = [0xff; 6].into_iter().chain(bytes.repeat(16)).collect();
    let send = || {
        let socket = UdpSocket::bind("0.0.0.0:0")?;
        socket.set_broadcast(true)?;
        socket.send_to(&packet, "255.255.255.255:9")
    };
    send().map(drop).map_err(|e| e.to_string())
}

/// One OSC message, as light desks and music programs understand it. Numbers go as numbers.
fn osc(to: &str, path: &str, value: &str) -> Result<(), String> {
    let packet = osc_packet(path, value).ok_or("An OSC address starts with /")?;
    let socket = UdpSocket::bind("0.0.0.0:0").map_err(|e| e.to_string())?;
    socket.send_to(&packet, to).map(drop).map_err(|_| "Write where OSC goes like 127.0.0.1:9000".into())
}

fn osc_packet(path: &str, value: &str) -> Option<Vec<u8>> {
    let padded = |text: &str| {
        let mut bytes = text.as_bytes().to_vec();
        bytes.resize(bytes.len() / 4 * 4 + 4, 0);
        bytes
    };
    let mut kinds = String::from(",");
    let mut values = vec![];
    for one in value.split_whitespace() {
        if let Ok(n) = one.parse::<i32>() {
            kinds.push('i');
            values.extend(n.to_be_bytes());
        } else if let Ok(n) = one.parse::<f32>() {
            kinds.push('f');
            values.extend(n.to_be_bytes());
        } else {
            kinds.push('s');
            values.extend(padded(one));
        }
    }
    path.starts_with('/').then(|| [padded(path), padded(&kinds), values].concat())
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::cell::{Cell, RefCell};

    #[derive(Default)]
    struct Paper(RefCell<Vec<String>>, Cell<u32>);
    impl World for Paper {
        fn go_on(&self) -> Result<(), String> {
            self.1.set(self.1.get() + 1);
            if self.1.get() > 30 { Err(STOPPED.into()) } else { Ok(()) }
        }
        fn step(&self, step: &Value) -> Result<(), String> {
            self.0.borrow_mut().push(text(step, "do").into());
            if text(step, "do") == "bad" { Err("no".into()) } else { Ok(()) }
        }
        fn is(&self, what: &Value) -> bool {
            text(what, "is") == "yes"
        }
    }

    fn done(steps: Value) -> (String, Result<(), String>) {
        let paper = Paper::default();
        let end = walk(&steps, &paper, 0);
        (paper.0.into_inner().join(" "), end)
    }

    #[test]
    fn steps_are_walked_in_order_with_choices_and_repeats() {
        let choice = |is: &str, not: bool| json!({ "do": "if", "is": is, "not": not, "then": [{ "do": "b" }], "other": [{ "do": "c" }] });
        assert_eq!(done(json!([{ "do": "a" }, choice("yes", false), choice("no", false), choice("no", true), { "do": "d" }])).0, "a b c b d");
        assert_eq!(done(json!([{ "do": "repeat", "times": 2, "steps": [{ "do": "a" }, { "do": "repeat", "times": 2, "steps": [{ "do": "b" }] }] }])).0, "a b b a b b");
        assert_eq!(done(json!([{ "do": "a" }, { "do": "bad" }, { "do": "b" }])), ("a bad".into(), Err("no".into())), "nothing goes on after a mistake");
        assert_eq!(done(json!([{ "do": "repeat", "times": 100, "steps": [{ "do": "a" }] }])).1, Err(STOPPED.into()), "a stop reaches into a repeat");
        assert_eq!(done(Value::Null), (String::new(), Ok(())));
    }

    #[test]
    fn keys_in_folders_are_found_and_nothing_else() {
        let keys = json!([{ "kind": "folder", "keys": [{ "title": "a" }, { "title": "b" }] }, { "title": "c" }]);
        assert_eq!(find(&keys, "0.1").unwrap()["title"], "b");
        assert_eq!(find(&keys, "1").unwrap()["title"], "c");
        assert!(["", "2", "0.2", "1.0", "-1", "0."].iter().all(|p| find(&keys, p).is_none()));
    }

    #[test]
    fn a_panel_never_sees_what_a_key_does() {
        let hub = Hub::new(crate::settings::Settings::default(), || {});
        let keys = json!([{ "title": "Go", "kind": "tap", "steps": [{ "do": "command", "command": "s3cret" }], "off": [] }, { "title": "Bye", "steps": [{ "do": "power", "what": "off" }], "second": [{ "do": "wait" }] }, { "title": "Two", "second": [{ "do": "wait" }] }, { "title": "Hidden", "only": "/no.app" }]);
        let tile = Tile { id: "t".into(), secret: serde_json::Map::from_iter([("keys".into(), keys)]), ..Tile::default() };
        let seen = reading(&hub, &tile);
        assert_eq!(seen["keys"], json!([{ "n": "0", "kind": "tap", "title": "Go", "does": "command" }, { "n": "1", "title": "Bye", "does": "power", "twice": true }, { "n": "2", "title": "Two", "second": true }]));
        assert!(touch(&hub, "", &tile, &json!({ "n": "7" })).is_err());
        assert_eq!(reading(&hub, &Tile::default())["problem"], "Add keys to this tile in the settings");
    }

    #[test]
    #[cfg_attr(windows, ignore = "uses programs that macOS and Linux have")]
    fn a_macro_runs_and_a_second_touch_stops_it() {
        let hub = Hub::new(crate::settings::Settings::default(), || {});
        let file = std::env::temp_dir().join(format!("lapcontrols-cargo-test-keys-{}", std::process::id()));
        let command = format!("echo {{value}} > '{}'", file.display());
        let keys = json!([{ "kind": "slide", "steps": [{ "do": "command", "command": command }] }, { "steps": [{ "do": "wait", "seconds": 50 }] }]);
        let tile = Tile { id: "u".into(), secret: serde_json::Map::from_iter([("keys".into(), keys)]), ..Tile::default() };
        touch(&hub, "", &tile, &json!({ "n": "0", "value": 41.6 })).unwrap();
        assert_eq!(std::fs::read_to_string(&file).unwrap().trim(), "42");
        let _ = std::fs::remove_file(file);
        let start = Instant::now();
        touch(&hub, "", &tile, &json!({ "n": "1" })).unwrap();
        assert_eq!(reading(&hub, &tile)["keys"][1]["runs"], true, "it goes on after the answer");
        touch(&hub, "", &tile, &json!({ "n": "1" })).unwrap();
        while reading(&hub, &tile)["keys"][1]["runs"] == true {
            assert!(start.elapsed().as_secs() < 8);
            sleep(Duration::from_millis(20));
        }
    }

    #[test]
    fn values_from_outside_are_compared_and_shown_on_keys() {
        assert!(compare(&json!(21), "above", "20.5") && !compare(&json!("warm"), "above", "20") && compare(&json!("OPEN"), "is", "open") && compare(&json!(3.0), "is", "3"));
        assert!(compare(&json!("a"), "is not", "b") && compare(&json!("Front door"), "contains", "door") && compare(&json!("on"), "on", "") && !compare(&Value::Null, "on", ""));
        let hub = Hub::new(crate::settings::Settings::default(), || {});
        live::set(&hub, "mqtt:k/lamp", json!({ "state": "ON", "brightness": 127 }), None, true).unwrap();
        let step = |text: &str, field: &str, top: u32| json!({ "do": "mqtt", "topic": "x", "state": "k/lamp", "text": text, "field": field, "top": top });
        assert_eq!([state(&hub, &step("on", "state", 100)), state(&hub, &step("off", "", 100)), state(&hub, &step(r#"{"state":"ON"}"#, "", 100))], [Some(true), Some(false), Some(true)]);
        assert_eq!(level(&hub, &step("{value}", "brightness", 254)), Some(50.0));
    }

    #[test]
    fn times_and_packets() {
        assert!(between(1380, "22:00", "07:00") && between(60, "22:00", "07:00") && !between(700, "22:00", "07:00"));
        assert!(between(540, "09:00", "17:00") && !between(1020, "09:00", "17:00") && !between(5, "", "17:00"));
        assert_eq!(osc_packet("/a", "1 0.5 hi").unwrap(), [b"/a\0\0,ifs\0\0\0\0".as_slice(), &1i32.to_be_bytes(), &0.5f32.to_be_bytes(), b"hi\0\0"].concat());
        assert_eq!(osc_packet("/abc", "").unwrap(), b"/abc\0\0\0\0,\0\0\0");
        assert!(osc_packet("a", "").is_none() && wake("3c:22").is_err());
    }
}
