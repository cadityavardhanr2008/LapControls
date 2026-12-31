//! Timed lyrics: from the person's own files, or from LRCLIB, a free public database, or a server that works like it.
use serde_json::Value;
use std::path::{Path, PathBuf};
use std::time::Duration;

/// The words with their times. Without times they are all at -1.
pub type Lines = Vec<(f64, String)>;

/// Looks for "Artist - Title.lrc" or "Title.lrc", in the folders inside too.
pub fn own(folder: &str, title: &str, artist: &str) -> Lines {
    let (both, only) = (bare(&format!("{artist}{title}")), bare(title));
    let home = crate::tools::home().to_string_lossy().into_owned();
    let start = folder.strip_prefix('~').map_or(PathBuf::from(folder), |rest| PathBuf::from(home + rest));
    if folder.is_empty() || only.is_empty() {
        return vec![];
    }
    let (mut look, mut second, mut left) = (vec![(start, 0)], None, 50_000);
    while let Some((at, deep)) = look.pop() {
        for file in std::fs::read_dir(at).into_iter().flatten().flatten().map(|f| f.path()) {
            left -= 1;
            if left == 0 {
                break;
            }
            if file.is_dir() && deep < 6 && !file.is_symlink() {
                look.push((file, deep + 1));
            } else if file.extension().is_some_and(|e| e.eq_ignore_ascii_case("lrc")) {
                let name = bare(&file.file_stem().unwrap_or_default().to_string_lossy());
                if name == both {
                    return read(&file);
                }
                if name == only {
                    second.get_or_insert(file);
                }
            }
        }
    }
    second.map_or(vec![], |file| read(&file))
}

fn read(file: &Path) -> Lines {
    parse(&std::fs::read_to_string(file).unwrap_or_default())
}

pub fn fetch(server: &str, title: &str, artist: &str, album: &str, length: f64) -> Lines {
    let server = if server.is_empty() { "https://lrclib.net" } else { server.trim_end_matches('/') };
    let ask = |what: &str, about: &[(&str, &str)]| -> Option<Value> {
        let call = ureq::get(format!("{server}/api/{what}")).config().timeout_global(Some(Duration::from_secs(10))).build();
        about.iter().fold(call, |call, (k, v)| call.query(k, v)).call().ok()?.body_mut().read_json().ok()
    };
    let exact = ask("get", &[("track_name", title), ("artist_name", artist), ("album_name", album), ("duration", &format!("{length:.0}"))]);
    let mut found = exact.map_or(vec![], |song| words(&song));
    if timed(&found) {
        return found;
    }
    // it only answers when all of that is written the same way, and films and singers are written in many ways
    let (plain, singer, film) = (core(title), people(artist).next().unwrap_or_default(), core(album));
    for more in [vec![("artist_name", singer)], vec![("album_name", film)], vec![]] {
        let all = ask("search", &[vec![("track_name", plain)], more].concat()).unwrap_or_default();
        let new = best(&all, title, artist, album, length);
        if timed(&new) {
            return new;
        }
        if found.is_empty() {
            found = new;
        }
    }
    found
}

fn timed(lines: &Lines) -> bool {
    lines.first().is_some_and(|(at, _)| *at >= 0.0)
}

fn words(song: &Value) -> Lines {
    let timed = parse(song["syncedLyrics"].as_str().unwrap_or_default());
    if !timed.is_empty() {
        return timed;
    }
    song["plainLyrics"].as_str().unwrap_or_default().trim().lines().map(|l| (-1.0, l.trim().to_string())).collect()
}

/// A name without what stands behind it: "Song (From “Film”)", "Song - Remastered 2011", "Song [Live]".
fn core(name: &str) -> &str {
    let short = [" (", " [", " - "].iter().filter_map(|end| name.find(end)).min().map_or(name, |at| &name[..at]).trim();
    if short.is_empty() { name } else { short }
}

fn people(names: &str) -> impl Iterator<Item = &str> {
    names.split([',', '&', ';', '/']).flat_map(|n| n.split(" feat")).map(str::trim).filter(|n| !n.is_empty())
}

fn bare(text: &str) -> String {
    text.chars().filter(|c| c.is_alphanumeric()).flat_map(char::to_lowercase).collect()
}

/// The same recording among what a search found: its name, as long to the second or two, and by somebody or from an album that is the same.
fn best(all: &Value, title: &str, artist: &str, album: &str, length: f64) -> Lines {
    let ours: Vec<String> = people(artist).map(bare).collect();
    let far = |song: &Value| (song["duration"].as_f64().unwrap_or(0.0) - length).abs();
    let same = |song: &&Value| {
        let of = |k: &str| song[k].as_str().unwrap_or_default();
        far(song) <= 2.5 && bare(core(of("trackName"))) == bare(core(title))
            && (people(of("artistName")).any(|n| ours.contains(&bare(n))) || !bare(album).is_empty() && bare(core(of("albumName"))) == bare(core(album)))
    };
    let mut fits: Vec<(&Value, Lines)> = all.as_array().into_iter().flatten().filter(same).map(|song| (song, words(song))).filter(|(_, l)| !l.is_empty()).collect();
    fits.sort_by(|(a, x), (b, y)| timed(y).cmp(&timed(x)).then(far(a).total_cmp(&far(b))));
    fits.into_iter().next().map_or(vec![], |(_, l)| l)
}

