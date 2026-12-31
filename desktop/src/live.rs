//! Values that come from outside, by name: "hook:solar", "mqtt:home/door", "home:light.desk". Tiles, keys and rules read them here.
use crate::hub::Hub;
use crate::settings::{self, Tile};
use serde_json::{Map, Value, json};
use std::collections::{BTreeSet, HashMap, VecDeque};
use std::sync::atomic::{AtomicBool, Ordering::SeqCst};
use std::sync::{LazyLock, Mutex, MutexGuard};
use std::time::{Duration, SystemTime, UNIX_EPOCH};

const MOST: usize = 300;
const PAST: usize = 120;

#[derive(Default)]
struct Live {
    value: Value,
    /// seconds since 1970, so that a value from before a restart still knows its age
    at: u64,
    until: Option<u64>,
    count: u64,
    /// what a chart shows, for each part of the value that somebody uses
    past: HashMap<String, VecDeque<f64>>,
}

#[derive(Default)]
struct All {
    values: HashMap<String, Live>,
    used: BTreeSet<(String, String)>,
}

fn all() -> MutexGuard<'static, All> {
    static ALL: LazyLock<Mutex<All>> = LazyLock::new(|| {
        let mut all = All::default();
        for (name, kept) in settings::load::<Map<String, Value>>("values.json").unwrap_or_default() {
            all.values.insert(name, Live { value: kept["value"].clone(), at: kept["at"].as_u64().unwrap_or_default(), until: kept["until"].as_u64(), ..Live::default() });
        }
        Mutex::new(all)
    });
    ALL.lock().unwrap_or_else(|broken| broken.into_inner())
}

fn now() -> u64 {
    SystemTime::now().duration_since(UNIX_EPOCH).map_or(0, |d| d.as_secs())
}

/// The part of a value that `field` names, such as "battery.level". Without one: what the value says in a word or number.
/// What Home Assistant calls attributes can be named directly. Numbers written as text are numbers.
pub fn plain(value: &Value, field: &str) -> Value {
    let dig = |from: &Value| field.split('.').try_fold(from, |at, part| if at.is_array() { at.get(part.parse::<usize>().ok()?) } else { at.get(part) }).cloned();
    let got = match value {
        _ if !field.is_empty() => dig(value).or_else(|| dig(&value["attributes"])).unwrap_or_default(),
        Value::Object(all) => ["value", "state"].iter().find_map(|k| all.get(*k)).cloned().unwrap_or_default(),
        _ => value.clone(),
    };
    match got.as_str().and_then(|s| s.trim().parse::<f64>().ok()).filter(|n| n.is_finite()) {
        Some(n) => json!(n),
        None => got,
    }
}

/// A number, text or yes and no, as people write it.
pub fn say(value: &Value) -> String {
    match value {
        Value::Null => String::new(),
        Value::String(s) => s.clone(),
        Value::Number(n) => n.as_f64().map_or(n.to_string(), |n| format!("{}", (n * 100.0).round() / 100.0)),
        other => other.to_string(),
    }
}

/// Is this what switches, doors and sensors say when they are on?
pub fn is_on(value: &Value) -> bool {
    match value {
        Value::Bool(on) => *on,
        Value::Number(n) => n.as_f64() != Some(0.0),
        Value::String(s) => ["on", "true", "yes", "open", "opening", "unlocked", "home", "playing", "heat", "cool", "auto", "heat_cool", "cleaning", "active", "detected"].contains(&s.to_lowercase().as_str()),
        _ => false,
    }
}

/// Something arrived. `lasts` seconds later it is forgotten, if that is given. What is not `new` is a value, but nothing that has just happened.
pub fn set(hub: &Hub, name: &str, value: Value, lasts: Option<u64>, new: bool) -> Result<(), &'static str> {
    let mut all = all();
    if !all.values.contains_key(name) && all.values.len() >= MOST {
        return Err("There are too many values already");
    }
    let fields: Vec<String> = all.used.iter().filter(|(n, _)| n == name).map(|(_, field)| field.clone()).collect();
    let live = all.values.entry(name.into()).or_default();
    for field in &fields {
        if let Some(n) = plain(&value, field).as_f64() {
            let past = live.past.entry(field.clone()).or_default();
            past.push_back(n);
            past.drain(..past.len().saturating_sub(PAST));
        }
    }
    (live.value, live.at, live.until, live.count) = (value, now(), lasts.map(|s| now() + s), live.count + u64::from(new));
    drop(all);
    if name.starts_with("hook:") {
        keep();
    }
    if !fields.is_empty() && !name.starts_with("mac:") {
        hub.hurry();
    }
    Ok(())
}

pub fn forget(hub: &Hub, name: &str) {
    all().values.remove(name);
    keep();
    hub.hurry();
}

