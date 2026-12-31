//! What the computer knows, and everyone who wants to hear when it changes.
use crate::media::Media;
use crate::settings::{self, Page, Settings, Tile};
use serde_json::{Map, Value, json};
use std::collections::{BTreeMap, HashSet};
use std::net::{Shutdown, TcpStream};
use std::sync::mpsc::{Receiver, SyncSender, sync_channel};
use std::sync::{Arc, Condvar, Mutex, MutexGuard};
use std::time::Duration;

pub struct Device {
    pub name: String,
    /// "permission", "missing", "connecting", "connected", "wifi", "away" and so on; the settings window has the words
    pub state: &'static str,
    pub key: String,
    /// the port on the device that leads back to this computer, while the cable is in
    pub back: Option<String>,
    /// what the device last said about itself: {battery, charging, ...}
    pub facts: Value,
}

/// Dropping it, for any reason, closes its connection. The live preview in the settings window is one too, with no key.
struct Panel {
    id: u64,
    key: String,
    device: String,
    /// the page it is showing
    page: usize,
    send: SyncSender<String>,
    stream: Option<Arc<TcpStream>>,
    wifi: bool,
}

impl Drop for Panel {
    fn drop(&mut self) {
        if let Some(stream) = &self.stream {
            let _ = stream.shutdown(Shutdown::Both);
        }
    }
}

#[derive(Default)]
pub struct State {
    pub media: Media,
    pub art: Option<String>,
    pub settings: Settings,
    /// What the settings window has changed and not saved yet. Only its preview shows it.
    pub draft: Option<Settings>,
    /// the latest reading of each tile
    data: Map<String, Value>,
    /// what tiles remember: when a timer ends, the words of a note
    pub kept: Map<String, Value>,
    pub devices: BTreeMap<String, Device>,
    pub no_adb: bool,
    /// a device came that LapControls isn't on yet
    pub greet: bool,
    pub wifi_problem: Option<String>,
    /// the computer is locked, or its screen is asleep
    pub away: bool,
    pub locked: bool,
    /// how it stands with what is connected: webhooks, MQTT, Home Assistant, and the last rule that failed
    pub links: BTreeMap<&'static str, String>,
    /// did the person let LapControls press keys and move the pointer?
    pub may_press: bool,
    /// everything the system asks the person for, and whether it is given
    pub permits: Vec<(&'static str, bool)>,
    /// the keys of devices that a rule has sent to the night screen
    nights: HashSet<String>,
    panels: Vec<Panel>,
    last_id: u64,
}

pub struct Hub {
    state: Mutex<State>,
    window: Box<dyn Fn() + Send + Sync>,
    hurry: (Mutex<bool>, Condvar),
}

impl Hub {
    pub fn new(settings: Settings, window: impl Fn() + Send + Sync + 'static) -> Arc<Self> {
        let mut kept: Map<String, Value> = settings::load("kept.json").unwrap_or_default();
        let draft = settings::load::<Value>("draft.json").and_then(|old| Settings::parse(&old.to_string())); // it may be from an older version
        let both = json!([settings, draft]).to_string();
        // ":" marks what belongs to no tile. A picture or font is named after the moment it was chosen, and goes when nothing uses it any more
        kept.retain(|id, _| match id.strip_prefix(':') {
            Some(name) => name.split_once('-').is_none_or(|(_, moment)| both.contains(moment)),
            None => settings.tiles().chain(draft.iter().flat_map(Settings::tiles)).any(|t| t.id.trim_end_matches('~') == id),
        });
        Arc::new(Self { state: Mutex::new(State { settings, draft, kept, ..State::default() }), window: Box::new(window), hurry: Default::default() })
    }

    pub fn read(&self) -> MutexGuard<'_, State> {
        self.state.lock().unwrap_or_else(|broken| broken.into_inner())
    }

