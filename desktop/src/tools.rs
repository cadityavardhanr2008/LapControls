//! Other programs a tile can show: containers, a command of one's own, games, and photos from a folder.
use crate::hub::Hub;
use crate::later::{finish, later, program, run};
use crate::settings::Tile;
use crate::{audio, keys, os, picture};
use serde_json::{Value, json};
use std::collections::{BTreeMap, HashMap};
use std::fs;
use std::hash::{DefaultHasher, Hash, Hasher};
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant, SystemTime};

/// The browsers whose tabs can be asked for, by their bundles.
#[cfg(target_os = "macos")]
const BROWSERS: [&str; 6] = ["com.apple.Safari", "com.google.Chrome", "com.microsoft.edgemac", "com.brave.Browser", "company.thebrowser.Browser", "com.vivaldi.Vivaldi"];

fn is_browser(app: &str) -> bool {
    #[cfg(target_os = "macos")]
    return BROWSERS.contains(&app);
    #[cfg(not(target_os = "macos"))]
    ["chrom", "edge", "brave", "vivaldi", "opera", "firefox", "librewolf", "zen"].iter().any(|name| app.to_lowercase().contains(name))
}

/// The pages where a film plays, on sites that are there for that. An address of any other site is never looked at.
pub const FILMS: &str = r"/^https:\/\/([\w-]+\.)*(netflix\.com\/([a-z-]+\/)?watch\/\d|hotstar\.com\/[^?#]*\/watch\b|(primevideo\.com|amazon\.(com|in|de|co\.uk|co\.jp)\/gp\/video|disneyplus\.com|hulu\.com|max\.com|hbomax\.com|peacocktv\.com|paramountplus\.com|tv\.apple\.com|crunchyroll\.com|zee5\.com|sonyliv\.com|jiocinema\.com|mxplayer\.in|aha\.video|sunnxt\.com|erosnow\.com|hoichoi\.tv|altt\.co\.in|lionsgateplay\.com|discoveryplus\.(com|in)|vimeo\.com|dailymotion\.com|twitch\.tv|kick\.com|plex\.tv|tubitv\.com|pluto\.tv|therokuchannel\.roku\.com|crackle\.com|fandangoathome\.com|viki\.com|viu\.com|iq\.com|wetv\.vip|bilibili\.(com|tv)|youku\.(com|tv)|kocowa\.com|hidive\.com|mubi\.com|curiositystream\.com|nebula\.tv|bbc\.co\.uk\/iplayer|itv\.com|channel4\.com|channel5\.com|10\.com\.au|10play\.com\.au|9now\.com\.au|7plus\.com\.au|sbs\.com\.au\/ondemand|abc\.net\.au|stan\.com\.au|binge\.com\.au|crave\.ca|gem\.cbc\.ca|nowtv\.com|sky\.com|canalplus\.com|arte\.tv|ardmediathek\.de|zdf\.de|joyn\.de|plus\.rtl\.de|france\.tv|tf1\.fr|raiplay\.it|rtve\.es|svtplay\.se|nrk\.no|shahid\.mbc\.net|shahid\.net|starzplay\.com|starz\.com|amcplus\.com|britbox\.com|acorn\.tv|shudder\.com|fubo\.tv|philo\.com|sling\.com|dazn\.com|fancode\.com|espn\.com|ted\.com|archive\.org)(\/[^?#]*)?\/(watch|play|player|videos?|vod|episodes?|shows?|series|serien?|tv|tv-shows|movies?|films?|filme|title|detail|details|embed|programmes?|programs|talks|sendung|iplayer|app|anime|web-series|originals|[\w-]*\d[\w-]*)([\/?#]|$))/";

/// Whether a tab has the words of the player. The two differ in spaces and signs, so only letters and digits count.
pub const NAMED: &str = r"((only) => (name) => !!name && (only(title) ? only(name).includes(only(title)) : name.includes(title)))((words) => words.toLowerCase().replace(/[^\p{L}\p{N}]+/gu, ''))";

/// Asks one browser for the tab that plays, and hands on only a video of YouTube or of a site for films. Every other address ends here.
/// Netflix may give its player other words than its tab; then its one open video is taken, if no tab at all has the words.
#[cfg(target_os = "macos")]
const TABS: &str = r"function run([id, title]) {
  try {
    const app = Application(id); if (!app.running()) return '[]';
    const tabs = app.windows.tabs, names = (id === 'com.apple.Safari' ? tabs.name() : tabs.title()).flat(), urls = tabs.url().flat(), named = NAMED;
    const tube = /^https:\/\/(www|m|music)\.youtube\.com\/watch\?/, film = FILMS;
    const mine = urls.filter((url, i) => named(names[i]) && (tube.test(url) || film.test(url))); if (mine.length) return JSON.stringify([mine.find((url) => /[?&]list=/.test(url)) || mine[0]]);
    if (names.some((n) => n && n.includes(title))) return '[]';
    const films = urls.filter((url) => film.test(url)); return JSON.stringify(films.length === 1 ? films : []);
  } catch (e) { return e.errorNumber === -1743 ? 'refused' : '[]'; }
}";

/// Finds the tab that plays and opens an address in it, or runs a script of ours in its page. Nothing about any tab comes back.
#[cfg(target_os = "macos")]
const IN_TAB: &str = r"function run([id, title, url, script]) {
  try {
    const app = Application(id), safari = id === 'com.apple.Safari'; if (!app.running()) return 'gone';
    const film = FILMS, named = NAMED, site = /^(netflix|jiohotstar\b.*)$/i.test(title); let tab, other, at;
    for (const w of app.windows()) {
      const names = safari ? w.tabs.name() : w.tabs.title();
      names.forEach((name, i) => { if (tab || !named(name)) return; const it = w.tabs[i]; if (!site || film.test(it.url())) { tab = it; at = [w, i]; } });
      if (!tab && !other) { const i = w.tabs.url().findIndex((u) => film.test(u)); if (i >= 0) { other = w.tabs[i]; at = [w, i]; } }
    }
    tab = tab || other; if (!tab) return 'gone';
    if (url === 'front') { const [w, i] = at; if (safari) w.currentTab = tab; else w.activeTabIndex = i + 1; w.index = 1; return 'done'; }
    if (url) { tab.url = url; return 'done'; }
    const ask = () => (safari ? app.doJavaScript(script, { in: tab }) : tab.execute({ javascript: script }));
    if (!script.startsWith('/* step by step */')) return ask() || 'none';
    for (let n = 0; n < 70; n++) { // between two pages there is nobody to ask
      let said; try { said = ask(); } catch (e) { if (!n || e.errorNumber === -1743) throw e; } if (said && said !== 'wait') return said; delay(0.3);
    }
    return 'missing';
  } catch (e) { return e.errorNumber === -1743 ? 'refused' : 'off'; }
}";

