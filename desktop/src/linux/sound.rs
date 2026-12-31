//! Volume, outputs, microphones, and who plays or listens, through PulseAudio's own tool, which also works with PipeWire.
use super::apps::mine;
use super::mixer::{self, OURS};
use super::{Sounding, Way, looks};
use crate::later::run;
use serde_json::{Value, json};
use std::io::{BufRead, BufReader};
use std::process::{Command, Stdio};
use std::sync::atomic::{AtomicBool, Ordering::Relaxed};
use std::sync::{Arc, Mutex, Once};
use std::time::{Duration, Instant};

/// `pactl` writes numbers the way people here do, unless it is told not to, and that breaks its JSON.
pub(super) fn pactl(words: &[&str]) -> Result<String, String> {
    let mut command = Command::new("pactl");
    command.env("LC_ALL", "C.UTF-8").args(words);
    crate::later::finish(command, 5)
}

fn asked(words: &[&str]) -> Value {
    pactl(&[&["-f", "json"], words].concat()).ok().and_then(|t| serde_json::from_str(&t).ok()).unwrap_or_default()
}

static KNOWN: Mutex<Option<(Instant, Arc<Value>)>> = Mutex::new(None);

fn forget() {
    *KNOWN.lock().unwrap_or_else(|broken| broken.into_inner()) = None;
}

/// Everything about sound, asked again only after something changed.
pub(super) fn all() -> Arc<Value> {
    let mut known = KNOWN.lock().unwrap_or_else(|broken| broken.into_inner());
    if let Some((_, all)) = known.as_ref().filter(|(at, _)| at.elapsed() < Duration::from_secs(if HEARS.load(Relaxed) { 10 } else { 1 })) {
        return all.clone();
    }
    let info = asked(&["info"]);
    let new = Arc::new(json!({ "out": info["default_sink_name"], "in": info["default_source_name"], "sinks": asked(&["list", "sinks"]), "sources": asked(&["list", "sources"]), "plays": asked(&["list", "sink-inputs"]), "hears": asked(&["list", "source-outputs"]) }));
    *known = Some((Instant::now(), new.clone()));
    new
}

/// `pactl` tells about every change, so nothing has to be asked again and again.
static HEARS: AtomicBool = AtomicBool::new(false);

/// Calls `wake` as soon as somebody turns the volume, mutes, or plays on something else, with whatever they do it.
pub fn hear_volume(wake: impl Fn() + Send + Sync + 'static) {
    static ON: Once = Once::new();
    ON.call_once(|| drop(std::thread::spawn(move || loop {
        let started = Command::new("pactl").env("LC_ALL", "C").arg("subscribe").stdin(Stdio::null()).stdout(Stdio::piped()).stderr(Stdio::null()).spawn();
        if let Ok(mut child) = started {
            // so that it doesn't outlive us
            for line in BufReader::new(child.stdout.take().unwrap()).lines().map_while(Result::ok) {
                HEARS.store(true, Relaxed);
                forget();
                if line.contains(" on sink #") || line.contains(" on server") {
                    wake();
                }
            }
            let _ = child.kill();
            let _ = child.wait();
        }
        HEARS.store(false, Relaxed);
        std::thread::sleep(Duration::from_secs(5));
    })));
}

fn kinds(input: bool) -> (&'static str, &'static str) {
    if input { ("sources", "source") } else { ("sinks", "sink") }
}

/// The name of the output or microphone in use. While LapControls changes the sound, that is the one it plays on.
pub(super) fn chosen(all: &Value, input: bool) -> Option<String> {
    let name = all[if input { "in" } else { "out" }].as_str().filter(|n| !n.is_empty() && *n != "@DEFAULT_SINK@")?;
    if name == OURS { mixer::real() } else { Some(name.into()) }
}

fn device<'a>(all: &'a Value, input: bool, name: &str) -> Option<&'a Value> {
    all[kinds(input).0].as_array()?.iter().find(|d| d["name"] == name)
}

fn in_use(input: bool) -> Option<Value> {
    let all = all();
    device(&all, input, &chosen(&all, input)?).cloned()
}

/// The loudest of its sides, in percent.
pub(super) fn level(of: &Value) -> Option<u8> {
    let sides = of["volume"].as_object()?.values();
    sides.filter_map(|s| s["value_percent"].as_str()?.trim_end_matches('%').trim().parse::<u32>().ok()).max().map(|p| p.min(255) as u8)
}

fn set(input: bool, what: &str, name: &str, value: &str) -> bool {
    let done = pactl(&[&format!("set-{}-{what}", kinds(input).1), name, value]).is_ok();
    forget();
    done
}

fn set_level(input: bool, d: &Value, percent: u8) -> bool {
    let Some(name) = d["name"].as_str() else { return false };
    if percent > 0 && d["mute"] == true {
        set(input, "mute", name, "0");
    }
    set(input, "volume", name, &format!("{}%", percent.min(100)))
}

