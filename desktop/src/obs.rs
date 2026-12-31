//! OBS Studio, through the WebSocket server it has inside. Only connected while a page has an OBS tile.
use crate::hub::Hub;
use crate::link::Wire;
use base64::Engine;
use serde_json::{Value, json};
use std::collections::VecDeque;
use std::io::ErrorKind;
use std::sync::{Arc, Mutex, PoisonError};
use std::time::{Duration, Instant};
use tungstenite::{Error, Message, WebSocket};

static NOW: Mutex<Value> = Mutex::new(Value::Null);
static WISHES: Mutex<VecDeque<(String, Value)>> = Mutex::new(VecDeque::new());

fn lock<T>(of: &'static Mutex<T>) -> std::sync::MutexGuard<'static, T> {
    of.lock().unwrap_or_else(PoisonError::into_inner)
}

pub fn reading(hub: &Hub) -> Value {
    let now = lock(&NOW).clone();
    if !now.is_null() {
        return now;
    }
    let state = hub.read();
    json!({ "problem": state.links.get("obs").filter(|w| !w.is_empty() && *w != "on").cloned().unwrap_or_else(|| "Open OBS, and switch on its server under Tools, WebSocket Server Settings".into()) })
}

/// What the panel may ask for, in OBS’s own words.
pub fn wish(what: &str, value: &Value) -> Result<Value, String> {
    let name = value["name"].as_str().unwrap_or_default();
    let (order, words) = match what {
        "scene" => ("SetCurrentProgramScene", json!({ "sceneName": name })),
        "mute" => ("SetInputMute", json!({ "inputName": name, "inputMuted": value["on"] == true })),
        "volume" => ("SetInputVolume", json!({ "inputName": name, "inputVolumeDb": value["db"].as_f64().ok_or("")?.clamp(-100.0, 0.0) })),
        "transition" => ("SetCurrentSceneTransition", json!({ "transitionName": name })),
        "stream" => ("ToggleStream", json!({})),
        "record" => ("ToggleRecord", json!({})),
        "pause" => ("ToggleRecordPause", json!({})),
        "replay" => ("ToggleReplayBuffer", json!({})),
        "clip" => ("SaveReplayBuffer", json!({})),
        "camera" => ("ToggleVirtualCam", json!({})),
        _ => return Err(String::new()),
    };
    if lock(&NOW).is_null() {
        return Err("OBS isn’t connected".into());
    }
    let mut wishes = lock(&WISHES);
    wishes.retain(|(o, w)| !(order == "SetInputVolume" && o == order && w["inputName"] == words["inputName"])); // only the newest place of a slider counts
    wishes.push_back((order.into(), words));
    Ok(Value::Null)
}

fn account(hub: &Hub) -> Option<[String; 2]> {
    let state = hub.read();
    if !state.tiles().any(|t| t.kind == "obs") {
        return None;
    }
    Some([Some(state.settings.account("obs", "url")).filter(|u| !u.is_empty()).unwrap_or("127.0.0.1:4455").trim_start_matches("ws://").trim_end_matches('/').to_string(), state.settings.account("obs", "password").to_string()])
}

pub fn watch(hub: Arc<Hub>) {
    loop {
        let who = account(&hub);
        match &who {
            None => hub.link("obs", ""),
            Some(place) => {
                let why = connect(&hub, place).err().unwrap_or_default();
                *lock(&NOW) = Value::Null;
                lock(&WISHES).clear();
                hub.link("obs", &why);
            }
        }
        let end = Instant::now() + Duration::from_secs(5);
        while Instant::now() < end && account(&hub) == who {
            std::thread::sleep(Duration::from_millis(500));
        }
    }
}

fn sha(words: &str) -> String {
    let hash = rustls::crypto::aws_lc_rs::cipher_suite::TLS13_AES_128_GCM_SHA256.tls13().map(|s| s.common.hash_provider.hash(words.as_bytes()));
    base64::engine::general_purpose::STANDARD.encode(hash.as_ref().map_or(&[][..], |h| h.as_ref()))
}

const QUESTIONS: [&str; 7] = ["GetSceneList", "GetInputList", "GetSceneTransitionList", "GetStreamStatus", "GetRecordStatus", "GetReplayBufferStatus", "GetVirtualCamStatus"];

fn connect(hub: &Arc<Hub>, [url, password]: &[String; 2]) -> Result<(), String> {
    let (host, port) = url.rsplit_once(':').and_then(|(h, p)| Some((h, p.parse().ok()?))).unwrap_or((url, 4455));
    let wire = Wire::to(host, port, false).map_err(|_| "OBS doesn’t answer. Open it, and switch on its server under Tools, WebSocket Server Settings")?;
    let tcp = wire.tcp.clone();
    let (mut socket, _) = tungstenite::client(format!("ws://{host}:{port}"), wire).map_err(|_| "This isn’t OBS’s WebSocket server")?;
    let gone = || "OBS closed the connection".to_string();
    let _ = tcp.set_read_timeout(Some(Duration::from_millis(40)));
    let (mut ready, mut is, mut asked, mut dirty) = (false, json!({ "on": true }), Instant::now(), true);
    loop {
        match socket.read() {
            Ok(Message::Text(text)) => {
                let m: Value = serde_json::from_str(&text).unwrap_or_default();
                let d = &m["d"];
                match m["op"].as_u64() {
                    Some(0) => {
                        let mut hello = json!({ "rpcVersion": 1, "eventSubscriptions": 0x7FF });
                        if let (Some(salt), Some(challenge)) = (d["authentication"]["salt"].as_str(), d["authentication"]["challenge"].as_str()) {
                            hello["authentication"] = sha(&(sha(&format!("{password}{salt}")) + challenge)).into();
                        }
                        send(&mut socket, 1, hello).ok_or_else(gone)?;
                    }
                    Some(2) => {
                        ready = true;
                        hub.link("obs", "on");
                    }
                    Some(5) => dirty = true, // something changed: all of it is asked again, which is simpler than following each change
                    Some(7) if d["requestStatus"]["result"] == true => {
                        for name in learn(&mut is, d["requestType"].as_str().unwrap_or_default(), d["requestId"].as_str().unwrap_or_default(), &d["responseData"]) {
                            for order in ["GetInputMute", "GetInputVolume"] {
                                send(&mut socket, 6, json!({ "requestType": order, "requestId": name, "requestData": { "inputName": name } })).ok_or_else(gone)?;
                            }
                        }
                        *lock(&NOW) = is.clone();
                    }
                    _ => {}
                }
            }
            Ok(Message::Close(why)) => return Err(if why.is_some_and(|w| u16::from(w.code) == 4009) { "OBS refused the password".into() } else { gone() }),
            Ok(_) => {}
            Err(Error::Io(e)) if [ErrorKind::WouldBlock, ErrorKind::TimedOut, ErrorKind::Interrupted].contains(&e.kind()) => {}
            Err(_) => return Err(gone()),
        }
        if !ready {
            if asked.elapsed().as_secs() > 10 {
                return Err(gone());
            }
            continue;
        }
        while let Some((order, words)) = { let next = lock(&WISHES).pop_front(); next } {
            send(&mut socket, 6, json!({ "requestType": order, "requestId": "", "requestData": words })).ok_or_else(gone)?;
        }
        let since = asked.elapsed().as_millis();
        if (dirty && since > 150) || since > 5000 {
            (asked, dirty) = (Instant::now(), false);
            for order in QUESTIONS {
                send(&mut socket, 6, json!({ "requestType": order, "requestId": "" })).ok_or_else(gone)?;
            }
            if account(hub).as_ref() != Some(&[url.clone(), password.clone()]) {
                let _ = socket.close(None);
                return Ok(());
            }
        }
    }
}

fn send(socket: &mut WebSocket<Wire>, op: u8, d: Value) -> Option<()> {
    socket.send(Message::text(json!({ "op": op, "d": d }).to_string())).ok()
}

/// Puts an answer into what is known. Gives the names of inputs whose sound is still to be asked for.
fn learn(is: &mut Value, order: &str, of: &str, d: &Value) -> Vec<String> {
    let names = |list: &Value, key: &str| list.as_array().into_iter().flatten().filter_map(|x| x[key].as_str().map(str::to_string)).collect::<Vec<_>>();
    let running = |d: &Value| json!({ "on": d["outputActive"], "paused": d["outputPaused"] == true, "ms": d["outputDuration"], "lost": d["outputSkippedFrames"] });
    match order {
        "GetSceneList" => {
            let mut all = names(&d["scenes"], "sceneName");
            all.reverse(); // OBS counts from the bottom of its list
            (is["scenes"], is["scene"]) = (json!(all), d["currentProgramSceneName"].clone());
        }
        "GetInputList" => {
            let all = names(&d["inputs"], "inputName");
            if let Some(sounds) = is["sounds"].as_object_mut() {
                sounds.retain(|name, _| all.contains(name));
            }
            return all;
        }
        "GetInputMute" => is["sounds"][of]["muted"] = d["inputMuted"].clone(),
        "GetInputVolume" => is["sounds"][of]["db"] = d["inputVolumeDb"].clone(),
        "GetSceneTransitionList" => (is["transitions"], is["transition"]) = (json!(names(&d["transitions"], "transitionName")), d["currentSceneTransitionName"].clone()),
        "GetStreamStatus" => is["stream"] = running(d),
        "GetRecordStatus" => is["record"] = running(d),
        "GetReplayBufferStatus" => is["replay"] = running(d),
        "GetVirtualCamStatus" => is["camera"] = running(d),
        _ => {}
    }
    Vec::new()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::settings::Settings;

    #[test]
    fn signs_in_learns_the_scenes_and_switches_them() {
        let door = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        let place = door.local_addr().unwrap().to_string();
        let there = std::thread::spawn(move || {
            let mut socket = tungstenite::accept(door.accept().unwrap().0).unwrap();
            let say = |socket: &mut WebSocket<_>, op: u8, d: Value| socket.send(Message::text(json!({ "op": op, "d": d }).to_string())).unwrap();
            say(&mut socket, 0, json!({ "authentication": { "salt": "s", "challenge": "c" } }));
            let mut key = String::new();
            while let Ok(m) = socket.read() {
                let Ok(m) = serde_json::from_str::<Value>(m.to_text().unwrap_or_default()) else { continue };
                if m["op"] == 1 {
                    key = m["d"]["authentication"].as_str().unwrap().into();
                    say(&mut socket, 2, json!({}));
                }
                let (order, id) = (m["d"]["requestType"].as_str().unwrap_or_default().to_string(), m["d"]["requestId"].clone());
                let data = match order.as_str() {
                    "GetSceneList" => json!({ "currentProgramSceneName": "Talk", "scenes": [{ "sceneName": "Break" }, { "sceneName": "Talk" }] }),
                    "GetInputList" => json!({ "inputs": [{ "inputName": "Mic" }, { "inputName": "Picture" }] }),
                    "GetInputMute" if id == "Mic" => json!({ "inputMuted": true }),
                    "SetCurrentProgramScene" => return (key, m["d"]["requestData"]["sceneName"].clone()),
                    _ => Value::Null,
                };
                if m["op"] == 6 {
                    say(&mut socket, 7, json!({ "requestType": order, "requestId": id, "requestStatus": { "result": !data.is_null() }, "responseData": data }));
                }
            }
            (key, Value::Null)
        });
        let settings = Settings::parse(&format!(r#"{{"pages":[{{"tiles":[{{"id":"o","kind":"obs"}}]}}],"accounts":{{"obs":{{"url":"{place}","password":"p"}}}}}}"#)).unwrap();
        let hub = Hub::new(settings, || {});
        let mine = hub.clone();
        std::thread::spawn(move || watch(mine));
        let end = Instant::now() + Duration::from_secs(5);
        while reading(&hub)["sounds"]["Mic"]["muted"] != true && Instant::now() < end {
            std::thread::sleep(Duration::from_millis(10));
        }
        let now = reading(&hub);
        assert_eq!((&now["scenes"], &now["scene"], &now["sounds"]), (&json!(["Talk", "Break"]), &json!("Talk"), &json!({ "Mic": { "muted": true } })));
        wish("scene", &json!({ "name": "Break" })).unwrap();
        assert!(wish("quit", &Value::Null).is_err());
        let (key, scene) = there.join().unwrap();
        assert_eq!(scene, "Break");
        assert_eq!(key, sha(&(sha("ps") + "c")));
        assert_eq!(sha("abc"), "ungWv48Bz+pBQUDeXa4iI7ADYaOWF3qctBD/YfIAFa0=");
    }
}
