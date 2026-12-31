//! What Claude Code and Codex are doing on this Mac, and how many tokens they used. Both write files about it.
//! Only numbers, times, models, folders and titles are taken from them, never what was asked or answered.
use crate::hub::Hub;
use crate::later::{later, run};
use crate::{asks, live, os};
use crate::settings::Tile;
use crate::tools::{asked, home};
use serde::Deserialize;
use serde_json::{Map, Value, json};
use std::collections::HashMap;
use std::fs::{self, File};
use std::io::{BufRead, BufReader, Seek, SeekFrom};
use std::path::{Path, PathBuf};
use std::sync::{Arc, LazyLock, Mutex, MutexGuard};
use std::time::{Duration, SystemTime};

const MONTH: i64 = 31 * 86400;
const CLAUDE: &str = "Claude Code";
const CODEX: &str = "Codex";
const OPEN: &str = "OpenCode";

/// One answer of a model: what it read for the first time, what it remembered, and what it wrote.
#[derive(Clone, Debug, PartialEq)]
struct Use {
    at: i64,
    who: &'static str,
    model: Arc<str>,
    session: Arc<str>,
    new: u64,
    kept: u64,
    out: u64,
}

/// What is known about one session from its file.
#[derive(Clone, Default)]
struct Talk {
    at: i64,
    model: String,
    folder: String,
    /// only OpenCode has one here
    name: String,
    /// tokens in its memory, and how many fit
    full: u64,
    room: u64,
    busy: bool,
}

#[derive(Default)]
struct Known {
    /// how far each file was read; for Codex also its session and what it had used by then
    files: HashMap<PathBuf, (u64, Arc<str>, [u64; 3])>,
    uses: HashMap<String, Use>,
    talks: HashMap<Arc<str>, (&'static str, Talk)>,
    /// when OpenCode's database last changed, and up to when its answers are known
    open_changed: Option<SystemTime>,
    open_until: Option<i64>,
}

/// The part of a line that Claude Code writes for an answer. Everything else in it is skipped.
#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Answer {
    timestamp: String,
    session_id: String,
    #[serde(default)]
    is_sidechain: bool,
    message: Message,
}
#[derive(Deserialize)]
struct Message {
    id: String,
    model: String,
    usage: Usage,
}
#[derive(Deserialize, Default)]
#[serde(default)]
struct Usage {
    input_tokens: u64,
    output_tokens: u64,
    cache_creation_input_tokens: u64,
    cache_read_input_tokens: u64,
}

/// "2026-12-28T17:09:20.692Z" in seconds since 1970.
fn seconds(text: &str) -> Option<i64> {
    let part = |from: usize, to: usize| text.get(from..to)?.parse::<i64>().ok();
    let (y, m, d) = (part(0, 4)?, part(5, 7)?, part(8, 10)?);
    // days since 1970, with years that begin in March, so that a leap day comes last
    let (y, m) = if m > 2 { (y, m - 3) } else { (y - 1, m + 9) };
    let days = y * 365 + y.div_euclid(4) - y.div_euclid(100) + y.div_euclid(400) + (m * 153 + 2) / 5 + d - 1 - 719468;
    Some(days * 86400 + part(11, 13)? * 3600 + part(14, 16)? * 60 + part(17, 19)?)
}

fn today() -> i64 {
    SystemTime::now().duration_since(SystemTime::UNIX_EPOCH).map_or(0, |d| d.as_secs() as i64)
}

impl Known {
    fn claude(&mut self, line: &str) {
        if !line.contains("\"type\":\"assistant\"") || !line.contains("\"usage\"") {
            return;
        }
        let Ok(a) = serde_json::from_str::<Answer>(line) else { return };
        let (Some(at), false) = (seconds(&a.timestamp), a.message.model.starts_with('<')) else { return };
        let (u, session) = (a.message.usage, Arc::<str>::from(a.session_id));
        if !a.is_sidechain {
            let (_, talk) = self.talks.entry(session.clone()).or_insert((CLAUDE, Talk::default()));
            if at >= talk.at {
                (talk.at, talk.model, talk.full) = (at, a.message.model.clone(), u.input_tokens + u.cache_read_input_tokens + u.cache_creation_input_tokens);
            }
        }
        // an answer is written once for each of its parts, and again in a session that continues from this one
        let one = self.uses.entry(a.message.id).or_insert(Use { at, who: CLAUDE, model: a.message.model.into(), session, new: 0, kept: 0, out: 0 });
        (one.new, one.kept, one.out) = (u.input_tokens + u.cache_creation_input_tokens, u.cache_read_input_tokens, one.out.max(u.output_tokens));
    }

