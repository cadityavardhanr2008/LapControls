//! Home Assistant: hears how the things that tiles, keys and rules use are doing, and switches them.
use crate::hub::Hub;
use crate::link::Wire;
use crate::settings::Tile;
use crate::{live, net};
use serde_json::{Map, Value, json};
use std::collections::BTreeSet;
use std::io::ErrorKind;
use std::sync::Arc;
use std::time::{Duration, Instant};
use tungstenite::{Error, Message, WebSocket};

type Account = [String; 2];
type Socket = WebSocket<Wire>;

/// Where it is, without a slash at the end, and the token it gave the person.
fn account(hub: &Hub) -> Account {
    let state = hub.read();
    let url = state.settings.account("home", "url").trim_end_matches('/').to_string();
    [if url.is_empty() || url.contains("://") { url } else { format!("http://{url}") }, state.settings.account("home", "token").to_string()]
}

/// Stays connected for as long as there is a token in the settings.
pub fn watch(hub: Arc<Hub>) {
    let mut wait = 1;
    loop {
        let who = account(&hub);
        if who.iter().any(String::is_empty) {
            hub.link("home", "");
        } else {
            let start = Instant::now();
            let why = connect(&hub, &who).err().unwrap_or_default();
            if account(&hub) != who {
                wait = 1;
                live::forget_all("home:");
                continue;
            }
            hub.link("home", &why);
            wait = if start.elapsed().as_secs() > 60 { 1 } else { (wait * 2).min(60) };
        }
        let end = Instant::now() + Duration::from_secs(wait);
        while Instant::now() < end && account(&hub) == who {
            std::thread::sleep(Duration::from_millis(250));
        }
    }
}

/// "https://home.example:8443/ha" gives the host, the port and whether it is encrypted.
fn place(url: &str) -> Option<(String, u16, bool)> {
    let url: tungstenite::http::Uri = url.parse().ok()?;
    let tls = match url.scheme_str()? { "http" => false, "https" => true, _ => return None };
    Some((url.host()?.trim_matches(['[', ']']).to_string(), url.port_u16().unwrap_or(if tls { 443 } else { 80 }), tls))
}

fn connect(hub: &Arc<Hub>, [url, token]: &Account) -> Result<(), String> {
    let (host, port, tls) = place(url).ok_or("Write its address like http://homeassistant.local:8123")?;
    let wire = Wire::to(&host, port, tls)?;
    let tcp = wire.tcp.clone();
    let address = format!("ws{}/api/websocket", url.trim_start_matches("http"));
    let (mut socket, _) = tungstenite::client(address, wire).map_err(|_| format!("{host} isn’t Home Assistant, or can’t be reached safely"))?;
    let gone = || format!("{host} closed the connection");
    let mut signed_in = false;
    let _ = tcp.set_read_timeout(Some(Duration::from_millis(500)));
    let (mut heard, mut asked) = (Instant::now(), Instant::now());
    let (mut number, mut mine, mut hears) = (0u64, 0u64, BTreeSet::new());
    loop {
        match socket.read() {
            Ok(Message::Text(text)) => {
                heard = Instant::now();
                let Ok(all) = serde_json::from_str::<Value>(&text) else { continue };
                // it may put several into one
                for m in all.as_array().map_or(std::slice::from_ref(&all), Vec::as_slice) {
                    match m["type"].as_str().unwrap_or_default() {
                        "auth_required" => say(&mut socket, &json!({ "type": "auth", "access_token": token })).ok_or_else(gone)?,
                        "auth_invalid" => return Err("Home Assistant refused the token".into()),
                        "auth_ok" => {
                            signed_in = true;
                            hub.link("home", "on");
                        }
                        "event" if m["id"] == mine => news(hub, &m["event"]),
                        _ => {}
                    }
                }
            }
            Ok(Message::Close(_)) => return Err(gone()),
            Ok(_) => heard = Instant::now(),
            Err(Error::Io(e)) if [ErrorKind::WouldBlock, ErrorKind::TimedOut, ErrorKind::Interrupted].contains(&e.kind()) => {}
            Err(_) => return Err(gone()),
        }
        if account(hub) != [url.clone(), token.clone()] {
            let _ = socket.close(None);
            return Ok(());
        }
        if heard.elapsed().as_secs() > 45 {
            return Err(format!("{host} doesn’t answer"));
        }
        if !signed_in {
            continue;
        }
        let want: BTreeSet<String> = live::used("home:").into_iter().filter(|e| is_entity(e)).collect();
        if want != hears {
            if mine > 0 {
                number += 1;
                say(&mut socket, &json!({ "id": number, "type": "unsubscribe_events", "subscription": mine })).ok_or_else(gone)?;
            }
            mine = 0;
            if !want.is_empty() {
                number += 1;
                mine = number;
                say(&mut socket, &json!({ "id": number, "type": "subscribe_entities", "entity_ids": want })).ok_or_else(gone)?;
            }
            hears = want;
        }
        if asked.elapsed().as_secs() > 20 {
            asked = Instant::now();
            number += 1;
            say(&mut socket, &json!({ "id": number, "type": "ping" })).ok_or_else(gone)?;
        }
    }
}

