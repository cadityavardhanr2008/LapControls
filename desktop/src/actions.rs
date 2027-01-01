//! What a tap does. A panel says which of its tiles was used and how; everything else is looked up here.
use crate::hub::Hub;
use crate::{asks, audio, calls, computer, dev, home, keys, later, media, net, obs, os, people, screen, tools};
use serde_json::{Value, json};
use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering::SeqCst};

/// Does it, or says why not. The panel shows the reason; without one it says that nothing arrived.
fn run(hub: &Arc<Hub>, key: &str, action: &Value) -> Result<Value, String> {
    let (kind, value) = (action["type"].as_str().unwrap_or_default(), &action["value"]);
    let done = |ok: bool| if ok { Ok(Value::Null) } else { Err(String::new()) };
    // while the computer is locked a device may look, and say which page it shows, but do nothing
    let barred = hub.read().barred();
    let shut = || Err("Unlock your Mac first".to_string());
    if let Some(id) = action["tile"].as_str() {
        let tile = hub.read().tile(key, id).ok_or("This tile is no longer on your computer’s list")?;
        // a focus timer begins its next part without a finger, and some answers take a call to ask for
        let looks = kind == "fetch" || kind == "seen" || kind == "picture" || (kind == "keep" && tile.kind == "focus") || (kind == "call" && tile.net["calls"][action["name"].as_str().unwrap_or_default()]["asks"] == true);
        if barred && !looks {
            return shut();
        }
        // what could do harm has to be switched on in the settings, by its exact name
        let on = |name: &str| tile.options.get(name).and_then(Value::as_bool) == Some(true);
        let text = value.as_str().unwrap_or_default();
        let option = |name: &str| tile.options.get(name).and_then(Value::as_str).unwrap_or_default();
        let number = || value.as_f64().unwrap_or(0.0);
        let ok = |done: Result<(), String>| done.map(|()| Value::Null);
        // a finger on the trackpad says something sixty times a second, and nothing on the panel changes for it
        if let ("trackpad", "move" | "scroll") = (tile.kind.as_str(), kind) {
            let (x, y) = (value[0].as_f64().unwrap_or(0.0), value[1].as_f64().unwrap_or(0.0));
            return ok(if kind == "move" { os::move_by(x, y) } else { os::scroll(x, y) });
        }
        if tile.kind == "screen" {
            let may = tile.options.get("control") != Some(&json!(false));
            let at = || screen::spot(key, &tile.id, &value["at"]).ok_or("The picture isn’t there yet");
            return ok(match kind {
                "look" => screen::look(hub, key, &tile.id, value),
                "seen" => {
                    screen::seen(key, &tile.id, value.as_u64().unwrap_or(0));
                    Ok(())
                }
                "allow" => {
                    if os::may_see() { os::ask_to_press() } else { os::ask_to_see() }
                    Ok(())
                }
                _ if !may => Err(String::new()),
                "at" => at().map_err(str::to_string).and_then(os::move_to),
                // fingers that work like a trackpad click where the pointer is
                "click" if value["at"].is_null() => keys::click(key, value["what"].as_str().unwrap_or("left"), None),
                "click" => at().map_err(str::to_string).and_then(|at| keys::click(key, value["what"].as_str().unwrap_or("left"), Some(at))),
                "move" => os::move_by(value[0].as_f64().unwrap_or(0.0), value[1].as_f64().unwrap_or(0.0)),
                "scroll" => screen::far(key, &tile.id, value).map_or(Ok(()), |(x, y)| os::scroll(x, y)),
                "press" => os::press(text, None),
                "type" if text.len() <= 20000 => os::write(text),
                _ => Err(String::new()),
            });
        }
        return match (tile.kind.as_str(), kind) {
            (_, "keep") => {
                hub.keep(&tile.id, value.clone());
                done(true)
            }
            (_, "fetch") => net::more(&tile.net, text),
            (_, "call") => net::call(&tile.net, action["name"].as_str().unwrap_or_default(), value).inspect(|_| if tile.net["calls"][action["name"].as_str().unwrap_or_default()]["asks"] != true { net::again(hub, &tile.net) }),
            // a tile that shows things from the internet may open one of them here, in the browser
            (_, "link") if !tile.net.is_null() && ["https://", "http://"].iter().any(|s| text.starts_with(s)) => done(os::open(text)),
            (_, "picture") => tools::cover(text).map(Value::String).ok_or_else(String::new),
            ("processes", "end") if on("end") => match value["app"].as_str() {
                Some(app) if os::quit_app(app) => done(true),
                _ => computer::end(value["pid"].as_u64().unwrap_or_default() as u32, value["name"].as_str().unwrap_or_default()),
            },
            ("programs" | "dock", "open") => done(os::open_app(text)),
            ("dock", "quit") if on("quit") => done(os::quit_app(text)),
            ("clipboard", "copy") => done(people::copy_again(value.as_u64().unwrap_or_default())),
            ("docker", "start" | "stop" | "restart") if on("allow") => {
                let end = tools::container_do(text, kind);
                later::again("docker");
                end
            }
            ("asks", "answer") if hub.read().settings.accounts.get("agents").and_then(|a| a.get("on")) == Some(&json!(true)) => ok(asks::answer(value)),
            ("watching", "press") if on("press") && ["f", "c"].contains(&text) => {
                ok(tools::key(hub, &tile, text))
            }
            ("watching", "jump") => ok(tools::jump(hub, &tile, value)),
            ("watching", "skip") => ok(tools::skip(hub, &tile, value.as_i64() != Some(-1))),
            ("watching", "go") => ok(tools::play_there(hub, &tile, text)),
            ("wireless" | "wifi", "wifi") => ok(os::set_wifi(value == true)).inspect(|_| later::again("wireless")),
            ("wireless" | "wifi", "join") => ok(os::join_wifi(text)).inspect(|_| later::again("wireless")),
            ("wireless" | "wifi", "leave") => ok(os::leave_wifi()).inspect(|_| later::again("wireless")),
            ("wireless" | "bluetooth", "bluetooth") => ok(os::ask_bluetooth(if value == true { "on" } else { "off" }, "")).inspect(|_| later::again("wireless")),
            ("wireless" | "bluetooth", "connect" | "disconnect") => ok(os::ask_bluetooth(kind, text)).inspect(|_| later::again("wireless")),
            ("call", "mic") => done(os::set_mic(value == false)),
            ("call", "answer" | "decline" | "end" | "camera") => ok(calls::wish(kind)),
            ("obs", "stream") if !on("stream") => Err(String::new()),
            ("obs", what) => obs::wish(what, value),
            ("servers", "open") => ok(dev::server("open", value)),
            ("servers", "stop") if on("allow") => ok(dev::server("stop", value)),
            ("services", "start" | "stop" | "restart") if on("allow") => ok(dev::service(option("names"), text, kind)),
            ("tasks", "run") => ok(dev::start(hub, &tile, value.as_u64().unwrap_or(u64::MAX) as usize)),
            ("tasks", "stop") => ok(dev::stop(&tile, value.as_u64().unwrap_or(u64::MAX) as usize)),
            ("command", "again") => {
                later::again(&tools::asked(&tile));
                done(true)
            }
            ("games", "open") if tile.options.get("play") != Some(&json!(false)) => done(tools::play(text)),
            ("house", "set") => ok(home::touch(hub, &tile, value)),
            ("assist", "ask") if (1..=1000).contains(&text.len()) => home::ask(hub, text),
            ("keys", "key") => keys::touch(hub, key, &tile, value),
            ("slider", "set") => ok(keys::set_level(hub, Some(option("what")).filter(|w| !w.is_empty()).unwrap_or("volume"), option("app"), number())),
            ("slider", "off") => done(if option("what") == "mic" { os::set_mic(value == true) } else { os::mute(value == true) }),
            ("outputs", "choose") => done(os::choose_way(value["id"].as_str().unwrap_or_default(), value["in"] == true)),
            ("outputs", "set") => done(os::set_way(value["id"].as_str().unwrap_or_default(), value["in"] == true, value["value"].as_f64().unwrap_or(0.0).clamp(0.0, 100.0) as u8)),
            ("mic", "set") => done(os::set_mic(value == true)),
            ("mic", "talk") => done(keys::talk(key, value == true)),
            ("mixer", "set") => ok(audio::set_app(hub, value["id"].as_str().unwrap_or_default(), value["value"].as_f64().unwrap_or(100.0))),
            ("equalizer", "set") => ok(audio::set_bands(hub, value)),
            ("ducking", "set") => ok(audio::set_voice(hub, (value == true).then(|| (option("app"), tile.options.get("left").and_then(Value::as_f64).unwrap_or(30.0))))),
            ("listen", "listen") => ok(audio::listen(hub, key, value == true, on("quiet"))),
            ("mixer" | "equalizer" | "ducking" | "spectrum" | "listen", "allow") => ok(audio::ask(hub)),
            ("sleep", "set") => {
                audio::sleep(number());
                done(true)
            }
            ("radio", "play") => done(os::radio(Some(text))),
            ("radio", "stop") => {
                os::radio(None);
                done(true)
            }
            ("trackpad" | "numpad" | "typing" | "call", "allow") => {
                os::ask_to_press();
                done(true)
            }
            ("trackpad", "click") => ok(keys::click(key, text, None)),
            ("trackpad" | "numpad" | "typing", "press") => ok(os::press(text, None)),
            ("typing", "type") if text.len() <= 20000 => ok(os::write(text)),
            _ => done(false),
        }
        .inspect(|_| hub.hurry());
    }
    if kind == "device" {
        hub.told(key, value.clone());
        return done(true);
    }
    if barred && kind != "page" {
        return shut();
    }
    if kind == "set" {
        return hub.show_set(key, value.as_str().unwrap_or(":first")).map(|()| Value::Null);
    }
    if kind == "page" {
        hub.turn(key, value.as_u64().unwrap_or_default() as usize);
        return done(true);
    }
    let was = media::place(hub);
    let went = media::act(hub, kind, value.as_f64().unwrap_or(0.0));
    if went && kind == "seek" {
        media::check_place(hub, was, std::time::Duration::from_millis(1500));
    }
    done(went)
}