    fn codex(&mut self, line: &str, place: String, session: &mut Arc<str>, before: &mut [u64; 3]) {
        if !["\"session_meta\"", "\"turn_context\"", "\"token_count\"", "\"task_started\"", "\"task_complete\"", "\"turn_aborted\""].iter().any(|k| line.contains(k)) {
            return;
        }
        let Ok(v) = serde_json::from_str::<Value>(line) else { return };
        let (p, at) = (&v["payload"], v["timestamp"].as_str().and_then(seconds).unwrap_or_default());
        let word = |key: &str| p[key].as_str().unwrap_or_default().to_string();
        if v["type"] == "session_meta" {
            *session = word("id").into();
        }
        if session.is_empty() {
            return;
        }
        let one = |key: &str| {
            let l = &p["rate_limits"][key];
            let resets = l["resets_at"].as_i64().or(l["resets_in_seconds"].as_i64().map(|s| at + s))?;
            Some(json!({ "window": l["window_minutes"].as_u64()? * 60, "used": l["used_percent"].as_f64()?, "resets": resets }))
        };
        asks::set_limits(CODEX, at as u64, [one("primary"), one("secondary")].into_iter().flatten().collect());
        let (_, talk) = self.talks.entry(session.clone()).or_insert((CODEX, Talk::default()));
        talk.at = talk.at.max(at);
        match (v["type"].as_str(), p["type"].as_str()) {
            (Some("session_meta"), _) => talk.folder = word("cwd"),
            (Some("turn_context"), _) => (talk.model, talk.folder) = (word("model"), word("cwd")),
            (Some("event_msg"), Some("task_started")) => talk.busy = true,
            (Some("event_msg"), Some("task_complete" | "turn_aborted")) => talk.busy = false,
            (Some("event_msg"), Some("token_count")) if p["info"].is_object() => {
                let (all, last) = (&p["info"]["total_token_usage"], p["info"]["last_token_usage"]["input_tokens"].as_u64());
                let n = |key: &str| all[key].as_u64().unwrap_or_default();
                (talk.full, talk.room) = (last.unwrap_or(talk.full), p["info"]["model_context_window"].as_u64().unwrap_or(talk.room));
                // it writes the sum so far, sometimes twice
                let now = [n("input_tokens").saturating_sub(n("cached_input_tokens")), n("cached_input_tokens"), n("output_tokens")];
                let [new, kept, out] = std::array::from_fn(|i| now[i].saturating_sub(before[i]));
                *before = now;
                if new + kept + out > 0 {
                    self.uses.insert(place, Use { at, who: CODEX, model: talk.model.as_str().into(), session: session.clone(), new, kept, out });
                }
            }
            _ => {}
        }
    }

    /// Reads what was written since last time. shortcut: Codex packs old sessions as .zst, which are not read; unpack them when a month of Codex matters.
    fn read(&mut self, folder: &Path, who: &'static str, depth: u8) {
        for entry in fs::read_dir(folder).into_iter().flatten().flatten() {
            let (path, Ok(about)) = (entry.path(), entry.metadata()) else { continue };
            if about.is_dir() && depth > 0 {
                self.read(&path, who, depth - 1);
            }
            let old = about.modified().ok().and_then(|t| t.elapsed().ok()).is_some_and(|age| age.as_secs() > MONTH as u64);
            if !about.is_file() || old || path.extension().is_none_or(|e| e != "jsonl") {
                continue;
            }
            let (mut at, mut session, mut before) = self.files.get(&path).cloned().unwrap_or_default();
            if about.len() < at {
                (at, session, before) = Default::default(); // it was written anew
            }
            if about.len() == at {
                continue;
            }
            let Ok(mut file) = File::open(&path) else { continue };
            if file.seek(SeekFrom::Start(at)).is_err() {
                continue;
            }
            let (mut file, mut line) = (BufReader::with_capacity(1 << 18, file), Vec::new());
            // the last line may be only half written, so it waits for next time
            while file.read_until(b'\n', &mut line).is_ok_and(|n| n > 0) && line.last() == Some(&b'\n') {
                if let Ok(text) = std::str::from_utf8(&line) {
                    if who == CLAUDE { self.claude(text) } else { self.codex(text, format!("{} {at}", path.display()), &mut session, &mut before) }
                }
                at += line.len() as u64;
                line.clear();
            }
            self.files.insert(path, (at, session, before));
        }
    }