fn say(socket: &mut Socket, words: &Value) -> Option<()> {
    socket.send(Message::text(words.to_string())).ok()
}

/// What changed: "a" are things in full, "c" what is different about them, "r" the ones that are gone.
fn news(hub: &Hub, event: &Value) {
    let set = |id: &str, value: Value, new: bool| { let _ = live::set(hub, &format!("home:{id}"), value, None, new); };
    for (id, is) in event["a"].as_object().into_iter().flatten() {
        set(id, json!({ "state": is["s"], "attributes": is["a"] }), false);
    }
    for (id, change) in event["c"].as_object().into_iter().flatten() {
        let mut now = live::get(&format!("home:{id}")).unwrap_or(json!({ "attributes": {} }));
        let before = now["state"].clone();
        if !change["+"]["s"].is_null() {
            now["state"] = change["+"]["s"].clone();
        }
        if let Some(all) = now["attributes"].as_object_mut() {
            all.extend(change["+"]["a"].as_object().cloned().unwrap_or_default());
            change["-"]["a"].as_array().into_iter().flatten().filter_map(Value::as_str).for_each(|gone| drop(all.remove(gone)));
        }
        let new = now["state"] != before;
        set(id, now, new);
    }
    for id in event["r"].as_array().into_iter().flatten().filter_map(Value::as_str) {
        live::forget(hub, &format!("home:{id}"));
    }
}

fn is_entity(id: &str) -> bool {
    let word = |w: &str| !w.is_empty() && w.bytes().all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'_');
    id.split_once('.').is_some_and(|(domain, name)| word(domain) && word(name))
}

fn request(hub: &Hub, path: &str, body: Value) -> Result<Value, String> {
    let [url, token] = account(hub);
    if url.is_empty() || token.is_empty() {
        return Err("Set up Home Assistant first, under Connections in the settings".into());
    }
    net::fetch(&json!({ "url": format!("{url}/api/{path}"), "method": if body.is_null() { "GET" } else { "POST" }, "headers": { "authorization": format!("Bearer {token}") }, "body": body }))
}

/// Everything there is to choose from, as `[[id, name], ...]`.
pub fn things(hub: &Hub) -> Result<Value, String> {
    let all = request(hub, "states", Value::Null)?;
    let mut list: Vec<(String, String)> = all.as_array().into_iter().flatten().filter_map(|e| Some((e["entity_id"].as_str()?.to_string(), e["attributes"]["friendly_name"].as_str().unwrap_or_default().to_string()))).collect();
    list.sort();
    Ok(list.into_iter().map(|(id, name)| json!([id, name])).collect())
}

/// Which service does this to a thing, and with what. `level` is from 0 to 100, for what can be more than on and off.
fn service(domain: &str, what: &str, on: bool, value: f64, top: f64) -> Option<(String, &'static str, Map<String, Value>)> {
    let whole = value.round();
    let with = |name: &str, v: Value| Map::from_iter([(name.to_string(), v)]);
    let none = Map::new();
    let (name, data) = match (domain, what) {
        ("light", "set") => ("turn_on", with("brightness_pct", json!(whole))),
        ("cover", "set") => ("set_cover_position", with("position", json!(whole))),
        ("fan", "set") => ("set_percentage", with("percentage", json!(whole))),
        ("humidifier", "set") => ("set_humidity", with("humidity", json!(whole))),
        ("media_player", "set") => ("volume_set", with("volume_level", json!(value / 100.0))),
        ("climate" | "water_heater", "set") => ("set_temperature", with("temperature", json!(value))),
        ("number" | "input_number", "set") => ("set_value", with("value", json!(value * top / 100.0))),
        (_, "set") => return None,
        ("scene" | "script", _) => ("turn_on", none),
        ("button" | "input_button", _) => ("press", none),
        ("automation", "toggle") => ("trigger", none),
        ("lock", "toggle") => (if on { "lock" } else { "unlock" }, none),
        ("lock", "on") => ("unlock", none),
        ("lock", _) => ("lock", none),
        ("cover", "toggle") => ("toggle", none),
        ("cover", "on") => ("open_cover", none),
        ("cover", "stop") => ("stop_cover", none),
        ("cover", _) => ("close_cover", none),
        ("vacuum", "toggle") => (if on { "return_to_base" } else { "start" }, none),
        ("vacuum", "on") => ("start", none),
        ("vacuum", _) => ("return_to_base", none),
        ("media_player", "toggle") => ("media_play_pause", none),
        (_, "toggle") => return Some(("homeassistant".into(), "toggle", none)),
        (_, "on") => return Some(("homeassistant".into(), "turn_on", none)),
        _ => return Some(("homeassistant".into(), "turn_off", none)),
    };
    Some((domain.into(), name, data))
}