/// Everything from one place is out of date, because the connection is gone.
pub fn forget_all(from: &str) {
    all().values.retain(|name, _| !name.starts_with(from));
}

/// Webhooks come once and are not sent again, so they survive a restart. Written a moment later, and once for many.
fn keep() {
    static SOON: AtomicBool = AtomicBool::new(false);
    if SOON.swap(true, SeqCst) {
        return;
    }
    std::thread::spawn(|| {
        std::thread::sleep(Duration::from_secs(3));
        SOON.store(false, SeqCst);
        let kept: Map<_, _> = all().values.iter().filter(|(n, _)| n.starts_with("hook:")).map(|(n, l)| (n.clone(), json!({ "value": l.value, "at": l.at, "until": l.until }))).collect();
        if let Err(e) = settings::save("values.json", &kept) {
            eprintln!("could not save the values of webhooks: {e}");
        }
    });
}

pub fn get(name: &str) -> Option<Value> {
    all().values.get(name).filter(|l| l.until.is_none_or(|t| t > now())).map(|l| l.value.clone())
}

/// How often something has arrived under this name since the program started.
pub fn count(name: &str) -> u64 {
    all().values.get(name).map_or(0, |l| l.count)
}

/// The names of everything that came from one place.
pub fn names(from: &str) -> Vec<String> {
    let mut names: Vec<_> = all().values.keys().filter_map(|n| n.strip_prefix(from)).map(str::to_string).collect();
    names.sort();
    names
}

/// What the tiles, keys and rules need from one place, "mqtt:" for example.
pub fn used(from: &str) -> BTreeSet<String> {
    all().used.iter().filter_map(|(name, _)| name.strip_prefix(from)).map(str::to_string).collect()
}

/// Looks through everything that is set for the names it uses. True if they changed.
pub fn look_through(hub: &Hub) -> bool {
    let mut used = BTreeSet::new();
    {
        let state = hub.read();
        state.tiles().for_each(|t| [&t.options, &t.secret].into_iter().for_each(|part| part.values().for_each(|v| find(v, &mut used))));
        state.tiles().for_each(|t| refers(&t.options, &mut used));
        [Some(&state.settings), state.draft.as_ref()].into_iter().flatten().flat_map(|s| &s.rules).for_each(|r| find(r, &mut used));
    }
    let mut all = all();
    let changed = all.used != used;
    all.used = used;
    changed
}

fn find(value: &Value, used: &mut BTreeSet<(String, String)>) {
    match value {
        Value::Array(list) => list.iter().for_each(|v| find(v, used)),
        Value::Object(all) => {
            refers(all, used);
            all.values().for_each(|v| find(v, used));
        }
        Value::String(text) => drop(words_with(text, |name, field| {
            used.insert((name.into(), field.into()));
            None
        })),
        _ => {}
    }
}

fn refers(all: &Map<String, Value>, used: &mut BTreeSet<(String, String)>) {
    let text = |name: &str| all.get(name).and_then(Value::as_str).unwrap_or_default();
    let mut add = |from: &str, name: &str, field: &str| if !name.is_empty() { used.insert((format!("{from}:{name}"), field.into())); };
    if ["hook", "mqtt", "home", "mac"].contains(&text("from")) {
        add(text("from"), text("name"), text("field"));
    }
    add("home", text("entity"), "");
    if text("is") == "plugged" {
        add("mac", "battery", "");
    }
    if text("do") == "mqtt" {
        add("mqtt", text("state"), text("field"));
    }
}

/// Fills in {hook:name}, {mqtt:topic} and {home:entity}, each also with a part of it: {mqtt:topic|battery}.
pub fn words(text: &str) -> String {
    words_with(text, |name, field| Some(say(&plain(&get(name).unwrap_or_default(), field))))
}

/// The same for a command: only numbers from outside get into it, so that nobody out there can write commands.
pub fn numbers(text: &str) -> String {
    words_with(text, |name, field| plain(&get(name)?, field).as_f64().map(|n| say(&json!(n))))
}

fn words_with(text: &str, mut say: impl FnMut(&str, &str) -> Option<String>) -> String {
    let (mut out, mut rest) = (String::new(), text);
    while let Some(start) = rest.find('{') {
        out += &rest[..start];
        rest = &rest[start..];
        let inside = rest[1..].split(['{', '}', '\n']).next().unwrap_or_default();
        if ["hook:", "mqtt:", "home:"].iter().any(|from| inside.starts_with(from)) && rest[1 + inside.len()..].starts_with('}') {
            let (name, field) = inside.split_once('|').unwrap_or((inside, ""));
            out += &say(name, field).unwrap_or_default();
            rest = &rest[inside.len() + 2..];
        } else {
            out.push('{');
            rest = &rest[1..];
        }
    }
    out + rest
}