/// What the page that plays says itself, where its address doesn't: the season and the episode written beside the video, YouTube's own list of a playlist, or all the episodes the player of Netflix knows, of which its public page names ten in a season.
const READ: &str = r"(() => { try {
  if (/(^|\.)youtube\.com$/.test(location.hostname)) {
    const list = new URLSearchParams(location.search).get('list'), seen = new Set(), videos = [];
    for (const item of document.querySelectorAll('ytd-playlist-panel-video-renderer')) {
      const link = item.querySelector('a[href]'), name = item.querySelector('#video-title'); if (!link || !name) continue;
      const at = new URL(link.href, location).searchParams, id = at.get('v'); if (!id || !list || at.get('list') !== list || seen.has(id)) continue;
      seen.add(id); videos.push({ id, name: name.textContent.trim().slice(0, 200), number: +at.get('index') || videos.length + 1 });
    }
    const head = document.querySelector('ytd-playlist-panel-renderer h3'); return videos.length ? JSON.stringify({ videos: videos.slice(0, 300), called: head ? head.textContent.trim().slice(0, 200) : '' }) : 'none';
  }
  if (/(^|\.)netflix\.com$/.test(location.hostname)) {
    const here = +(/watch\/(\d+)/.exec(location.pathname) || [])[1], been = new Set(); let left = 40000;
    const of = (o, ...names) => { for (const box of [o, o._video, o._season, o._metadata]) for (const n of names) if (box && typeof box === 'object') { const v = box[n] ?? box['_' + n]; if (v != null && typeof v !== 'function') return v; } };
    // its shape is Netflix's own affair, so the seasons are looked for wherever they are
    const walk = (o, deep) => {
      if (!o || typeof o !== 'object' || deep > 9 || been.has(o) || left-- < 0 || o instanceof Node || o === window) return null; been.add(o);
      const seasons = of(o, 'seasons'); if (Array.isArray(seasons)) {
        const all = seasons.flatMap((s, i) => { const eps = s && of(s, 'episodes'); return Array.isArray(eps) ? eps.map((e, n) => ({ id: +of(e, 'id', 'episodeId', 'videoId'), season: +(of(s, 'seq', 'number') ?? i + 1), number: +(of(e, 'seq', 'number') ?? n + 1), name: `${of(e, 'title', 'name') ?? ''}`.slice(0, 200) })) : []; }).filter((e) => e.id && e.season && e.number);
        if (all.some((e) => e.id === here)) return all;
      }
      for (const k of Object.keys(o)) { let v; try { v = o[k]; } catch { continue; } const got = walk(v, deep + 1); if (got) return got; } return null;
    };
    const all = here && walk(window.netflix.appContext.state.playerApp.getState().videoPlayer, 0); return all ? JSON.stringify({ episodes: all.slice(0, 1500) }) : 'none';
  }
  const form = /\bS(?:eason)?\s*(\d{1,2})[^\p{L}\p{N}]{0,4}E(?:p(?:isode)?)?\.?\s*(\d{1,4})\b[\s:.,|•·–—-]*(.*)$/iu, said = (m) => JSON.stringify({ season: +m[1], episode: +m[2], ...(m[3] && { part: m[3].slice(0, 120) }) });
  const data = navigator.mediaSession && navigator.mediaSession.metadata; for (const words of data ? [data.title, data.artist, data.album] : []) { const m = form.exec(words || ''); if (m) return said(m); }
  // from the video outwards, and no further than where it is clear: a list of episodes names many
  for (let box = document.querySelector('video'); (box = box && box.parentElement);) {
    const found = new Map(); for (const e of box.querySelectorAll('*')) {
      if (e.children.length > 3 || /^(SCRIPT|STYLE)$/.test(e.tagName)) continue; const words = e.textContent.trim().replace(/\s+/g, ' '), m = words.length < 160 && form.exec(words);
      if (m) { const key = m[1] * 1000 + +m[2], had = found.get(key); if (!had || m[3].length > had[3].length) found.set(key, m); }
    }
    if (found.size) return found.size === 1 ? said([...found.values()][0]) : 'none';
  }
  return 'none';
} catch { return 'none'; } })()";

/// Moves the video of a page. Netflix stops with an error when its time is set from outside, so there its own player is asked.
/// It brings up its controls whenever its time changes: they stay unseen until they have gone again, or the mouse or a key is really used.
const MOVE: &str = r"(() => { try {
  const by = BY, to = TO;
  if (/(^|\.)netflix\.com$/.test(location.hostname)) {
    const all = window.netflix.appContext.state.playerApp.getAPI().videoPlayer, ids = all.getAllPlayerSessionIds(), player = all.getVideoPlayerBySessionId(ids.find((id) => id.startsWith('watch')) || ids[0]);
    const parts = '[data-uia^=control], [data-uia^=timeline], [data-uia=nfplayer-exit], [class*=controls-container], [class*=back-container], [class*=flag-container]';
    if (!document.getElementById('lap-quiet')) {
      const quiet = document.createElement('style'), start = Date.now(), used = ['mousemove', 'mousedown', 'keydown', 'touchstart']; quiet.id = 'lap-quiet';
      quiet.textContent = `:is(${parts}), :not(:has(video)):has(${parts}) { opacity: 0 !important; transition: none !important; }`; document.documentElement.append(quiet);
      const end = () => { clearInterval(look); quiet.remove(); used.forEach((e) => removeEventListener(e, real, true)); }, real = (e) => { if (e.type !== 'mousemove' || e.movementX || e.movementY) end(); }; used.forEach((e) => addEventListener(e, real, true));
      const look = setInterval(() => { if (Date.now() - start > 2000 && !document.querySelector(parts)) end(); }, 500);
    }
    player.seek(Math.max(0, by === null ? to * 1000 : player.getCurrentTime() + by * 1000)); return 'done';
  }
  const size = (v) => v.clientWidth * v.clientHeight, video = [...document.querySelectorAll('video')].sort((a, b) => a.paused - b.paused || size(b) - size(a))[0]; if (!video) return 'none';
  video.currentTime = Math.max(0, by === null ? to : video.currentTime + by); return 'done';
} catch (e) { return 'none'; } })()";

/// Another episode on JioHotstar, whose addresses only the page of the series knows. The tab goes there, and there the season, “View More” and the episode are pressed, a step each time this is run.
/// What isn't found within 20 seconds, or isn't there, leads back to the page it came from.
const PICK: &str = r"/* step by step */ (() => { try {
  const id = WISH, season = SEASON, episode = EPISODE, name = NAME, box = sessionStorage, series = /^(\/[a-z-]+)?\/shows\/[^/]+\/\d+/.exec(location.pathname);
  if (!/(^|\.)hotstar\.com$/.test(location.hostname) || !series) return 'wait';
  let wish = JSON.parse(box.getItem('lap-pick') || '{}');
  if (/\/watch$/.test(location.pathname)) { if (wish.id !== id) { box.setItem('lap-pick', JSON.stringify({ id, back: location.href, since: Date.now() })); location.assign(series[0]); } return 'wait'; }
  if (wish.id !== id) return 'wait';
  const away = () => { box.removeItem('lap-pick'); location.assign(wish.back); return 'missing'; }; if (Date.now() - wish.since > 20000) return away();
  const plain = (words) => words.toLowerCase().replace(/[^\p{L}\p{N}]+/gu, ''), cards = [...document.querySelectorAll('[data-testid=episode-card]')]; if (!cards.length) return 'wait';
  const at = (card) => (/\bS(\d+)\s*E(\d+)\b/.exec(card.innerText) || []).slice(1).map(Number), keys = [...cards[0].closest('[data-testid^=scroll-section]').querySelectorAll('button')], words = (key) => key.textContent.trim();
  if (at(cards[0])[0] !== season) {
    const tab = keys.find((key) => (/^\D+(\d+)$/.exec(words(key)) || [])[1] === `${season}`); if (!tab) return away();
    if (wish.season !== season) { wish.season = season; box.setItem('lap-pick', JSON.stringify(wish)); tab.click(); } return 'wait';
  }
  const card = cards.find((card) => plain(name) && card.innerText.split('\n').some((line) => plain(line) === plain(name))) || cards.find((card) => at(card)[1] === episode), link = card && card.querySelector('a[href]');
  if (link) { box.removeItem('lap-pick'); link.click(); return 'done'; }
  const more = keys.find((key) => /^view more$/i.test(words(key))); if (!more) return away();
  if (wish.seen !== cards.length) { wish.seen = cards.length; box.setItem('lap-pick', JSON.stringify(wish)); more.click(); } return 'wait';
} catch (e) { return 'wait'; } })()";

/// Turns the subtitles of a page on or off: by Netflix's own player, by a key that says so, or in the video itself.
const SUBTITLES: &str = r"(() => { try {
  if (/(^|\.)netflix\.com$/.test(location.hostname)) {
    const all = window.netflix.appContext.state.playerApp.getAPI().videoPlayer, ids = all.getAllPlayerSessionIds(), player = all.getVideoPlayerBySessionId(ids.find((id) => id.startsWith('watch')) || ids[0]);
    const now = player.getTimedTextTrack(), off = (t) => !t || t.isNoneTrack, list = player.getTimedTextTrackList(), like = (t) => (navigator.language || 'en').startsWith((t.bcp47 || '').split('-')[0] || '?');
    const to = off(now) ? window.lapSubtitles || list.find((t) => !off(t) && like(t)) || list.find((t) => !off(t)) : list.find(off); if (!to) return 'none';
    if (!off(now)) window.lapSubtitles = now; player.setTimedTextTrack(to); return 'done';
  }
  const own = document.querySelector('.ytp-subtitles-button'); if (own) { own.click(); return 'done'; }
  const size = (v) => v.clientWidth * v.clientHeight, video = [...document.querySelectorAll('video')].sort((a, b) => size(b) - size(a))[0]; if (!video) return 'none';
  const all = [...video.textTracks].filter((t) => /^(subtitles|captions)$/.test(t.kind)), on = all.filter((t) => t.mode === 'showing'); if (!all.length) return 'none';
  if (on.length) on.forEach((t) => { t.mode = 'disabled'; }); else all[0].mode = 'showing'; return 'done';
} catch (e) { return 'none'; } })()";

