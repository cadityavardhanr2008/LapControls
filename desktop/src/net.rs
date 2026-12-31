//! Asks other computers for what tiles show. Only what the settings window wrote down for a tile is ever asked.
use crate::hub::Hub;
use crate::later::{self, later};
use serde_json::{Value, json};
use std::io::Read;
use std::sync::{Arc, LazyLock};
use std::time::{Duration, Instant};

const MOST: u64 = 6 << 20;

static WEB: LazyLock<ureq::Agent> = LazyLock::new(|| agent(false));
/// For computers at home whose certificate nobody else vouches for. Only where the person said so for that one tile.
static OWN: LazyLock<ureq::Agent> = LazyLock::new(|| agent(true));

fn agent(own: bool) -> ureq::Agent {
    let limits = ureq::Agent::config_builder().timeout_global(Some(Duration::from_secs(20))).user_agent("LapControls");
    limits.tls_config(ureq::tls::TlsConfig::builder().disable_verification(own).build()).http_status_as_error(false).build().into()
}

/// A request is {url, method, headers, body, as, own, auth}. The answer is JSON, or "text", a "calendar", a "netflix" page, the "tube" page of a video, an "image" or only the "status" when it asks for that.
pub fn fetch(request: &Value) -> Result<Value, String> {
    let web = if request["own"] == true { &OWN } else { &WEB };
    let (url, kind, start) = (request["url"].as_str().unwrap_or_default(), request["as"].as_str().unwrap_or("json"), Instant::now());
    let mut call = ureq::http::Request::builder().uri(url).method(request["method"].as_str().unwrap_or("GET"));
    for (name, value) in request["headers"].as_object().into_iter().flatten() {
        call = call.header(name, value.as_str().unwrap_or_default());
    }
    let wrong = |_| "This address isn’t right".to_string();
    if request["auth"] == "spotify" {
        if !crate::spotify::is_theirs(url) {
            return Err("Only Spotify gets Spotify’s key".into());
        }
        call = call.header("authorization", format!("Bearer {}", crate::spotify::key()?));
    }
    let answer = match &request["body"] {
        Value::Null => web.run(call.body(()).map_err(wrong)?),
        Value::String(text) => web.run(call.body(text.clone()).map_err(wrong)?),
        body => web.run(call.header("content-type", "application/json").body(body.to_string()).map_err(wrong)?),
    };
    let ms = start.elapsed().as_millis() as u64;
    if kind == "status" {
        return Ok(match answer {
            Ok(answer) => json!({ "status": answer.status().as_u16(), "ms": ms }),
            Err(e) => json!({ "status": 0, "ms": ms, "why": e.to_string() }),
        });
    }
    let host = url.split('/').nth(2).unwrap_or(url);
    let mut answer = answer.map_err(|_| format!("{host} doesn’t answer"))?;
    match answer.status().as_u16() {
        200..300 => {}
        403 if request["auth"] == "spotify" => return Err("Spotify refused this. You need Premium, and your app at Spotify must have you under User Management".into()),
        401 | 403 => return Err(format!("{host} refused the sign-in")),
        404 => return Err(format!("{host} doesn’t have this")),
        429 => return Err(format!("{host} was asked too often. It will be asked again soon")),
        status => return Err(format!("{host} answered with error {status}")),
    }
    let picture = answer.headers().get("content-type").and_then(|t| t.to_str().ok()).filter(|t| t.starts_with("image/")).map(str::to_string);
    let mut bytes = Vec::new();
    let size = answer.body_mut().as_reader().take(MOST + 1).read_to_end(&mut bytes).map_err(|_| format!("{host} stopped halfway"))?;
    if size as u64 > MOST {
        return Err(format!("{host} sent more than fits"));
    }
    match kind {
        "calendar" => Ok(format!("{}\n{}", request["mark"].as_str().unwrap_or_default(), coming(&String::from_utf8_lossy(&bytes), &last_month())).into()),
        "netflix" => series(&String::from_utf8_lossy(&bytes)).ok_or_else(|| format!("{host} sent something else than expected")),
        "tube" => tube(&String::from_utf8_lossy(&bytes)).ok_or_else(|| format!("{host} sent something else than expected")),
        "text" => Ok(String::from_utf8_lossy(&bytes).into()),
        "image" => Ok(crate::picture(&picture.ok_or_else(|| format!("{host} didn’t send a picture"))?, &bytes).into()),
        _ if bytes.is_empty() => Ok(json!({})),
        _ => serde_json::from_slice(&bytes).map_err(|_| format!("{host} sent something else than expected")),
    }
}

