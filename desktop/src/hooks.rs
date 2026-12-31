//! Webhooks: a small web server that other programs send values and messages to. It is off until somebody switches it on,
//! listens only on this computer unless the network is allowed too, and answers nobody without the key.
use crate::hub::{Hub, same};
use crate::{agents, asks, later, link, live};
use serde_json::{Map, Value, json};
use std::io::{BufRead, BufReader, Read, Write};
use std::net::TcpStream;
use std::sync::atomic::{AtomicBool, Ordering::SeqCst};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

pub const PORT: u64 = 8799;
const HEAD: u64 = 16 << 10;
const BODY: usize = 256 << 10;

/// The server that is open: how it was asked for, its port, and the flag that closes it.
static OPEN: Mutex<Option<((bool, u16), Arc<AtomicBool>)>> = Mutex::new(None);

/// Makes the server match the settings.
pub fn open(hub: &Arc<Hub>) {
    let (hooks, wish) = {
        let all = &hub.read().settings.accounts;
        let is = |of: &str, what: &str| all.get(of).and_then(|a| a.get(what)) == Some(&json!(true));
        let hooks = is("hooks", "on");
        let port = all.get("hooks").and_then(|h| h.get("port")).and_then(Value::as_u64).unwrap_or(PORT) as u16;
        // Claude Code and Codex ask here too, and only ever from this computer
        (hooks, (hooks || is("agents", "on") || is("agents", "limits")).then_some((hooks && is("hooks", "network"), port)))
    };
    let mut open = OPEN.lock().unwrap_or_else(|broken| broken.into_inner());
    if open.as_ref().map(|(is, _)| *is) == wish {
        if wish.is_some() {
            hub.link("hooks", if hooks { "on" } else { "" });
        }
        return;
    }
    if let Some(((_, port), closing)) = open.take() {
        closing.store(true, SeqCst);
        let _ = TcpStream::connect(("127.0.0.1", port)); // it notices when somebody knocks
        std::thread::sleep(Duration::from_millis(150)); // the same port may be wanted again
    }
    let Some((network, port)) = wish else { return hub.link("hooks", "") };
    let serving = hub.clone();
    match link::listen(if network { "0.0.0.0" } else { "127.0.0.1" }, port, move |tcp| drop(serve(&serving, tcp))) {
        Ok((_, closing)) => {
            *open = Some(((network, port), closing));
            hub.link("hooks", if hooks { "on" } else { "" });
        }
        Err(e) if e.kind() == std::io::ErrorKind::AddrInUse => hub.link("hooks", "Another program uses this port. Choose another one"),
        Err(e) => hub.link("hooks", &e.to_string()),
    }
}

struct Asked {
    method: String,
    path: String,
    query: Map<String, Value>,
    key: String,
    body: Value,
}

fn serve(hub: &Arc<Hub>, tcp: TcpStream) -> std::io::Result<()> {
    tcp.set_write_timeout(Some(Duration::from_secs(5)))?;
    let got = read(&tcp);
    let (status, answer) = match got {
        Ok(asked) if ["/agent", "/limits"].contains(&asked.path.as_str()) => return agent(hub, &tcp, &asked),
        Ok(asked) => answer(hub, &asked),
        Err(status) => (status, json!({ "error": "This request can’t be read" })),
    };
    say(&tcp, status, "application/json", &answer.to_string())
}

fn say(mut tcp: &TcpStream, status: &str, kind: &str, body: &str) -> std::io::Result<()> {
    write!(tcp, "HTTP/1.1 {status}\r\ncontent-type: {kind}; charset=utf-8\r\ncontent-length: {}\r\ncache-control: no-store\r\nconnection: close\r\n\r\n{body}", body.len())
}