/// Presses the page's own key for the next or the previous episode: one that says so, or else a plain “Next” near the video.
const SKIP: &str = r"(() => { try {
  const next = NEXT, size = (v) => v.clientWidth * v.clientHeight, video = [...document.querySelectorAll('video')].sort((a, b) => size(b) - size(a))[0]; if (!video) return 'none';
  const sure = next ? /\bnext[-_ ]?(ep|video)|control-next|ytp-next-button/i : /\bprev(ious)?[-_ ]?(ep|video)|control-prev|ytp-prev-button/i, plain = next ? /^(play |skip to )?next$/i : /^(play |go to )?prev(ious)?$/i;
  const all = [...document.querySelectorAll('button, a, [role=button]')].filter((e) => !e.disabled), words = (e, names) => names.map((n) => e.getAttribute(n) || '').concat(e.textContent.length < 40 ? e.textContent.trim() : '');
  let key = all.find((e) => words(e, ['aria-label', 'title', 'data-title-no-tooltip', 'data-uia', 'data-testid', 'id', 'class']).some((w) => sure.test(w)));
  for (let box = video.parentElement, n = 0; !key && box && n < 6; box = box.parentElement, n++) key = all.find((e) => box.contains(e) && words(e, ['aria-label', 'title']).some((w) => plain.test(w)));
  if (!key) return 'none'; key.click(); return 'done';
} catch (e) { return 'none'; } })()";

/// What LapControls ever does in a page: its name, the script, and the words in it that a wish fills in.
pub const PAGES: [(&str, &str, &[&str]); 5] = [("read", READ, &[]), ("move", MOVE, &["BY", "TO"]), ("pick", PICK, &["WISH", "SEASON", "EPISODE", "NAME"]), ("subtitles", SUBTITLES, &[]), ("skip", SKIP, &["NEXT"])];
/// One of them, with what is filled in.
type Wish = (&'static str, Vec<Value>);

#[cfg(target_os = "macos")]
fn script((name, with): &Wish) -> String {
    let Some((_, text, words)) = PAGES.iter().find(|p| p.0 == *name) else { return String::new() };
    words.iter().zip(with).fold(text.to_string(), |text, (word, value)| text.replace(word, &value.to_string()))
}

/// What plays in the browser, from the address of its tab: a YouTube video and its playlist, the number of a Netflix video, or the names and numbers other sites write into it.
fn film(tabs: &str, title: &str) -> Value {
    if tabs.trim() == "refused" {
        return json!({ "title": title, "refused": true });
    }
    let tabs: Vec<String> = serde_json::from_str(tabs).unwrap_or_default();
    let Some(url) = tabs.first() else { return Value::Null };
    let fine = |id: &&str| id.chars().all(|c| c.is_ascii_alphanumeric() || "-_".contains(c));
    let part = |name: &str| url.split(['?', '&', '#']).find_map(|p| p.strip_prefix(name)).filter(fine).unwrap_or_default();
    let steps: Vec<&str> = url.split(['?', '#']).next().unwrap_or_default().split('/').skip(2).collect();
    if url.contains("youtube.com/") {
        return json!({ "title": title, "video": part("v="), "list": part("list=") });
    }
    if steps.first() == Some(&"www.netflix.com") {
        return steps.iter().position(|s| *s == "watch").and_then(|i| steps.get(i + 1)).filter(|id| fine(id)).map_or(Value::Null, |id| json!({ "title": title, "netflix": id }));
    }
    let mut said = written(&steps[1..]);
    if said.is_empty() {
        return Value::Null;
    }
    if steps[0] == "www.hotstar.com" && steps.contains(&"shows") {
        said.insert("pick".into(), true.into());
    }
    said.insert("title".into(), title.into());
    said.into()
}

/// The names and numbers in an address such as /shows/<name>/<number>/season-1/<episode>/<number>/watch or /movies/<name>/<number>.
fn written(steps: &[&str]) -> serde_json::Map<String, Value> {
    const SHOWS: [&str; 17] = ["show", "shows", "series", "tv", "tv-show", "tv-shows", "tvshows", "tv-series", "web-series", "anime", "originals", "program", "programs", "programmes", "serie", "serien", "sendung"];
    const FILMS: [&str; 6] = ["movie", "movies", "film", "films", "filme", "pelicula"];
    const SEASON: [&str; 6] = ["season", "seasons", "staffel", "temporada", "saison", "stagione"];
    const EPISODE: [&str; 6] = ["episode", "ep", "folge", "episodio", "capitulo", "episodes"];
    const NOTHING: [&str; 9] = ["watch", "details", "detail", "play", "player", "video", "videos", "online", "all"];
    let number = |word: &str| word.parse::<u32>().ok().filter(|n| (1..2000).contains(n));
    let mut said = serde_json::Map::new();
    let lower: Vec<String> = steps.iter().map(|s| s.to_lowercase()).collect();
    // season-1, season/1, season1, s01e02
    let tokens: Vec<&str> = lower.iter().flat_map(|s| s.split(|c: char| !c.is_alphanumeric())).filter(|t| !t.is_empty()).collect();
    for (i, token) in tokens.iter().enumerate() {
        for (name, words) in [("season", SEASON), ("episode", EPISODE)] {
            let near = words.iter().find_map(|w| token.strip_prefix(w)).and_then(|rest| if rest.is_empty() { number(tokens.get(i + 1)?) } else { number(rest) });
            if let Some(n) = near && !said.contains_key(name) {
                said.insert(name.into(), n.into());
            }
        }
        if let Some((s, e)) = token.strip_prefix('s').and_then(|t| t.split_once('e')).and_then(|(s, e)| Some((number(s)?, number(e)?))) {
            said.insert("season".into(), s.into());
            said.insert("episode".into(), e.into());
        }
    }
    // the words of a name, without the numbers a site puts around them; an id has capitals or no letters at all
    let name = |step: &str| {
        let mut words: Vec<&str> = step.split(['-', '_']).filter(|w| !w.is_empty()).collect();
        if let Some(end) = words.iter().position(|w| SEASON.contains(w) || EPISODE.contains(w)) {
            words.truncate(end);
        }
        let id = |w: &&str| w.len() > 4 && w.chars().any(|c| c.is_ascii_digit());
        while words.last().is_some_and(|w| id(w) || NOTHING.contains(w)) {
            words.pop();
        }
        if words.first().is_some_and(|w| id(w) || *w == "watch") {
            words.remove(0);
        }
        let name = words.join(" ");
        let good = !name.chars().any(|c| c.is_uppercase() || c == '%') && words.iter().any(|w| w.len() > 1 && w.chars().all(char::is_alphabetic));
        (good && !NOTHING.contains(&&*name)).then_some(name)
    };
    let after = |words: &[&str]| steps.iter().position(|s| words.contains(s)).map(|i| &steps[i + 1..]);
    if let Some(rest) = after(&SHOWS) && let Some((i, show)) = rest.iter().enumerate().find_map(|(i, s)| Some((i, name(s)?))) {
        said.insert("name".into(), show.into());
        if let Some(part) = rest[i + 1..].iter().find_map(|s| name(s)) {
            said.insert("part".into(), part.into());
        }
    } else if let Some(film) = after(&FILMS).and_then(|rest| rest.iter().find_map(|s| name(s))) {
        said.insert("name".into(), film.into());
        said.insert("film".into(), true.into());
    } else if said.contains_key("episode") && let Some(show) = steps.iter().find(|s| s.contains('-') && EPISODE.iter().any(|e| s.contains(e))).and_then(|s| name(s)) {
        said.insert("name".into(), show.into());
    } else if let Some(part) = steps.iter().rev().find(|s| s.contains('-')).and_then(|s| name(s)) {
        said.insert("part".into(), part.into());
    }
    said
}

fn in_tab(app: &str, title: &str, url: &str, wish: &Wish) -> Result<(), String> {
    Err(match ask_tab(app, title, url, wish)?.trim() {
        "done" => return Ok(()),
        #[cfg(not(target_os = "macos"))]
        "refused" => "Add LapControls to your browser first: on your computer, in LapControls under Permissions",
        #[cfg(target_os = "macos")]
        "refused" => "Let LapControls use your browser: System Settings, Privacy & Security, Automation",
        "off" => "Your browser has to allow it first: on your Mac, LapControls shows how, under Permissions",
        "missing" => "JioHotstar’s own list doesn’t show this episode",
        _ => "The page with the video wasn’t found",
    }.into())
}

#[cfg_attr(not(target_os = "macos"), expect(unused_variables))]
fn ask_tab(app: &str, title: &str, url: &str, wish: &Wish) -> Result<String, String> {
    #[cfg(target_os = "macos")]
    return os::script(&[&IN_TAB.replace("FILMS", FILMS).replace("NAMED", NAMED), app, title, url, &script(wish)]);
    #[cfg(not(target_os = "macos"))]
    crate::browser::ask(json!({ "do": "tab", "title": title, "url": url, "page": wish.0, "with": wish.1 }), "gone")
}

/// The address of the tab that plays, if it is one of a site for films.
#[cfg_attr(not(target_os = "macos"), expect(unused_variables))]
fn the_tab(app: &str, title: &str) -> String {
    #[cfg(target_os = "macos")]
    return os::script(&[&TABS.replace("FILMS", FILMS).replace("NAMED", NAMED), app, title]).unwrap_or_default();
    #[cfg(not(target_os = "macos"))]
    crate::browser::ask(json!({ "do": "find", "title": title }), "[]").unwrap_or_default()
}

/// Moves what plays: {by} seconds, and {to} for players that only know a place.
pub fn jump(hub: &Hub, tile: &Tile, value: &Value) -> Result<(), String> {
    let (title, app, netflix) = { let state = hub.read(); (state.media.title.clone(), state.media.app.clone(), stops(&state.media)) };
    let on = |name: &str| tile.options.get(name) == Some(&json!(true));
    let to = value["to"].as_f64().filter(|to| (0.0..1e6).contains(to)).ok_or("Nothing is playing")?;
    let by = value["by"].as_f64().filter(|by| by.abs() < 1e6);
    let inside = if on("steer") && is_browser(&app) { in_tab(&app, &title, "", &("move", vec![json!(by), json!(to)])) } else { Err(String::new()) };
    if inside.is_ok() || !netflix {
        let can = hub.read().media.json()["can"]["seek"] == true;
        if inside.is_ok() || (can && crate::media::act(hub, "seek", to)) {
            return Ok(());
        }
        return Err(inside.err().filter(|why| !why.is_empty()).unwrap_or("The player can’t do that".into()));
    }
    // the ordinary way would stop Netflix with an error, and its arrow keys bring up its own time line
    Err(inside.err().filter(|why| !why.is_empty()).unwrap_or("Netflix can only be moved with “Move the video inside its page”, in this tile’s settings".into()))
}

/// Full screen (F) or subtitles (C), by the keys that most players know.
pub fn key(hub: &Hub, tile: &Tile, key: &str) -> Result<(), String> {
    let (title, app, netflix) = { let state = hub.read(); (state.media.title.clone(), state.media.app.clone(), stops(&state.media)) };
    if key == "c" && tile.options.get("steer") == Some(&json!(true)) && !title.is_empty() && is_browser(&app) && in_tab(&app, &title, "", &("subtitles", vec![])).is_ok() {
        return Ok(());
    }
    if key == "c" && netflix {
        return Err("Netflix has no key for subtitles. They need “Move the video inside its page”, in this tile’s settings".into());
    }
    press_there(tile, &title, &app, key)
}

/// Presses a key in the player, once it really is in front, and in a browser the tab that plays.
fn press_there(tile: &Tile, title: &str, app: &str, key: &str) -> Result<(), String> {
    let place = os::place_of(app).ok_or("Nothing is playing")?;
    os::may_press()?; // before anything on the screen moves
    if tile.options.get("tabs") == Some(&json!(true)) && !title.is_empty() && is_browser(app) {
        let _ = in_tab(app, title, "front", &("", vec![])); // not found: most likely it is the only one
    }
    os::press_in(&place, key)
}

/// The wish such as “S2E5 The Buoy”.
fn pick(wish: &str) -> Option<Wish> {
    let (place, name) = wish.split_once(' ')?;
    let (season, episode) = place.strip_prefix('S')?.split_once('E')?;
    let (season, episode): (u16, u16) = (season.parse().ok()?, episode.parse().ok()?);
    let id = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).ok()?.as_millis().to_string();
    Some(("pick", vec![json!(id), json!(season), json!(episode), json!(name.chars().take(200).collect::<String>())]))
}

