//! Claude Code and Codex can ask here before they go on, so that somebody answers on a phone or tablet.
//! Both are told so in their own settings, once the person switches it on. What they ask is shown and then forgotten.
use crate::hub::Hub;
use crate::settings::{self, folder};
use crate::tools::home;
use serde_json::{Map, Value, json};
use std::collections::HashMap;
use std::fs;
use std::path::Path;
use std::sync::atomic::{AtomicU64, Ordering::Relaxed};
use std::sync::{Arc, Condvar, LazyLock, Mutex, MutexGuard};
use std::time::{Duration, Instant, SystemTime};

/// One question that somebody is waiting with, and the answer once there is one.
struct Wait {
    n: u64,
    /// what the device shows
    shown: Value,
    /// "allow", "ask" or "done"
    kind: &'static str,
    /// what the program wanted to do, in its own words
    input: Value,
    answer: Option<Value>,
}

static WAITS: Mutex<Vec<Wait>> = Mutex::new(Vec::new());
static ANSWERED: Condvar = Condvar::new();
const HOLD: u64 = 590; // the programs give up after 600

fn waits() -> MutexGuard<'static, Vec<Wait>> {
    WAITS.lock().unwrap_or_else(|broken| broken.into_inner())
}

/// The words of `text`, but not more of them than a small screen shows. The end matters most when somebody has finished speaking.
fn some(text: &str, most: usize, end: bool) -> String {
    let count = text.chars().count();
    if count <= most {
        return text.into();
    }
    if end { format!("…{}", text.chars().skip(count - most).collect::<String>()) } else { format!("{}…", text.chars().take(most).collect::<String>()) }
}

/// What a tool is about to do, in one text: its command, its file, or everything it was given.
fn about(input: &Value) -> String {
    let word = ["command", "file_path", "path", "url", "plan", "query", "pattern"].iter().find_map(|k| input[*k].as_str());
    some(&word.map_or_else(|| if input.is_null() { String::new() } else { input.to_string() }, str::to_string), 1500, false)
}

/// A program asks. This returns when somebody answered, when it stopped waiting (`gone`), or at once if no device could answer. `{}` lets it go on as always.
pub fn heard(hub: &Arc<Hub>, who: &str, body: &Value, gone: impl Fn() -> bool) -> Value {
    let word = |key: &str| body[key].as_str().unwrap_or_default();
    let (tool, input) = (word("tool_name"), &body["tool_input"]);
    let own = |key: &str| hub.read().settings.accounts.get("agents").and_then(|a| a.get(key)).cloned().unwrap_or_default();
    // it can't be answered at the computer while it waits for a device, so that must not take long
    let hold = own("wait").as_u64().unwrap_or(60).clamp(5, HOLD);
    let (kind, words) = match word("hook_event_name") {
        "PermissionRequest" if !["AskUserQuestion", "ExitPlanMode"].contains(&tool) => ("allow", about(input)),
        "PreToolUse" if tool == "AskUserQuestion" => ("ask", String::new()),
        // while something of it still runs, it has not finished
        "Stop" if own("reply") == true && body["background_tasks"].as_array().is_none_or(Vec::is_empty) => ("done", some(word("last_assistant_message"), 1500, true)),
        _ => return json!({}),
    };
    let devices = hub.having("asks");
    if devices.is_empty() || own("on") != true {
        return json!({});
    }
    static NEXT: AtomicU64 = AtomicU64::new(1);
    let n = NEXT.fetch_add(1, Relaxed);
    let place = word("cwd").rsplit('/').next().unwrap_or_default();
    let now = SystemTime::now().duration_since(SystemTime::UNIX_EPOCH).map_or(0, |d| d.as_secs());
    let shown = json!({ "n": n, "who": who, "session": word("session_id"), "folder": place, "kind": kind, "tool": tool, "words": words, "note": input["description"], "questions": if kind == "ask" { input["questions"].clone() } else { Value::Null }, "at": now, "until": now + hold });
    waits().push(Wait { n, shown, kind, input: input.clone(), answer: None });
    hub.hurry();
    let say = match kind { "allow" => "wants to do something", "ask" => "has a question", _ => "has finished" };
    for (key, tile) in devices {
        if tile.options.get("tell") != Some(&json!(false)) {
            hub.whisper(&key, &json!({ "note": { "text": format!("{who} {say}{}", if place.is_empty() { String::new() } else { format!(" ({place})") }), "ring": true } }));
        }
    }
    let end = Instant::now() + Duration::from_secs(hold);
    let mut all = waits();
    let answer = loop {
        if let Some(answer) = all.iter_mut().find(|w| w.n == n).and_then(|w| w.answer.take()) {
            break answer;
        }
        if Instant::now() > end || gone() {
            break json!({}); // it asks where it always does
        }
        all = ANSWERED.wait_timeout(all, Duration::from_millis(400)).unwrap_or_else(|broken| broken.into_inner()).0;
    };
    all.retain(|w| w.n != n);
    drop(all);
    hub.hurry();
    answer
}