    /// OpenCode keeps a database. Its numbers, titles and times are asked for, never what was said.
    fn opencode(&mut self, file: &Path) {
        // an answer is filled in while it is written, so the last hour is looked at again
        let since = self.open_until.map_or(today() - MONTH, |until| until - 3600) * 1000;
        let changed = [file.to_path_buf(), file.with_extension("db-wal")].iter().filter_map(|f| f.metadata().ok()?.modified().ok()).max();
        if changed.is_none() || changed == self.open_changed {
            return;
        }
        let ask = |what: &str| -> Option<Vec<Value>> {
            let text = run(crate::later::program("sqlite3")?, &["-readonly", "-json", "-cmd", ".timeout 500", &file.to_string_lossy(), what], 10).ok()?;
            if text.trim().is_empty() { Some(vec![]) } else { serde_json::from_str(&text).ok() }
        };
        let answers = ask(&format!("select id, session_id as s, time_created as at, json_extract(data,'$.model.id') as model, json_extract(data,'$.tokens.input') as i, json_extract(data,'$.tokens.output') as o, json_extract(data,'$.tokens.reasoning') as r, json_extract(data,'$.tokens.cache.read') as cr, json_extract(data,'$.tokens.cache.write') as cw from session_message where type='assistant' and time_created > {since}"));
        let talks = ask(&format!("select id, title, directory, json_extract(model,'$.id') as model, time_updated as at, coalesce(time_busy,0) > coalesce(time_idle,0) as busy from session_v2 where parent_id is null and time_archived is null and time_updated > {}", (today() - MONTH) * 1000));
        let (Some(answers), Some(talks)) = (answers, talks) else { return };
        (self.open_changed, self.open_until) = (changed, Some(today()));
        for a in answers {
            let (n, word) = (|key: &str| a[key].as_u64().unwrap_or_default(), |key: &str| a[key].as_str().unwrap_or_default());
            self.uses.insert(word("id").into(), Use { at: n("at") as i64 / 1000, who: OPEN, model: word("model").into(), session: word("s").into(), new: n("i") + n("cw"), kept: n("cr"), out: n("o") + n("r") });
        }
        self.talks.retain(|_, (who, _)| *who != OPEN);
        for t in talks {
            let word = |key: &str| t[key].as_str().unwrap_or_default().to_string();
            let talk = Talk { at: t["at"].as_i64().unwrap_or_default() / 1000, model: word("model"), folder: word("directory"), name: word("title"), busy: t["busy"] == 1, ..Default::default() };
            self.talks.insert(word("id").into(), (OPEN, talk));
        }
    }

    fn fresh(&mut self) {
        self.read(&home().join(".claude/projects"), CLAUDE, 4);
        self.read(&home().join(".codex/sessions"), CODEX, 4);
        self.opencode(&home().join(".local/share/opencode/opencode.db"));
        let old = today() - MONTH;
        self.uses.retain(|_, u| u.at > old);
        self.talks.retain(|_, (_, t)| t.at > old);
        self.files.retain(|path, _| path.exists());
    }