/// Of the public page of a Netflix title only its name, its episodes, or of a film its trailers and those like it: a megabyte would be a lot for the device.
fn series(page: &str) -> Option<Value> {
    let page = page.replace("\\x", "\\u00");
    // the page writes everything as JSON; the text ends at the first quotation mark that isn't escaped
    let words = |from: &str, name: &str| {
        let text = &from[from.find(&format!("\"{name}\":\""))? + name.len() + 3..];
        serde_json::Deserializer::from_str(text).into_iter::<String>().next()?.ok()
    };
    let number = |from: &str, name: &str| serde_json::Deserializer::from_str(&from[from.find(&format!("\"{name}\":"))? + name.len() + 3..]).into_iter::<u64>().next()?.ok();
    // its pictures lie on servers near you, whose names differ; this one name knows them all
    let near = |url: &str| Some(format!("https://occ.a.nflxso.net/{}", url.strip_prefix("https://")?.split_once(".nflxso.net/")?.1));
    let art = |from: &str, name: &str| {
        near(&words(&from[from.find(&format!("\"{name}\":{{"))?..], "url")?)
    };
    let main = ["Show", "Movie"].iter().find_map(|kind| page.find(&format!("\"videos\":[{{\"__typename\":\"{kind}\",\"title\":")))?;
    let (mut episodes, mut season, mut from) = (Vec::<Value>::new(), 0, 0);
    for one in page.split("\"__typename\":\"Episode\"").skip(1) {
        let (id, n) = (number(one, "videoId"), number(one, "number"));
        if let (Some(id), Some(n)) = (id, n) && !episodes.iter().any(|e| e["id"] == id) {
            episodes.push(json!({ "id": id, "season": 1, "number": n, "name": words(one, "title"), "runtime": number(one, "runtimeSec").map(|s| s / 60), "summary": words(one, "shortSynopsis"), "image": art(one, "merchStill300") }));
        }
        // a season says its own number after its episodes; one without a number is counted
        if let Some(label) = words(one, "numberLabelV2") {
            season = label.rsplit(' ').next().and_then(|n| n.parse().ok()).unwrap_or(season + 1);
            episodes[from..].iter_mut().for_each(|e| e["season"] = json!(season));
            from = episodes.len();
        }
    }
    // these two are whole pieces of JSON
    let part = |name: &str| -> Value { page.split_once(&format!("\"{name}\":")).and_then(|(_, rest)| serde_json::Deserializer::from_str(rest).into_iter().next()?.ok()).unwrap_or_default() };
    let some = |from: &Value, art: &str| from["videoId"].is_u64().then(|| json!({ "id": from["videoId"], "name": from["title"], "seconds": from["runtimeSec"], "image": from[art]["url"].as_str().and_then(near) }));
    let trailers: Vec<_> = part("trailers")["edges"].as_array().into_iter().flatten().filter_map(|t| some(&t["node"], "artwork")).collect();
    let like: Vec<_> = part("similarVideos").as_array().into_iter().flatten().filter_map(|t| some(t, "boxshot300")).collect();
    Some(json!({ "name": words(&page[main..], "title")?, "image": art(&page[main..], "billboardOrStoryArt960"), "episodes": episodes, "trailers": trailers, "like": like }))
}

/// Of the page of a YouTube video only the playlist it belongs to and what is written under it.
fn tube(page: &str) -> Option<Value> {
    fn next<T: serde::de::DeserializeOwned>(page: &str, after: &str) -> Option<T> {
        serde_json::Deserializer::from_str(&page[page.find(after)? + after.len()..]).into_iter::<T>().next()?.ok()
    }
    let all: Value = next(page, "var ytInitialData = ")?;
    let list = &all["contents"]["twoColumnWatchNextResults"]["playlist"]["playlist"];
    let text = |v: &Value| v["simpleText"].as_str().map(str::to_string).or_else(|| Some(v["runs"].as_array()?.iter().filter_map(|r| r["text"].as_str()).collect()));
    let videos: Vec<_> = list["contents"].as_array()?.iter().map(|v| &v["playlistPanelVideoRenderer"]).filter(|v| v["videoId"].is_string()).collect();
    // a long list comes as a piece around the video, and only the one that plays is marked instead of numbered
    let first = videos.iter().enumerate().find_map(|(i, v)| text(&v["indexText"])?.parse::<usize>().ok()?.checked_sub(i)).unwrap_or(1);
    let videos: Vec<_> = videos.iter().enumerate().map(|(i, v)| json!({ "id": v["videoId"], "name": text(&v["title"]), "number": first + i, "length": text(&v["lengthText"]) })).collect();
    Some(json!({ "name": list["title"], "total": list["totalVideos"], "videos": videos, "about": next::<String>(page, "\"shortDescription\":") }))
}