/// Another video, in the tab that plays now where that may be used, or else in the browser as usual.
pub fn play_there(hub: &Hub, tile: &Tile, url: &str) -> Result<(), String> {
    if let Some(wish) = pick(url) {
        let (title, app) = { let state = hub.read(); (state.media.title.clone(), state.media.app.clone()) };
        if tile.options.get("steer") != Some(&json!(true)) || title.is_empty() || !is_browser(&app) {
            return Err("This needs “Move the video inside its page”, in this tile’s settings".into());
        }
        return in_tab(&app, &title, "", &wish).inspect(|_| look_again());
    }
    if !["https://www.youtube.com/watch?v=", "https://www.netflix.com/watch/"].iter().any(|start| url.starts_with(start)) {
        return Err("The page with the video wasn’t found".into());
    }
    let (title, app) = { let state = hub.read(); (state.media.title.clone(), state.media.app.clone()) };
    let may = tile.options.get("tabs") == Some(&json!(true)) && !title.is_empty() && is_browser(&app);
    if (may && in_tab(&app, &title, url, &("", vec![])).is_ok()) || os::open(url) {
        look_again();
        Ok(())
    } else {
        Err("Your Mac couldn’t open it".into())
    }
}

/// The next or the previous one where no address is known: the page's own key, if this tile may press it, or else what the player offers.
pub fn skip(hub: &Hub, tile: &Tile, next: bool) -> Result<(), String> {
    let (title, app) = { let state = hub.read(); (state.media.title.clone(), state.media.app.clone()) };
    let may = tile.options.get("steer") == Some(&json!(true)) && !title.is_empty() && is_browser(&app);
    let inside = if may { in_tab(&app, &title, "", &("skip", vec![json!(next)])) } else { Err(String::new()) };
    if inside.is_ok() || crate::media::act(hub, if next { "next" } else { "previous" }, 0.0) {
        look_again();
        return Ok(());
    }
    Err("The player can’t do that".into())
}

/// Since when this title plays; empty after a wish for another video, which may well come under the same title.
static SINCE: Mutex<Option<Since>> = Mutex::new(None);

struct Since {
    title: String,
    length: f64,
    at: Instant,
    /// Every new video is a new question, so nobody gets the answer for the one before it.
    round: u64,
}

/// What the tabs said last, and what they said before a wish for another video: right after it, the old page is still there.
static LAST: Mutex<Value> = Mutex::new(Value::Null);
static BEFORE: Mutex<Option<(Value, Instant)>> = Mutex::new(None);

/// The round of what plays now, and whether it has only just begun. Netflix and JioHotstar have the same title for everything, but hardly the same length.
fn round(since: &mut Option<Since>, title: &str, length: f64, by_length: bool) -> (u64, bool) {
    static ROUND: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);
    match since {
        Some(s) if s.title == title && !(by_length && s.length > 0.0 && length > 0.0 && (s.length - length).abs() > 20.0) => {
            if length > 0.0 {
                s.length = length; // a live one grows bit by bit
            }
        }
        _ => *since = Some(Since { title: title.into(), length, at: Instant::now(), round: ROUND.fetch_add(1, std::sync::atomic::Ordering::Relaxed) }),
    }
    since.as_ref().map_or((0, true), |s| (s.round, s.at.elapsed() < Duration::from_secs(20)))
}

fn look_again() {
    *BEFORE.lock().unwrap_or_else(|broken| broken.into_inner()) = Some((LAST.lock().unwrap_or_else(|broken| broken.into_inner()).clone(), Instant::now()));
    *SINCE.lock().unwrap_or_else(|broken| broken.into_inner()) = None;
}

/// What the last look at the tabs found: the title it was for, and whether that was Netflix.
static FOUND: Mutex<(String, bool)> = Mutex::new((String::new(), false));

/// Netflix in a browser stops with an error when its time is set from outside.
pub fn stops(now: &crate::media::Media) -> bool {
    let found = FOUND.lock().unwrap_or_else(|broken| broken.into_inner());
    is_browser(&now.app) && (now.title.trim().eq_ignore_ascii_case("netflix") || (found.1 && found.0 == now.title))
}