/// The tile that shows one value.
pub fn reading(tile: &Tile) -> Option<Value> {
    if tile.kind != "value" {
        return None;
    }
    let option = |name: &str| tile.options.get(name).and_then(Value::as_str).unwrap_or_default();
    let (from, name, field) = (Some(option("from")).filter(|f| !f.is_empty()).unwrap_or("hook"), option("name"), option("field"));
    if name.is_empty() {
        return Some(json!({ "problem": "Choose in the settings what this shows" }));
    }
    let name = format!("{from}:{name}");
    let Some(value) = get(&name) else { return Some(json!({ "problem": "Nothing has arrived yet" })) };
    let all = all();
    let live = all.values.get(&name)?;
    let more = |part: &str| value.get(part).or_else(|| value["attributes"].get(part)).cloned().unwrap_or_default();
    let unit = match more("unit") { Value::Null => more("unit_of_measurement"), unit => unit };
    Some(json!({ "value": plain(&value, field), "on": is_on(&plain(&value, field)), "unit": unit, "top": more("top"), "note": more("note"), "items": more("items"), "at": live.at, "past": live.past.get(field) }))
}

/// Tests that say what is used take turns, as there is only one list of it.
#[cfg(test)]
pub static TURN: Mutex<()> = Mutex::new(());

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parts_of_values_are_found_and_numbers_are_numbers() {
        let light = json!({ "state": "on", "attributes": { "brightness": 128, "rooms": ["a", "b"] } });
        assert_eq!((plain(&light, ""), plain(&light, "brightness"), plain(&light, "rooms.1")), (json!("on"), json!(128), json!("b")));
        assert_eq!((plain(&json!("21.50"), ""), plain(&json!({ "value": 3 }), ""), plain(&json!({ "a": 1 }), "b.c")), (json!(21.5), json!(3), Value::Null));
        assert_eq!((say(&json!(21.499999)), say(&json!(3.0)), say(&json!("NaN"))), ("21.5".into(), "3".into(), "NaN".into()));
        assert!(is_on(&json!("ON")) && !is_on(&json!("off")) && !is_on(&json!(0)) && is_on(&json!(7)));
    }

    #[test]
    fn only_names_are_filled_in() {
        let fill = |t: &str| words_with(t, |name, field| Some(format!("<{name}+{field}>")));
        assert_eq!(fill(r#"{"a": {mqtt:x/y|b.c}, "b": "{hook:n}"} {value} {"#), r#"{"a": <mqtt:x/y+b.c>, "b": "<hook:n+>"} {value} {"#);
        assert_eq!(fill("{hook:open"), "{hook:open");
        assert_eq!(fill("{{hook:é}}"), "{<hook:é+>}");
    }

    #[test]
    fn what_is_used_is_found_everywhere_and_shown() {
        let _turn = TURN.lock();
        let hub = Hub::new(Default::default(), || {});
        let tile = |id: &str, options: Value| json!({ "id": id, "kind": "value", "options": options });
        let settings = json!({ "pages": [{ "tiles": [tile("v", json!({ "from": "mqtt", "name": "test/a", "field": "t" })), tile("w", json!({ "items": [{ "entity": "light.desk" }] })), { "id": "k", "kind": "keys", "secret": { "keys": [{ "steps": [{ "do": "mqtt", "topic": "x", "state": "test/b" }, { "do": "tell", "text": "It is {hook:test-h}" }] }] } }] }],
            "rules": [{ "when": [{ "is": "group", "when": [{ "is": "value", "from": "home", "name": "sun.sun" }] }] }] });
        hub.read().settings = crate::settings::Settings::parse(&settings.to_string()).unwrap();
        look_through(&hub);
        assert_eq!((used("mqtt:").into_iter().collect::<Vec<_>>().join(" "), used("home:").into_iter().collect::<Vec<_>>().join(" "), used("hook:").len()), ("test/a test/b".into(), "light.desk sun.sun".into(), 1));
        for t in [20, 21] {
            set(&hub, "mqtt:test/a", json!({ "t": t, "unit": "°C" }), None, true).unwrap();
        }
        let shown = hub.read().settings.tiles().next().map(reading).unwrap().unwrap();
        assert_eq!((&shown["value"], &shown["unit"], &shown["past"]), (&json!(21), &json!("°C"), &json!([20.0, 21.0])));
        assert_eq!((count("mqtt:test/a"), words("{mqtt:test/a|t}°")), (2, "21°".into()));
        set(&hub, "mqtt:test/a", json!(1), Some(0), false).unwrap();
        assert_eq!(get("mqtt:test/a"), None, "it is forgotten when its time is over");
    }
}