/// Reads "[01:02.50] words" lines. A line can carry several times.
fn parse(text: &str) -> Lines {
    let mut lines = Vec::new();
    for mut line in text.lines() {
        let mut times = Vec::new();
        while let Some((stamp, rest)) = line.trim_start().strip_prefix('[').and_then(|l| l.split_once(']')) {
            let time = stamp.split_once(':').and_then(|(m, s)| Some(m.parse::<u32>().ok()? as f64 * 60.0 + s.parse::<f64>().ok().filter(|s| s.is_finite())?));
            let Some(time) = time else { break };
            times.push(time);
            line = rest;
        }
        let words = line.trim();
        lines.extend(times.into_iter().map(|t| (t, if words.is_empty() { "♪".into() } else { words.to_string() })));
    }
    lines.sort_by(|a, b| a.0.total_cmp(&b.0));
    lines
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    #[ignore = "asks lrclib.net; run with: cargo test -- --ignored"]
    fn finds_a_famous_song() {
        assert!(fetch("", "Bohemian Rhapsody", "Queen", "A Night at the Opera", 354.0).len() > 20);
        assert!(fetch("", "No such song at all", "Nobody", "Nothing", 100.0).is_empty());
    }

    #[test]
    fn a_song_is_found_however_it_is_written() {
        use serde_json::json;
        let song = |name: &str, artist: &str, album: &str, duration: f64, synced: &str| json!({ "trackName": name, "artistName": artist, "albumName": album, "duration": duration, "syncedLyrics": synced, "plainLyrics": "plain" });
        let find = |all: Value| best(&all, "Tram Song (From \"Night Lines\")", "Ann Bee, Cee Dee", "Night Lines (Original Motion Picture Soundtrack)", 200.4);
        let words = |l: Lines| l.first().map(|(_, w)| w.clone()).unwrap_or_default();
        // other singers named first, another album, a second longer
        assert_eq!(words(find(json!([song("Tram Song", "CEE DEE & Ann Bee", "Hits", 201.0, "[00:01]yes")]))), "yes");
        // only the film is the same; the nearer one wins, and one with times wins over one without
        assert_eq!(words(find(json!([song("Tram Song", "Composer", "Night Lines", 200.0, ""), song("Tram Song - Lofi", "Composer", "Night Lines", 202.0, "[00:01]far"), song("tram song", "Composer", "Night lines", 200.0, "[00:01]near")]))), "near");
        // somebody else's, another recording, another song
        assert!(find(json!([song("Tram Song", "Nobody", "Other", 200.0, "[00:01]no"), song("Tram Song", "Ann Bee", "Night Lines", 260.0, "[00:01]no"), song("Tram", "Ann Bee", "Night Lines", 200.0, "[00:01]no")])).is_empty());
        assert!(find(json!({ "message": "busy" })).is_empty());
        assert_eq!([core("A - Live"), core("(Intro)"), core("Só - Tão (x)")], ["A", "(Intro)", "Só"]);
    }

    #[test]
    fn own_files_come_by_their_name() {
        let folder = std::env::temp_dir().join(format!("lapcontrols-cargo-test-lrc-{}", std::process::id()));
        std::fs::create_dir_all(folder.join("deep")).unwrap();
        std::fs::write(folder.join("deep/The Band – A Song!.lrc"), "[00:01]yes").unwrap();
        std::fs::write(folder.join("a song.LRC"), "[00:01]title only").unwrap();
        let find = |title: &str, artist: &str| own(folder.to_str().unwrap(), title, artist);
        assert_eq!(find("A song", "the band"), [(1.0, "yes".to_string())]);
        assert_eq!(find("A Song", "Others"), [(1.0, "title only".to_string())]);
        assert!(find("Nothing", "the band").is_empty() && own("", "A Song", "x").is_empty());
        std::fs::remove_dir_all(folder).unwrap();
    }

    #[test]
    fn reads_timed_lines() {
        let got = parse("[ar:Someone]\n[00:12.50] Second\n[00:03.00][01:00.00] Again [live]\n[00:20.00]\nno time\n[99999999999:0] big");
        let want = [(3.0, "Again [live]"), (12.5, "Second"), (20.0, "♪"), (60.0, "Again [live]")];
        assert_eq!(got, want.map(|(t, w)| (t, w.to_string())));
    }
}
