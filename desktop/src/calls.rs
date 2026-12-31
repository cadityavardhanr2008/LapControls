//! Calls: who rings, who talks, and the buttons of the program that does it.
//! Only its buttons are read, never who calls or what is said.
use crate::hub::Hub;
use crate::os;
use serde_json::{Value, json};
use std::sync::{Arc, Mutex};
use std::time::Instant;

struct Program {
    /// how its identifiers begin, for its helpers too. The first one is the program itself
    ids: &'static [&'static str],
    name: &'static str,
    /// a browser: it also plays and listens without any call, and it never rings
    web: bool,
    /// its own shortcuts, for when no button is found
    camera: &'static str,
    end: &'static str,
}

const fn program(name: &'static str, ids: &'static [&'static str], camera: &'static str, end: &'static str) -> Program {
    Program { ids, name, web: false, camera, end }
}
const fn browser(name: &'static str, ids: &'static [&'static str]) -> Program {
    Program { ids, name, web: true, camera: "cmd+KeyE", end: "" } // the one of Google Meet
}

/// Zoom has other keys on a Mac.
const ZOOM: (&str, &str) = if cfg!(target_os = "macos") { ("cmd+shift+KeyV", "cmd+KeyW") } else { ("alt+KeyV", "alt+KeyQ") };

/// Macs know them by their bundles, Linux by the files or packages of their apps, Windows by their programs.
const PROGRAMS: &[Program] = &[
    program("FaceTime", &["com.apple.FaceTime", "com.apple.mobilephone", "com.apple.TelephonyUtilities", "com.apple.avconferenced"], "", ""),
    program("Zoom", &["us.zoom.xos", "us.zoom", "Zoom", "us.zoom.Zoom"], ZOOM.0, ZOOM.1),
    program("Teams", &["com.microsoft.teams2", "com.microsoft.teams", "ms-teams", "teams", "teams-for-linux", "com.github.IsmaelMartinez.teams_for_linux"], "cmd+shift+KeyO", "cmd+shift+KeyH"),
    program("WhatsApp", &["net.whatsapp.WhatsApp", "WhatsApp"], "", ""),
    program("Discord", &["com.hnc.Discord", "Discord", "com.discordapp.Discord"], "", ""),
    program("Slack", &["com.tinyspeck.slackmacgap", "Slack", "com.slack.Slack"], "", ""),
    program("Webex", &["Cisco-Systems.Spark", "com.cisco.webexmeetingsapp", "com.webex", "Webex", "CiscoCollabHost"], "", ""),
    program("Telegram", &["ru.keepcoder.Telegram", "org.telegram.desktop", "Telegram", "telegram-desktop"], "", ""),
    program("Signal", &["org.whispersystems.signal-desktop", "Signal", "signal-desktop", "org.signal.Signal"], "", ""),
    program("Skype", &["com.skype.skype", "Skype", "skypeforlinux", "com.skype.Client"], "", ""),
    program("Viber", &["com.viber.osx", "Viber", "com.viber.Viber"], "", ""),
    browser("Chrome", &["com.google.Chrome", "chrome", "google-chrome", "chromium", "chromium-browser", "org.chromium.Chromium"]),
    browser("Safari", &["com.apple.Safari", "com.apple.WebKit"]),
    browser("Firefox", &["org.mozilla.firefox", "firefox"]),
    browser("Edge", &["com.microsoft.edgemac", "msedge", "microsoft-edge", "com.microsoft.Edge"]),
    browser("Brave", &["com.brave.Browser", "brave", "brave-browser"]),
    browser("Arc", &["company.thebrowser.Browser", "Arc"]),
];

// shortcut: English only, until the panel itself speaks other languages
const ANSWER: &[&str] = &["accept", "answer", "accept call", "answer call", "accept with audio", "accept with video", "accept audio call", "accept video call", "join call"];
const DECLINE: &[&str] = &["decline", "reject", "ignore", "decline call", "reject call", "decline audio call", "decline video call"];
const END: &[&str] = &["end", "leave", "hang up", "end call", "leave call", "leave meeting", "disconnect", "leave huddle", "leave huddle for me"];
const CAMERA: &[&str] = &["camera", "turn off camera", "turn on camera", "turn camera off", "turn camera on", "stop video", "start video", "stop camera", "start camera", "mute camera", "unmute camera", "turn off video", "turn on video", "turn off my video", "turn on my video"];

#[derive(Clone, Copy, PartialEq)]
enum Is {
    Rings,
    Talks,
}

struct Call {
    who: &'static Program,
    is: Is,
    since: Instant,
}

static NOW: Mutex<Option<Call>> = Mutex::new(None);

fn now() -> std::sync::MutexGuard<'static, Option<Call>> {
    NOW.lock().unwrap_or_else(|broken| broken.into_inner())
}

fn who(bundle: &str) -> Option<&'static Program> {
    PROGRAMS.iter().find(|p| p.ids.iter().any(|id| bundle.split_at_checked(id.len()).is_some_and(|(start, rest)| start.eq_ignore_ascii_case(id) && (rest.is_empty() || rest.starts_with('.')))))
}

