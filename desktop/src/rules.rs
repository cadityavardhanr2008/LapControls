//! Rules: things that happen by themselves, when something becomes true and when it is over. Their steps are those of keys.
use crate::hub::Hub;
use crate::{keys, live};
use serde_json::{Value, json};
use std::collections::HashMap;
use std::sync::atomic::{AtomicBool, Ordering::Relaxed};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

/// What is remembered about a rule while the program runs.
#[derive(Default)]
struct Memory {
    /// true for how long now
    since: Option<Instant>,
    /// its steps have been done, and it is not over yet
    open: bool,
    /// how often the things it waits for had arrived
    counts: HashMap<String, u64>,
    /// stops the steps that still run
    stop: Arc<AtomicBool>,
    last: Option<Instant>,
}

impl Memory {
    /// Is it time for the first steps (true) or for the ones when it is over (false)?
    fn next(&mut self, yes: bool, hold: Duration, now: Instant) -> Option<bool> {
        if !yes {
            self.since = None;
            return std::mem::take(&mut self.open).then_some(false);
        }
        let since = *self.since.get_or_insert(now);
        (!self.open && now.duration_since(since) >= hold).then(|| {
            self.open = true;
            true
        })
    }
}

/// By the text of the rule, so one that was changed starts anew. None until the first look.
static KNOWN: Mutex<Option<HashMap<String, Memory>>> = Mutex::new(None);

/// Looks at every rule. Called about once a second, and at once when something arrives.
pub fn look(hub: &Arc<Hub>) {
    let rules = hub.read().settings.rules.clone();
    let mut known = KNOWN.lock().unwrap_or_else(|broken| broken.into_inner());
    for (rule, steps, stop) in due(hub, &rules, &mut known, Instant::now()) {
        let hub = hub.clone();
        std::thread::spawn(move || run(&hub, &rule, steps, &stop));
    }
}

