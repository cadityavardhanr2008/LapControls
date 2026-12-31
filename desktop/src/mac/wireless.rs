//! Bluetooth and Wi-Fi: what is there, and their switches.
use super::control::hidden;
use crate::later::run;
use objc2::msg_send;
use objc2::rc::{Allocated, Retained};
use objc2::runtime::{AnyClass, AnyObject};
use objc2_foundation::NSString;
use serde_json::{Map, Value, json};
use std::ffi::c_void;
use std::sync::Mutex;

const BLUETOOTH: &str = "/System/Library/Frameworks/IOBluetooth.framework/IOBluetooth";

/// Every device this Mac knows, those that are connected first: its name, what macOS says about it, and whether it is connected.
fn known() -> (Option<bool>, Vec<(String, Map<String, Value>, bool)>) {
    let report: Value = run("/usr/sbin/system_profiler", &["SPBluetoothDataType", "-json"], 20).ok().and_then(|t| serde_json::from_str(&t).ok()).unwrap_or_default();
    let all = &report["SPBluetoothDataType"][0];
    let of = |key: &str, on: bool| all[key].as_array().into_iter().flatten().filter_map(Value::as_object).flatten().filter_map(move |(name, d)| Some((name.clone(), d.as_object()?.clone(), on))).collect::<Vec<_>>();
    (all["controller_properties"]["controller_state"].as_str().map(|s| s == "attrib_on"), [of("device_connected", true), of("device_not_connected", false)].concat())
}

/// What `pmset` says about things with a battery of their own: " -Keyboard (id=5)\t58%; charging".
fn levels(words: &str) -> Vec<(String, u64, bool)> {
    words.lines().filter_map(|line| {
        let (name, rest) = line.trim().strip_prefix('-')?.rsplit_once(" (id=")?;
        let rest = rest.split_once(')')?.1.trim();
        Some((name.to_string(), rest.split_once('%')?.0.parse().ok()?, rest.contains("; charging"))).filter(|(name, ..)| !name.starts_with("InternalBattery"))
    }).collect()
}

fn looks(kind: &str, name: &str) -> &'static str {
    let is = |word| kind.contains(word);
    if is("Keyboard") { "keyboard" } else if is("Head") { super::looks(name, "Bluetooth", false) } else if is("peaker") { "speaker" } else if is("hone") { "phone" } else if is("omputer") || is("aptop") { "laptop" } else if is("Mouse") || is("rackpad") { "mouse" } else { "bluetooth" }
}

pub fn bluetooth() -> Value {
    let level = |v: Option<&Value>| v.and_then(Value::as_str).and_then(|s| s.trim_end_matches('%').parse::<u64>().ok());
    let (on, all) = known();
    let told = levels(&run("/usr/bin/pmset", &["-g", "accps"], 5).unwrap_or_default());
    let list: Vec<_> = all.iter().map(|(name, d, here)| {
        let ears = ["device_batteryLevelLeft", "device_batteryLevelRight", "device_batteryLevelMain", "device_batteryLevel"].iter().filter_map(|k| level(d.get(*k))).min();
        let other = told.iter().find(|(n, ..)| n == name);
        json!({ "name": name, "icon": looks(d.get("device_minorType").and_then(Value::as_str).unwrap_or_default(), name), "on": here,
            "level": ears.or(other.map(|o| o.1)).filter(|_| *here), "charging": other.is_some_and(|o| o.2), "case": level(d.get("device_batteryLevelCase")) })
    }).collect();
    json!({ "on": on, "list": list })
}

/// The network a tile joined, and the channel it was on. macOS hides the name of the current network, as it tells where you are.
/// shortcut: another network on the same channel, chosen on the Mac itself, keeps the old name until the Wi-Fi was off; CWInterface.ssid knows better once there is leave to use the location
static JOINED: Mutex<Option<(String, Option<isize>)>> = Mutex::new(None);