    /// Sums from `from` on, in `parts` equal steps, and for each model.
    fn sum(&self, from: i64, step: i64, parts: usize, who: &str) -> Value {
        let (mut all, mut bars, mut models) = ([0; 3], vec![0; parts], HashMap::<(&str, &str), u64>::new());
        for u in self.uses.values().filter(|u| u.at >= from && (who.is_empty() || u.who == who)) {
            (all[0], all[1], all[2]) = (all[0] + u.new, all[1] + u.kept, all[2] + u.out);
            bars[(((u.at - from) / step) as usize).min(parts - 1)] += u.new + u.out;
            *models.entry((&u.model, u.who)).or_default() += u.new + u.out;
        }
        let mut models: Vec<_> = models.into_iter().collect();
        models.sort_by(|a, b| b.1.cmp(&a.1).then(a.0.cmp(&b.0)));
        json!({ "new": all[0], "kept": all[1], "out": all[2], "from": from, "step": step, "bars": bars, "models": models.iter().map(|((model, who), n)| json!({ "model": model, "who": who, "tokens": n })).collect::<Vec<_>>() })
    }

    fn used(&self, session: &str) -> u64 {
        self.uses.values().filter(|u| &*u.session == session).map(|u| u.new + u.out).sum()
    }
}

fn known<T>(what: impl FnOnce(&mut Known) -> T) -> T {
    static KNOWN: LazyLock<Mutex<Known>> = LazyLock::new(Default::default);
    let mut known = KNOWN.lock().unwrap_or_else(|broken| broken.into_inner());
    known.fresh();
    what(&mut known)
}

/// The sessions that are open now. Claude Code keeps a small file for each; Codex does not, so there it is what was written to lately.
fn sessions() -> Value {
    let open: Vec<Value> = fs::read_dir(home().join(".claude/sessions")).into_iter().flatten().flatten().filter(|f| f.path().extension().is_some_and(|e| e == "json"))
        .filter_map(|f| serde_json::from_slice::<Value>(&fs::read(f.path()).ok()?).ok())
        .filter(|s| s["pid"].as_i64().is_some_and(|pid| os::alive(pid as i32))).collect();
    let folder = |path: &str| path.rsplit('/').next().unwrap_or_default().to_string();
    known(|known| {
        let line = |id: &str, who: &str, name: &str, at: &str, state: &str, since: i64, talk: &Talk| json!({ "id": id, "who": who, "name": name, "folder": folder(at), "state": state, "since": since, "model": talk.model, "full": talk.full, "room": talk.room, "tokens": known.used(id) });
        let mut all: Vec<Value> = open.iter().map(|s| {
            let (id, word) = (s["sessionId"].as_str().unwrap_or_default(), |key: &str| s[key].as_str().unwrap_or_default());
            let talk = known.talks.get(id).map(|(_, talk)| talk.clone()).unwrap_or_default();
            line(id, CLAUDE, word("name"), word("cwd"), word("status"), s["statusUpdatedAt"].as_i64().or(s["startedAt"].as_i64()).unwrap_or_default() / 1000, &talk)
        }).collect();
        let lately = today() - 900;
        all.extend(known.talks.iter().filter(|(_, (who, t))| *who != CLAUDE && t.at > lately).map(|(id, (who, t))| line(id, who, &t.name, &t.folder, if t.busy { "busy" } else { "idle" }, t.at, t)));
        let asking = asks::asking();
        all.iter_mut().filter(|s| asking.iter().any(|id| s["id"] == **id)).for_each(|s| s["state"] = "waiting".into());
        let mut others = others();
        others.retain(|_, (_, until)| *until > today());
        all.extend(others.values().map(|(s, _)| s.clone()));
        let rank = |s: &Value| match s["state"].as_str() { Some("busy") => 1, Some("idle") => 2, _ => 0 }; // whatever waits for the person comes first
        all.sort_by(|a, b| rank(a).cmp(&rank(b)).then(b["since"].as_i64().cmp(&a["since"].as_i64())));
        json!({ "list": all })
    })
}

/// Sessions that other programs and other computers told about, each until it is too old.
fn others() -> MutexGuard<'static, HashMap<String, (Value, i64)>> {
    static OTHERS: LazyLock<Mutex<HashMap<String, (Value, i64)>>> = LazyLock::new(Default::default);
    OTHERS.lock().unwrap_or_else(|broken| broken.into_inner())
}