pub fn reading(hub: &Arc<Hub>, tile: &Tile) -> Option<Value> {
    let number = |name: &str, first: u64| tile.options.get(name).and_then(Value::as_u64).unwrap_or(first);
    let option = |name: &str| tile.options.get(name).and_then(Value::as_str).unwrap_or_default();
    match tile.kind.as_str() {
        "keys" => return Some(keys::reading(hub, tile)),
        "wireless" | "bluetooth" | "wifi" => return later(hub, "wireless", Duration::from_secs(6), || Ok(json!({ "bluetooth": os::bluetooth(), "wifi": os::wifi() }))).map(|(_, v)| (*v).clone()),
        "slider" => {
            let what = Some(option("what")).filter(|w| !w.is_empty()).unwrap_or("volume");
            let value = keys::level_of(hub, what, option("app"));
            return Some(value.map_or(json!({ "problem": "Your Mac can’t change this right now" }), |v| json!({ "value": v, "off": match what { "volume" => os::muted(), "mic" => os::mic_off() == Some(true), _ => false } })));
        }
        "outputs" => {
            let side = |input: bool| os::ways(input).iter().map(|w| json!({ "id": w.uid, "name": w.name, "icon": w.icon, "on": w.on, "level": w.level })).collect::<Vec<_>>();
            return Some(json!({ "out": side(false), "in": side(true) }));
        }
        "mic" => return Some(os::mic_off().map_or(json!({ "problem": "Your Mac has no microphone" }), |off| json!({ "off": off, "used": !os::listeners().is_empty() }))),
        "sleep" => return Some(json!({ "left": audio::sleeping() })),
        "trackpad" | "numpad" | "typing" => return Some(json!({ "may": os::can_press() })),
        "screen" => return Some(json!({ "may": os::may_see(), "press": os::can_press() })),
        "radio" => return Some(json!({ "on": os::on_air().map(|(address, heard)| json!({ "address": address, "heard": heard })) })),
        kind => if let Some(sound) = audio::reading(kind) { return Some(sound) },
    }
    let got = match tile.kind.as_str() {
        "obs" => return Some(crate::obs::reading(hub)),
        "mail" => {
            let part = |name: &str| tile.secret.get(name).and_then(Value::as_str).unwrap_or_default().to_string();
            let (host, user, password, folder, most) = (part("host"), part("user"), part("password"), option("box").to_string(), number("count", 15) as usize);
            if [&host, &user, &password].iter().any(|w| w.is_empty()) {
                return Some(json!({ "problem": "Add your mail server, address and app password in this tile’s settings" }));
            }
            later(hub, &format!("mail {host} {user} {folder} {most}"), Duration::from_secs(120), move || crate::mail::unread(&host, &user, &password, if folder.is_empty() { "INBOX" } else { &folder }, most))
        }
        "docker" => later(hub, "docker", Duration::from_secs(4), containers),
        "watching" if ["online", "tabs"].iter().all(|name| tile.options.get(*name) == Some(&json!(true))) => {
            let (title, app, playing, length) = { let state = hub.read(); (state.media.title.clone(), state.media.app.clone(), state.media.playing, state.media.length) };
            if title.is_empty() || !playing || !is_browser(&app) {
                return None;
            }
            // A tab gets its title a moment after the video begins, so at first it is looked for again and again.
            // Netflix goes on to the next episode under the same title, so only YouTube is ever left in peace.
            // An advertisement on YouTube has a length of its own under the title of the video.
            let by_length = LAST.lock().unwrap_or_else(|broken| broken.into_inner())["video"].is_null();
            let (round, new) = round(&mut SINCE.lock().unwrap_or_else(|broken| broken.into_inner()), &title, length, by_length);
            let inside = tile.options.get("steer") == Some(&json!(true));
            let found = { let found = FOUND.lock().unwrap_or_else(|broken| broken.into_inner()); found.0 == title && !found.1 };
            let looking = json!({ "tube": null, "looking": true });
            let still = looking.clone();
            later(hub, &format!("tabs {round} {title}"), Duration::from_secs(if new { 3 } else if found { 300 } else { 12 }), move || {
                let tube = film(&the_tab(&app, &title), &title);
                if tube["list"].as_str().is_some_and(|l| !l.is_empty()) || tube["netflix"].is_string() { // without a playlist it is looked at again soon, as one may be opened for the same video
                    *FOUND.lock().unwrap_or_else(|broken| broken.into_inner()) = (title, tube["netflix"].is_string());
                }
                if BEFORE.lock().unwrap_or_else(|broken| broken.into_inner()).as_ref().is_some_and(|(old, at)| at.elapsed() < Duration::from_secs(6) && !tube.is_null() && *old == tube) {
                    return Ok(looking);
                }
                *LAST.lock().unwrap_or_else(|broken| broken.into_inner()) = tube.clone();
                let mut tube = tube;
                // a single video says all there is to know in its address, and the list of a series is read once for each episode
                static LIST: Mutex<Option<(Value, serde_json::Map<String, Value>)>> = Mutex::new(None);
                if inside && tube["refused"].is_null() && tube["list"] != "" && let Some(tube) = tube.as_object_mut() {
                    // some pages take the words away with their controls, and then what they said of this very video still holds
                    let id = tube.get("netflix").cloned().unwrap_or_else(|| json!([&*tube, length]));
                    let known = LIST.lock().unwrap_or_else(|broken| broken.into_inner()).clone().filter(|(of, _)| *of == id).map(|(_, said)| said);
                    let ask = || serde_json::from_str::<serde_json::Map<String, Value>>(&ask_tab(&app, tube["title"].as_str().unwrap_or_default(), "", &("read", vec![])).unwrap_or_default()).ok();
                    let said = if id.is_string() { known.or_else(ask) } else { ask().or(known) }.unwrap_or_default();
                    if !said.is_empty() {
                        *LIST.lock().unwrap_or_else(|broken| broken.into_inner()) = Some((id, said.clone()));
                    }
                    tube.extend(said);
                }
                Ok(json!({ "tube": tube }))
            })
            .or_else(|| Some((0, Arc::new(still))))
        }
        "command" => {
            let command = tile.secret.get("command").and_then(Value::as_str).unwrap_or_default().to_string();
            if command.trim().is_empty() {
                return Some(json!({ "problem": "Write a command in the settings" }));
            }
            later(hub, &asked(tile), Duration::from_secs(number("every", 60).max(1)), move || {
                let mut shell = os::shell(&command);
                shell.current_dir(home());
                let (text, failed) = finish(shell, 60).map_or_else(|why| (why, true), |text| (text, false));
                Ok(json!({ "text": text.trim_end().chars().take(16000).collect::<String>(), "failed": failed }))
            })
        }
        "games" => later(hub, "games", Duration::from_secs(300), || Ok(games())),
        "photos" => {
            let folder = tile.secret.get("folder").and_then(Value::as_str).unwrap_or("~/Pictures").to_string();
            let mix = tile.options.get("mix").and_then(Value::as_bool).unwrap_or(true);
            later(hub, &asked(tile), Duration::from_secs(number("every", 30).max(5)), move || next_photo(&folder, mix))
        }
        _ => return None,
    };
    got.map(|(_, value)| (*value).clone())
}

/// Two tiles with the same options share what comes of it.
pub fn asked(tile: &Tile) -> String {
    format!("{} {} {}", tile.kind, Value::Object(tile.options.clone()), Value::Object(tile.secret.clone()))
}

pub fn home() -> PathBuf {
    std::env::home_dir().unwrap_or_default()
}

// ---- containers
fn docker() -> Result<PathBuf, String> {
    program("docker").or_else(|| program("podman")).ok_or("Docker isn’t installed on this computer".into())
}

fn containers() -> Result<Value, String> {
    let text = run(docker()?, &["ps", "-a", "--format", "{{json .}}"], 15).map_err(|_| "Docker isn’t running")?;
    Ok(text.lines().filter_map(container).collect())
}

/// Docker and Podman write the same things a little differently.
fn container(line: &str) -> Option<Value> {
    let c: Value = serde_json::from_str(line).ok()?;
    let name = c["Names"].as_str().or(c["Names"][0].as_str())?;
    let label = "com.docker.compose.project";
    let project = c["Labels"][label].as_str().or_else(|| c["Labels"].as_str()?.split(',').find_map(|l| l.strip_prefix(label)?.strip_prefix('=')));
    Some(json!({ "name": name, "image": c["Image"], "on": c["State"] == "running", "state": c["State"], "note": c["Status"], "project": project }))
}