    /// Changes the state, then sends the named parts to every panel and refreshes the settings window.
    pub fn change(&self, parts: &[&str], change: impl FnOnce(&mut State)) {
        let mut state = self.read();
        change(&mut state);
        if !parts.is_empty() {
            state.tell(parts);
        }
        drop(state);
        (self.window)();
    }

    /// New readings, by tile. Panels only hear of what changed.
    pub fn data(&self, mut new: Map<String, Value>) {
        let mut state = self.read();
        new.retain(|id, value| state.data.get(id) != Some(value));
        if !new.is_empty() {
            let message = json!({ "data": new }).to_string();
            state.panels.retain(|p| p.send.try_send(message.clone()).is_ok());
            state.data.extend(new);
        }
    }

    /// A tile remembers something new. Every panel showing it hears of it, and it survives a restart.
    pub fn keep(&self, tile: &str, value: Value) {
        let tile = tile.trim_end_matches('~'); // a tile with unsaved changes is still the same tile
        let mut state = self.read();
        let message = json!({ "kept": { tile: value } }).to_string();
        state.panels.retain(|p| p.send.try_send(message.clone()).is_ok());
        if value.is_null() {
            state.kept.remove(tile);
        } else {
            state.kept.insert(tile.into(), value);
        }
        let kept = state.kept.clone();
        drop(state);
        if let Err(e) = settings::save("kept.json", &kept) {
            eprintln!("could not save what the tiles remember: {e}");
        }
    }

    pub fn kept(&self, name: &str) -> Value {
        self.read().kept.get(name).cloned().unwrap_or_default()
    }

    /// Is a panel with this key connected? The preview in the settings window has none.
    pub fn has(&self, key: &str) -> bool {
        self.read().panels.iter().any(|p| p.key == key)
    }

    /// Something every panel hears once. It isn't part of the state.
    pub fn say(&self, news: &Value) {
        let message = news.to_string();
        self.read().panels.retain(|p| p.send.try_send(message.clone()).is_ok());
    }

    /// Whether anybody looks: a device, or the settings window.
    pub fn watched(&self) -> bool {
        !self.read().panels.is_empty()
    }

    /// Something for one device only. If it is behind, it misses this; it isn't dropped for that.
    pub fn whisper(&self, key: &str, news: &Value) {
        if let Some(panel) = self.read().panels.iter().find(|p| p.key == key) {
            let _ = panel.send.try_send(news.to_string());
        }
    }

    /// The keys of the named devices, by id or by the name they go by. No names: all of them.
    pub fn keys_of(&self, devices: &[&str]) -> Vec<String> {
        let state = self.read();
        let all = state.devices.iter().filter(|(id, d)| !d.key.is_empty() && (devices.is_empty() || devices.iter().any(|name| name == id || d.name.eq_ignore_ascii_case(name))));
        all.map(|(_, d)| d.key.clone()).collect()
    }

    /// The connected devices that have a tile of this kind on some page, each with its first one.
    pub fn having(&self, kind: &str) -> Vec<(String, Tile)> {
        let state = self.read();
        let find = |p: &Panel| state.pages(p).into_iter().flat_map(|page| &page.tiles).flat_map(Tile::all).find(|t| t.kind == kind).map(|t| (p.key.clone(), t.clone()));
        state.panels.iter().filter(|p| !p.key.is_empty()).filter_map(find).collect()
    }

    /// Only a dim clock on one device, until it is called off. A device that connects later hears of it then.
    pub fn night(&self, key: &str, on: Option<bool>) {
        let on = {
            let nights = &mut self.read().nights;
            let on = on.unwrap_or(!nights.contains(key));
            if on { nights.insert(key.into()) } else { nights.remove(key) };
            on
        };
        self.whisper(key, &json!({ "night": on }));
    }

    /// Says how it stands with a connection, in words for the settings window. Empty words: there is none.
    pub fn link(&self, name: &'static str, words: &str) {
        if self.read().links.get(name).map_or("", String::as_str) != words {
            self.change(&[], |s| drop(s.links.insert(name, words.into())));
        }
    }