/// The first day of last month, as 20260131: what ended before it no longer matters to a calendar.
fn last_month() -> String {
    let day = crate::os::now().day;
    let part = |n: usize| day.split('-').nth(n).and_then(|p| p.parse::<u32>().ok()).unwrap_or(1);
    let (year, month) = if part(1) == 1 { (part(0) - 1, 12) } else { (part(0), part(1) - 1) };
    format!("{year:04}{month:02}01")
}

/// Of a calendar file only what a tile shows, and nothing that is long over: no notes, guests or attachments leave the Mac.
fn coming(words: &str, since: &str) -> String {
    const KEEP: [&str; 10] = ["DTSTART", "DTEND", "DURATION", "RRULE", "EXDATE", "RECURRENCE-ID", "UID", "SUMMARY", "LOCATION", "STATUS"];
    let whole = words.replace("\r\n", "\n").replace("\n ", "").replace("\n\t", "");
    let mut out = String::new();
    for event in whole.split("BEGIN:VEVENT").skip(1).filter_map(|e| e.split("END:VEVENT").next()) {
        let named = |line: &&str| line.split([':', ';']).next().is_some_and(|name| KEEP.contains(&name));
        let mut inside = false; // an alarm in it has a description and a duration of its own
        let outside = |line: &&str| {
            inside = line.starts_with("BEGIN:") || inside;
            let out = !inside;
            inside = inside && !line.starts_with("END:");
            out
        };
        let lines: Vec<_> = event.lines().filter(outside).filter(named).collect();
        let start = |name: &str| lines.iter().find(|l| l.starts_with(name)).and_then(|l| l.rsplit(':').next()).unwrap_or_default();
        let last = [start("DTSTART"), start("DTEND")].into_iter().max().unwrap_or_default();
        if last >= since || lines.iter().any(|l| l.starts_with("RRULE") || l.starts_with("RECURRENCE-ID")) {
            out += &format!("BEGIN:VEVENT\n{}\nEND:VEVENT\n", lines.join("\n"));
        }
    }
    out
}

/// The answers to all of a tile's requests, if one of them is new since `seen`. Tiles that ask the same share the answer.
pub fn answers(hub: &Arc<Hub>, net: &Value, seen: &mut u64) -> Option<Value> {
    let requests = net["get"].as_array().filter(|r| !r.is_empty())?;
    let every = Duration::from_secs(net["every"].as_u64().unwrap_or(60).max(1));
    let got: Vec<_> = requests.iter().map(|r| (r.clone(), r.to_string())).map(|(r, key)| later(hub, &key, every, move || fetch(&r))).collect();
    let got: Vec<_> = got.into_iter().collect::<Option<_>>()?;
    let version = got.iter().fold(0u64, |a, (version, _)| a.wrapping_mul(31).wrapping_add(*version));
    if std::mem::replace(seen, version) == version {
        return None;
    }
    Some(if let [(_, one)] = &got[..] { (**one).clone() } else { got.iter().map(|(_, value)| (**value).clone()).collect() })
}

/// Something was just changed there, so what was known about it is old.
pub fn again(hub: &Hub, net: &Value) {
    for request in net["get"].as_array().into_iter().flatten() {
        later::again(&request.to_string());
    }
    hub.hurry();
}

/// A panel wants more from a place its tile is allowed to ask, such as the picture that belongs to an answer.
pub fn more(net: &Value, url: &str) -> Result<Value, String> {
    let places = net["allow"].as_array().into_iter().flatten();
    let place = places.into_iter().find(|p| p["start"].as_str().is_some_and(|start| start.len() > 8 && url.starts_with(start)));
    let place = place.ok_or("This tile may not ask there")?;
    fetch(&json!({ "url": url, "as": place["as"], "headers": place["headers"], "own": place["own"] }))
}