/// What the tile shows, the oldest question first.
pub fn waiting(hub: &Hub) -> Value {
    if hub.read().settings.accounts.get("agents").and_then(|a| a.get("on")) != Some(&json!(true)) {
        return json!({ "problem": "Switch this on in the settings, under Connections" });
    }
    json!({ "list": waits().iter().filter(|w| w.answer.is_none()).map(|w| w.shown.clone()).collect::<Vec<_>>() })
}

/// The sessions that wait for the person at the moment.
pub fn asking() -> Vec<String> {
    waits().iter().filter(|w| w.kind != "done").filter_map(|w| w.shown["session"].as_str().map(str::to_string)).collect()
}

/// Somebody answered on a device: `{n, allow, say}`, `{n, answers}` or `{n, say}`. `{n, skip}` leaves it to the computer.
pub fn answer(value: &Value) -> Result<(), String> {
    let mut all = waits();
    let wait = all.iter_mut().find(|w| Some(w.n) == value["n"].as_u64() && w.answer.is_none()).ok_or("It no longer waits for an answer")?;
    let say = value["say"].as_str().map(str::trim).filter(|s| !s.is_empty() && s.len() <= 8000);
    wait.answer = Some(match wait.kind {
        _ if value["skip"] == true => json!({}),
        "allow" => {
            let decision = match value["allow"].as_bool().ok_or("")? {
                true => json!({ "behavior": "allow" }),
                false => json!({ "behavior": "deny", "message": say.unwrap_or("The person said no to this.") }),
            };
            json!({ "hookSpecificOutput": { "hookEventName": "PermissionRequest", "decision": decision } })
        }
        "ask" => {
            let answers = value["answers"].as_object().filter(|a| wait.input["questions"].as_array().is_some_and(|q| q.iter().all(|q| q["question"].as_str().is_some_and(|q| a.get(q).is_some_and(Value::is_string)))));
            let mut input = wait.input.clone();
            input["answers"] = json!(answers.ok_or("Answer every question first")?);
            json!({ "hookSpecificOutput": { "hookEventName": "PreToolUse", "permissionDecision": "allow", "updatedInput": input } })
        }
        _ => say.map_or(json!({}), |say| json!({ "decision": "block", "reason": say })),
    });
    ANSWERED.notify_all();
    Ok(())
}

// ---- how much of a plan is used up
/// By program: when it said so, and its limits as `{window, used, resets}`, in seconds and percent.
static LIMITS: LazyLock<Mutex<HashMap<String, (u64, Vec<Value>)>>> = LazyLock::new(Default::default);

pub fn set_limits(who: &str, at: u64, limits: Vec<Value>) {
    let mut all = LIMITS.lock().unwrap_or_else(|b| b.into_inner());
    if !limits.is_empty() && all.get(who).is_none_or(|(before, _)| at >= *before) {
        all.insert(who.into(), (at, limits));
    }
}

pub fn limits() -> Value {
    let all = LIMITS.lock().unwrap_or_else(|b| b.into_inner());
    let mut list: Vec<Value> = all.iter().flat_map(|(who, (at, limits))| limits.iter().map(move |l| json!({ "who": who, "at": at, "window": l["window"], "used": l["used"], "resets": l["resets"] }))).collect();
    list.sort_by_key(|l| (l["who"].to_string(), l["window"].as_u64()));
    json!({ "list": list })
}

/// Claude Code hands its status line everything it knows. The limits are taken from that, and the answer is what the line then shows.
pub fn status(body: &Value) -> String {
    let now = SystemTime::now().duration_since(SystemTime::UNIX_EPOCH).map_or(0, |d| d.as_secs());
    let one = |key: &str, window: u64| { let l = &body["rate_limits"][key]; Some(json!({ "window": window, "used": l["used_percentage"].as_f64()?, "resets": l["resets_at"].as_u64()? })) };
    let all: Vec<Value> = [one("five_hour", 5 * 3600), one("seven_day", 7 * 86400)].into_iter().flatten().collect();
    let mut words = vec![body["model"]["display_name"].as_str().unwrap_or_default().to_string()];
    words.extend(all.iter().map(|l| format!("{:.0}% of {}", l["used"].as_f64().unwrap_or(0.0), if l["window"] == 18000 { "5 hours" } else { "7 days" })));
    set_limits("Claude Code", now, all);
    words.retain(|w| !w.is_empty());
    words.join(", ")
}