    pub fn sees(&self, kind: &str) -> bool {
        self.read().seeing(kind).next().is_some()
    }

    /// What changes many times a second, for the tiles of a kind that somebody looks at. Nobody is dropped for being behind.
    pub fn quick(&self, kind: &str, value: &Value) {
        let state = self.read();
        for (panel, id) in state.seeing(kind) {
            let _ = panel.send.try_send(json!({ "data": { id: value } }).to_string());
        }
    }

    /// A device says something about itself: how full it is, when its alarm rings.
    pub fn told(&self, key: &str, facts: Value) {
        if let Some(device) = self.read().devices.values_mut().find(|d| !key.is_empty() && d.key == key) {
            device.facts = facts;
        }
    }

    /// A panel turned to another page. Its readings are due now, not at the next second.
    pub fn turn(&self, key: &str, page: usize) {
        if let Some(panel) = self.read().panels.iter_mut().find(|p| p.key == key) {
            panel.page = page;
        }
        self.hurry();
    }

    /// The device with this key shows another set from now on: by its id, or ":first" and ":next".
    pub fn show_set(&self, key: &str, set: &str) -> Result<(), String> {
        let settings = {
            let mut state = self.read();
            let Some(device) = state.devices.iter().find(|(_, d)| !key.is_empty() && d.key == key).map(|(id, _)| id.clone()) else { return Err(String::new()) };
            let sets: Vec<&str> = state.settings.sets().into_iter().map(|(id, _)| id).collect();
            let now = sets.iter().position(|s| *s == state.settings.set_on(&device)).unwrap_or(0);
            let to = match set { ":first" => "", ":next" => sets[(now + 1) % sets.len()], other => other };
            if !sets.contains(&to) {
                return Err("This set is gone".into());
            }
            let to = to.to_string();
            if let Some(draft) = &mut state.draft {
                draft.on.insert(device.clone(), to.clone()); // or saving other changes later would switch it back
                let _ = settings::save("draft.json", draft);
            }
            state.settings.on.insert(device, to);
            state.settings.clone()
        };
        self.change(&["config"], |_| {});
        self.hurry();
        settings::save("settings.json", &settings).map_err(|e| e.to_string())
    }

    /// Something is new: work out what the tiles show now, not at the next second.
    pub fn hurry(&self) {
        *self.hurry.0.lock().unwrap_or_else(|broken| broken.into_inner()) = true;
        self.hurry.1.notify_one();
    }

    /// The settings window shows a page of a device's in its preview.
    pub fn look_at(&self, device: &str, page: usize) {
        if let Some(preview) = self.read().panels.iter_mut().find(|p| p.key.is_empty()) {
            preview.device = device.into();
        }
        self.turn("", page);
    }

    pub fn preview_says(&self, news: &Value) {
        if let Some(preview) = self.read().panels.iter().find(|p| p.key.is_empty()) {
            let _ = preview.send.try_send(news.to_string());
        }
    }

    /// Waits a second, or less when somebody turns a page.
    pub fn rest(&self) {
        let now = self.hurry.0.lock().unwrap_or_else(|broken| broken.into_inner());
        if let Ok((mut now, _)) = self.hurry.1.wait_timeout_while(now, Duration::from_secs(1), |now| !*now) {
            *now = false;
        }
    }

    /// Lets a panel in if it has a device's key. The first message it gets is everything.
    pub fn join(&self, key: &str, stream: Option<Arc<TcpStream>>, wifi: bool) -> Option<(u64, SyncSender<String>, Receiver<String>)> {
        let mut state = self.read();
        let (id, device) = state.devices.iter_mut().find(|(_, d)| !d.key.is_empty() && same(&d.key, key))?;
        device.state = if wifi { "wifi" } else { "connected" };
        let id = id.clone();
        let joined = state.add(key, id, stream, wifi);
        if state.nights.contains(key) {
            let _ = joined.1.try_send(json!({ "night": true }).to_string());
        }
        drop(state);
        (self.window)();
        Some(joined)
    }

