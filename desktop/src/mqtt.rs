//! MQTT, the language of smart homes: hears the topics that tiles, keys and rules use, and sends to others. Version 3.1.1, at most once.
use crate::hub::Hub;
use crate::link::Wire;
use crate::live;
use serde_json::Value;
use std::collections::BTreeSet;
use std::io::{ErrorKind, Read, Write};
use std::net::Shutdown;
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

const MOST: usize = 1 << 20;
const PING: Duration = Duration::from_secs(20);
/// The connection. Whoever writes a packet holds it, so two never mix.
static OUT: Mutex<Option<Wire>> = Mutex::new(None);

/// Where the broker is, and who we are there: everything that, once changed, needs a new connection.
type Account = [String; 3];

fn account(hub: &Hub) -> Account {
    let state = hub.read();
    ["url", "user", "password"].map(|part| state.settings.account("mqtt", part).to_string())
}

/// Stays connected for as long as there is a broker in the settings.
pub fn watch(hub: Arc<Hub>) {
    let mut wait = 1;
    loop {
        let who = account(&hub);
        if who[0].is_empty() {
            hub.link("mqtt", "");
        } else {
            let start = Instant::now();
            let why = connect(&hub, &who).err().unwrap_or_default();
            *OUT.lock().unwrap_or_else(|broken| broken.into_inner()) = None;
            if account(&hub) != who {
                wait = 1;
                live::forget_all("mqtt:");
                continue;
            }
            hub.link("mqtt", &why);
            wait = if start.elapsed().as_secs() > 60 { 1 } else { (wait * 2).min(60) };
        }
        let end = Instant::now() + Duration::from_secs(wait);
        while Instant::now() < end && account(&hub) == who {
            std::thread::sleep(Duration::from_millis(250));
        }
    }
}

fn text(s: &str) -> Vec<u8> {
    let s = &s.as_bytes()[..s.len().min(65535)];
    [&(s.len() as u16).to_be_bytes(), s].concat()
}

fn packet(kind: u8, body: &[u8]) -> Vec<u8> {
    let (mut out, mut left) = (vec![kind], body.len());
    loop {
        let byte = (left % 128) as u8;
        left /= 128;
        out.push(if left > 0 { byte | 128 } else { byte });
        if left == 0 {
            return [out, body.to_vec()].concat();
        }
    }
}

/// The first whole packet in `from`, taken out of it.
fn take(from: &mut Vec<u8>) -> Result<Option<(u8, Vec<u8>)>, String> {
    let mut size = 0;
    for n in 1..=4 {
        let Some(byte) = from.get(n) else { return Ok(None) };
        size |= usize::from(byte & 127) << (7 * (n - 1));
        if size > MOST {
            return Err("The broker sent more than fits".into());
        }
        if byte & 128 == 0 {
            if from.len() < 1 + n + size {
                return Ok(None);
            }
            let kind = from[0];
            let body = from[1 + n..1 + n + size].to_vec();
            from.drain(..1 + n + size);
            return Ok(Some((kind, body)));
        }
    }
    Err("The broker sent something else than MQTT".into())
}

/// "mqtts://broker.home:8883" gives the host, the port and whether it is encrypted.
fn place(url: &str) -> Option<(&str, u16, bool)> {
    let (tls, rest) = match url.split_once("://") {
        Some(("mqtt" | "tcp", rest)) => (false, rest),
        Some(("mqtts" | "ssl", rest)) => (true, rest),
        Some(_) => return None,
        None => (false, url),
    };
    let rest = rest.trim_end_matches('/');
    let (host, port) = rest.rsplit_once(':').map_or(Some((rest, if tls { 8883 } else { 1883 })), |(host, port)| Some((host, port.parse().ok()?)))?;
    (!host.is_empty() && !host.contains(['/', '@', ' '])).then_some((host, port, tls))
}

fn send(bytes: &[u8]) -> Result<(), String> {
    let mut out = OUT.lock().unwrap_or_else(|broken| broken.into_inner());
    let wire = out.as_mut().ok_or("MQTT isn’t connected. Look under Connections in the settings")?;
    wire.write_all(bytes).map_err(|_| {
        let _ = wire.tcp.shutdown(Shutdown::Both); // half a packet may be out there
        "The MQTT broker didn’t take it".to_string()
    })
}