/// Does something to one thing: "toggle", "on", "off", "stop" or "set".
pub fn act(hub: &Hub, id: &str, what: &str, value: f64) -> Result<(), String> {
    if !is_entity(id) {
        return Err("Choose a thing from Home Assistant in the settings".into());
    }
    let domain = id.split('.').next().unwrap_or_default();
    let is = live::get(&format!("home:{id}")).unwrap_or_default();
    let (domain, name, mut data) = service(domain, what, live::is_on(&is["state"]), value, is["attributes"]["max"].as_f64().unwrap_or(100.0)).ok_or("This can only be switched on and off")?;
    data.insert("entity_id".into(), json!(id));
    request(hub, &format!("services/{domain}/{name}"), data.into()).map(drop)
}

/// How far a thing is, from 0 to 100, if it is something that has a level.
pub fn level(id: &str) -> Option<f64> {
    let is = live::get(&format!("home:{id}"))?;
    let part = |name: &str| is["attributes"][name].as_f64();
    match id.split('.').next()? {
        "light" => Some(part("brightness").unwrap_or(0.0) / 2.55),
        "cover" => part("current_position"),
        "fan" => part("percentage"),
        "humidifier" => part("humidity"),
        "media_player" => part("volume_level").map(|v| v * 100.0),
        "climate" | "water_heater" => part("temperature"),
        "number" | "input_number" => Some(live::plain(&is, "").as_f64()? * 100.0 / part("max").unwrap_or(100.0)),
        _ => None,
    }
}

/// Asks its assistant, as one would aloud.
pub fn ask(hub: &Hub, words: &str) -> Result<Value, String> {
    let answer = request(hub, "conversation/process", json!({ "text": words }))?;
    Ok(answer["response"]["speech"]["plain"]["speech"].as_str().unwrap_or("Home Assistant had no answer").into())
}

fn entities(tile: &Tile) -> impl Iterator<Item = &str> {
    tile.options.get("items").and_then(Value::as_array).into_iter().flatten().filter_map(|it| it["entity"].as_str()).filter(|e| !e.is_empty())
}

pub fn reading(hub: &Hub, tile: &Tile) -> Option<Value> {
    if tile.kind != "house" {
        return None;
    }
    let link = hub.read().links.get("home").cloned().unwrap_or_default();
    let problem = |why: &str| Some(json!({ "problem": why }));
    if account(hub).iter().any(String::is_empty) {
        return problem("Set up Home Assistant first, under Connections in the settings");
    }
    if entities(tile).next().is_none() {
        return problem("Choose in the settings what this shows");
    }
    if link != "on" && !link.is_empty() {
        return problem(&link);
    }
    let one = |id: &str| {
        let Some(is) = live::get(&format!("home:{id}")) else { return json!({ "id": id }) };
        json!({ "id": id, "name": is["attributes"]["friendly_name"], "state": is["state"], "unit": is["attributes"]["unit_of_measurement"], "on": live::is_on(&is["state"]), "level": level(id) })
    };
    Some(json!({ "items": entities(tile).map(one).collect::<Vec<_>>() }))
}