/// Claude Code and Codex, which run on this computer. They have a key of their own that opens nothing else.
fn agent(hub: &Arc<Hub>, tcp: &TcpStream, asked: &Asked) -> std::io::Result<()> {
    let key = hub.read().settings.account("agents", "key").to_string();
    if key.len() < 16 || !same(&key, &asked.key) || !tcp.peer_addr()?.ip().is_loopback() {
        return say(tcp, "401 Unauthorized", "text/plain", "");
    }
    if asked.path == "/limits" {
        return say(tcp, "200 OK", "text/plain", &asks::status(&asked.body));
    }
    let who = if asked.query.get("who").is_some_and(|w| w == "Codex") { "Codex" } else { "Claude Code" };
    let gone = || tcp.set_nonblocking(true).and_then(|()| tcp.peek(&mut [0])).map_or_else(|e| e.kind() != std::io::ErrorKind::WouldBlock, |n| n == 0);
    let answer = asks::heard(hub, who, &asked.body, gone);
    tcp.set_nonblocking(false)?;
    say(tcp, "200 OK", "application/json", &answer.to_string())
}

/// Reads one request. Whoever it is has ten seconds in all.
fn read(tcp: &TcpStream) -> Result<Asked, &'static str> {
    const BAD: &str = "400 Bad Request";
    let end = Instant::now() + Duration::from_secs(10);
    let in_time = || {
        let left = end.saturating_duration_since(Instant::now());
        if left.is_zero() { Err("408 Request Timeout") } else { tcp.set_read_timeout(Some(left)).map_err(|_| BAD) }
    };
    let mut from = BufReader::new(tcp);
    let (mut lines, mut size) = (vec![], 0);
    loop {
        in_time()?;
        let mut line = String::new();
        size += (&mut from).take(HEAD).read_line(&mut line).map_err(|_| BAD)? as u64;
        if size > HEAD || line.is_empty() {
            return Err(BAD);
        }
        match line.trim_end() {
            "" => break,
            line => lines.push(line.to_string()),
        }
    }
    let mut first = lines.first().ok_or(BAD)?.split(' ');
    let (method, target) = (first.next().ok_or(BAD)?.to_string(), first.next().ok_or(BAD)?);
    let head = |name: &str| lines[1..].iter().filter_map(|l| l.split_once(':')).find(|(n, _)| n.eq_ignore_ascii_case(name)).map_or("", |(_, v)| v.trim());
    if !head("transfer-encoding").is_empty() {
        return Err("411 Length Required");
    }
    let long = head("content-length");
    let long = if long.is_empty() { 0 } else { long.parse::<usize>().map_err(|_| BAD)? };
    if long > BODY {
        return Err("413 Content Too Large");
    }
    if head("expect").eq_ignore_ascii_case("100-continue") {
        write!(&*tcp, "HTTP/1.1 100 Continue\r\n\r\n").map_err(|_| BAD)?;
    }
    let mut body = vec![0; long];
    let mut at = 0;
    while at < long {
        in_time()?;
        match from.read(&mut body[at..]).map_err(|_| BAD)? {
            0 => return Err(BAD),
            n => at += n,
        }
    }
    let (path, query) = target.split_once('?').unwrap_or((target, ""));
    let mut query = form(query);
    let key = head("authorization").strip_prefix("Bearer ").map(str::to_string).or_else(|| query.remove("key").map(|k| live::say(&k))).unwrap_or_default();
    let text = String::from_utf8_lossy(&body);
    let body = match text.trim() {
        "" => Value::Null,
        text if head("content-type").starts_with("application/x-www-form-urlencoded") && text.contains('=') => form(text).into(),
        text => serde_json::from_str(text).unwrap_or_else(|_| text.into()),
    };
    Ok(Asked { method, path: decode(path), query, key, body })
}