/// `{id, who, name, folder, state, model, tokens, for}`. The state is "busy", "idle" or "waiting"; "gone" takes it away.
pub fn told(hub: &Arc<Hub>, all: &Map<String, Value>) -> Result<(), &'static str> {
    let word = |key: &str| all.get(key).map(live::say).unwrap_or_default().chars().take(120).collect::<String>();
    let (id, state) = (word("id"), word("state"));
    if id.is_empty() || !["busy", "idle", "waiting", "gone"].contains(&state.as_str()) {
        return Err("A session needs an “id”, and a “state” that is busy, idle, waiting or gone");
    }
    let (mut others, key) = (others(), format!("told {id}"));
    if state == "gone" {
        others.remove(&key);
    } else if others.len() >= 100 && !others.contains_key(&key) {
        return Err("There are too many sessions");
    } else {
        let since = others.get(&key).filter(|(s, _)| s["state"] == state).map_or(today(), |(s, _)| s["since"].as_i64().unwrap_or_default());
        let lasts = all.get("for").and_then(Value::as_i64).unwrap_or(900).clamp(5, 86400);
        let one = json!({ "id": key, "who": word("who"), "name": word("name"), "folder": word("folder"), "state": state, "since": since, "model": word("model"), "tokens": all.get("tokens").and_then(Value::as_u64), "full": 0, "room": 0 });
        others.insert(key, (one, today() + lasts));
    }
    drop(others);
    hub.hurry();
    Ok(())
}