pub fn container_do(name: &str, what: &str) -> Result<Value, String> {
    let safe = !name.starts_with('-') && !name.is_empty() && name.bytes().all(|b| b.is_ascii_alphanumeric() || b"_.-".contains(&b));
    if !safe || !["start", "stop", "restart"].contains(&what) {
        return Err(String::new());
    }
    run(docker()?, &[what, name], 40).map(|_| Value::Null)
}

// ---- games
/// Steam writes `"name" "value"` lines, with braces around groups.
fn pairs(text: &str) -> impl Iterator<Item = (&str, &str)> {
    text.lines().filter_map(|line| {
        let mut parts = line.split('"');
        Some((parts.nth(1)?, parts.nth(1)?))
    })
}

fn games() -> Value {
    let steam = os::steam();
    let mut libraries = vec![steam.join("steamapps")];
    if let Ok(text) = fs::read_to_string(steam.join("steamapps/libraryfolders.vdf")) {
        libraries.extend(pairs(&text).filter(|(k, _)| *k == "path").map(|(_, v)| Path::new(&v.replace("\\\\", "\\")).join("steamapps")));
    }
    let mut all: HashMap<String, Value> = HashMap::new();
    for file in libraries.iter().filter_map(|l| fs::read_dir(l).ok()).flatten().flatten().map(|f| f.path()) {
        let manifest = file.file_name().is_some_and(|n| n.to_string_lossy().starts_with("appmanifest_"));
        let Some(text) = manifest.then(|| fs::read_to_string(&file).ok()).flatten() else { continue };
        let about: HashMap<_, _> = pairs(&text).collect();
        if let (Some(id), Some(name)) = (about.get("appid"), about.get("name"))
            && *id != "228980" // Steam's own shared files
        {
            let played: u64 = about.get("LastPlayed").and_then(|t| t.parse().ok()).unwrap_or(0);
            all.insert(id.to_string(), json!({ "id": format!("steam:{id}"), "name": name, "played": played }));
        }
    }
    let mut all: Vec<Value> = all.into_values().chain(os::games().into_iter().map(|a| json!({ "id": a.id, "name": a.name, "played": 0 }))).collect();
    all.sort_by(|a, b| b["played"].as_u64().cmp(&a["played"].as_u64()).then_with(|| a["name"].as_str().cmp(&b["name"].as_str())));
    json!({ "list": all })
}

pub fn play(id: &str) -> bool {
    match id.strip_prefix("steam:").and_then(|n| n.parse::<u64>().ok()) {
        Some(n) => os::open(&format!("steam://rungameid/{n}")),
        None => os::games().iter().any(|a| a.id == id) && os::open_app(id),
    }
}

/// The icons that were given out, and a mark of how each looked.
static SHOWN: Mutex<BTreeMap<String, u64>> = Mutex::new(BTreeMap::new());

fn mark(png: &[u8]) -> u64 {
    let mut hash = DefaultHasher::new();
    png.hash(&mut hash);
    hash.finish()
}

/// Which of the icons that were given out look different now.
fn changed(icons: impl Fn(&[String]) -> Vec<Option<Vec<u8>>>) -> Vec<String> {
    let before = SHOWN.lock().unwrap_or_else(|broken| broken.into_inner()).clone();
    let ids: Vec<_> = before.keys().cloned().collect();
    let now: Vec<_> = before.iter().zip(icons(&ids)).map(|((id, old), png)| (id, old, png.map_or(0, |png| mark(&png)))).filter(|(_, old, new)| *old != new).map(|(id, _, new)| (id.clone(), new)).collect();
    SHOWN.lock().unwrap_or_else(|broken| broken.into_inner()).extend(now.iter().cloned());
    now.into_iter().map(|(id, _)| id).collect()
}

/// What is quick to see of a new icon: the style of them all, and when each program was last changed.
fn traces() -> Vec<(String, [Option<SystemTime>; 3])> {
    let ids: Vec<_> = SHOWN.lock().unwrap_or_else(|broken| broken.into_inner()).keys().cloned().collect();
    let when = |path: &Path| fs::metadata(path).and_then(|m| m.modified()).ok();
    let of = |id: String| { let at = Path::new(&id); let all = [when(at), when(&at.join("Contents/Info.plist")), when(&at.join("Icon\r"))]; (id, all) };
    std::iter::once((os::style(), [None; 3])).chain(ids.into_iter().map(of)).collect()
}

/// Every second the traces are looked at. After a new one, and now and then because no trace catches everything, the icons themselves are.
pub fn icons(hub: &Hub) {
    os::icon(""); // it remembers the style that this program began with
    let (mut before, mut next, mut until) = (vec![], Instant::now(), Instant::now());
    loop {
        std::thread::sleep(Duration::from_secs(1));
        if !hub.watched() || hub.read().away {
            continue;
        }
        let (now, from) = (traces(), Instant::now());
        // an icon that was given out for the first time is no new one
        if now.iter().any(|(id, when)| before.iter().any(|(b, old)| b == id && old != when)) || now[0] != *before.first().unwrap_or(&now[0]) {
            until = from + Duration::from_secs(12); // the system draws them anew one by one
        }
        before = now;
        if from < next && from > until {
            continue;
        }
        let new = os::tidy(|| changed(os::icons));
        next = Instant::now() + Duration::from_secs(5).max(from.elapsed() * 100);
        if !new.is_empty() {
            hub.say(&json!({ "icons": new }));
        }
    }
}

/// The picture of a program or a game, by its id.
pub fn cover(id: &str) -> Option<String> {
    let Some(n) = id.strip_prefix("steam:").and_then(|n| n.parse::<u64>().ok()) else {
        let png = os::icon(id)?;
        SHOWN.lock().unwrap_or_else(|broken| broken.into_inner()).insert(id.into(), mark(&png));
        return Some(picture("image/png", &png));
    };
    let cache = os::steam().join("appcache/librarycache");
    let named = |f: &PathBuf| f.file_name().is_some_and(|n| n.to_string_lossy().contains("library_600x900") || n.to_string_lossy().contains("library_capsule"));
    let old = cache.join(format!("{n}_library_600x900.jpg"));
    let file = if old.is_file() { Some(old) } else { files(&cache.join(n.to_string()), 3).into_iter().find(named) };
    fs::read(file?).ok().map(|jpg| picture("image/jpeg", &jpg))
}

// ---- photos
fn files(folder: &Path, depth: usize) -> Vec<PathBuf> {
    let mut all = vec![];
    for file in fs::read_dir(folder).into_iter().flatten().flatten().map(|f| f.path()) {
        let name = file.file_name().unwrap_or_default().to_string_lossy();
        if name.starts_with('.') || name.ends_with("library") || all.len() > 20000 {
            continue;
        }
        if file.is_dir() {
            if depth > 0 {
                all.extend(files(&file, depth - 1));
            }
        } else {
            all.push(file);
        }
    }
    all.sort();
    all
}

fn next_photo(folder: &str, mix: bool) -> Result<Value, String> {
    static AT: std::sync::Mutex<usize> = std::sync::Mutex::new(0);
    let folder = folder.strip_prefix("~/").map_or_else(|| PathBuf::from(folder), |rest| home().join(rest));
    let kinds = ["jpg", "jpeg", "png", "heic", "webp", "gif", "tif", "tiff"];
    let photos: Vec<_> = files(&folder, 5).into_iter().filter(|f| f.extension().is_some_and(|e| kinds.contains(&e.to_string_lossy().to_lowercase().as_str()))).collect();
    if photos.is_empty() {
        return Ok(json!({}));
    }
    for _ in 0..5 {
        let n = if mix { getrandom::u32().map_err(|e| e.to_string())? as usize } else { let mut at = AT.lock().unwrap_or_else(|b| b.into_inner()); *at += 1; *at - 1 };
        let photo = &photos[n % photos.len()];
        if let Some(jpg) = os::smaller(photo, 1600) {
            return Ok(json!({ "picture": picture("image/jpeg", &jpg), "name": photo.file_stem().unwrap_or_default().to_string_lossy() }));
        }
    }
    Err("These pictures can’t be read".into())
}