// ---- telling the programs where to ask
/// The files that hold where to ask and with which key. The programs' own settings only name them, so the key is nowhere else.
const CLAUDE: &str = "lapcontrols-claude.curl";
const CODEX: &str = "lapcontrols-codex.curl";
const LINE: &str = "lapcontrols-limits.curl";

fn command(name: &str, otherwise: &str) -> String {
    if cfg!(windows) {
        // whichever of Windows' shells runs it
        let file = folder().join(name).to_string_lossy().replace('\\', "/");
        return format!("curl.exe -K \"{file}\" --data-binary @- || {}", if otherwise == "true" { "exit 0" } else { "echo {}" });
    }
    format!("curl -K '{}' --data-binary @- 2>/dev/null || {otherwise}", folder().join(name).to_string_lossy().replace('\'', r"'\''"))
}

/// Puts our hooks among the others, or takes them out. What belongs to somebody else is not touched.
fn hooks(all: &mut Value, name: &str, wanted: &[(&str, &str, u64)]) {
    if !all["hooks"].is_object() {
        if wanted.is_empty() {
            return;
        }
        all["hooks"] = json!({});
    }
    let Some(events) = all["hooks"].as_object_mut() else { return };
    let ours = |hook: &Value| hook["command"].as_str().is_some_and(|c| c.contains(name));
    events.retain(|_, groups| {
        let Some(list) = groups.as_array_mut() else { return true };
        let before = list.len();
        list.retain_mut(|group| match group["hooks"].as_array_mut() {
            Some(hooks) if hooks.iter().any(ours) => {
                hooks.retain(|h| !ours(h));
                !hooks.is_empty()
            }
            _ => true,
        });
        before == list.len() || !list.is_empty()
    });
    for (event, matcher, seconds) in wanted {
        let mut group = json!({ "hooks": [{ "type": "command", "command": command(name, "echo '{}'"), "timeout": seconds }] });
        if !matcher.is_empty() {
            group = json!({ "matcher": matcher, "hooks": group["hooks"] });
        }
        match events.entry(*event).or_insert(json!([])).as_array_mut() {
            Some(list) => list.push(group),
            None => continue,
        }
    }
    if events.is_empty() {
        all.as_object_mut().map(|a| a.shift_remove("hooks"));
    }
}

/// Changes a settings file of another program: its order and everything else in it stay, and the first time a copy of it is kept beside it.
fn edit(file: &Path, change: impl FnOnce(&mut Value)) -> Result<(), String> {
    let name = file.display();
    let real = fs::canonicalize(file).unwrap_or(file.to_path_buf()); // it may only point to another file
    let text = match fs::read_to_string(&real) {
        Ok(text) => text,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => String::new(),
        Err(e) => return Err(format!("{name} can’t be read: {e}")),
    };
    let before: Value = if text.trim().is_empty() { json!({}) } else { serde_json::from_str(&text).ok().filter(Value::is_object).ok_or(format!("{name} has a mistake in it, so it was left as it is"))? };
    let mut now = before.clone();
    change(&mut now);
    if now == before {
        return Ok(());
    }
    let (new, kept) = (real.with_extension("json.new"), real.with_extension("json.before-lapcontrols"));
    let save = || {
        if !text.is_empty() {
            if !kept.exists() {
                fs::copy(&real, &kept)?;
            }
            fs::copy(&real, &new)?; // the new file belongs to the same people as the old one
        }
        fs::write(&new, serde_json::to_string_pretty(&now)? + "\n")?;
        fs::rename(&new, &real)
    };
    save().map_err(|e: std::io::Error| format!("{name} can’t be changed: {e}"))
}