fn connect(hub: &Arc<Hub>, who: &Account) -> Result<(), String> {
    let [url, user, password] = who;
    let (host, port, tls) = place(url).ok_or("Write the broker’s address like mqtt://192.168.1.5:1883")?;
    let mut wire = Wire::to(host, port, tls)?;
    let name = format!("lapcontrols-{}", crate::wifi::random().ok_or("no random numbers")?.get(..8).unwrap_or_default());
    let flags = 2 | if user.is_empty() { 0 } else { 128 } | if user.is_empty() || password.is_empty() { 0 } else { 64 };
    let mut hello = [text("MQTT"), vec![4, flags, 0, 60], text(&name)].concat();
    if !user.is_empty() {
        hello.extend(text(user));
        if !password.is_empty() {
            hello.extend(text(password));
        }
    }
    let gone = || format!("{host} closed the connection");
    wire.write_all(&packet(0x10, &hello)).map_err(|_| gone())?;
    let (mut got, mut heard, mut asked) = (vec![], Instant::now(), Instant::now());
    let (mut on, mut topics, mut number) = (false, BTreeSet::new(), 0u16);
    let _ = wire.tcp.set_read_timeout(Some(Duration::from_millis(500)));
    loop {
        let mut bytes = [0; 8192];
        match wire.read(&mut bytes) {
            Ok(0) => return Err(gone()),
            Ok(n) => {
                got.extend(&bytes[..n]);
                heard = Instant::now();
            }
            Err(e) if [ErrorKind::WouldBlock, ErrorKind::TimedOut, ErrorKind::Interrupted].contains(&e.kind()) => {}
            Err(e) if e.kind() == ErrorKind::InvalidData => return Err(format!("{host} can’t prove who it is: {e}")),
            Err(_) => return Err(gone()),
        }
        while let Some((kind, body)) = take(&mut got)? {
            match kind >> 4 {
                2 if body.len() == 2 => {
                    match body[1] {
                        0 => {}
                        4 | 5 => return Err(format!("{host} refused the sign-in")),
                        why => return Err(format!("{host} doesn’t want us (reason {why})")),
                    }
                    *OUT.lock().unwrap_or_else(|broken| broken.into_inner()) = Some(wire.clone());
                    on = true;
                    hub.link("mqtt", "on");
                }
                3 => heard_of(hub, kind, &body, &topics),
                _ => {}
            }
        }
        if account(hub) != *who {
            let _ = send(&packet(0xE0, &[]));
            return Ok(());
        }
        if heard.elapsed() > PING * 2 || (!on && asked.elapsed() > PING / 2) {
            return Err(format!("{host} doesn’t answer"));
        }
        if !on {
            continue;
        }
        let want = live::used("mqtt:");
        for (kind, changed) in [(0x82, want.difference(&topics)), (0xA2, topics.difference(&want))] {
            for topic in changed {
                number = number.wrapping_add(1).max(1);
                send(&packet(kind, &[number.to_be_bytes().to_vec(), text(topic), if kind == 0x82 { vec![0] } else { vec![] }].concat()))?;
            }
        }
        topics = want;
        if asked.elapsed() > PING {
            asked = Instant::now();
            send(&packet(0xC0, &[]))?;
        }
    }
}

fn heard_of(hub: &Hub, kind: u8, body: &[u8], topics: &BTreeSet<String>) {
    let Some((long, rest)) = body.split_first_chunk::<2>() else { return };
    let long = usize::from(u16::from_be_bytes(*long));
    // everything is asked for "at most once", so no number stands between the topic and what it says
    let (Some(topic), Some(says)) = (rest.get(..long).and_then(|t| std::str::from_utf8(t).ok()), rest.get(long..)) else { return };
    let says = String::from_utf8_lossy(says);
    let value = serde_json::from_str(&says).unwrap_or_else(|_| Value::from(says.into_owned()));
    for filter in topics.iter().filter(|f| fits(f, topic)) {
        let _ = live::set(hub, &format!("mqtt:{filter}"), value.clone(), None, kind & 1 == 0); // the 1 means that the broker had kept it from earlier
    }
}

/// "home/+/door" fits "home/back/door", and "home/#" everything under home.
fn fits(filter: &str, topic: &str) -> bool {
    let (mut f, mut t) = (filter.split('/'), topic.split('/'));
    loop {
        match (f.next(), t.next()) {
            (Some("#"), _) | (None, None) => return true,
            (Some("+"), Some(_)) => {}
            (Some(a), Some(b)) if a == b => {}
            _ => return false,
        }
    }
}