/// 0 to 100, or nothing when there is no output.
pub fn volume() -> Option<u8> {
    let d = in_use(false)?;
    if d["mute"] == true { Some(0) } else { level(&d).map(|l| l.min(100)) }
}

pub fn set_volume(percent: u8) -> bool {
    in_use(false).is_some_and(|d| set_level(false, &d, percent))
}

/// Every output, or every microphone. What only repeats an output, and what LapControls made up for itself, stays out of it.
pub fn ways(input: bool) -> Vec<Way> {
    let all = all();
    let now = chosen(&all, input);
    all[kinds(input).0].as_array().into_iter().flatten().filter_map(|d| way(d, input, now.as_deref() == d["name"].as_str())).collect()
}

/// Where this laptop plays right now.
pub fn playing_on() -> Option<Way> {
    way(&in_use(false)?, false, true)
}

fn way(d: &Value, input: bool, on: bool) -> Option<Way> {
    let uid = d["name"].as_str().filter(|n| !n.starts_with(OURS) && !n.ends_with(".monitor") && *n != "auto_null")?.to_string();
    let port = d["active_port"].as_str().unwrap_or_default();
    let about = |key: &str| d["properties"][key].as_str().unwrap_or_default();
    let name = [about("device.description"), d["description"].as_str().unwrap_or_default(), &uid].into_iter().find(|n| !n.is_empty() && *n != "(null)")?.to_string();
    let (bus, built_in) = (about("device.bus"), about("device.form_factor") == "internal" || port.contains("speaker"));
    let how = match () {
        _ if bus == "bluetooth" || uid.starts_with("bluez") => "Bluetooth",
        _ if port.contains("hdmi") || uid.contains("hdmi") => "Screen",
        _ if uid.contains("raop") => "AirPlay",
        _ if bus == "usb" => "USB",
        _ if port.contains("headphones") || port.contains("headset") => "Cable",
        _ => "",
    };
    let icon = if input { "mic" } else { looks(&name, how, built_in || (bus == "pci" && how.is_empty())) };
    Some(Way { on, level: if d["mute"] == true { Some(0) } else { level(d).map(|l| l.min(100)) }, uid, name, icon, how })
}

pub fn choose_way(uid: &str, input: bool) -> bool {
    let all = all();
    if device(&all, input, uid).is_none() {
        return false;
    }
    if !input && all["out"] == OURS {
        mixer::play_on(uid);
        return true;
    }
    let done = pactl(&[&format!("set-default-{}", kinds(input).1), uid]).is_ok();
    // what plays already stays where it was unless it is moved
    for one in all[if input { "hears" } else { "plays" }].as_array().into_iter().flatten().filter_map(|p| p["index"].as_u64()) {
        let _ = pactl(&[if input { "move-source-output" } else { "move-sink-input" }, &one.to_string(), uid]);
    }
    forget();
    done
}

pub fn set_way(uid: &str, input: bool, percent: u8) -> bool {
    let all = all();
    device(&all, input, uid).is_some_and(|d| set_level(input, d, percent))
}

/// Mutes, or unmutes, the output in use.
pub fn mute(on: bool) -> bool {
    in_use(false).is_some_and(|d| set(false, "mute", d["name"].as_str().unwrap_or_default(), if on { "1" } else { "0" }))
}

pub fn muted() -> bool {
    in_use(false).is_some_and(|d| d["mute"] == true)
}

/// -100 is all left, 100 all right. Nothing for an output that can't lean to one side.
pub fn balance() -> Option<i32> {
    let d = in_use(false)?;
    (d["volume"].as_object()?.len() == 2).then(|| (d["balance"].as_f64().unwrap_or(0.0) * 100.0).round() as i32)
}

pub fn set_balance(to: i32) -> bool {
    let set = || {
        let d = in_use(false)?;
        let (loud, to) = (f64::from(level(&d)?), f64::from(to.clamp(-100, 100)) / 100.0);
        let sides = [(loud * (1.0 - to).min(1.0)), (loud * (1.0 + to).min(1.0))].map(|v| format!("{}%", v.round()));
        let done = pactl(&["set-sink-volume", d["name"].as_str()?, &sides[0], &sides[1]]).is_ok();
        forget();
        Some(done)
    };
    set() == Some(true)
}

/// Is the microphone in use silenced? Nothing when there is none.
pub fn mic_off() -> Option<bool> {
    let all = all();
    let d = device(&all, true, &chosen(&all, true)?)?;
    (!d["name"].as_str()?.ends_with(".monitor")).then(|| d["mute"] == true)
}

/// It was this program that silenced them.
static SILENT: AtomicBool = AtomicBool::new(false);