/// One of the things a tile can do elsewhere, with what the panel chose put into it: {value}, or {name} of an object.
pub fn call(net: &Value, name: &str, value: &Value) -> Result<Value, String> {
    let request = net["calls"].get(name).ok_or("This tile can’t do that")?;
    fetch(&fill(request, value, ""))
}

fn fill(request: &Value, value: &Value, place: &str) -> Value {
    match request {
        Value::Object(o) => o.iter().map(|(k, v)| (k.clone(), fill(v, value, k))).collect(),
        Value::Array(a) => a.iter().map(|v| fill(v, value, place)).collect(),
        Value::String(text) => {
            if text == "{value}" && place != "url" {
                return value.clone();
            }
            let word = |v: &Value| v.as_str().map_or_else(|| v.to_string(), str::to_string);
            let safe = |v: &Value| if place == "url" { escaped(&word(v)) } else { word(v) };
            let mut out = text.replace("{value}", &safe(value));
            for (k, v) in value.as_object().into_iter().flatten() {
                if *text == format!("{{{k}}}") && place != "url" {
                    return v.clone();
                }
                out = out.replace(&format!("{{{k}}}"), &safe(v));
            }
            out.into()
        }
        other => other.clone(),
    }
}

/// Nothing a panel sends can change which address is asked, only fill in the blank.
pub fn escaped(text: &str) -> String {
    text.bytes().map(|b| if b.is_ascii_alphanumeric() || b"-_.~".contains(&b) { (b as char).to_string() } else { format!("%{b:02X}") }).collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Write;
    use std::net::TcpListener;
    use std::sync::atomic::{AtomicU64, Ordering::Relaxed};

    #[test]
    #[ignore = "asks netflix.com; run with: cargo test -- --ignored"]
    fn a_public_film_has_trailers_and_films_like_it() {
        let got = fetch(&json!({ "url": "https://www.netflix.com/title/81458416", "as": "netflix" })).unwrap();
        let fine = |part: &str| got[part].as_array().is_some_and(|all| all.len() > 2 && all.iter().all(|v| v["name"].is_string() && v["image"].is_string()));
        assert!(got["episodes"] == json!([]) && fine("trailers") && fine("like"), "{got}");
    }

    #[test]
    #[ignore = "asks youtube.com; run with: cargo test -- --ignored"]
    fn a_public_mix_is_read_from_youtube_itself() {
        let got = fetch(&json!({ "url": "https://www.youtube.com/watch?v=dQw4w9WgXcQ&list=RDdQw4w9WgXcQ", "as": "tube" })).unwrap();
        assert!(got["videos"].as_array().unwrap().len() > 10 && got["videos"][0]["name"].is_string(), "{got}");
    }

    #[test]
    fn a_netflix_page_becomes_its_name_and_episodes() {
        let episode = |id: u32, n: u32, name: &str| format!(r#"{{"__typename":"EpisodeEdge","node":{{"__typename":"Episode","videoId":{id},"number":{n},"runtimeSec":2640,"shortSynopsis":"The keeper\x27s \"lamp\"","title":"{name}","art":{{"width":3}}}}}}"#);
        let page = format!(r#"<script>x = {{"videos":[{{"__typename":"Movie","videoId":5,"title":"Other"}}],"videos":[{{"__typename":"Show","title":"Slow\x20Tram Home","videoId":9,"seasons":[{},{},"numberLabelV2":"Season\x201",{},"numberLabelV2":"Season\x202"]}}]"#, episode(11, 1, "Fog"), episode(12, 2, "Low\\x20Tide"), episode(21, 1, "The Bridge"));
        let got = series(&page).unwrap();
        assert_eq!((&got["name"], got["episodes"].as_array().unwrap().len()), (&json!("Slow Tram Home"), 3));
        assert_eq!(got["episodes"][1], json!({ "id": 12, "season": 1, "number": 2, "name": "Low Tide", "runtime": 44, "summary": "The keeper's \"lamp\"", "image": null }));
        let still = r#","merchStill300":{"__typename":"Image","url":"https:\x2F\x2Focc-0-1-2.1.nflxso.net\x2Fdnm\x2Fa.jpg?r=1"}"#; // whatever server it names, one known address is used
        let with = |url: &str| series(&page.replacen(r#""number":1,"#, &format!(r#""number":1{url},"#), 1)).unwrap()["episodes"][0]["image"].clone();
        assert_eq!((with(still), with(&still.replace("occ-0-1-2.1.nflxso.net", "evil.example"))), (json!("https://occ.a.nflxso.net/dnm/a.jpg?r=1"), Value::Null));
        assert_eq!((&got["episodes"][2]["season"], &got["episodes"][2]["name"]), (&json!(2), &json!("The Bridge")));
        let film = r#""videos":[{"__typename":"Movie","title":"Low Tide"}],"trailers":{"edges":[{"__typename":"SupplementalEdge","node":{"__typename":"Supplemental","artwork":{"__typename":"Image","url":"https:\x2F\x2Focc-0-1-2.1.nflxso.net\x2Ft.jpg"},"runtimeSec":82,"title":"Teaser:\x20Low Tide","type":"TEASER","videoId":31}}]},"similarVideos":[{"__typename":"Movie","videoId":41,"title":"Fog","boxshot300":{"__typename":"Image","url":"https:\x2F\x2Focc-0-1-2.1.nflxso.net\x2Fb.jpg"}},{"__typename":"Show","videoId":42,"title":"Slow Tram Home"}],"trending":[{"__typename":"Movie","title":"Not like it"},{"__typename":"Movie","videoId":43,"title":"Nor this"}]"#;
        let film = series(film).unwrap();
        assert_eq!(film["trailers"], json!([{ "id": 31, "name": "Teaser: Low Tide", "seconds": 82, "image": "https://occ.a.nflxso.net/t.jpg" }]));
        assert_eq!(film["like"], json!([{ "id": 41, "name": "Fog", "seconds": null, "image": "https://occ.a.nflxso.net/b.jpg" }, { "id": 42, "name": "Slow Tram Home", "seconds": null, "image": null }]));
        assert_eq!((series("<html>nothing</html>"), series(r#""videos":[{"__typename":"Movie","title":"Low Tide""#).unwrap()["episodes"].clone()), (None, json!([])));
    }

    #[test]
    fn a_youtube_page_becomes_its_playlist() {
        let video = |id: &str, n: &str, name: &str| format!(r#"{{"playlistPanelVideoRenderer":{{"videoId":"{id}","title":{{"simpleText":"{name}"}},"indexText":{{"simpleText":"{n}"}},"lengthText":{{"simpleText":"2:01"}}}}}}"#);
        let page = format!(r#"<script>var ytInitialPlayerResponse = {{"videoDetails":{{"shortDescription":"By the \"harbour\""}}}};</script><script>var ytInitialData = {{"contents":{{"twoColumnWatchNextResults":{{"playlist":{{"playlist":{{"title":"Walks","totalVideos":250,"contents":[{},{},{{"messageRenderer":{{}}}}]}}}}}}}}}};</script>"#, video("aaa", "▶", "Fog"), video("bbb", "41", "Low tide"));
        let got = tube(&page).unwrap();
        assert_eq!(got, json!({ "name": "Walks", "total": 250, "about": "By the \"harbour\"", "videos": [{ "id": "aaa", "name": "Fog", "number": 40, "length": "2:01" }, { "id": "bbb", "name": "Low tide", "number": 41, "length": "2:01" }] }));
        assert_eq!((tube("<html>"), tube("var ytInitialData = {\"contents\":{}};")), (None, None));
    }

    /// A web server that answers every request with what `say` makes of it.
    fn server(say: impl Fn(&str) -> String + Send + 'static) -> String {
        let door = TcpListener::bind("127.0.0.1:0").unwrap();
        let at = format!("http://{}", door.local_addr().unwrap());
        std::thread::spawn(move || {
            for stream in door.incoming() {
                let mut stream = stream.unwrap();
                let mut text = [0; 4096];
                let size = stream.read(&mut text).unwrap();
                let _ = stream.write_all(say(&String::from_utf8_lossy(&text[..size])).as_bytes());
            }
        });
        at
    }

    fn page(status: &str, body: &str) -> String {
        format!("HTTP/1.1 {status}\r\ncontent-type: image/png\r\ncontent-length: {}\r\nconnection: close\r\n\r\n{body}", body.len())
    }

    #[test]
    fn a_calendar_keeps_only_what_is_shown() {
        let words = "BEGIN:VCALENDAR\r\nBEGIN:VEVENT\r\nDTSTART:20200101T100000Z\r\nDTEND:20200101T110000Z\r\nSUMMARY:Over\r\nEND:VEVENT\r\nBEGIN:VEVENT\r\nDTSTART;TZID=Asia/Kolkata:20260105T090000\r\nSUMMARY:Stand-up wi\r\n th everyone\r\nATTENDEE:mailto:a@example.com\r\nBEGIN:VALARM\r\nDURATION:PT5M\r\nEND:VALARM\r\nSTATUS:CONFIRMED\r\nEND:VEVENT\r\nBEGIN:VEVENT\r\nDTSTART:20190101\r\nRRULE:FREQ=YEARLY\r\nDESCRIPTION:secret\r\nEND:VEVENT\r\nEND:VCALENDAR";
        assert_eq!(coming(words, "20251201"), "BEGIN:VEVENT\n\nDTSTART;TZID=Asia/Kolkata:20260105T090000\nSUMMARY:Stand-up with everyone\nSTATUS:CONFIRMED\nEND:VEVENT\nBEGIN:VEVENT\n\nDTSTART:20190101\nRRULE:FREQ=YEARLY\nEND:VEVENT\n".replace("VEVENT\n\n", "VEVENT\n"));
        assert_eq!(last_month().len(), 8);
    }

    #[test]
    fn asks_once_for_everyone_and_keeps_the_last_good_answer() {
        let count = Arc::new(AtomicU64::new(0));
        let counted = count.clone();
        let at = server(move |_| match counted.fetch_add(1, Relaxed) {
            0 => page("200 OK", r#"{"n":1}"#),
            _ => page("500 Oops", ""),
        });
        let hub = Hub::new(crate::settings::Settings::default(), || {});
        let net = json!({ "every": 1, "get": [{ "url": format!("{at}/a") }] });
        let (mut a, mut b) = (0, 0);
        assert!(answers(&hub, &net, &mut a).is_none(), "nothing has come back yet");
        hub.rest();
        assert_eq!(answers(&hub, &net, &mut a), Some(json!({ "n": 1 })));
        assert_eq!(answers(&hub, &net, &mut a), None, "nothing new");
        assert_eq!(answers(&hub, &net, &mut b), Some(json!({ "n": 1 })), "another tile asks the same");
        assert_eq!(count.load(Relaxed), 1);
        std::thread::sleep(Duration::from_millis(1050));
        answers(&hub, &net, &mut a);
        hub.rest();
        assert_eq!((answers(&hub, &net, &mut a), count.load(Relaxed)), (None, 2), "the second answer was an error");
    }

    #[test]
    fn only_goes_where_the_tile_may_and_cannot_be_talked_into_another_address() {
        let at = server(|request| page("200 OK", &json!(request.lines().next()).to_string()));
        let net = json!({ "allow": [{ "start": format!("{at}/covers/") }], "calls": { "on": { "url": format!("{at}/light/{{id}}?v={{v}}"), "method": "POST", "body": { "level": "{v}", "name": "x{id}" } } } });
        assert_eq!(more(&net, &format!("{at}/covers/1")).unwrap(), "GET /covers/1 HTTP/1.1");
        assert!(more(&net, &format!("{at}/secret")).is_err() && more(&json!({}), &at).is_err());
        assert_eq!(call(&net, "on", &json!({ "id": "../../admin?", "v": 7 })).unwrap(), "POST /light/..%2F..%2Fadmin%3F?v=7 HTTP/1.1");
        assert!(call(&net, "off", &json!(1)).is_err());
        let filled = fill(&net["calls"]["on"], &json!({ "id": "a\"b", "v": 7 }), "");
        assert_eq!(filled["body"], json!({ "level": 7, "name": "xa\"b" }));
        assert!(fetch(&json!({ "url": format!("{at}/x"), "as": "image" })).unwrap().as_str().unwrap().starts_with("data:image/png;base64,"));
        assert!(fetch(&json!({ "url": "nonsense" })).is_err());
    }
}
