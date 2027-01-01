//! What is playing. How each system tells it is in `os::watch_player`; the names in it are those of the helper for macOS.
use crate::{hub::Hub, lyrics, os};
use serde_json::{Map, Value, json};
use std::process::Child;
use std::sync::{Arc, Mutex};
use std::time::{Duration, SystemTime, UNIX_EPOCH};

/// the numbers macOS has for them
pub const PLAY: u64 = 0;
pub const PAUSE: u64 = 1;
pub const NEXT: u64 = 4;
pub const PREVIOUS: u64 = 5;
pub const SEEK: u64 = 24;

#[derive(Clone, Default)]
pub struct Media {
    pub title: String,
    pub artist: String,
    pub album: String,
    pub length: f64,
    position: f64,
    /// when `position` was true, in seconds since 1970
    at: f64,
    rate: f64,
    pub playing: bool,
    commands: Vec<u64>,
    /// 1 is off, 2 whole albums, 3 songs; 0 when the player doesn't say
    shuffle: u64,
    /// 1 is off, 2 this song, 3 the whole list; 0 when the player doesn't say
    repeat: u64,
    pub volume: Option<u8>,
    /// the program that plays, by its bundle
    pub app: String,
    /// its process, where the system says it
    pid: i32,
    /// where it plays: name, icon and connection
    pub out: Option<(String, &'static str, &'static str)>,
    pub lyrics: Vec<(f64, String)>,
    /// The same lines in English and in Telugu letters, or nothing where that changes nothing.
    letters: Vec<[String; 2]>,
    /// The words are still being looked for.
    searching: bool,
}

fn now() -> f64 {
    SystemTime::now().duration_since(UNIX_EPOCH).map_or(0.0, |d| d.as_secs_f64())
}

impl Media {
    fn from(p: &Map<String, Value>) -> Self {
        let words = |k: &str| p.get(k).and_then(Value::as_str).unwrap_or_default().to_string();
        let seconds = |k: &str| p.get(k).and_then(Value::as_f64).unwrap_or(0.0) / 1e6;
        let rate = p.get("playbackRate").and_then(Value::as_f64).filter(|r| *r > 0.0).unwrap_or(1.0);
        let mode = |k: &str| p.get(k).and_then(Value::as_u64).unwrap_or(0);
        let commands = p.get("supportedCommands").and_then(Value::as_array).into_iter().flatten();
        Self {
            title: words("title"),
            app: Some(words("parentApplicationBundleIdentifier")).filter(|a| !a.is_empty()).unwrap_or_else(|| words("bundleIdentifier")),
            pid: p.get("processIdentifier").and_then(Value::as_i64).unwrap_or(0) as i32,
            artist: words("artist"),
            album: words("album"),
            length: seconds("durationMicros"),
            position: seconds("elapsedTimeMicros"),
            at: seconds("timestampEpochMicros"),
            rate,
            playing: p.get("playing").and_then(Value::as_bool).unwrap_or(false),
            commands: commands.filter(|c| c["enabled"] != json!(false)).filter_map(|c| c["id"].as_u64()).collect(),
            shuffle: mode("shuffleMode"),
            repeat: mode("repeatMode"),
            ..Self::default()
        }
    }

    fn position(&self, now: f64) -> f64 {
        let moved = if self.playing && self.at > 0.0 { (now - self.at).max(0.0) * self.rate } else { 0.0 };
        let position = self.position + moved;
        if self.length > 0.0 { position.min(self.length) } else { position }
    }

    fn same_song(&self, other: &Self) -> bool {
        (&self.title, &self.artist, &self.album) == (&other.title, &other.artist, &other.album)
    }

    pub fn json(&self) -> Value {
        let can = |id| self.commands.contains(&id);
        let line = |(n, (at, words)): (usize, &(f64, String))| match self.letters.get(n) {
            Some([latin, telugu]) if !telugu.is_empty() => json!([at, words, latin, telugu]),
            Some([latin, _]) if !latin.is_empty() => json!([at, words, latin]),
            _ => json!([at, words]),
        };
        json!({
            "title": self.title, "artist": self.artist, "length": self.length, "position": self.position(now()),
            "playing": self.playing, "rate": self.rate, "volume": self.volume, "out": self.out.as_ref().map(|(name, icon, how)| json!({ "name": name, "icon": icon, "how": how })), "lyrics": self.lyrics.iter().enumerate().map(line).collect::<Vec<_>>(), "searching": self.searching, "shuffle": self.shuffle, "repeat": self.repeat,
            "can": { "play": can(PLAY) || can(PAUSE), "next": can(NEXT), "previous": can(PREVIOUS), "seek": can(SEEK) },
        })
    }
}

