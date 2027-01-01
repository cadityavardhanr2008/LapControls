//! What the settings window decides: pages of tiles, their look, and the switches.
use serde::{Deserialize, Serialize, de::DeserializeOwned};
use serde_json::{Map, Value, json};
use std::collections::{BTreeMap, HashSet};
use std::io::{self, Write};
use std::sync::{LazyLock, Mutex};
use std::{fs, path::PathBuf};

/// One tile. What this program has no use for, such as its name, size and place, goes to the panel as it is.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Tile {
    pub id: String,
    pub kind: String,
    pub options: Map<String, Value>,
    /// Never leaves this computer: addresses, keys, commands.
    #[serde(skip_serializing_if = "Map::is_empty")]
    pub secret: Map<String, Value>,
    /// What to ask the internet for. The settings window works it out from the options.
    #[serde(skip_serializing_if = "Value::is_null")]
    pub net: Value,
    /// The tiles of a stack.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub tiles: Vec<Tile>,
    #[serde(flatten)]
    pub rest: Map<String, Value>,
}

impl Tile {
    /// This tile, then the ones in it.
    pub fn all(&self) -> impl Iterator<Item = &Tile> {
        std::iter::once(self).chain(&self.tiles)
    }

    fn without_secrets(mut self) -> Self {
        self.secret.clear();
        self.net = Value::Null;
        self.tiles = self.tiles.into_iter().map(Self::without_secrets).collect();
        self
    }
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Page {
    pub tiles: Vec<Tile>,
    #[serde(flatten)]
    pub rest: Map<String, Value>,
}

impl Page {
    /// Whether it opens by itself for a call: "ring" only when one comes in, "talk" also when one begins.
    pub fn for_calls(&self) -> Option<&str> {
        self.rest.get("calls").and_then(Value::as_str).filter(|how| !how.is_empty() && self.rest.get("hidden") != Some(&json!(true)))
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Settings {
    /// The first set of pages, which goes by the empty name. More sets are in `own`.
    pub pages: Vec<Page>,
    pub own: BTreeMap<String, Vec<Page>>,
    /// What the sets are called.
    pub names: BTreeMap<String, String>,
    /// Which set a device shows. The empty device stands for all that are not named.
    pub on: BTreeMap<String, String>,
    /// How the other sets look, the strength of the glass among it. A set without an entry looks like the first one.
    pub looks: BTreeMap<String, Map<String, Value>>,
    pub glass: f64,
    /// How the panel looks and behaves. Only the panel reads it.
    pub look: Map<String, Value>,
    /// Ask lrclib.net for the words of the song that is playing. Off until the person wants it: it tells a website what plays.
    pub lyrics: bool,
    /// A folder with the person's own .lrc files, and a server that works like lrclib.net.
    pub lyrics_folder: String,
    pub lyrics_server: String,
    /// Let paired devices connect over Wi-Fi.
    pub wifi: bool,
    /// Open by itself, without the window, when the person logs in.
    pub login: bool,
    /// Sign-ins that several tiles share. Never leaves this computer.
    pub accounts: BTreeMap<String, Map<String, Value>>,
    /// What happens by itself, and when (rules.rs). They hold steps like keys do, so they never leave this computer either.
    pub rules: Vec<Value>,
}

const FIRST: [&str; 6] = ["music", "lyrics", "clock", "timer", "memory", "storage"];

fn page(kinds: &[impl AsRef<str>]) -> Page {
    let tile = |kind: &str| Tile { id: kind.into(), kind: kind.into(), ..Tile::default() };
    Page { tiles: kinds.iter().map(|k| tile(k.as_ref())).collect(), rest: Map::from_iter([("name".into(), json!("Home"))]) }
}

impl Default for Settings {
    fn default() -> Self {
        Self { pages: vec![page(&FIRST)], own: BTreeMap::new(), names: BTreeMap::new(), on: BTreeMap::new(), looks: BTreeMap::new(), glass: 0.6, look: Map::new(), lyrics: false, lyrics_folder: String::new(), lyrics_server: String::new(), wifi: false, login: true, accounts: BTreeMap::new(), rules: vec![] }
    }
}

impl Settings {
    /// The pages that a device shows. Unless one of them opens for calls, or that is switched off, one more does.
    pub fn pages(&self, device: &str) -> Vec<&Page> {
        static CALLS: LazyLock<Page> = LazyLock::new(|| {
            serde_json::from_value(json!({ "name": "Call", "icon": "call", "sub": true, "calls": "talk", "tiles": [
                { "id": "call-now", "kind": "call", "size": 5 },
                { "id": "call-volume", "kind": "slider", "size": 1.3, "options": { "what": "volume" } },
                { "id": "call-mic", "kind": "slider", "size": 1.3, "options": { "what": "mic" } },
            ] })).unwrap_or_default()
        });
        let mut pages: Vec<_> = self.set(self.set_on(device)).iter().collect();
        if self.look.get("calls") != Some(&json!(false)) && !pages.iter().any(|p| p.for_calls().is_some()) {
            pages.push(&CALLS);
        }
        pages
    }

    /// The set that a device shows. One that is gone counts as the first.
    pub fn set_on(&self, device: &str) -> &str {
        self.on.get(device).or(self.on.get("")).map_or("", String::as_str)
    }

    /// Every set with its name, in order.
    pub fn sets(&self) -> Vec<(&str, String)> {
        let name = |id: &str| self.names.get(id).cloned().unwrap_or_else(|| format!("Set {}", if id.is_empty() { "1" } else { id }));
        std::iter::once("").chain(self.own.keys().map(String::as_str)).map(|id| (id, name(id))).collect()
    }

    pub fn set(&self, set: &str) -> &[Page] {
        self.own.get(set).unwrap_or(&self.pages)
    }

    /// A sign-in's part, or nothing at all.
    pub fn account(&self, of: &str, part: &str) -> &str {
        self.accounts.get(of).and_then(|a| a.get(part)).and_then(Value::as_str).unwrap_or_default().trim()
    }

    pub fn every_page(&self) -> impl Iterator<Item = &Page> {
        self.pages.iter().chain(self.own.values().flatten())
    }

    /// Is this what lies behind some page?
    pub fn scene(&self, scene: &str) -> bool {
        std::iter::once(&self.look).chain(self.looks.values()).any(|look| look.get("scene").is_some_and(|s| s == scene)) || self.every_page().any(|p| p.rest.get("scene").is_some_and(|s| s == scene))
    }

    pub fn tiles(&self) -> impl Iterator<Item = &Tile> {
        self.every_page().flat_map(|p| &p.tiles).flat_map(Tile::all)
    }

    /// What one device gets to see of it.
    pub fn for_panel(&self, device: &str) -> Value {
        let pages = self.pages(device).into_iter().map(|p| Page { tiles: p.tiles.iter().cloned().map(Tile::without_secrets).collect(), rest: p.rest.clone() });
        let set = Some(self.set_on(device)).filter(|set| self.own.contains_key(*set)).unwrap_or_default();
        let (mut look, mut glass) = (self.look.clone(), self.glass);
        if let Some(own) = self.looks.get(set) {
            // where somebody is, the fonts they brought, the lock and the calls are the same in every set
            look.retain(|k, _| ["place", "fonts", "lock", "calls"].contains(&k.as_str()));
            look.extend(own.clone());
            glass = look.remove("glass").and_then(|g| g.as_f64()).unwrap_or(0.6).clamp(0.0, 1.0);
        }
        json!({ "system": crate::os::SYSTEM, "pages": pages.collect::<Vec<_>>(), "glass": glass, "look": look, "set": set, "sets": self.sets() })
    }

    pub fn parse(text: &str) -> Option<Self> {
        let mut value: Value = serde_json::from_str(text).ok()?;
        // before there were pages, the settings were one list of names
        if value["pages"].is_null()
            && let Some(names) = value["tiles"].as_array()
        {
            let names: Vec<&str> = FIRST.into_iter().chain(["network"]).filter(|kind| names.iter().any(|n| n == kind)).collect();
            value["pages"] = json!([page(&names)]);
        }
        let before_sets = value["on"].is_null();
        let mut new: Self = serde_json::from_value(value).ok()?;
        // Bluetooth alone and Wi-Fi alone were a choice in the tile that shows both
        let split = |t: &mut Tile| {
            if t.kind == "wireless" && let Some(show @ ("bluetooth" | "wifi")) = t.options.remove("show").as_ref().and_then(Value::as_str) { t.kind = show.into() }
        };
        for t in new.pages.iter_mut().chain(new.own.values_mut().flatten()).flat_map(|p| &mut p.tiles) {
            split(t);
            t.tiles.iter_mut().for_each(split);
        }
        // before there were sets, a device got its own copy of all pages as soon as it was chosen in a list, and then missed
        // every later change. Those copies become sets to choose from, and every device shows the first one again
        if before_sets && !new.own.is_empty() {
            let bare = |pages: &[Page]| {
                let mut pages = pages.to_vec();
                pages.iter_mut().flat_map(|p| &mut p.tiles).for_each(|t| {
                    t.id.clear();
                    t.tiles.iter_mut().for_each(|t| t.id.clear());
                });
                pages
            };
            let mut seen = vec![bare(&new.pages)];
            for pages in std::mem::take(&mut new.own).into_values() {
                if !seen.contains(&bare(&pages)) {
                    seen.push(bare(&pages));
                    new.names.insert(seen.len().to_string(), format!("Set {}", seen.len()));
                    new.own.insert(seen.len().to_string(), pages);
                }
            }
        }
        new.glass = if new.glass.is_finite() { new.glass.clamp(0.0, 1.0) } else { 0.6 };
        // readings and answers find their tile by its id, so no two may share one
        let mut seen = HashSet::new();
        for tiles in new.pages.iter_mut().chain(new.own.values_mut().flatten()).map(|p| &mut p.tiles) {
            for inside in tiles.iter_mut().map(|t| &mut t.tiles) {
                inside.retain(|t| !t.id.is_empty() && seen.insert(t.id.clone()));
            }
            tiles.retain(|t| !t.id.is_empty() && seen.insert(t.id.clone()));
        }
        Some(new)
    }

    pub fn load() -> Self {
        let Ok(text) = fs::read_to_string(folder().join("settings.json")) else { return Self::default() };
        Self::parse(&text).unwrap_or_else(|| {
            eprintln!("settings.json cannot be read. It is kept as settings.broken.json");
            let _ = fs::rename(folder().join("settings.json"), folder().join("settings.broken.json"));
            Self::default()
        })
    }
}

/// Where LapControls keeps its files. LAPCONTROLS_HOME moves it, so a trial run leaves the real one alone.
pub fn folder() -> PathBuf {
    std::env::var_os("LAPCONTROLS_HOME").map_or_else(crate::os::files, PathBuf::from)
}

pub fn load<T: DeserializeOwned>(name: &str) -> Option<T> {
    serde_json::from_slice(&fs::read(folder().join(name)).ok()?).ok()
}

pub fn remove(name: &str) {
    let _ = fs::remove_file(folder().join(name));
}

/// Only this user can read the file, and a crash halfway leaves the old one whole.
pub fn save(name: &str, value: &impl Serialize) -> io::Result<()> {
    write(name, &serde_json::to_vec_pretty(value)?)
}

pub fn write(name: &str, bytes: &[u8]) -> io::Result<()> {
    static ONE_AT_A_TIME: Mutex<()> = Mutex::new(());
    let _turn = ONE_AT_A_TIME.lock();
    let (file, new) = (folder().join(name), folder().join(format!("{name}.new")));
    fs::create_dir_all(folder())?;
    let _ = fs::remove_file(&new);
    let mut options = fs::OpenOptions::new();
    options.write(true).create_new(true);
    #[cfg(unix)]
    std::os::unix::fs::OpenOptionsExt::mode(&mut options, 0o600);
    options.open(&new)?.write_all(bytes)?;
    fs::rename(new, file)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_first_versions_settings_become_a_page() {
        let s = Settings::parse(r#"{"tiles":["clock","nonsense","music","clock"],"glass":9}"#).unwrap();
        assert_eq!(s.tiles().map(|t| t.kind.as_str()).collect::<Vec<_>>(), ["music", "clock"]);
        assert_eq!((s.glass, s.lyrics, s.wifi, s.login), (1.0, false, false, true));
        assert!(!Settings::parse(r#"{"pages":[],"login":false}"#).unwrap().login, "switched off stays off");
        assert_eq!(Settings::parse(&serde_json::to_string(&s).unwrap()).unwrap(), s, "nothing is lost when saved again");
        assert!(Settings::parse("{broken").is_none());
    }

    #[test]
    fn bluetooth_and_wifi_became_tiles_of_their_own() {
        let one = |show: &str| json!({ "id": show, "kind": "wireless", "options": { "show": show, "all": false } });
        let s = Settings::parse(&json!({ "pages": [{ "tiles": [one("wifi"), { "id": "s", "kind": "stack", "tiles": [one("bluetooth")] }] }], "own": { "2": [{ "tiles": [one("both")] }] }, "on": {} }).to_string()).unwrap();
        let (home, other) = (&s.pages[0].tiles, &s.own["2"][0].tiles[0]);
        assert_eq!([&home[0].kind, &home[1].tiles[0].kind, &other.kind], ["wifi", "bluetooth", "wireless"]);
        assert!([&home[0], &home[1].tiles[0], other].iter().all(|t| t.options == *json!({ "all": false }).as_object().unwrap()));
    }

    #[test]
    fn copies_that_devices_had_become_sets_and_each_device_shows_the_set_it_should() {
        let page = |id: &str, kind: &str| json!([{ "name": "A", "tiles": [{ "id": id, "kind": kind }] }]);
        let old = json!({ "pages": page("a", "x"), "own": { "pad": page("b", "y"), "phone": page("c", "y"), "tv": page("d", "x") } });
        let mut s = Settings::parse(&old.to_string()).unwrap();
        assert_eq!((s.own.len(), s.names["2"].as_str(), s.pages("pad")[0].tiles[0].kind.as_str()), (1, "Set 2", "x"));
        s.on.insert("pad".into(), "2".into());
        let mut s = Settings::parse(&serde_json::to_string(&s).unwrap()).unwrap();
        assert_eq!((s.pages("pad")[0].tiles[0].kind.as_str(), s.pages("phone")[0].tiles[0].kind.as_str()), ("y", "x"));
        s.on = [(String::new(), "2".to_string())].into();
        assert_eq!(s.pages("phone")[0].tiles[0].kind, "y");
        s.own.clear();
        assert_eq!(s.pages("phone")[0].tiles[0].kind, "x", "a set that is gone leaves no device empty");
    }

    #[test]
    fn every_set_has_call_controls_unless_it_has_its_own_or_they_are_switched_off() {
        let count = |own: &str, look: &str| {
            let s = Settings::parse(&format!(r#"{{"pages":[{{"tiles":[]}}],"own":{{"2":[{{"tiles":[]{own}}}]}},"on":{{"pad":"2"}},"look":{look}}}"#)).unwrap();
            let told = s.for_panel("pad")["pages"].as_array().unwrap().iter().filter(|p| p["calls"] == "talk" && p["sub"] == true).count();
            (s.pages("pad").iter().filter(|p| p.for_calls().is_some()).count(), told, serde_json::to_string(&s).unwrap().contains("call-now"))
        };
        assert_eq!(count("", "{}"), (1, 1, false), "built in, and never saved among the person's pages");
        assert_eq!(count(r#","calls":"ring""#, "{}"), (1, 0, false), "their own page comes first");
        assert_eq!(count(r#","calls":"ring","hidden":true"#, "{}"), (1, 1, false), "a hidden page cannot open");
        assert_eq!(count("", r#"{"calls":false}"#), (0, 0, false));
    }

    #[test]
    fn every_set_has_its_own_look_and_the_place_goes_for_all() {
        let s = Settings::parse(r#"{"pages":[{"tiles":[]}],"own":{"2":[{"tiles":[]}],"3":[{"tiles":[]}]},"names":{"2":"Evening"},"on":{"pad":"2","tv":"3","old":"9"},
            "glass":0.9,"look":{"scene":"black","dim":5,"place":{"name":"Oslo"}},"looks":{"2":{"scene":"mac","glass":0.2}}}"#).unwrap();
        let of = |device: &str| s.for_panel(device);
        assert_eq!((&of("pad")["look"], &of("pad")["glass"]), (&json!({ "scene": "mac", "place": { "name": "Oslo" } }), &json!(0.2)));
        assert_eq!((&of("phone")["look"]["scene"], &of("phone")["glass"], &of("tv")["look"]["scene"]), (&json!("black"), &json!(0.9), &json!("black")));
        assert_eq!((&of("old")["set"], &of("pad")["sets"]), (&json!(""), &json!([["", "Set 1"], ["2", "Evening"], ["3", "Set 3"]])));
        assert!(s.scene("mac") && s.scene("black") && !s.scene("song"));
    }

    #[test]
    fn secrets_stay_here_and_every_tile_has_its_own_id() {
        let text = r#"{"accounts":{"mail":{"password":"p4ss"}},"rules":[{"then":[{"do":"command","command":"s3cret"}]}],"pages":[{"name":"A","tiles":[
            {"id":"a","kind":"x","name":"Mine","size":3,"options":{"o":1},"secret":{"key":"s3cret"},"net":{"get":"https://k3y"}},
            {"id":"a","kind":"y"},{"id":"","kind":"z"},{"id":"s","kind":"stack","tiles":[{"id":"b","kind":"x","secret":{"key":"s3cret"}}]}]}]}"#;
        let s = Settings::parse(text).unwrap();
        assert_eq!(s.tiles().map(|t| t.id.as_str()).collect::<Vec<_>>(), ["a", "s", "b"]);
        let seen = s.for_panel("any").to_string();
        assert!(!seen.contains("s3cret") && !seen.contains("k3y") && !seen.contains("p4ss"), "{seen}");
        assert_eq!(s.for_panel("any")["pages"][0]["tiles"][0], json!({ "id": "a", "kind": "x", "name": "Mine", "size": 3, "options": { "o": 1 } }));
    }
}