/// A touch on the tile. It reaches only the things that are on it.
pub fn touch(hub: &Hub, tile: &Tile, value: &Value) -> Result<(), String> {
    let id = value["id"].as_str().unwrap_or_default();
    if !entities(tile).any(|e| e == id) {
        return Err("This is no longer on the tile".into());
    }
    match value["value"].as_f64() {
        Some(level) => act(hub, id, "set", level.clamp(0.0, 100.0)),
        None => act(hub, id, "toggle", 0.0),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::settings::Settings;
    use std::io::{Read, Write};
    use std::net::TcpListener;

    #[test]
    fn each_kind_of_thing_gets_the_service_it_knows() {
        let ask = |domain: &str, what: &str, on: bool| service(domain, what, on, 40.0, 200.0).map(|(d, n, data)| format!("{d}.{n}{}", if data.is_empty() { String::new() } else { Value::Object(data).to_string() }));
        for (domain, what, on, want) in [
            ("light", "toggle", true, "homeassistant.toggle"), ("light", "set", true, r#"light.turn_on{"brightness_pct":40.0}"#), ("lock", "toggle", true, "lock.lock"), ("lock", "toggle", false, "lock.unlock"),
            ("cover", "off", true, "cover.close_cover"), ("scene", "toggle", false, "scene.turn_on"), ("number", "set", false, r#"number.set_value{"value":80.0}"#), ("switch", "off", true, "homeassistant.turn_off"),
        ] {
            assert_eq!(ask(domain, what, on).unwrap(), want);
        }
        assert!(ask("switch", "set", true).is_none());
        assert!(is_entity("light.desk_2") && !is_entity("light") && !is_entity("light.a/../b") && !is_entity("Light.x"));
        assert_eq!(place("https://a.b/x"), Some(("a.b".into(), 443, true)));
        assert!(place("ftp://a").is_none() && place("a b").is_none());
    }

    #[test]
    fn it_signs_in_hears_what_changes_and_switches_only_what_is_on_the_tile() {
        let _turn = live::TURN.lock();
        let house = TcpListener::bind("127.0.0.1:0").unwrap();
        let settings = json!({ "pages": [{ "tiles": [{ "id": "h", "kind": "house", "options": { "items": [{ "entity": "light.desk" }] } }] }], "accounts": { "home": { "url": format!("http://{}/", house.local_addr().unwrap()), "token": "t0k" } } });
        let hub = Hub::new(Settings::parse(&settings.to_string()).unwrap(), || {});
        let tile = hub.read().settings.tiles().next().unwrap().clone();
        live::look_through(&hub);
        std::thread::spawn({ let hub = hub.clone(); move || watch(hub) });
        let (tcp, _) = house.accept().unwrap();
        tcp.set_read_timeout(Some(Duration::from_secs(8))).unwrap();
        let mut socket = tungstenite::accept(tcp).unwrap();
        let mut talk = |say: Value| {
            socket.send(Message::text(say.to_string())).unwrap();
            serde_json::from_str::<Value>(socket.read().unwrap().to_text().unwrap()).unwrap()
        };
        assert_eq!(talk(json!({ "type": "auth_required" })), json!({ "type": "auth", "access_token": "t0k" }));
        let asked = talk(json!({ "type": "auth_ok" }));
        assert_eq!((&asked["type"], &asked["entity_ids"]), (&json!("subscribe_entities"), &json!(["light.desk"])));
        socket.send(Message::text(json!([{ "id": asked["id"], "type": "event", "event": { "a": { "light.desk": { "s": "off", "a": { "friendly_name": "Desk", "brightness": null } } } } }]).to_string())).unwrap();
        socket.send(Message::text(json!({ "id": asked["id"], "type": "event", "event": { "c": { "light.desk": { "+": { "s": "on", "a": { "brightness": 255 } } } } } }).to_string())).unwrap();
        for n in 0.. {
            if reading(&hub, &tile).unwrap()["items"][0]["on"] == true { break }
            assert!(n < 300);
            std::thread::sleep(Duration::from_millis(20));
        }
        assert_eq!(reading(&hub, &tile).unwrap()["items"], json!([{ "id": "light.desk", "name": "Desk", "state": "on", "unit": null, "on": true, "level": 100.0 }]));
        assert_eq!(live::count("home:light.desk"), 1, "only the change is news");

        let serving = std::thread::spawn(move || {
            let (mut tcp, _) = house.accept().unwrap();
            tcp.set_read_timeout(Some(Duration::from_millis(700))).unwrap();
            let (mut got, mut bytes) = (vec![], [0; 2000]);
            while let Ok(n) = tcp.read(&mut bytes) {
                if n == 0 { break }
                got.extend(&bytes[..n]);
            }
            tcp.write_all(b"HTTP/1.1 200 OK\r\ncontent-length: 2\r\nconnection: close\r\n\r\n[]").unwrap();
            String::from_utf8(got).unwrap()
        });
        assert!(touch(&hub, &tile, &json!({ "id": "lock.front" })).is_err());
        touch(&hub, &tile, &json!({ "id": "light.desk", "value": 30 })).unwrap();
        let got = serving.join().unwrap();
        assert!(got.starts_with("POST /api/services/light/turn_on ") && got.to_lowercase().contains("bearer t0k") && got.contains(r#""brightness_pct":30.0"#), "{got}");
    }
}