fn apply(home: &Path, about: &Map<String, Value>, port: u64) -> Result<String, String> {
    let on = |key: &str| about.get(key) == Some(&json!(true));
    let key = about.get("key").and_then(Value::as_str).unwrap_or_default();
    let (ask, limits) = (on("on") && key.len() >= 16, on("limits") && key.len() >= 16);
    for (name, path, wanted) in [(CLAUDE, "agent?who=Claude%20Code", ask), (CODEX, "agent?who=Codex", ask), (LINE, "limits", limits)] {
        if wanted {
            settings::write(name, format!("silent\nfail\nmax-time = 600\nconnect-timeout = 2\nheader = \"Authorization: Bearer {key}\"\nurl = \"http://127.0.0.1:{port}/{path}\"\n").as_bytes()).map_err(|e| e.to_string())?;
        } else {
            settings::remove(name);
        }
    }
    let mut events = if ask { vec![("PermissionRequest", "", 600), ("PreToolUse", "AskUserQuestion", 600)] } else { vec![] };
    if ask && on("reply") {
        events.push(("Stop", "", 600));
    }
    let mut own_line = false;
    let line = command(LINE, "true");
    if home.join(".claude").is_dir() {
        edit(&home.join(".claude/settings.json"), |s| {
            hooks(s, CLAUDE, &events);
            let mine = s["statusLine"]["command"].as_str().is_some_and(|c| c.contains(LINE));
            own_line = limits && !mine && s["statusLine"].is_object();
            if limits && !own_line {
                s["statusLine"] = json!({ "type": "command", "command": line });
            } else if !limits && mine {
                s.as_object_mut().map(|s| s.shift_remove("statusLine"));
            }
            if s["statusLine"].is_null() {
                s.as_object_mut().map(|s| s.shift_remove("statusLine")); // looking at it made it
            }
        })?;
    }
    if home.join(".codex").is_dir() {
        let mut none = false;
        edit(&home.join(".codex/hooks.json"), |s| {
            hooks(s, CODEX, &events.iter().filter(|(e, ..)| *e != "PreToolUse").copied().collect::<Vec<_>>());
            none = s.as_object().is_some_and(Map::is_empty);
        })?;
        if none {
            let _ = fs::remove_file(home.join(".codex/hooks.json")); // there was nothing in it but ours
        }
    }
    Ok(if own_line { format!("You have a status line of your own, so it stays. To see Claude’s limits, let it also send what it reads to: {line}") } else { "on".into() })
}