    /// The live preview in the settings window, showing what `device` would.
    pub fn preview(&self, device: &str) -> (u64, Receiver<String>) {
        let (id, _, receive) = self.read().add("", device.into(), None, false);
        (id, receive)
    }

    /// A panel's connection ended.
    pub fn left(&self, id: u64, key: &str) {
        self.change(&[], |s| {
            s.panels.retain(|p| p.id != id);
            if !key.is_empty()
                && !s.panels.iter().any(|p| p.key == key)
                && let Some(d) = s.devices.values_mut().find(|d| d.key == key)
            {
                d.state = if d.back.is_some() { "connecting" } else { "away" };
            }
        });
    }
}

/// Takes as long for a key that is nearly right as for one that is all wrong.
pub fn same(a: &str, b: &str) -> bool {
    a.len() == b.len() && a.bytes().zip(b.bytes()).fold(0, |all, (a, b)| all | (a ^ b)) == 0
}

impl State {
    fn add(&mut self, key: &str, device: String, stream: Option<Arc<TcpStream>>, wifi: bool) -> (u64, SyncSender<String>, Receiver<String>) {
        let (send, receive) = sync_channel(64);
        let _ = send.try_send(self.message(&["status", "away", "locked", "config", "art", "media", "kept", "data", "icons"], &device));
        self.drop_panel(key); // one panel for each device
        self.last_id += 1;
        self.panels.push(Panel { id: self.last_id, key: key.into(), device, page: 0, send: send.clone(), stream, wifi });
        (self.last_id, send, receive)
    }

    /// The lock of the computer holds for every device too, unless the person switched that off.
    pub fn barred(&self) -> bool {
        self.locked && self.settings.look.get("lock") != Some(&json!(false))
    }