pub fn publish(topic: &str, says: &str, keep: bool) -> Result<(), String> {
    if topic.is_empty() || topic.contains(['+', '#', '\0']) {
        return Err("Write a topic without + and #".into());
    }
    send(&packet(0x30 | u8::from(keep), &[text(topic), says.as_bytes().to_vec()].concat()))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::settings::Settings;
    use serde_json::json;
    use std::net::TcpListener;

    #[test]
    fn addresses_and_topics() {
        assert_eq!(place("mqtts://a.b"), Some(("a.b", 8883, true)));
        assert_eq!(place("10.0.0.1:99"), Some(("10.0.0.1", 99, false)));
        assert!(["http://a", "", "a:x", "mqtt://u:p@h"].iter().all(|u| place(u).is_none()));
        assert!(fits("a/+/c", "a/b/c") && fits("a/#", "a/b/c") && fits("a/#", "a") && !fits("a/+", "a/b/c") && !fits("a/b", "a"));
    }

    #[test]
    fn packets_are_cut_where_they_end() {
        let long = packet(0x30, &[7; 300]);
        let mut got = [&long[..], &packet(0xD0, &[]), &long[..100]].concat();
        assert_eq!(take(&mut got).unwrap().unwrap(), (0x30, vec![7; 300]));
        assert_eq!(take(&mut got).unwrap().unwrap(), (0xD0, vec![]));
        assert_eq!((take(&mut got).unwrap(), got.len()), (None, 100));
        assert!(take(&mut vec![0x30, 255, 255, 255, 255]).is_err() && take(&mut vec![]).unwrap().is_none());
    }

    #[test]
    fn a_broker_is_greeted_heard_and_spoken_to() {
        let broker = TcpListener::bind("127.0.0.1:0").unwrap();
        let settings = json!({ "pages": [{ "tiles": [{ "id": "a", "kind": "value", "options": { "from": "mqtt", "name": "test-m/+/t", "field": "x" } }] }],
            "accounts": { "mqtt": { "url": format!("mqtt://{}", broker.local_addr().unwrap()), "user": "me", "password": "pw" } } });
        let hub = Hub::new(Settings::parse(&settings.to_string()).unwrap(), || {});
        let _turn = live::TURN.lock();
        live::look_through(&hub);
        std::thread::spawn({ let hub = hub.clone(); move || watch(hub) });
        let (mut tcp, _) = broker.accept().unwrap();
        tcp.set_read_timeout(Some(Duration::from_secs(8))).unwrap();
        let mut got = vec![];
        let mut next = |tcp: &mut std::net::TcpStream, kind: u8| loop {
            if let Some((k, body)) = take(&mut got).unwrap() {
                if k == kind { return body } else { continue }
            }
            let mut bytes = [0; 500];
            let n = tcp.read(&mut bytes).unwrap();
            assert!(n > 0, "it hung up");
            got.extend(&bytes[..n]);
        };
        let hello = next(&mut tcp, 0x10);
        assert!(hello.starts_with(b"\0\x04MQTT\x04\xc2\0\x3c") && hello.ends_with(b"\0\x02me\0\x02pw"));
        tcp.write_all(&packet(0x20, &[0, 0])).unwrap();
        assert_eq!(next(&mut tcp, 0x82)[2..], [text("test-m/+/t"), vec![0]].concat());
        tcp.write_all(&packet(0x31, &[text("test-m/a/t"), br#"{"x":4}"#.to_vec()].concat())).unwrap();
        let until = |yes: &dyn Fn() -> bool| for n in 0.. { if yes() { break } assert!(n < 300); std::thread::sleep(Duration::from_millis(20)); };
        until(&|| live::get("mqtt:test-m/+/t") == Some(json!({ "x": 4 })));
        assert_eq!(live::count("mqtt:test-m/+/t"), 0, "it had been kept from earlier");
        tcp.write_all(&packet(0x30, &[text("test-m/b/t"), b"ON".to_vec()].concat())).unwrap();
        until(&|| live::get("mqtt:test-m/+/t") == Some(json!("ON")) && live::count("mqtt:test-m/+/t") == 1);
        publish("out/x", "hi", true).unwrap();
        assert_eq!(next(&mut tcp, 0x31), [text("out/x"), b"hi".to_vec()].concat());
        assert!(publish("a/#", "", false).is_err());
        assert_eq!(hub.read().links["mqtt"], "on");
        drop((tcp, broker));
        until(&|| hub.read().links["mqtt"] != "on");
    }
}