/// Keeps the picture behind the panel the same as the one on this computer's desktop, while a page wants that. It goes nowhere else.
pub fn wallpaper(hub: &Arc<Hub>) {
    const NAME: &str = ":wallpaper";
    let (wanted, have) = {
        let state = hub.read();
        (state.newest().scene("mac") || state.settings.scene("mac"), state.kept.contains_key(NAME))
    };
    if !wanted {
        if have {
            hub.keep(NAME, Value::Null);
        }
        return;
    }
    static LAST: std::sync::Mutex<Option<(PathBuf, Option<std::time::SystemTime>)>> = std::sync::Mutex::new(None);
    let to = hub.clone();
    later(hub, "wallpaper", Duration::from_secs(5), move || {
        let file = os::wallpaper().ok_or("This wallpaper can’t be read")?;
        let now = Some((file.clone(), fs::metadata(&file).and_then(|m| m.modified()).ok()));
        let mut last = LAST.lock().unwrap_or_else(|b| b.into_inner());
        if *last != now || to.kept(NAME).is_null() {
            to.keep(NAME, picture("image/jpeg", &os::smaller(&file, 1920).ok_or("This wallpaper can’t be read")?).into());
            *last = now;
        }
        Ok(Value::Null)
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The scripts themselves, with a made-up browser in place of the real call, so that a test can never read or touch somebody's tabs.
    #[cfg(target_os = "macos")]
    fn made_up(script: &str, fake: &str, words: &[&str]) -> String {
        let script = script.replace("FILMS", FILMS).replace("NAMED", NAMED).replace("Application(id)", "made_up(id)");
        assert!(script.contains("made_up(id)") && !script.contains("Application("));
        let script = format!("function made_up() {{ {fake} }} {script}");
        run("/usr/bin/osascript", &[&["-l", "JavaScript", "-e", &script], words].concat(), 20).unwrap().trim().to_string()
    }

    #[test]
    fn another_video_under_the_same_title_is_a_new_question() {
        let mut since = None;
        let mut ask = |title: &str, length: f64, by_length: bool| round(&mut since, title, length, by_length).0;
        let first = ask("Netflix", 2900.0, true);
        assert!([ask("Netflix", 2900.0, true), ask("Netflix", 0.0, true), ask("Netflix", 2905.0, true), ask("Netflix", 2920.0, true)].iter().all(|r| *r == first)); // still loading, or live
        let second = ask("Netflix", 3500.0, true);
        assert!(second != first && ask("Harbour walk", 600.0, false) != second);
        let video = ask("Harbour walk", 600.0, false);
        assert_eq!(ask("Harbour walk", 15.0, false), video); // an advertisement
        assert_ne!(ask("Netflix", 3500.0, true), second); // the same title again, later
    }

    #[cfg(target_os = "macos")]
    #[test]
    fn only_the_video_that_plays_is_taken_from_the_tabs() {
        let tabs = |film: &str, name: &str| format!("return {{ running: () => true, windows: {{ tabs: {{ name: () => [['Mail', '{name}'], ['Bank']], title() {{ return this.name(); }}, url: () => [['https://mail.example/', '{film}'], ['https://bank.example/?u=https://www.youtube.com/watch?v=x']] }} }} }};");
        let ask = |url: &str, name: &str, title: &str| film(&made_up(TABS, &tabs(url, name), &["com.google.Chrome", title]), title);
        let tube = "https://www.youtube.com/watch?v=bbb&list=PL1_x-2&index=2";
        assert_eq!(ask(tube, "(3) Harbour walk - YouTube", "Harbour walk"), json!({ "title": "Harbour walk", "video": "bbb", "list": "PL1_x-2" }));
        assert_eq!(ask(tube, "Harbour walk | Part 2 - YouTube", "Harbour  walk |  part 2")["list"], "PL1_x-2"); // the player keeps spaces that the tab drops
        assert_eq!((ask(tube, "Harbour walk - YouTube", "A song"), ask(tube, "Harbour walk - YouTube", "Bank")), (Value::Null, Value::Null));
        assert_eq!(ask("https://www.youtube.com/watch?v=c%2F&list=../x", "Odd one", "Odd one"), json!({ "title": "Odd one", "video": "", "list": "" }));
        let netflix = "https://www.netflix.com/watch/70001?trackId=9";
        assert_eq!(ask(netflix, "Netflix", "Netflix"), json!({ "title": "Netflix", "netflix": "70001" }));
        assert_eq!(ask(netflix, "Netflix", "The Lighthouse Shift")["netflix"], "70001"); // the player says more than the tab
        assert_eq!((ask(netflix, "Netflix", "Mail"), ask("https://www.netflix.com/browse", "Netflix", "Netflix")), (Value::Null, Value::Null));
        assert_eq!(ask("https://www.hotstar.com/in/shows/slow-tram-home/6207/the-bridge/1000/watch", "JioHotstar", "JioHotstar"), json!({ "title": "JioHotstar", "name": "slow tram home", "part": "the bridge", "pick": true }));
        assert_eq!(ask("https://www.hotstar.com/in/movies/low-tide/77/watch", "JioHotstar", "JioHotstar"), json!({ "title": "JioHotstar", "name": "low tide", "film": true }));
        let some = |url: &str| { let mut got = ask(url, "Player", "Player"); got.as_object_mut().map(|o| o.remove("title")); got };
        for (url, want) in [
            ("https://www.zee5.com/tv-shows/details/night-ferry/0-6-4z5123/season-2-episode-7-the-buoy/0-1-6z5/watch", json!({ "name": "night ferry", "season": 2, "episode": 7 })),
            ("https://www.sonyliv.com/shows/night-ferry-1700000123/the-buoy-1000456789", json!({ "name": "night ferry", "part": "the buoy" })),
            ("https://www.mxplayer.in/show/watch-night-ferry/season-1/the-buoy-online-9f3e2a1b77", json!({ "name": "night ferry", "season": 1, "part": "the buoy" })),
            ("https://www.viki.com/videos/1204v-night-ferry-episode-5", json!({ "name": "night ferry", "episode": 5 })),
            ("https://www.crunchyroll.com/watch/GZ7UV8KWZ/the-buoy", json!({ "part": "the buoy" })),
            ("https://tubitv.com/movies/312345/low-tide", json!({ "name": "low tide", "film": true })),
            ("https://www.bbc.co.uk/iplayer/episode/m001x/night-ferry-s02e03", json!({ "season": 2, "episode": 3 })),
            ("https://www.disneyplus.com/play/0b1c-22", Value::Null),
            ("https://bank.example/shows/night-ferry/watch", Value::Null),
            ("https://www.crunchyroll.com.evil.example/watch/x/the-buoy", Value::Null),
        ] {
            let got = some(url);
            for (k, v) in want.as_object().into_iter().flatten() { assert_eq!(&got[k], v, "{k} of {url}: {got}"); }
            assert_eq!(got.is_null(), want.is_null(), "{url}: {got}");
        }
        assert_eq!(made_up(TABS, "return { running: () => false };", &["com.apple.Safari", "x"]), "[]");
        assert_eq!(film(&made_up(TABS, "throw Object.assign(new Error(), { errorNumber: -1743 });", &["com.apple.Safari", "x"]), "x")["refused"], true);
    }

    #[cfg(target_os = "macos")]
    #[test]
    fn another_video_and_a_jump_reach_only_the_tab_that_plays() {
        // two windows; Netflix is open twice, and only one of the two plays something
        let fake = "const tab = (name, url) => ({ name: () => name, address: url, get url() { return () => this.address; }, set url(to) { this.address = to; made_up.log = (made_up.log || '') + name + ' ' + url + ' > ' + to; } });
            const tabs = (all) => Object.assign(all, { name: () => all.map((t) => t.name()), title: () => all.map((t) => t.name()), url: () => all.map((t) => t.address) });
            const windows = [{ tabs: tabs([tab('Mail', 'https://mail.example/'), tab('Netflix', 'https://www.netflix.com/browse')]) }, { tabs: tabs([tab('Netflix', 'https://www.netflix.com/watch/1')]) }];
            return { running: () => true, windows: () => windows, doJavaScript: (script, { in: tab }) => tab.address + ' ' + script };";
        let ask = |title: &str, url: &str| made_up(IN_TAB, fake, &["com.apple.Safari", title, url, "script"]);
        assert_eq!((ask("Netflix", "").as_str(), ask("Mail", "").as_str()), ("https://www.netflix.com/watch/1 script", "https://mail.example/ script"));
        assert_eq!(ask("Netflix", "https://www.netflix.com/watch/2"), "done");
        // a wish in steps: the page is asked again while it says “wait” or is not there, and only the first refusal counts
        let steps = |first: &str| made_up(IN_TAB, &format!("let n = 0; const tab = {{ url: () => 'https://www.hotstar.com/in/shows/a/1/watch', execute() {{ return [() => {first}, () => {{ throw new Error('between two pages'); }}, () => null, () => 'done'][n++](); }} }}; return {{ running: () => true, windows: () => [{{ tabs: Object.assign([tab], {{ title: () => ['JioHotstar'], url: () => [tab.url()] }}) }}] }};"), &["com.google.Chrome", "JioHotstar", "", PICK]);
        assert_eq!((steps("'wait'").as_str(), steps("'missing'").as_str(), steps("{ throw new Error('no scripts'); }").as_str()), ("done", "missing", "off"));
        let wish = script(&pick("S2E11 The \"Buoy\" </script>").unwrap());
        assert!(wish.contains("season = 2, episode = 11, name = \"The \\\"Buoy\\\" </script>\"") && pick("https://www.netflix.com/watch/1").is_none() && pick("S2Ex a").is_none());
        let front = |id: &str| made_up(&IN_TAB.replace("return 'done'; }\n    if (url)", "return [w.index, w.currentTab && w.currentTab.address, w.activeTabIndex].join(' '); }\n    if (url)"), fake, &[id, "Netflix", "front", ""]);
        assert_eq!((front("com.apple.Safari"), front("com.google.Chrome")), ("1 https://www.netflix.com/watch/1 ".trim().into(), "1  1".into()));
        assert_eq!(made_up(IN_TAB, "return { running: () => true, windows: () => [] };", &["com.apple.Safari", "x", "", "s"]), "gone");
        assert_eq!(made_up(IN_TAB, "throw Object.assign(new Error(), { errorNumber: 12 });", &["com.google.Chrome", "x", "", "s"]), "off");

        let keys = |all: &str, next: bool| run("/usr/bin/osascript", &["-l", "JavaScript", "-e", &format!("const pressed = [], key = (o) => ({{ textContent: '', getAttribute: (n) => o[n], click: () => pressed.push(o.id) }}), keys = [{all}].map(key), player = {{ contains: (e) => e !== keys[0], parentElement: null }}, document = {{ querySelectorAll: (q) => (q === 'video' ? [{{ clientWidth: 9, clientHeight: 9, parentElement: player }}] : keys) }}; const said = {}; [said, pressed].join(' ')", SKIP.replace("NEXT", &next.to_string()))], 20).unwrap().trim().to_string();
        let (rows, plain, sure) = ("{ id: 'rows', 'aria-label': 'Next' }", "{ id: 'plain', title: 'Next' }", "{ id: 'sure', 'data-uia': 'control-next' }");
        assert_eq!(keys(&format!("{rows}, {plain}, {sure}"), true), "done sure"); // the arrow of a row of pictures is not it
        assert_eq!((keys(&format!("{rows}, {plain}"), true), keys(&format!("{rows}, {sure}"), false)), ("done plain".into(), "none ".trim().into()));
        let words = |world: &str| run("/usr/bin/osascript", &["-l", "JavaScript", "-e", &format!("{world} const said = [{SUBTITLES}, now(), {SUBTITLES}, now()]; said.join(' ')")], 20).unwrap().trim().to_string();
        assert_eq!(words("const navigator = { language: 'en-IN' }, list = [{ isNoneTrack: true, id: 'off' }, { id: 'hi', bcp47: 'hi' }, { id: 'en', bcp47: 'en' }]; let on = list[0]; const now = () => on.id, location = { hostname: 'www.netflix.com' }, player = { getTimedTextTrack: () => on, getTimedTextTrackList: () => list, setTimedTextTrack: (t) => { on = t; } }, window = { netflix: { appContext: { state: { playerApp: { getAPI: () => ({ videoPlayer: { getAllPlayerSessionIds: () => ['watch-2'], getVideoPlayerBySessionId: () => player } }) } } } } };"), "done en done off");
        assert_eq!(words("const track = { kind: 'subtitles', mode: 'disabled' }, now = () => track.mode, location = { hostname: 'video.example' }, document = { querySelector: () => null, querySelectorAll: () => [{ clientWidth: 9, clientHeight: 9, textTracks: [track] }] };"), "done showing done disabled");
        let page = |world: &str, by: Option<f64>, to: f64| run("/usr/bin/osascript", &["-l", "JavaScript", "-e", &format!("{world} const said = {}; [said, at].join(' ')", script(&("move", vec![json!(by), json!(to)])))], 20).unwrap().trim().to_string();
        let flix = "let at = 60000; const document = { getElementById: () => ({}) }, location = { hostname: 'www.netflix.com' }, player = { getCurrentTime: () => at, seek: (t) => { at = t; } }, window = { netflix: { appContext: { state: { playerApp: { getAPI: () => ({ videoPlayer: { getAllPlayerSessionIds: () => ['motion-1', 'watch-2'], getVideoPlayerBySessionId: (id) => id === 'watch-2' && player } }) } } } } };";
        assert_eq!((page(flix, Some(10.0), 70.0), page(flix, Some(-90.0), 0.0), page(flix, None, 5.0)), ("done 70000".into(), "done 0".into(), "done 5000".into()));
        let other = "const all = [{ paused: true, clientWidth: 900, clientHeight: 500, currentTime: 1 }, { paused: false, clientWidth: 300, clientHeight: 200, currentTime: 30 }], at = { toString: () => all.map((v) => v.currentTime).join() }, location = { hostname: 'video.example' }, document = { querySelectorAll: () => all };";
        assert_eq!((page(other, Some(-10.0), 0.0), page(other, None, 90.0)), ("done 1,20".into(), "done 1,90".into()));
    }

    #[test]
    fn containers_of_docker_and_podman_look_the_same() {
        let docker = container(r#"{"Names":"web-1","Image":"nginx","State":"running","Status":"Up 2 hours","Labels":"a=b,com.docker.compose.project=shop,c=d"}"#).unwrap();
        let podman = container(r#"{"Names":["web-1"],"Image":"nginx","State":"running","Status":"Up 2 hours","Labels":{"com.docker.compose.project":"shop"}}"#).unwrap();
        assert_eq!(docker, podman);
        assert_eq!((&docker["name"], &docker["project"], &docker["on"]), (&json!("web-1"), &json!("shop"), &json!(true)));
        for (name, what) in [("-v", "start"), ("a;b", "start"), ("", "start"), ("a", "rm")] {
            assert!(container_do(name, what).is_err());
        }
    }

    #[test]
    fn steam_files_are_understood() {
        let text = "\"AppState\"\n{\n\t\"appid\"\t\t\"620\"\n\t\"name\"\t\t\"Portal 2\"\n\t\"UserConfig\"\n\t{\n\t}\n}";
        assert_eq!(pairs(text).collect::<Vec<_>>(), [("appid", "620"), ("name", "Portal 2")]);
    }

    #[test]
    fn the_wallpaper_can_be_read() {
        let small = os::smaller(&os::wallpaper().unwrap(), 200).unwrap();
        assert_eq!(small[..3], [0xff, 0xd8, 0xff]);
    }

    #[test]
    fn an_icon_that_changed_is_told_once() {
        SHOWN.lock().unwrap().extend([("a".into(), mark(b"old")), ("b".into(), mark(b"same"))]);
        let look = |ids: &[String]| ids.iter().map(|id| match id.as_str() { "a" => Some(b"new".to_vec()), "b" => Some(b"same".to_vec()), _ => None }).collect();
        let ours = |all: Vec<String>| all.into_iter().filter(|id| id == "a" || id == "b").collect::<Vec<_>>();
        assert_eq!(ours(changed(look)), ["a"]);
        assert!(ours(changed(look)).is_empty());
        assert_eq!(ours(changed(|ids| vec![None; ids.len()])), ["a", "b"]); // both programs were taken off
    }

    #[test]
    fn photos_are_found_and_made_smaller() {
        let folder = std::env::temp_dir().join(format!("lapcontrols-cargo-test-photos-{}", std::process::id()));
        fs::create_dir_all(folder.join("inside")).unwrap();
        assert_eq!(next_photo(&folder.to_string_lossy(), true), Ok(json!({})));
        let icon = os::installed().iter().find_map(|a| os::icon(&a.id)).unwrap();
        fs::write(folder.join("inside/Tree.png"), icon).unwrap();
        fs::write(folder.join("notes.txt"), "no picture").unwrap();
        let photo = next_photo(&folder.to_string_lossy(), true).unwrap();
        assert!(photo["name"] == "Tree" && photo["picture"].as_str().unwrap().starts_with("data:image/jpeg;base64,/9j/"));
        fs::remove_dir_all(folder).unwrap();
    }
}