/// Somebody who listens talks. Somebody who only plays may be ringing, and `rings` finds out.
fn find(sounds: &[os::Sounding], rings: impl Fn(&'static Program) -> bool) -> Option<(&'static Program, Is)> {
    let talks = sounds.iter().filter(|s| s.hears).find_map(|s| who(&s.bundle));
    talks.map(|p| (p, Is::Talks)).or_else(|| sounds.iter().filter(|s| s.plays).filter_map(|s| who(&s.bundle)).find(|p| !p.web && rings(p)).map(|p| (p, Is::Rings)))
}

/// Presses a button of the program, or of the banner macOS shows for it. With `press` off it only says whether it is there.
fn button(who: &Program, words: &[&str], press: bool) -> bool {
    who.ids.iter().copied().chain([os::BANNERS]).any(|id| os::button(id, words, press))
}

pub fn holds(what: &str) -> bool {
    now().as_ref().is_some_and(|c| what == "call" || c.is == Is::Rings)
}

/// Looks once a second, but only where somebody wants to know: a tile, a page that opens by itself, or a rule.
pub fn look(hub: &Arc<Hub>) {
    let pages = opening(hub);
    let rules = || hub.read().settings.rules.iter().any(|r| { let r = r.to_string(); r.contains(r#""is":"call""#) || r.contains(r#""is":"rings""#) });
    if pages.is_empty() && hub.having("call").is_empty() && !rules() {
        *now() = None;
        return;
    }
    let found = find(&os::sounding(), |p| (cfg!(not(target_os = "macos")) || os::can_press()) && button(p, ANSWER, false));
    let before = now().as_ref().map(|c| (c.is, std::ptr::from_ref(c.who)));
    if before == found.map(|(who, is)| (is, std::ptr::from_ref(who))) {
        return;
    }
    *now() = found.map(|(who, is)| Call { who, is, since: Instant::now() });
    static OPENED: Mutex<Vec<String>> = Mutex::new(vec![]);
    let mut opened = OPENED.lock().unwrap_or_else(|broken| broken.into_inner());
    match found {
        Some((_, is)) => for (key, page, only_ringing) in pages {
            if !opened.contains(&key) && (is == Is::Rings || !only_ringing) {
                hub.whisper(&key, &json!({ "page": page, "call": true }));
                opened.push(key);
            }
        },
        None => opened.drain(..).for_each(|key| hub.whisper(&key, &json!({ "page": ":back", "call": false }))),
    }
    hub.hurry();
}

/// The connected devices with a page that opens for calls: which page, and whether only one that rings opens it.
fn opening(hub: &Hub) -> Vec<(String, usize, bool)> {
    let of = |pages: Vec<&crate::settings::Page>| pages.iter().enumerate().find_map(|(n, p)| p.for_calls().map(|how| (n, how == "ring")));
    let all: Vec<_> = {
        let state = hub.read();
        state.devices.iter().filter(|(_, d)| !d.key.is_empty()).filter_map(|(id, d)| of(state.settings.pages(id)).map(|(n, ring)| (d.key.clone(), n, ring))).collect()
    };
    all.into_iter().filter(|(key, ..)| hub.has(key)).collect()
}

pub fn reading() -> Value {
    let call = now();
    let (is, app, since) = call.as_ref().map_or(("", "", 0), |c| (if c.is == Is::Rings { "rings" } else { "talks" }, c.who.name, c.since.elapsed().as_secs()));
    json!({ "is": is, "app": app, "for": since, "mic": os::mic_off().map(|off| !off), "camera": os::camera_on(), "may": os::can_press() })
}

/// Answers, declines, hangs up, or switches the camera.
pub fn wish(what: &str) -> Result<(), String> {
    let who = now().as_ref().map(|c| c.who).ok_or("There is no call right now")?;
    if cfg!(target_os = "macos") { os::may_press()? } // elsewhere only keys need it
    let (words, keys) = match what {
        "answer" => (ANSWER, ""),
        "decline" => (DECLINE, ""),
        "end" => (END, who.end),
        "camera" => (CAMERA, who.camera),
        _ => return Err(String::new()),
    };
    if button(who, words, true) {
        return Ok(());
    }
    let place = who.ids.iter().find_map(|id| os::place_of(id)).filter(|_| !keys.is_empty());
    let Some(place) = place else { return Err(format!("{} shows no button for this. Use it on the Mac", who.name)) };
    os::may_press()?;
    os::press_in(&place, keys)?;
    if what == "end" {
        std::thread::sleep(std::time::Duration::from_millis(500));
        button(who, &["leave meeting", "leave", "leave call"], true); // some ask once more
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_call_is_told_from_other_sounds() {
        let s = |bundle: &str, plays, hears| os::Sounding { bundle: bundle.into(), plays, hears };
        let name = |sounds: &[os::Sounding], rings: bool| find(sounds, |_| rings).map(|(p, is)| (p.name, is == Is::Rings));
        assert_eq!(name(&[s("com.spotify.client", true, false), s("com.google.Chrome.helper", true, false)], true), None); // music and a video
        assert_eq!(name(&[s("net.whatsapp.WhatsApp", true, false)], true), Some(("WhatsApp", true)));
        assert_eq!(name(&[s("net.whatsapp.WhatsApp", true, false)], false), None); // a voice message
        assert_eq!(name(&[s("com.google.Chrome.helper", true, true)], false), Some(("Chrome", false)));
        assert_eq!(name(&[s("us.zoom.xos", true, true)], true), Some(("Zoom", false)));
        assert_eq!(name(&[s("com.apple.VoiceMemos", false, true), s("us.zoomer", true, true)], true), None);
    }
}