/// The cover as a data URL. The type comes from whatever is playing, even a web page, so only plain picture types pass.
fn cover(p: &Map<String, Value>) -> Option<String> {
    let kind = p.get("artworkMimeType")?.as_str()?;
    let data = p.get("artworkData")?.as_str()?;
    let safe = ["image/jpeg", "image/jpg", "image/png", "image/webp"].contains(&kind)
        && data.len() < 8_000_000
        && data.bytes().all(|b| b.is_ascii_alphanumeric() || b"+/=".contains(&b));
    (safe && !data.is_empty()).then(|| format!("data:{kind};base64,{data}"))
}

/// Applies one line from the Mac’s helper: a whole new state, or only what changed.
#[cfg(any(test, target_os = "macos"))]
pub fn merge(known: &mut Map<String, Value>, line: &str) -> Option<()> {
    let mut message: Value = serde_json::from_str(line).ok()?;
    let Value::Object(payload) = message["payload"].take() else { return None };
    if message["diff"] != json!(true) {
        known.clear();
    }
    for (k, v) in payload {
        if v.is_null() { known.remove(&k) } else { known.insert(k, v) };
    }
    Some(())
}


pub fn watch(hub: Arc<Hub>, child: Arc<Mutex<Option<Child>>>) {
    loop {
        os::watch_player(&child, |known| update(&hub, Media::from(known), cover(known)));
        update(&hub, Media::default(), None);
        std::thread::sleep(Duration::from_secs(3));
    }
}

/// macOS says nothing when the last player quits, so its song and its lyrics would stay.
pub fn quit(hub: &Arc<Hub>) {
    let pid = hub.read().media.pid;
    if pid > 0 && !os::alive(pid) {
        update(hub, Media::default(), None);
    }
}

fn update(hub: &Arc<Hub>, mut new: Media, art: Option<String>) {
    let (same, late, new_art) = {
        let state = hub.read();
        // some players say how long the song is a moment after its name, and without that nobody could look for its words
        (state.media.same_song(&new), state.media.length < 1.0 && new.length >= 1.0 && state.media.lyrics.is_empty(), state.art != art)
    };
    let song = new.clone();
    hub.change(if new_art { &["media", "art"] } else { &["media"] }, |s| {
        new.volume = s.media.volume;
        new.out = s.media.out.take();
        if same {
            new.lyrics = std::mem::take(&mut s.media.lyrics);
            new.letters = std::mem::take(&mut s.media.letters);
            new.searching = s.media.searching || late;
        } else {
            new.searching = !new.title.is_empty();
        }
        s.media = new;
        s.art = art;
    });
    if !same || late {
        find_lyrics(hub, song);
    }
}

fn find_lyrics(hub: &Arc<Hub>, song: Media) {
    if song.title.is_empty() {
        return;
    }
    let (online, folder, server) = {
        let s = &hub.read().settings;
        (s.lyrics, s.lyrics_folder.clone(), s.lyrics_server.clone())
    };
    // Without an album it is probably a video, and what someone watches is nobody else's business.
    let online = online && !song.artist.is_empty() && !song.album.is_empty() && song.length >= 1.0;
    let hub = hub.clone();
    std::thread::spawn(move || {
        let mut found = lyrics::own(&folder, &song.title, &song.artist);
        if found.is_empty() && online {
            found = lyrics::fetch(&server, &song.title, &song.artist, &song.album, song.length);
        }
        let letters = crate::letters::letters(&found.iter().map(|(_, words)| words.as_str()).collect::<Vec<_>>());
        let news = {
            let now = &hub.read().media;
            now.same_song(&song) && (now.searching || now.lyrics != found)
        };
        if news {
            hub.change(&["media"], |s| {
                if s.media.same_song(&song) {
                    s.media.lyrics = found;
                    s.media.letters = letters;
                    s.media.searching = false;
                }
            });
        }
    });
}

/// Where lyrics come from was changed while something plays.
pub fn lyrics_changed(hub: &Arc<Hub>) {
    let song = hub.read().media.clone();
    find_lyrics(hub, song);
}

/// Where the player last said it was, and when.
pub fn place(hub: &Hub) -> (f64, f64) {
    let media = &hub.read().media;
    (media.position, media.at)
}

/// Spotify says yes to a new place even when it is only the remote of a phone, and then nothing moves. It tells every real move,
/// so after silence the devices hear again where the song is. Other players may move without a word, so they are left alone.
pub fn check_place(hub: &Arc<Hub>, was: (f64, f64), wait: Duration) {
    if !hub.read().media.app.to_lowercase().contains("spotify") {
        return;
    }
    let hub = hub.clone();
    std::thread::spawn(move || {
        std::thread::sleep(wait);
        if place(&hub) == was {
            hub.change(&["media"], |_| {});
        }
    });
}