    fn seeing<'a>(&'a self, kind: &'a str) -> impl Iterator<Item = (&'a Panel, &'a str)> {
        let tiles = |p: &'a Panel| self.pages(p).into_iter().nth(p.page).into_iter().flat_map(|page| &page.tiles).flat_map(Tile::all);
        self.panels.iter().flat_map(move |p| tiles(p).filter(move |t| t.kind == kind).map(move |t| (p, t.id.as_str())))
    }

    /// What a panel shows: the preview has what is not saved yet, every device what is.
    fn pages(&self, panel: &Panel) -> Vec<&Page> {
        if panel.key.is_empty() {
            return self.draft.as_ref().unwrap_or(&self.settings).set(&panel.device).iter().collect(); // the preview names a set, not a device
        }
        self.settings.pages(&panel.device)
    }

    pub fn newest(&self) -> &Settings {
        self.draft.as_ref().unwrap_or(&self.settings)
    }

    /// Every tile there is, also those that are not saved yet.
    pub fn tiles(&self) -> impl Iterator<Item = &Tile> {
        self.settings.tiles().chain(self.draft.iter().flat_map(Settings::tiles))
    }

    /// The tiles somebody is looking at, each once.
    pub fn shown(&self) -> Vec<Tile> {
        let pages = self.panels.iter().filter_map(|p| self.pages(p).into_iter().nth(p.page));
        let mut seen = HashSet::new();
        pages.flat_map(|p| &p.tiles).flat_map(Tile::all).filter(|t| seen.insert(&t.id)).cloned().collect()
    }

    /// Every tile on every page of the devices that are connected.
    pub fn open(&self) -> Vec<Tile> {
        let mut seen = HashSet::new();
        self.panels.iter().flat_map(|p| self.pages(p)).flat_map(|p| &p.tiles).flat_map(Tile::all).filter(|t| seen.insert(&t.id)).cloned().collect()
    }

    /// This tile, if it is on the page that the device with this key shows right now.
    pub fn looking_at(&self, key: &str, id: &str) -> Option<Tile> {
        let panel = self.panels.iter().find(|p| p.key == key)?;
        self.pages(panel).get(panel.page)?.tiles.iter().flat_map(Tile::all).find(|t| t.id == id).cloned()
    }

    /// How full the phones and tablets are that told so.
    pub fn batteries(&self) -> Vec<Value> {
        let told = self.devices.values().filter(|d| d.facts["battery"].is_number() && self.panels.iter().any(|p| p.key == d.key));
        told.map(|d| json!({ "name": d.name, "icon": "tablet", "level": d.facts["battery"], "charging": d.facts["charging"] })).collect()
    }

    pub fn device_name(&self, key: &str) -> Option<String> {
        self.panels.iter().find(|p| p.key == key).and_then(|p| self.devices.get(&p.device)).map(|d| d.name.clone())
    }

    /// A tile on the pages of the device with this key.
    pub fn tile(&self, key: &str, id: &str) -> Option<Tile> {
        let panel = self.panels.iter().find(|p| p.key == key)?;
        self.pages(panel).iter().flat_map(|p| &p.tiles).flat_map(Tile::all).find(|t| t.id == id).cloned()
    }

    pub fn knows(&self, tile: &str) -> bool {
        self.data.contains_key(tile)
    }

    /// Takes what was saved, or a new draft. The readings of tiles that are gone or changed are forgotten, so nobody sees an old one.
    pub fn set(&mut self, saved: Option<Settings>, draft: Option<Settings>) {
        let before: Vec<Tile> = self.tiles().cloned().collect();
        self.draft = draft;
        if let Some(saved) = saved {
            self.settings = saved;
        }
        let same: HashSet<String> = self.tiles().filter(|t| before.contains(t)).map(|t| t.id.clone()).collect();
        self.data.retain(|id, _| same.contains(id));
    }

    /// Sends parts of the state to every panel. One that stopped reading is dropped, and connects again when it can.
    fn tell(&mut self, parts: &[&str]) {
        let shared = (!parts.contains(&"config")).then(|| self.message(parts, ""));
        let mut panels = std::mem::take(&mut self.panels);
        panels.retain(|p| p.send.try_send(shared.clone().unwrap_or_else(|| self.message(parts, &p.device))).is_ok());
        self.panels = panels;
    }

    pub fn drop_panel(&mut self, key: &str) {
        self.panels.retain(|p| p.key != key);
    }

    /// The cable is out. A connection over Wi-Fi is not touched by that.
    pub fn unplugged(&mut self, id: &str) {
        let Some(device) = self.devices.get_mut(id) else { return };
        if device.key.is_empty() {
            self.devices.remove(id); // never set up
            return;
        }
        device.back = None;
        if !matches!(device.state, "wifi" | "invited") {
            device.state = "away";
            let key = device.key.clone();
            self.drop_panel(&key);
        }
    }

    pub fn wifi_off(&mut self) {
        self.panels.retain(|p| !p.wifi);
    }

    fn message(&self, parts: &[&str], device: &str) -> String {
        let mut out = Map::new();
        for part in parts {
            let value = match *part {
                "media" => self.media.json(),
                "art" => json!(self.art),
                "away" => json!(self.away),
                "locked" => json!(self.locked),
                "data" => json!(self.data),
                "kept" => json!(self.kept),
                "icons" => json!(true), // it may have missed some that changed
                "config" => self.settings.for_panel(device),
                // who plugged in a cable knows that it is there
                _ => json!(if self.devices.get(device).is_some_and(|d| d.state == "wifi") { "Connected over Wi-Fi" } else { "" }),
            };
            out.insert((*part).into(), value);
        }
        Value::Object(out).to_string()
    }

    /// What the settings window shows.
    pub fn window(&self) -> Value {
        json!({
            "settings": self.settings, "draft": self.draft, "media": self.media.json(), "noAdb": self.no_adb, "wifiProblem": self.wifi_problem, "links": self.links, "mayPress": self.may_press, "permits": self.permits, "system": crate::os::SYSTEM,
            "devices": self.devices.iter().filter(|(_, d)| d.state != "invited").map(|(id, d)| json!({ "id": id, "name": d.name, "state": d.state, "fresh": d.key.is_empty(), "screen": d.facts["screen"], "old": crate::devices::old(&d.facts) })).collect::<Vec<_>>(),
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn hub() -> Arc<Hub> {
        let hub = Hub::new(Settings::default(), || {});
        hub.change(&[], |s| {
            s.draft = None; // this Mac's own, if there is one
            s.devices.insert("a".into(), Device { name: "Pad".into(), state: "connecting", key: "secret".into(), back: None, facts: Value::Null });
            s.devices.insert("b".into(), Device { name: "Not set up".into(), state: "missing", key: String::new(), back: None, facts: Value::Null });
        });
        hub
    }

    #[test]
    fn a_device_changes_its_own_set_and_no_other() {
        // SAFETY: every test sets the same value, before anything here reads it
        unsafe { std::env::set_var("LAPCONTROLS_HOME", std::env::temp_dir().join(format!("lapcontrols-cargo-test-{}", std::process::id()))) };
        let hub = hub();
        hub.change(&[], |s| s.settings = Settings::parse(r#"{"pages":[{"tiles":[]}],"own":{"2":[{"tiles":[]}]},"on":{"b":"2"}}"#).unwrap());
        let shown = |device: &str| hub.read().settings.set_on(device).to_string();
        hub.show_set("secret", "2").unwrap();
        assert_eq!((shown("a"), shown("b")), ("2".into(), "2".into()));
        hub.show_set("secret", ":next").unwrap();
        assert_eq!((shown("a"), shown("b")), (String::new(), "2".into()));
        assert!(hub.show_set("secret", "9").is_err() && hub.show_set("", "2").is_err() && hub.show_set("other", "2").is_err());
    }

    #[test]
    fn only_a_device_with_its_key_gets_in() {
        let hub = hub();
        assert!(hub.join("wrong", None, true).is_none());
        assert!(hub.join("", None, true).is_none(), "a device without a key must not match an empty one");
        let first: Value = serde_json::from_str(&hub.join("secret", None, false).unwrap().2.recv().unwrap()).unwrap();
        assert!(first["config"]["pages"][0]["tiles"].is_array() && first["media"].is_object());
        assert_eq!(hub.read().devices["a"].state, "connected");
    }

    #[test]
    fn a_panel_that_stops_reading_is_dropped() {
        let hub = hub();
        let _panel = hub.join("secret", None, false).unwrap();
        for _ in 0..70 {
            hub.change(&["config"], |_| {});
        }
        assert!(hub.read().panels.is_empty());
    }

    #[test]
    fn an_old_connection_ending_leaves_the_new_one() {
        let hub = hub();
        let old = hub.join("secret", None, false).unwrap().0;
        let new = hub.join("secret", None, false).unwrap().0;
        hub.left(old, "secret");
        assert_eq!(hub.read().devices["a"].state, "connected");
        hub.change(&[], |s| s.devices.get_mut("a").unwrap().back = Some("1".into()));
        hub.left(new, "secret");
        assert_eq!(hub.read().devices["a"].state, "connecting", "the cable is still in");
    }

    #[test]
    fn pulling_the_cable_leaves_wifi_alone() {
        let hub = hub();
        let _cable = hub.join("secret", None, false).unwrap();
        hub.change(&[], |s| s.unplugged("a"));
        assert!(hub.read().panels.is_empty() && hub.read().devices["a"].state == "away");
        let _wifi = hub.join("secret", None, true).unwrap();
        hub.change(&[], |s| s.unplugged("a"));
        assert!(!hub.read().panels.is_empty() && hub.read().devices["a"].state == "wifi");
        hub.change(&[], |s| s.wifi_off());
        assert!(hub.read().panels.is_empty());
        hub.change(&[], |s| s.unplugged("b"));
        assert!(!hub.read().devices.contains_key("b"), "a device that was never set up is forgotten");
    }

    #[test]
    fn what_is_not_saved_yet_only_reaches_the_preview() {
        let hub = hub();
        let with = |tiles: &str| Settings::parse(&format!(r#"{{"pages":[{{"tiles":[{tiles}]}}]}}"#));
        hub.change(&[], |s| s.set(with(r#"{"id":"a","kind":"clock"},{"id":"b","kind":"cpu"}"#), None));
        let device = hub.join("secret", None, false).unwrap();
        let _preview = hub.preview("");
        hub.data(Map::from_iter([("a".into(), json!(1)), ("b".into(), json!(2))]));
        hub.change(&[], |s| s.set(None, with(r#"{"id":"a~","kind":"memory"},{"id":"b","kind":"cpu"},{"id":"c","kind":"note"}"#)));
        let state = hub.read();
        assert_eq!(state.shown().iter().map(|t| t.id.as_str()).collect::<HashSet<_>>(), HashSet::from(["a", "a~", "b", "c"]));
        assert!(state.tile("secret", "c").is_none() && state.tile("", "c").is_some(), "a device can’t use a tile that isn’t saved");
        assert!(state.knows("a") && state.knows("b") && !state.settings.for_panel("a").to_string().contains("note"));
        drop(state);
        hub.change(&[], |s| s.set(with(r#"{"id":"a","kind":"memory"}"#), None));
        assert!(!hub.read().knows("a"), "it is another kind of tile now");
        drop(device);
    }

    #[test]
    fn only_tiles_on_an_open_page_are_worked_out_and_a_device_sees_its_own_pages() {
        let hub = hub();
        let settings = r#"{"pages":[{"tiles":[{"id":"a","kind":"memory"}]},{"tiles":[{"id":"s","kind":"stack","tiles":[{"id":"b","kind":"cpu"}]}]}],"on":{},"own":{"x":[{"tiles":[{"id":"c","kind":"clock"}]}]}}"#;
        hub.change(&[], |s| s.settings = Settings::parse(settings).unwrap());
        let shown = || hub.read().shown().into_iter().map(|t| t.id).collect::<Vec<_>>();
        assert!(shown().is_empty(), "nobody is looking");
        let panel = hub.join("secret", None, false).unwrap();
        panel.2.recv().unwrap();
        assert_eq!(shown(), ["a"]);
        hub.turn("secret", 1);
        assert_eq!(shown(), ["s", "b"]);
        assert!(hub.read().tile("secret", "a").is_some() && hub.read().tile("secret", "c").is_none(), "c is in another set");
        let preview = hub.preview("x");
        assert_eq!(shown(), ["s", "b", "c"]);
        hub.left(preview.0, "");
        hub.change(&[], |s| drop(s.settings.on.insert("a".into(), "x".into())));
        hub.turn("secret", 0);
        assert_eq!(shown(), ["c"], "the device shows that set now");
        hub.change(&[], |s| s.settings.on.clear());
        hub.turn("secret", 1);
        assert_eq!(hub.read().devices["b"].state, "missing", "closing the preview touches no device");

        let news = || serde_json::from_str::<Value>(&panel.2.recv().unwrap()).unwrap();
        hub.data(Map::from_iter([("a".into(), json!(1)), ("b".into(), json!(2))]));
        assert_eq!(news(), json!({ "data": { "a": 1, "b": 2 } }));
        hub.data(Map::from_iter([("a".into(), json!(1))]));
        hub.data(Map::from_iter([("a".into(), json!(1)), ("b".into(), json!(3))]));
        assert_eq!(news(), json!({ "data": { "b": 3 } }), "only what changed");
    }
}