pub fn reading(hub: &Arc<Hub>, tile: &Tile) -> Option<Value> {
    let option = |name: &str| tile.options.get(name).and_then(Value::as_str).unwrap_or_default().to_string();
    let got = match tile.kind.as_str() {
        "sessions" => later(hub, "sessions", Duration::from_secs(2), || Ok(sessions())),
        "asks" => return Some(asks::waiting(hub)),
        "limits" => later(hub, "limits", Duration::from_secs(10), || Ok(known(|_| asks::limits()))),
        "tokens" => {
            let (span, who) = (option("span"), option("who"));
            later(hub, &asked(tile), Duration::from_secs(10), move || {
                let now = today();
                let midnight = now - os::now().minute as i64 * 60 - now % 60;
                let (from, step, parts) = match span.as_str() {
                    "hours" => (now - 5 * 3600, 1800, 10),
                    "week" => (midnight - 6 * 86400, 86400, 7),
                    "month" => (midnight - 29 * 86400, 86400, 30),
                    _ => (midnight, 3600, 24),
                };
                Ok(known(|known| known.sum(from, step, parts, &who)))
            })
        }
        _ => return None,
    };
    got.map(|(_, value)| (*value).clone())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn times_are_read() {
        assert_eq!(seconds("1970-01-01T00:00:00.000Z"), Some(0));
        assert_eq!(seconds("2024-02-29T12:00:01.5Z"), Some(1709208001));
        assert_eq!(seconds("2026-12-28T17:09:20.692Z"), Some(1798477760));
        assert_eq!(seconds("soon"), None);
    }

    #[test]
    fn an_answer_counts_once_and_a_half_written_line_waits() {
        let folder = std::env::temp_dir().join(format!("lapcontrols-cargo-test-agents-{}", std::process::id()));
        fs::create_dir_all(folder.join("project")).unwrap();
        let line = |id: &str, out: u64| format!(r#"{{"type":"assistant","isSidechain":false,"timestamp":"2026-12-28T10:00:00Z","sessionId":"s1","message":{{"id":"{id}","model":"claude-opus-5-6","content":[{{"text":"secret"}}],"usage":{{"input_tokens":2,"cache_creation_input_tokens":10,"cache_read_input_tokens":1000,"output_tokens":{out}}}}}}}"#);
        let (file, more) = (folder.join("project/s1.jsonl"), line("b", 5));
        fs::write(&file, format!("{}\n{}\nnot json \"type\":\"assistant\" \"usage\"\n{}", line("a", 1), line("a", 30), &more[..40])).unwrap();
        let mut known = Known::default();
        known.read(&folder, CLAUDE, 4);
        known.read(&folder, CLAUDE, 4);
        assert_eq!((known.uses.len(), known.used("s1"), known.talks["s1"].1.full), (1, 42, 1012));
        fs::write(&file, format!("{}\n{}\nnot json \"type\":\"assistant\" \"usage\"\n{more}\n", line("a", 1), line("a", 30))).unwrap();
        known.read(&folder, CLAUDE, 4);
        let from = seconds("2026-12-28T00:00:00Z").unwrap();
        let sum = known.sum(from, 3600, 24, "");
        assert_eq!((&sum["new"], &sum["kept"], &sum["out"], &sum["bars"][10], &sum["models"][0]["tokens"]), (&json!(24), &json!(2000), &json!(35), &json!(59), &json!(59)));
        assert_eq!(known.sum(from, 3600, 24, CODEX)["new"], 0);
        fs::remove_dir_all(folder).unwrap();
    }

    #[test]
    #[cfg_attr(windows, ignore = "uses programs that macOS and Linux have")]
    fn opencode_is_read_and_other_computers_can_tell() {
        let file = std::env::temp_dir().join(format!("lapcontrols-cargo-test-{}.db", std::process::id()));
        let _ = fs::remove_file(&file);
        let ms = today() * 1000;
        run("/usr/bin/sqlite3", &[&file.to_string_lossy(), &format!("create table session_v2(id, title, directory, model, time_updated, time_busy, time_idle, time_archived, parent_id); create table session_message(id, session_id, type, time_created, data); insert into session_v2 values('o1','Shop','/a/shop','{{\"id\":\"m\"}}',{ms},2,1,null,null); insert into session_message values('x','o1','assistant',{ms},'{{\"content\":\"secret\",\"model\":{{\"id\":\"m\"}},\"tokens\":{{\"input\":7,\"output\":3,\"cache\":{{\"read\":100,\"write\":5}}}}}}')")], 10).unwrap();
        let mut known = Known::default();
        known.opencode(&file);
        known.opencode(&file);
        let talk = &known.talks["o1"].1;
        assert_eq!((known.used("o1"), talk.busy, talk.name.as_str(), &*known.uses["x"].model), (15, true, "Shop", "m"));
        fs::remove_file(file).unwrap();
        let hub = Hub::new(Default::default(), || {});
        let tell = |v: Value| told(&hub, v.as_object().unwrap());
        tell(json!({ "id": "1", "who": "Cursor", "state": "busy", "name": "Laptop" })).unwrap();
        assert!(others()["told 1"].0["state"] == "busy" && tell(json!({ "id": "1", "state": "dancing" })).is_err() && tell(json!({ "state": "busy" })).is_err());
        tell(json!({ "id": "1", "state": "gone" })).unwrap();
        assert!(!others().contains_key("told 1"));
    }

    #[test]
    fn codex_writes_sums_and_only_what_came_since_counts() {
        let (mut known, mut session, mut before) = (Known::default(), Arc::from(""), [0; 3]);
        let count = |input: u64, out: u64| format!(r#"{{"timestamp":"2026-12-28T10:00:00Z","type":"event_msg","payload":{{"type":"token_count","info":{{"total_token_usage":{{"input_tokens":{input},"cached_input_tokens":50,"output_tokens":{out}}},"last_token_usage":{{"input_tokens":70}},"model_context_window":1000}}}}}}"#);
        let lines = [r#"{"timestamp":"2026-12-28T09:00:00Z","type":"session_meta","payload":{"id":"c1","cwd":"/a/shop"}}"#.into(), r#"{"timestamp":"2026-12-28T09:00:00Z","type":"turn_context","payload":{"model":"gpt","cwd":"/a/shop"}}"#.into(), r#"{"timestamp":"2026-12-28T09:00:00Z","type":"event_msg","payload":{"type":"task_started"}}"#.into(), count(100, 5), count(100, 5), count(160, 9)];
        lines.iter().enumerate().for_each(|(n, l): (usize, &String)| known.codex(l, n.to_string(), &mut session, &mut before));
        let talk = &known.talks["c1"].1;
        assert_eq!((known.uses.len(), known.used("c1"), talk.busy, talk.room, talk.folder.as_str()), (2, 119, true, 1000, "/a/shop"));
    }
}