/// Saved networks, how good the connection is, and its name when a tile made it.
pub fn wifi() -> Value {
    let saved = card_name().and_then(|card| run("/usr/sbin/networksetup", &["-listpreferredwirelessnetworks", &card], 5)).map(|t| t.lines().skip(1).map(|l| l.trim().to_string()).filter(|l| !l.is_empty()).collect::<Vec<_>>()).unwrap_or_default();
    // SAFETY: loads the framework, then only reads numbers from it, with the types its headers give
    unsafe {
        let Some(card) = card() else { return Value::Null };
        let (on, signal, rate): (bool, isize, f64) = (msg_send![&*card, powerOn], msg_send![&*card, rssiValue], msg_send![&*card, transmitRate]);
        let locked: isize = msg_send![&*card, security]; // 0 is an open network, and an endless number one that it can't tell
        let channel: Option<Retained<AnyObject>> = msg_send![&*card, wlanChannel];
        let (band, number): (isize, isize) = channel.map_or((0, 0), |c| (msg_send![&*c, channelBand], msg_send![&*c, channelNumber]));
        let here = on && signal < 0;
        let mut joined = JOINED.lock().unwrap_or_else(|broken| broken.into_inner());
        let name = still(&mut joined, here, number);
        json!({ "on": on, "signal": Some(signal).filter(|_| here), "name": name, "locked": here && locked > 0 && locked != isize::MAX, "saved": saved, "rate": rate.round(), "band": match band { 1 => "2.4 GHz", 2 => "5 GHz", 3 => "6 GHz", _ => "" } })
    }
}

/// The name is right for as long as the connection stays what it was.
fn still(joined: &mut Option<(String, Option<isize>)>, here: bool, channel: isize) -> Option<String> {
    let (name, on) = joined.take()?;
    (here && on.is_none_or(|on| on == channel)).then(|| {
        *joined = Some((name.clone(), Some(channel)));
        name
    })
}

/// The Wi-Fi card as macOS's own framework sees it.
fn card() -> Option<Retained<AnyObject>> {
    // SAFETY: loads the framework; both calls take nothing and give an object or nothing
    unsafe {
        let _: Option<*mut c_void> = hidden("/System/Library/Frameworks/CoreWLAN.framework/CoreWLAN", c"OBJC_CLASS_$_CWWiFiClient");
        let client: Option<Retained<AnyObject>> = msg_send![AnyClass::get(c"CWWiFiClient")?, sharedWiFiClient];
        msg_send![&*client?, interface]
    }
}

fn card_name() -> Result<String, String> {
    let ports = run("/usr/sbin/networksetup", &["-listallhardwareports"], 5)?;
    ports.split("Hardware Port: ").find_map(|p| p.strip_prefix("Wi-Fi")?.split("Device: ").nth(1)?.lines().next().map(str::to_string)).ok_or("This Mac has no Wi-Fi".into())
}

/// Joins a network this Mac knows. `networksetup` says what went wrong but calls it a success, so its words count.
pub fn join_wifi(name: &str) -> Result<(), String> {
    let card = card_name()?;
    if !wifi()["saved"].as_array().is_some_and(|all| all.iter().any(|n| n == name)) {
        return Err("Your Mac doesn’t know this network".into());
    }
    let said = run("/usr/sbin/networksetup", &["-setairportnetwork", &card, name], 30)?;
    if said.contains("Could not find") {
        return Err("This network isn’t near".into());
    }
    if !said.trim().is_empty() {
        return Err("macOS didn’t join it. Choose it once in the Wi-Fi menu of your Mac".into());
    }
    *JOINED.lock().unwrap_or_else(|broken| broken.into_inner()) = Some((name.into(), None));
    Ok(())
}

pub fn leave_wifi() -> Result<(), String> {
    let card = card().ok_or("This Mac has no Wi-Fi")?;
    // SAFETY: takes nothing and gives nothing
    unsafe { msg_send![&*card, disassociate] }
    Ok(())
}

pub fn set_wifi(on: bool) -> Result<(), String> {
    run("/usr/sbin/networksetup", &["-setairportpower", &card_name()?, if on { "on" } else { "off" }], 10).map(drop)
}

/// Asks a second LapControls to do it: should macOS stop a program that touches Bluetooth without leave, it isn't this one.
pub fn ask_bluetooth(what: &str, name: &str) -> Result<(), String> {
    let me = std::env::current_exe().map_err(|e| e.to_string())?;
    run(me, &["--bluetooth", what, name], 20).map(drop).map_err(|why| if why.trim().is_empty() { "On your Mac, open System Settings, Privacy & Security, Bluetooth, and allow LapControls".into() } else { why })
}