/// Makes the programs' settings match ours. Only called when the person saved something about it.
pub fn hook_up(hub: &Hub) {
    let (about, port) = { let s = &hub.read().settings; (s.accounts.get("agents").cloned().unwrap_or_default(), s.accounts.get("hooks").and_then(|h| h.get("port")).and_then(Value::as_u64).unwrap_or(crate::hooks::PORT)) };
    let done = apply(&home(), &about, port);
    let any = ["on", "limits"].iter().any(|k| about.get(*k) == Some(&json!(true)));
    hub.link("agents", &done.map_or_else(|why| why, |words| if any { words } else { String::new() }));
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn hooks_come_and_go_and_everything_else_stays() {
        let home = std::env::temp_dir().join(format!("lapcontrols-cargo-test-asks-{}", std::process::id()));
        fs::create_dir_all(home.join(".claude")).unwrap();
        fs::create_dir_all(home.join(".codex")).unwrap();
        unsafe { std::env::set_var("LAPCONTROLS_HOME", std::env::temp_dir().join(format!("lapcontrols-cargo-test-{}", std::process::id()))) };
        let (file, codex) = (home.join(".claude/settings.json"), home.join(".codex/hooks.json"));
        let first = "{\n  \"model\": \"opus\",\n  \"hooks\": {\n    \"Stop\": [\n      {\n        \"hooks\": [\n          {\n            \"type\": \"command\",\n            \"command\": \"say done\"\n          }\n        ]\n      }\n    ]\n  },\n  \"env\": {\n    \"A\": \"1\"\n  }\n}\n";
        fs::write(&file, first).unwrap();
        let about = |more: Value| { let mut a = json!({ "key": "k".repeat(32) }); a.as_object_mut().unwrap().extend(more.as_object().unwrap().clone()); a.as_object().unwrap().clone() };
        let read = |f: &Path| serde_json::from_str::<Value>(&fs::read_to_string(f).unwrap()).unwrap();
        for _ in 0..2 {
            assert_eq!(apply(&home, &about(json!({ "on": true, "reply": true, "limits": true })), 8799).unwrap(), "on");
        }
        let now = read(&file);
        assert_eq!(now.as_object().unwrap().keys().collect::<Vec<_>>(), ["model", "hooks", "env", "statusLine"]);
        assert_eq!((now["hooks"]["Stop"].as_array().unwrap().len(), now["hooks"]["PermissionRequest"].as_array().unwrap().len(), &now["hooks"]["PreToolUse"][0]["matcher"]), (2, 1, &json!("AskUserQuestion")));
        assert!(!now.to_string().contains("kkkk"), "the key stays with us");
        assert!(read(&codex)["hooks"]["PreToolUse"].is_null() && read(&codex)["hooks"]["Stop"].is_array());
        apply(&home, &about(json!({})), 8799).unwrap();
        assert_eq!(fs::read_to_string(&file).unwrap(), first);
        assert!(!codex.exists());
        fs::write(&file, r#"{"statusLine":{"type":"command","command":"mine"}}"#).unwrap();
        assert!(apply(&home, &about(json!({ "limits": true })), 8799).unwrap().contains("of your own"));
        assert_eq!(read(&file)["statusLine"]["command"], "mine");
        fs::write(&file, "{ broken").unwrap();
        assert!(apply(&home, &about(json!({ "on": true })), 8799).is_err());
        assert_eq!(fs::read_to_string(&file).unwrap(), "{ broken");
        fs::remove_dir_all(home).unwrap();
    }

    #[test]
    fn a_device_answers_for_the_person() {
        let hub = Hub::new(Default::default(), || {});
        let allow = json!({ "hook_event_name": "PermissionRequest", "session_id": "s", "cwd": "/a/shop", "tool_name": "Bash", "tool_input": { "command": "rm -r old" } });
        assert_eq!(heard(&hub, "Claude Code", &allow, || false), json!({}), "nobody could answer, so it asks where it always does");
        hub.change(&[], |s| {
            s.settings = settings::Settings::parse(r#"{"pages":[{"tiles":[{"id":"a","kind":"asks"}]}],"accounts":{"agents":{"on":true,"reply":true}}}"#).unwrap();
            s.devices.insert("d".into(), crate::hub::Device { name: "Pad".into(), state: "", key: "secret".into(), back: None, facts: Value::Null });
        });
        let _panel = hub.join("secret", None, false).unwrap();
        let ask = |body: Value, reply: Value| {
            let asking = hub.clone();
            let asked = std::thread::spawn(move || heard(&asking, "Claude Code", &body, || false));
            let shown = loop { if let Some(one) = waiting(&hub)["list"].get(0) { break one.clone() } std::thread::sleep(Duration::from_millis(5)) };
            let mut reply = reply;
            reply["n"] = shown["n"].clone();
            let done = answer(&reply);
            if done.is_err() { answer(&json!({ "n": shown["n"], "allow": false, "answers": { "Which?": "A" } })).unwrap() }
            (shown, done.is_ok(), asked.join().unwrap())
        };
        let (shown, _, got) = ask(allow.clone(), json!({ "allow": true }));
        assert_eq!((&shown["words"], &shown["folder"], &got["hookSpecificOutput"]["decision"]), (&json!("rm -r old"), &json!("shop"), &json!({ "behavior": "allow" })));
        assert_eq!(ask(allow.clone(), json!({ "allow": false, "say": "Keep it" })).2["hookSpecificOutput"]["decision"], json!({ "behavior": "deny", "message": "Keep it" }));
        assert!(!ask(allow.clone(), json!({ "allow": "yes" })).1, "only a clear yes is one");
        assert_eq!(ask(allow.clone(), json!({ "skip": true })).2, json!({}));
        let question = json!({ "hook_event_name": "PreToolUse", "tool_name": "AskUserQuestion", "tool_input": { "questions": [{ "question": "Which?", "options": [{ "label": "A" }] }] } });
        assert!(!ask(question.clone(), json!({ "answers": {} })).1);
        let got = ask(question, json!({ "answers": { "Which?": "A" } })).2;
        assert_eq!((&got["hookSpecificOutput"]["updatedInput"]["answers"], &got["hookSpecificOutput"]["updatedInput"]["questions"][0]["question"]), (&json!({ "Which?": "A" }), &json!("Which?")));
        let stop = json!({ "hook_event_name": "Stop", "last_assistant_message": "Done." });
        assert_eq!(ask(stop.clone(), json!({ "say": "Now the tests" })).2, json!({ "decision": "block", "reason": "Now the tests" }));
        assert_eq!(ask(stop, json!({})).2, json!({}));
        assert_eq!(heard(&hub, "Claude Code", &allow, || true), json!({}), "it was answered at the computer");
        assert!(waiting(&hub)["list"].as_array().unwrap().is_empty() && answer(&json!({ "n": 1, "allow": true })).is_err());
    }

    #[test]
    fn limits_are_taken_from_the_status_line() {
        let line = status(&json!({ "model": { "display_name": "Opus" }, "rate_limits": { "five_hour": { "used_percentage": 41.6, "resets_at": 1800000000 } } }));
        assert_eq!(line, "Opus, 42% of 5 hours");
        assert_eq!(limits()["list"][0]["used"], 41.6);
        assert_eq!(status(&json!({})), "");
        assert_eq!(limits()["list"].as_array().unwrap().iter().filter(|l| l["who"] == "Claude Code").count(), 1, "a line that says nothing about them changes nothing");
    }
}