/// "a=1&b=two%20words", with what looks like a number or yes and no as such.
fn form(text: &str) -> Map<String, Value> {
    let pairs = text.split('&').filter(|p| !p.is_empty()).map(|p| p.split_once('=').unwrap_or((p, "")));
    pairs.map(|(k, v)| (decode(&k.replace('+', " ")), decode(&v.replace('+', " ")))).map(|(k, v)| (k, serde_json::from_str(&v).ok().filter(|v: &Value| v.is_number() || v.is_boolean()).unwrap_or(v.into()))).collect()
}

fn decode(text: &str) -> String {
    let (mut out, bytes, mut at) = (vec![], text.as_bytes(), 0);
    while at < bytes.len() {
        let hex = (bytes[at] == b'%').then(|| text.get(at + 1..at + 3).and_then(|h| u8::from_str_radix(h, 16).ok())).flatten();
        out.push(hex.unwrap_or(bytes[at]));
        at += if hex.is_some() { 3 } else { 1 };
    }
    String::from_utf8_lossy(&out).into_owned()
}

fn answer(hub: &Arc<Hub>, asked: &Asked) -> (&'static str, Value) {
    let (key, on) = { let s = &hub.read().settings; (s.account("hooks", "key").to_string(), s.accounts.get("hooks").and_then(|h| h.get("on")) == Some(&json!(true))) };
    if !on || key.len() < 16 || !same(&key, &asked.key) {
        return ("401 Unauthorized", json!({ "error": "Send the key from LapControls, as “Authorization: Bearer …” or ?key=…" }));
    }
    let bad = |why: &str| ("400 Bad Request", json!({ "error": why }));
    let ok = || ("200 OK", json!({ "ok": true }));
    // what comes in the address and in the body belongs together
    let mut all = asked.query.clone();
    if let Value::Object(body) = &asked.body {
        all.extend(body.clone());
    }
    let text = |name: &str| all.get(name).map(live::say).unwrap_or_default();
    let writes = asked.method == "POST" || asked.method == "PUT" || (asked.method == "GET" && !asked.query.is_empty());
    let devices = || hub.keys_of(&Some(text("device")).filter(|d| !d.is_empty()).iter().map(String::as_str).collect::<Vec<_>>());
    match (asked.path.trim_end_matches('/'), asked.method.as_str()) {
        (path, method) if path.starts_with("/value/") => {
            let name = path["/value/".len()..].trim();
            if name.is_empty() || name.chars().count() > 80 || name.contains(['{', '}', '|']) || name.chars().any(char::is_control) {
                return bad("A name has 1 to 80 letters, without { } and |");
            }
            let name = format!("hook:{name}");
            if method == "DELETE" {
                live::forget(hub, &name);
                return ok();
            }
            if !writes {
                return live::get(&name).map_or(("404 Not Found", json!({ "error": "Nothing has this name" })), |v| ("200 OK", v));
            }
            let lasts = all.remove("for").and_then(|s| s.as_u64());
            let value = if asked.body.is_null() || asked.body.is_object() { all.into() } else if all.is_empty() { asked.body.clone() } else { all.insert("value".into(), asked.body.clone()); all.into() };
            live::set(hub, &name, value, lasts, true).map_or_else(bad, |()| ok())
        }
        ("/note", _) if writes => {
            let words = asked.body.as_str().map_or_else(|| text("text"), str::to_string);
            if words.is_empty() {
                return bad("A note needs “text”");
            }
            let yes = |name: &str| all.get(name).is_some_and(live::is_on);
            let note = json!({ "note": { "text": words.chars().take(1000).collect::<String>(), "speak": yes("speak"), "ring": yes("ring") } });
            devices().iter().for_each(|d| hub.whisper(d, &note));
            ok()
        }
        ("/page", _) if writes => {
            let page = asked.body.as_str().map_or_else(|| all.get("page").cloned().unwrap_or_default(), Value::from);
            devices().iter().for_each(|d| hub.whisper(d, &json!({ "page": page })));
            ok()
        }
        ("/session", _) if writes => agents::told(hub, &all).map_or_else(bad, |()| ok()),
        ("/again", "POST" | "GET") => {
            later::all_again();
            hub.hurry();
            ok()
        }
        ("" | "/note" | "/page" | "/session", _) => bad("Send something to /value/NAME, /note, /page, /session or /again"),
        _ => ("404 Not Found", json!({ "error": "There are /value/NAME, /note, /page, /session and /again" })),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn ask(port: u16, request: &str) -> String {
        let mut tcp = TcpStream::connect(("127.0.0.1", port)).unwrap();
        tcp.write_all(request.as_bytes()).unwrap();
        let mut answer = String::new();
        let _ = tcp.read_to_string(&mut answer);
        answer.split(' ').nth(1).unwrap_or("none").to_string() + answer.split("\r\n\r\n").nth(1).unwrap_or_default()
    }

    #[test]
    fn values_come_in_every_common_form_and_only_with_the_key() {
        let hub = Hub::new(Default::default(), || {});
        let key = "k".repeat(32);
        hub.read().settings.accounts.insert("hooks".into(), json!({ "on": true, "key": key }).as_object().unwrap().clone());
        let serving = hub.clone();
        let (port, _) = link::listen("127.0.0.1", 0, move |tcp| drop(serve(&serving, tcp))).unwrap();
        let send = |name: &str, kind: &str, body: &str| ask(port, &format!("POST /value/{name} HTTP/1.1\r\nHost: x\r\nAuthorization: Bearer {key}\r\nContent-Type: {kind}\r\nContent-Length: {}\r\n\r\n{body}", body.len()));
        assert_eq!(send("t-json", "application/json", r#"{"value":12.5,"unit":"W"}"#), r#"200{"ok":true}"#);
        send("t-text", "text/plain", "hello there");
        send("t%20form", "application/x-www-form-urlencoded", "value=7&note=a+b%21");
        assert_eq!(live::get("hook:t-json").unwrap(), json!({ "value": 12.5, "unit": "W" }));
        assert_eq!(live::get("hook:t-text").unwrap(), json!("hello there"));
        assert_eq!(live::get("hook:t form").unwrap(), json!({ "value": 7, "note": "a b!" }));
        assert!(ask(port, &format!("GET /value/t-get?key={key}&value=3&for=60 HTTP/1.1\r\n\r\n")).starts_with("200"));
        assert_eq!(ask(port, &format!("GET /value/t-get?key={key} HTTP/1.1\r\n\r\n")), r#"200{"value":3}"#);
        assert!(ask(port, &format!("DELETE /value/t-get?key={key} HTTP/1.1\r\n\r\n")).starts_with("200") && live::get("hook:t-get").is_none());

        for (request, status) in [
            ("POST /value/x HTTP/1.1\r\nContent-Length: 1\r\n\r\n1".to_string(), "401"),
            (format!("GET /value/x?key={}&value=1 HTTP/1.1\r\n\r\n", "w".repeat(32)), "401"),
            (format!("POST /value/x?key={key} HTTP/1.1\r\nContent-Length: 999999999\r\n\r\n"), "413"),
            (format!("POST /value/x?key={key} HTTP/1.1\r\nContent-Length: -1\r\n\r\n"), "400"),
            (format!("GET /value/a%7Cb?key={key}&value=1 HTTP/1.1\r\n\r\n"), "400"),
            (format!("GET /nothing?key={key} HTTP/1.1\r\n\r\n"), "404"),
            (format!("GET /{} HTTP/1.1\r\n\r\n", "a".repeat(20000)), "400"),
            ("nonsense\r\n\r\n".into(), "400"),
        ] {
            assert!(ask(port, &request).starts_with(status), "{}", &request[..request.len().min(60)]);
        }
        assert!(live::get("hook:x").is_none());
        hub.read().settings.accounts.clear();
        assert!(ask(port, "GET /value/t-text?key= HTTP/1.1\r\n\r\n").starts_with("401"), "no key is no way in either");
    }
}