/// What that second one does. `what` is "on", "off", "connect" or "disconnect".
pub fn do_bluetooth(what: &str, name: &str) -> Result<(), String> {
    if what == "ask" {
        // SAFETY: nobody listens, so macOS only shows its question
        unsafe {
            super::input::may_bluetooth();
            let one: Allocated<AnyObject> = msg_send![AnyClass::get(c"CBCentralManager").ok_or("This Mac has no Bluetooth")?, alloc];
            let _asking: Retained<AnyObject> = msg_send![one, initWithDelegate: None::<&AnyObject>, queue: None::<&AnyObject>];
            for _ in 0..500 {
                if super::input::may_bluetooth() != 0 { break }
                objc2_foundation::NSRunLoop::currentRunLoop().runUntilDate(&objc2_foundation::NSDate::dateWithTimeIntervalSinceNow(0.2));
            }
        }
        return Ok(());
    }
    // SAFETY: both functions take or give one int, and the device's methods are those of its public header
    unsafe {
        if ["on", "off"].contains(&what) {
            let want = i32::from(what == "on");
            let set: unsafe extern "C" fn(i32) = hidden(BLUETOOTH, c"IOBluetoothPreferenceSetControllerPowerState").ok_or("This Mac can’t switch Bluetooth from here")?;
            let get: unsafe extern "C" fn() -> i32 = hidden(BLUETOOTH, c"IOBluetoothPreferenceGetControllerPowerState").ok_or("This Mac can’t switch Bluetooth from here")?;
            set(want);
            for _ in 0..25 {
                if get() == want {
                    return Ok(());
                }
                std::thread::sleep(std::time::Duration::from_millis(200));
            }
            return Err("Bluetooth didn’t switch".into());
        }
        let _: Option<*mut c_void> = hidden(BLUETOOTH, c"OBJC_CLASS_$_IOBluetoothDevice");
        let at = known().1.into_iter().find(|(n, ..)| n == name).and_then(|(_, d, _)| d.get("device_address")?.as_str().map(str::to_string)).ok_or("This device is no longer paired with your Mac")?;
        let class = AnyClass::get(c"IOBluetoothDevice").ok_or("This Mac has no Bluetooth")?;
        let device: Option<Retained<AnyObject>> = msg_send![class, deviceWithAddressString: &*NSString::from_str(&at)];
        let device = device.ok_or("This device is no longer paired with your Mac")?;
        let status: i32 = if what == "connect" { msg_send![&*device, openConnection] } else { msg_send![&*device, closeConnection] };
        if status == 0 { Ok(()) } else if what == "connect" { Err("It didn’t answer. Is it switched on and near?".into()) } else { Err("It didn’t let go".into()) }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn batteries_of_things_are_read() {
        let words = "Now drawing from 'AC Power'\n -InternalBattery-0 (id=3)\t85%; AC attached; not charging present: true\n -Desk (left) board (id=52)\t58%; \n -Mouse (id=9)\t7%; charging; 1:00\n";
        assert_eq!(levels(words), [("Desk (left) board".into(), 58, false), ("Mouse".into(), 7, true)]);
        assert_eq!((looks("Keyboard", "x"), looks("Headphones", "AirPods Pro"), looks("", "x")), ("keyboard", "earbuds", "bluetooth"));
    }

    #[test]
    fn a_network_keeps_its_name_only_while_the_connection_stays() {
        let mut joined = Some(("Attic".to_string(), None));
        assert_eq!(still(&mut joined, true, 36).as_deref(), Some("Attic"));
        assert_eq!(still(&mut joined, true, 36).as_deref(), Some("Attic"));
        assert_eq!(still(&mut joined, true, 11), None);
        assert_eq!(still(&mut joined, true, 36), None);
    }

    #[test]
    #[ignore = "prints what this Mac has"]
    fn shows_what_is_there() {
        let b = bluetooth();
        let w = wifi();
        println!("on {}, {} devices, levels {:?}, {} {} {} saved", b["on"], b["list"].as_array().unwrap().len(), b["list"].as_array().unwrap().iter().map(|d| (&d["icon"], &d["on"], &d["level"])).collect::<Vec<_>>(), w["signal"], w["band"], w["saved"].as_array().unwrap().len());
    }
}