/// Does it and hands over the answer. What can take a while does not hold up the next tap.
pub fn answer(hub: &Arc<Hub>, key: &str, action: Value, slow: &Arc<AtomicUsize>, say: impl FnOnce(Value) + Send + 'static) {
    let id = action["id"].clone();
    let reply = move |done: Result<Value, String>| match done {
        Ok(Value::Null) => json!({ "answer": id, "done": true }),
        Ok(value) => json!({ "answer": id, "done": true, "value": value }),
        Err(why) => json!({ "answer": id, "done": false, "why": why }),
    };
    if action["tile"].is_null() || ["keep", "move", "scroll", "seen", "at", "click"].iter().any(|t| action["type"] == *t) {
        return say(reply(run(hub, key, &action)));
    }
    if slow.fetch_add(1, SeqCst) >= 24 {
        slow.fetch_sub(1, SeqCst);
        return say(reply(Err("Too much at once. Try again in a moment".into())));
    }
    let (hub, key, slow) = (hub.clone(), key.to_string(), slow.clone());
    std::thread::spawn(move || {
        let done = run(&hub, &key, &action);
        slow.fetch_sub(1, SeqCst);
        say(reply(done));
    });
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::hub::Device;
    use crate::settings::Settings;

    #[test]
    fn a_locked_computer_takes_nothing_from_a_device_but_still_shows_itself() {
        // SAFETY: every test sets the same value, before anything here reads it
        unsafe { std::env::set_var("LAPCONTROLS_HOME", std::env::temp_dir().join(format!("lapcontrols-cargo-test-{}", std::process::id()))) };
        let settings = json!({ "pages": [{ "name": "A", "tiles": [{ "id": "n", "kind": "notes" }, { "id": "f", "kind": "focus" }, { "id": "c", "kind": "call" }] }], "on": {} });
        let hub = Hub::new(Settings::parse(&settings.to_string()).unwrap(), || {});
        hub.change(&[], |s| drop(s.devices.insert("a".into(), Device { name: "Pad".into(), state: "connected", key: "secret".into(), back: None, facts: Value::Null })));
        let _panel = hub.join("secret", None, false).unwrap();
        let shut = |action: Value| run(&hub, "secret", &action) == Err("Unlock your Mac first".into());
        let note = json!({ "tile": "n", "type": "keep", "value": "words" });
        assert!(!shut(note.clone()));
        hub.read().locked = true;
        for action in [note.clone(), json!({ "tile": "c", "type": "answer" }), json!({ "tile": "c", "type": "decline" }), json!({ "type": "volume", "value": 1 }), json!({ "type": "seek", "value": 1 }), json!({ "type": "set", "value": "x" })] {
            assert!(shut(action.clone()), "{action}");
        }
        assert!(!shut(json!({ "tile": "n", "type": "picture", "value": "/Applications/None.app" })));
        assert!(!shut(json!({ "tile": "n", "type": "fetch", "value": "https://example.com" })) && !shut(json!({ "tile": "f", "type": "keep", "value": {} })) && !shut(json!({ "type": "page", "value": 0 })));
        hub.read().settings.look.insert("lock".into(), json!(false));
        assert!(!shut(note));
    }
}
