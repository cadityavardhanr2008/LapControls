//! What people do at this computer: programs, the clipboard, how long they use what, and whether they are on air.
use crate::hub::Hub;
use crate::later::later;
use crate::settings::{self, Tile};
use crate::os;
use serde_json::{Value, json};
use std::collections::{BTreeMap, HashMap, VecDeque};
use std::sync::{Arc, Mutex, MutexGuard};
use std::time::{Duration, Instant, SystemTime};

/// What was copied, the latest first: its number, the text, and when. Only in memory, and only while a tile shows it.
type Clips = VecDeque<(u64, String, SystemTime)>;

fn clips() -> MutexGuard<'static, Clips> {
    static CLIPS: Mutex<Clips> = Mutex::new(VecDeque::new());
    CLIPS.lock().unwrap_or_else(|broken| broken.into_inner())
}

/// Seconds in front, by program and by day.
type Usage = BTreeMap<String, HashMap<String, u64>>;

pub struct People {
    seen: isize,
    usage: Usage,
    last: Instant,
    saved: Instant,
}

impl People {
    pub fn new() -> Self {
        Self { seen: -1, usage: settings::load("usage.json").unwrap_or_default(), last: Instant::now(), saved: Instant::now() }
    }

    /// What has to be noticed when it happens, even if no panel shows it right now. Nothing is noticed without a tile for it.
    pub fn watch(&mut self, hub: &Hub) {
        let has = |kind: &str| hub.read().tiles().any(|t| t.kind == kind);
        if !has("clipboard") {
            clips().clear();
        } else if let Some(text) = os::copied(&mut self.seen) {
            let mut all = clips();
            all.retain(|(_, old, _)| *old != text);
            let number = all.iter().map(|c| c.0).max().unwrap_or(0) + 1;
            all.push_front((number, text, SystemTime::now()));
            all.truncate(50);
        }
        let passed = self.last.elapsed();
        if passed < Duration::from_secs(4) {
            return;
        }
        self.last = Instant::now();
        if !has("usage") && !self.usage.is_empty() {
            self.usage.clear(); // nobody looks at it any more, so it isn't kept either
            settings::remove("usage.json");
        }
        // after a long gap the computer was asleep
        if has("usage") && passed < Duration::from_secs(30) && os::idle() < 180.0 && let Some(app) = os::front() {
            *self.usage.entry(os::now().day).or_default().entry(app.id).or_default() += passed.as_secs();
            while self.usage.len() > 7 {
                self.usage.pop_first();
            }
            if self.saved.elapsed() > Duration::from_secs(60) {
                self.saved = Instant::now();
                if let Err(e) = settings::save("usage.json", &self.usage) {
                    eprintln!("could not save how long programs were used: {e}");
                }
            }
        }
    }

    pub fn reading(&self, hub: &Arc<Hub>, tile: &Tile) -> Option<Value> {
        Some(match tile.kind.as_str() {
            "clipboard" => {
                let one = |(n, text, when): &(u64, String, SystemTime)| json!({ "n": n, "text": text.trim().chars().take(240).collect::<String>(), "at": when.duration_since(SystemTime::UNIX_EPOCH).map(|d| d.as_millis() as u64).unwrap_or(0) });
                json!({ "list": clips().iter().take(30).map(one).collect::<Vec<_>>() })
            }
            "programs" => {
                let all = later(hub, "programs", Duration::from_secs(120), || Ok(os::installed().iter().map(|a| json!([a.id, a.name])).collect()))?.1;
                json!({ "all": *all, "on": os::running().iter().map(|a| a.id.clone()).collect::<Vec<_>>() })
            }
            "dock" => {
                let front = os::front().map(|a| a.id);
                json!({ "on": os::running().iter().map(|a| json!([a.id, a.name])).collect::<Vec<_>>(), "front": front })
            }
            "usage" => {
                let name = |id: &str| std::path::Path::new(id).file_stem().unwrap_or_default().to_string_lossy().into_owned();
                let day = |apps: &HashMap<String, u64>| {
                    let mut all: Vec<_> = apps.iter().filter(|(_, s)| **s >= 60).collect();
                    all.sort_by(|a, b| b.1.cmp(a.1).then_with(|| a.0.cmp(b.0)));
                    all.iter().take(25).map(|(id, s)| json!([id, name(id), **s / 60 * 60])).collect::<Vec<_>>()
                };
                let mut days: Vec<_> = self.usage.iter().rev().take(7).map(|(d, apps)| json!({ "day": d, "all": apps.values().sum::<u64>() / 60 * 60, "apps": day(apps) })).collect();
                days.reverse();
                json!({ "days": days, "today": os::now().day })
            }
            "call" => crate::calls::reading(),
            "onair" => {
                let mut names: Vec<_> = os::listeners().iter().map(|id| os::name_of(id).unwrap_or_default()).collect();
                names.sort();
                names.dedup();
                json!({ "mic": names, "camera": os::camera_on() })
            }
            _ => return None,
        })
    }
}

/// Puts something that was copied before back on the clipboard.
pub fn copy_again(number: u64) -> bool {
    let text = clips().iter().find(|c| c.0 == number).map(|c| c.1.clone());
    text.is_some_and(|text| os::copy(&text))
}