/// What a key can do with the music, by its word.
pub fn does(hub: &Hub, what: &str) -> bool {
    let (now, playing) = {
        let media = &hub.read().media;
        (media.position(now()), media.playing)
    };
    match what {
        "toggle" => act(hub, if playing { "pause" } else { "play" }, 0.0),
        "back" => act(hub, "seek", (now - 15.0).max(0.0)),
        "forward" => act(hub, "seek", now + 15.0),
        "again" => act(hub, "seek", 0.0),
        what => act(hub, what, 0.0),
    }
}

pub fn act(hub: &Hub, kind: &str, value: f64) -> bool {
    let command = match kind {
        "play" => PLAY,
        "pause" => PAUSE,
        "next" => NEXT,
        "previous" => PREVIOUS,
        "seek" if value.is_finite() && value >= 0.0 => {
            if crate::tools::stops(&hub.read().media) {
                return false;
            }
            return os::tell_player("seek", (value * 1e6) as u64);
        }
        // the player says what it did, so the next tap goes on from there
        "shuffle" => {
            let next = if hub.read().media.shuffle > 1 { 1 } else { 3 };
            return os::tell_player("shuffle", next);
        }
        "repeat" => {
            let next = match hub.read().media.repeat { 3 => 2, 2 => 1, _ => 3 };
            return os::tell_player("repeat", next);
        }
        "volume" if (0.0..=100.0).contains(&value) => {
            let done = os::set_volume(value as u8);
            hub.change(&["media"], |s| s.media.volume = os::volume());
            return done;
        }
        _ => return false,
    };
    os::tell_player("send", command)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn known(lines: &[&str]) -> Map<String, Value> {
        let mut known = Map::new();
        for line in lines {
            merge(&mut known, line).unwrap();
        }
        known
    }

    #[test]
    fn follows_whole_states_and_changes() {
        let m = Media::from(&known(&[
            r#"{"diff":false,"payload":{"title":"A","artist":"B","playing":true,"durationMicros":60000000,"elapsedTimeMicros":10000000,"timestampEpochMicros":100000000,"playbackRate":1.5,"supportedCommands":[{"id":0,"enabled":true},{"id":4,"enabled":false},{"id":24}]}}"#,
            r#"{"diff":true,"payload":{"title":"C","artist":null}}"#,
        ]));
        assert_eq!((m.title.as_str(), m.artist.as_str(), m.commands.clone()), ("C", "", vec![0, 24]));
        assert_eq!(m.position(110.0), 25.0);
        assert_eq!(m.position(1000.0), 60.0, "never past the end");
        let nothing = Media::from(&known(&[r#"{"diff":false,"payload":{"title":"A"}}"#, r#"{"diff":false,"payload":{}}"#]));
        assert!(nothing.title.is_empty());
        assert!(merge(&mut Map::new(), "not json").is_none());
    }

    #[test]
    fn a_cover_cannot_smuggle_anything_else() {
        let art = |kind: &str, data: &str| cover(json!({ "artworkMimeType": kind, "artworkData": data }).as_object().unwrap());
        assert_eq!(art("image/png", "aGk=").unwrap(), "data:image/png;base64,aGk=");
        assert!(art("image/svg+xml", "aGk=").is_none());
        assert!(art("image/png", "aGk=\");}").is_none());
        assert!(cover(&Map::new()).is_none());
    }

    #[test]
    fn a_song_that_stayed_is_told_again() {
        use crate::{hub::Device, settings::Settings};
        // SAFETY: every test sets the same value, before anything here reads it
        unsafe { std::env::set_var("LAPCONTROLS_HOME", std::env::temp_dir().join(format!("lapcontrols-cargo-test-{}", std::process::id()))) };
        let hub = Hub::new(Settings::parse(r#"{"pages":[]}"#).unwrap(), || {});
        hub.change(&[], |s| drop(s.devices.insert("a".into(), Device { name: "Pad".into(), state: "connected", key: "secret".into(), back: None, facts: Value::Null })));
        let (_id, _send, hears) = hub.join("secret", None, false).unwrap();
        let told = |app: &str, moves: bool| {
            hub.change(&[], |s| s.media = Media { title: "A".into(), app: app.into(), position: 5.0, at: 1.0, ..Media::default() });
            while hears.try_recv().is_ok() {}
            check_place(&hub, place(&hub), Duration::from_millis(60));
            if moves {
                hub.change(&[], |s| s.media.position = 9.0);
            }
            std::thread::sleep(Duration::from_millis(250));
            hears.try_recv().is_ok()
        };
        assert!(told("com.spotify.client", false), "it stayed, so the devices hear where it is");
        assert!(!told("com.spotify.client", true), "it moved and said so itself");
        assert!(!told("com.google.Chrome", false), "another player may have moved without a word");
    }
}
