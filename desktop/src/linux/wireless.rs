//! Bluetooth and Wi-Fi: what is there, and their switches. NetworkManager and BlueZ do the work, as on every desktop.
use super::{bus, looks};
use crate::later::run;
use gtk::gio::DBusConnection;
use gtk::prelude::*;
use serde_json::{Value, json};

const BLUEZ: &str = "org.bluez";

/// Everything BlueZ knows, by its path.
fn known(on: &DBusConnection) -> Option<Value> {
    bus::ask(on, BLUEZ, "/", "org.freedesktop.DBus.ObjectManager", "GetManagedObjects", None, 4).ok().map(|v| bus::plain(&v)[0].take())
}

pub fn bluetooth() -> Value {
    bus::system().and_then(|on| known(&on)).map_or(json!({ "on": null, "list": [] }), |all| about(&all))
}

/// Every device this laptop is paired with, those that are connected first.
fn about(all: &Value) -> Value {
    let all = || all.as_object().into_iter().flatten().map(|(_, v)| v);
    let on = all().find_map(|v| v["org.bluez.Adapter1"]["Powered"].as_bool());
    let mut list: Vec<Value> = all().filter(|v| v["org.bluez.Device1"]["Paired"] == true).map(|v| {
        let d = &v["org.bluez.Device1"];
        let (name, here) = (d["Alias"].as_str().unwrap_or_default(), d["Connected"] == true);
        let icon = match d["Icon"].as_str().unwrap_or_default() {
            "input-keyboard" => "keyboard",
            "input-mouse" | "input-tablet" => "mouse",
            "phone" => "phone",
            "computer" => "laptop",
            i if i.starts_with("audio") => looks(name, "Bluetooth", false),
            _ => "bluetooth",
        };
        json!({ "name": name, "icon": icon, "on": here, "level": v["org.bluez.Battery1"]["Percentage"].as_u64().filter(|_| here), "charging": false, "case": null })
    }).collect();
    list.sort_by_key(|d| d["on"] != true);
    json!({ "on": on, "list": list })
}

pub fn ask_bluetooth(what: &str, name: &str) -> Result<(), String> {
    do_bluetooth(what, name)
}

/// `what` is "on", "off", "connect" or "disconnect".
pub fn do_bluetooth(what: &str, name: &str) -> Result<(), String> {
    let on = bus::system().ok_or("This laptop has no Bluetooth")?;
    let all = known(&on).ok_or("This laptop has no Bluetooth")?;
    let find = |test: &dyn Fn(&Value) -> bool| all.as_object().into_iter().flatten().find(|(_, v)| test(v)).map(|(path, _)| path.clone());
    if ["on", "off"].contains(&what) {
        let card = find(&|v| v["org.bluez.Adapter1"].is_object()).ok_or("This laptop has no Bluetooth")?;
        return bus::set_property(&on, BLUEZ, &card, "org.bluez.Adapter1", "Powered", &(what == "on").to_variant());
    }
    let device = find(&|v| v["org.bluez.Device1"]["Alias"] == name && v["org.bluez.Device1"]["Paired"] == true).ok_or("This device is no longer paired with your laptop")?;
    bus::ask(&on, BLUEZ, &device, "org.bluez.Device1", if what == "connect" { "Connect" } else { "Disconnect" }, None, 20)
        .map(drop).map_err(|_| if what == "connect" { "It didn’t answer. Is it switched on and near?".into() } else { "It didn’t let go".into() })
}

// ---- Wi-Fi
fn nmcli(words: &[&str], seconds: u64) -> Result<String, String> {
    run("nmcli", &[&["-t"], words].concat(), seconds).map_err(|why| if why.contains("No such file") { "This needs NetworkManager on your laptop".into() } else { why.trim().trim_start_matches("Error: ").to_string() })
}

/// `nmcli -t` puts a colon between the parts, and a backslash before one that belongs to a name.
fn parts(line: &str) -> Vec<String> {
    let (mut all, mut now, mut signs) = (vec![], String::new(), line.chars());
    while let Some(c) = signs.next() {
        match c {
            '\\' => now.extend(signs.next()),
            ':' => all.push(std::mem::take(&mut now)),
            c => now.push(c),
        }
    }
    all.push(now);
    all
}