/// A rule, which of its steps are due, and what stops them.
type Due = (Value, &'static str, Arc<AtomicBool>);

fn due(hub: &Arc<Hub>, rules: &[Value], known: &mut Option<HashMap<String, Memory>>, now: Instant) -> Vec<Due> {
    let starting = known.is_none();
    let mut before = known.take().unwrap_or_default();
    let (mut after, mut due) = (HashMap::new(), vec![]);
    for rule in rules.iter().filter(|r| r["on"] != false && r["when"].as_array().is_some_and(|w| !w.is_empty())) {
        let id = rule.to_string();
        let old = before.remove(&id);
        let new = old.is_none();
        let mut memory = old.unwrap_or_default();
        let mut waits = vec![];
        arrivals(&rule["when"], &mut waits);
        let counts: HashMap<String, u64> = waits.into_iter().map(|name| (live::count(&name), name)).map(|(count, name)| (name, count)).collect();
        let arrived = |name: &str| !new && counts.get(name) > memory.counts.get(name);
        let yes = all(hub, rule, &arrived);
        let flash = !counts.is_empty();
        memory.counts = counts;
        let next = if flash {
            // something that arrives is over at once. A flood of it counts once a second
            let go = yes && memory.last.is_none_or(|last| now.duration_since(last) >= Duration::from_secs(1));
            go.then(|| memory.last = Some(now)).map(|()| true)
        } else if new && !starting && yes {
            // somebody is still writing it, and it is true already: it waits for the next time
            (memory.since, memory.open) = (Some(now), true);
            None
        } else {
            memory.next(yes, Duration::from_secs_f64(rule["hold"].as_f64().unwrap_or(0.0).clamp(0.0, 86400.0)), now)
        };
        if let Some(first) = next {
            memory.stop.store(true, Relaxed);
            memory.stop = Arc::default();
            due.push((rule.clone(), if first { "then" } else { "after" }, memory.stop.clone()));
        }
        after.insert(id, memory);
    }
    // a rule that was switched off, changed or removed in the middle leaves nothing on
    due.extend(before.into_iter().filter(|(_, m)| m.open).filter_map(|(id, memory)| {
        memory.stop.store(true, Relaxed);
        Some((serde_json::from_str(&id).ok()?, "after", Arc::default()))
    }));
    *known = Some(after);
    due
}

fn arrivals(when: &Value, names: &mut Vec<String>) {
    for one in when.as_array().into_iter().flatten() {
        let text = |name: &str| one[name].as_str().unwrap_or_default();
        match text("is") {
            "arrives" => names.push(format!("{}:{}", text("from"), text("name"))),
            "group" => arrivals(&one["when"], names),
            _ => {}
        }
    }
}

/// All of the conditions in `of`, or any of them, as it says.
fn all(hub: &Arc<Hub>, of: &Value, arrived: &dyn Fn(&str) -> bool) -> bool {
    let mut each = of["when"].as_array().into_iter().flatten().map(|one| {
        let text = |name: &str| one[name].as_str().unwrap_or_default();
        let is = match text("is") {
            "arrives" => arrived(&format!("{}:{}", text("from"), text("name"))),
            "group" => all(hub, one, arrived),
            _ => keys::holds(hub, one),
        };
        is != (one["not"] == true)
    });
    if of["all"] == "any" { each.any(|yes| yes) } else { each.all(|yes| yes) }
}

fn run(hub: &Arc<Hub>, rule: &Value, steps: &str, stop: &AtomicBool) {
    let end = perform(hub, rule, steps, stop);
    let name = rule["name"].as_str().filter(|n| !n.is_empty()).unwrap_or("A rule");
    match end {
        Err(why) if why != keys::STOPPED => hub.link("rules", &format!("{name}: {why}")),
        _ if hub.read().links.get("rules").is_some_and(|w| w.starts_with(&format!("{name}: "))) => hub.link("rules", ""),
        _ => {}
    }
}

fn perform(hub: &Arc<Hub>, rule: &Value, steps: &str, stop: &AtomicBool) -> Result<(), String> {
    let device: Vec<&str> = rule["device"].as_str().filter(|d| !d.is_empty()).into_iter().collect();
    keys::perform(hub, &hub.keys_of(&device), &rule[steps], stop)
}

/// The button in the settings: does what the rule would.
pub fn try_it(hub: &Arc<Hub>, rule: &Value) -> Result<Value, String> {
    perform(hub, rule, "then", &AtomicBool::new(false)).map(|()| json!(null))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::settings::Settings;

    #[test]
    fn a_rule_waits_until_it_held_long_enough_and_ends_once() {
        let (mut m, start) = (Memory::default(), Instant::now());
        let mut at = |yes, seconds| m.next(yes, Duration::from_secs(10), start + Duration::from_secs(seconds));
        assert_eq!([at(true, 0), at(true, 9), at(false, 10), at(true, 11), at(true, 20)], [None; 5], "it was not true all the time");
        assert_eq!([at(true, 21), at(true, 40), at(false, 41), at(false, 42)], [Some(true), None, Some(false), None]);
    }

    #[test]
    fn conditions_arrivals_and_changes() {
        let _turn = live::TURN.lock();
        let hub = Hub::new(Settings::default(), || {});
        let value = |how: &str, value: &str| json!({ "is": "value", "from": "hook", "name": "r-t", "field": "", "how": how, "value": value });
        let rule = |when: Value, all: &str| json!({ "name": "R", "on": true, "when": when, "all": all, "then": [], "after": [] });
        let hot = rule(json!([value("above", "20")]), "all");
        let either = rule(json!([value("is", "HOT"), { "is": "group", "all": "all", "when": [value("above", "5"), value("below", "10")] }]), "any");
        let ring = rule(json!([{ "is": "arrives", "from": "hook", "name": "r-bell" }]), "all");
        let (mut known, start) = (None, Instant::now());
        let mut look = |rules: &[&Value], ms: u64| due(&hub, &rules.iter().map(|r| (*r).clone()).collect::<Vec<_>>(), &mut known, start + Duration::from_millis(ms)).into_iter().map(|(_, steps, _)| steps).collect::<Vec<_>>();
        let set = |name: &str, value: Value| live::set(&hub, name, value, None, true).unwrap();
        assert!(look(&[&hot, &either, &ring], 0).is_empty(), "what never arrived is not above anything");
        set("hook:r-t", json!("21.5"));
        assert_eq!(look(&[&hot, &either, &ring], 10), ["then"]);
        set("hook:r-t", json!(7));
        assert_eq!(look(&[&hot, &either, &ring], 20), ["after", "then"]);
        set("hook:r-t", json!({ "value": "hot" }));
        assert!(look(&[&hot, &either, &ring], 30).is_empty(), "still true, for another reason");
        set("hook:r-bell", json!("ding"));
        assert_eq!(look(&[&hot, &either, &ring], 40), ["then"]);
        assert!(look(&[&hot, &either, &ring], 50).is_empty());
        set("hook:r-bell", json!("ding"));
        assert!(look(&[&hot, &either, &ring], 60).is_empty(), "too soon after the last");
        assert_eq!(look(&[&hot, &ring], 70), ["after"], "removed while it was true");
        assert!(look(&[&hot, &either, &ring], 80).is_empty(), "a new one that is true already waits for the next time");
        assert_eq!(known.as_ref().unwrap().len(), 3);
    }

    #[test]
    #[cfg_attr(windows, ignore = "uses programs that macOS and Linux have")]
    fn a_rule_does_its_steps_and_says_what_went_wrong() {
        let hub = Hub::new(Settings::default(), || {});
        let file = std::env::temp_dir().join(format!("lapcontrols-cargo-test-rules-{}", std::process::id()));
        live::set(&hub, "hook:r-word", json!("$(touch /tmp/never) 12"), None, true).unwrap();
        live::set(&hub, "hook:r-number", json!(12.5), None, true).unwrap();
        let rule = json!({ "name": "Files", "then": [{ "do": "command", "command": format!("echo '[{{hook:r-word}}][{{hook:r-number}}]' > '{}'", file.display()) }], "after": [{ "do": "wake", "mac": "no" }] });
        run(&hub, &rule, "then", &AtomicBool::new(false));
        assert_eq!(std::fs::read_to_string(&file).unwrap().trim(), "[][12.5]", "a command gets numbers from outside, never words");
        let _ = std::fs::remove_file(file);
        run(&hub, &rule, "after", &AtomicBool::new(false));
        assert!(hub.read().links["rules"].starts_with("Files: Write the other computer"));
        run(&hub, &rule, "then", &AtomicBool::new(true));
        assert!(hub.read().links["rules"].is_empty());
    }
}