/// Called when LapControls ends: nothing that it changed for itself may stay behind.
pub fn free_mic() {
    if SILENT.load(Relaxed) && mic_off() == Some(true) {
        set_mic(false);
    }
    mixer::let_go();
}

/// Silences every microphone, or lets them all hear again.
pub fn set_mic(off: bool) -> bool {
    SILENT.store(off, Relaxed);
    for mic in ways(true) {
        set(true, "mute", &mic.uid, if off { "1" } else { "0" });
    }
    mic_off() == Some(off)
}

/// The program behind a stream, as short as its own file is called: "firefox".
pub(super) fn who(stream: &Value) -> String {
    let about = |key: &str| stream["properties"][key].as_str().unwrap_or_default();
    let name = [about("application.process.binary"), about("application.id"), about("application.name")].into_iter().find(|n| !n.is_empty()).unwrap_or_default();
    name.trim_end_matches("-bin").trim_end_matches(".exe").to_string()
}

/// Streams of others that aren't paused, and that hear a microphone rather than what the laptop plays.
fn streams(all: &Value, kind: &str) -> Vec<String> {
    let monitors: Vec<_> = all["sources"].as_array().into_iter().flatten().filter(|s| s["name"].as_str().is_some_and(|n| n.ends_with(".monitor"))).map(|s| &s["index"]).collect();
    let own = |s: &&Value| s["properties"]["application.name"] != "LapControls" && s["properties"]["application.id"] != "org.PulseAudio.pavucontrol";
    all[kind].as_array().into_iter().flatten().filter(|s| s["corked"] != true).filter(own).filter(|s| !monitors.contains(&&s["source"])).map(who).filter(|w| !w.is_empty()).collect()
}

pub fn sounding() -> Vec<Sounding> {
    let all = all();
    let (plays, hears) = (streams(&all, "plays"), streams(&all, "hears"));
    let one = |bundle: &String, plays, hears| Sounding { bundle: bundle.to_lowercase(), plays, hears };
    plays.iter().map(|b| one(b, true, false)).chain(hears.iter().map(|b| one(b, false, true))).collect()
}

/// The programs that listen to a microphone right now.
pub fn listeners() -> Vec<String> {
    streams(&all(), "hears")
}

/// Whether one of this person's programs has a camera open.
pub fn camera_on() -> bool {
    let has = |pid: i32| std::fs::read_dir(format!("/proc/{pid}/fd")).into_iter().flatten().flatten().any(|f| std::fs::read_link(f.path()).is_ok_and(|to| to.to_string_lossy().starts_with("/dev/video")));
    std::path::Path::new("/dev/video0").exists() && mine().into_iter().any(has)
}

/// What plays a file, on these outputs at once or where everything plays. `loud` is 1 for as loud as it is.
pub fn player(file: &str, loud: f64, outs: &[String]) -> Vec<Command> {
    let one = |out: Option<&String>| {
        let mut player = Command::new("paplay");
        player.args(out.map(|o| format!("--device={o}")));
        player.args(["--client-name=LapControls", &format!("--volume={}", (loud * 65536.0).round().clamp(0.0, 131072.0)), file]);
        player
    };
    if outs.is_empty() { vec![one(None)] } else { outs.iter().map(|o| one(Some(o))).collect() }
}

pub fn say(text: &str) -> Result<(), String> {
    let speaker = ["spd-say", "espeak-ng", "espeak"].into_iter().find_map(crate::later::program).ok_or("Install speech-dispatcher or espeak on your laptop to let it speak")?;
    let wait: &[&str] = if speaker.ends_with("spd-say") { &["--wait"] } else { &[] };
    run(speaker, &[wait, &["--", text]].concat(), 60).map(drop)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn outputs_and_streams_are_read() {
        let sink = json!({ "name": "bluez_output.1", "mute": false, "volume": { "front-left": { "value_percent": "40%" }, "front-right": { "value_percent": "52%" } }, "properties": { "device.bus": "bluetooth", "device.description": "Buds" } });
        let w = way(&sink, false, true).unwrap();
        assert_eq!((w.name.as_str(), w.how, w.level, w.icon), ("Buds", "Bluetooth", Some(52), looks("Buds", "Bluetooth", false)));
        assert!(way(&json!({ "name": "x.monitor" }), true, false).is_none());
        let stream = |binary: &str, source: u64, corked: bool| json!({ "source": source, "corked": corked, "properties": { "application.process.binary": binary } });
        let all = json!({ "sources": [{ "index": 1, "name": "mic" }, { "index": 2, "name": "out.monitor" }], "hears": [stream("firefox-bin", 1, false), stream("levels", 2, false), stream("zoom", 1, true)] });
        assert_eq!(streams(&all, "hears"), ["firefox"]);
    }
}