/// Saved networks, how good the connection is, and its name.
pub fn wifi() -> Value {
    let Ok(cards) = nmcli(&["-f", "TYPE,DEVICE", "device"], 5) else { return Value::Null };
    if !cards.lines().any(|l| l.starts_with("wifi:")) {
        return Value::Null;
    }
    let on = nmcli(&["radio", "wifi"], 5).is_ok_and(|t| t.trim() == "enabled");
    let saved: Vec<String> = nmcli(&["-f", "TYPE,NAME", "connection"], 5).unwrap_or_default().lines().map(parts).filter(|p| p[0].contains("wireless")).filter_map(|p| p.get(1).cloned()).collect();
    let near = nmcli(&["-f", "IN-USE,SIGNAL,FREQ,RATE,SSID,SECURITY", "device", "wifi", "list", "--rescan", "no"], 5).unwrap_or_default();
    let mut all = connection(&near);
    all["on"] = on.into();
    all["saved"] = saved.into();
    all
}

fn connection(near: &str) -> Value {
    let Some(p) = near.lines().map(parts).find(|p| p.len() >= 5 && p[0] == "*") else { return json!({ "signal": null, "name": null, "rate": 0, "band": "" }) };
    let first = |s: &str| s.split(' ').next().and_then(|n| n.parse::<f64>().ok()).unwrap_or(0.0);
    let band = match first(&p[2]) as u32 { 2000..3000 => "2.4 GHz", 4900..5925 => "5 GHz", 5925.. => "6 GHz", _ => "" };
    // the tile thinks in dBm, NetworkManager in percent, which it works out from -100 to -40
    json!({ "signal": first(&p[1]) * 0.6 - 100.0, "name": p[4], "rate": first(&p[3]), "band": band, "locked": p.get(5).is_some_and(|s| !s.is_empty() && s != "--") })
}

/// Joins a network this laptop knows.
pub fn join_wifi(name: &str) -> Result<(), String> {
    if !wifi()["saved"].as_array().is_some_and(|all| all.iter().any(|n| n == name)) {
        return Err("Your laptop doesn’t know this network".into());
    }
    nmcli(&["connection", "up", "id", name], 40).map(drop)
}

pub fn leave_wifi() -> Result<(), String> {
    let cards = nmcli(&["-f", "TYPE,DEVICE", "device"], 5)?;
    let card = cards.lines().map(parts).find(|p| p[0] == "wifi").and_then(|p| p.get(1).cloned()).ok_or("This laptop has no Wi-Fi")?;
    nmcli(&["device", "disconnect", &card], 15).map(drop)
}

pub fn set_wifi(on: bool) -> Result<(), String> {
    nmcli(&["radio", "wifi", if on { "on" } else { "off" }], 10).map(drop)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn devices_and_networks_are_read() {
        let all = json!({ "/org/bluez/hci0": { "org.bluez.Adapter1": { "Powered": true } },
            "/a": { "org.bluez.Device1": { "Alias": "Desk board", "Icon": "input-keyboard", "Paired": true, "Connected": false } },
            "/b": { "org.bluez.Device1": { "Alias": "AirPods", "Icon": "audio-headset", "Paired": true, "Connected": true }, "org.bluez.Battery1": { "Percentage": 70 } },
            "/c": { "org.bluez.Device1": { "Alias": "Somebody’s", "Paired": false } } });
        let got = about(&all);
        assert_eq!((&got["on"], &got["list"][0]["name"], &got["list"][0]["level"], &got["list"][1]["icon"], got["list"].as_array().unwrap().len()), (&json!(true), &json!("AirPods"), &json!(70), &json!("keyboard"), 2));
        let got = connection(" :40:2412 MHz:54 Mbit/s:Other:\n*:75:5180 MHz:540 Mbit/s:Attic\\: 5:WPA2\n");
        assert_eq!(got, json!({ "signal": -55.0, "name": "Attic: 5", "rate": 540.0, "band": "5 GHz", "locked": true }));
        assert_eq!(connection("*:75:5180 MHz:540 Mbit/s:Café:\n")["locked"], false);
        assert!(connection("")["signal"].is_null());
    }
}
