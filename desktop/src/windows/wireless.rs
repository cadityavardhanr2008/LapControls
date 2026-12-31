//! Bluetooth and Wi-Fi: what is there, and their switches.
use super::{com, looks, until_zero};
use serde_json::{Value, json};
use std::collections::HashMap;
use std::ffi::c_void;
use windows::Devices::Bluetooth::{BluetoothConnectionStatus, BluetoothDevice, BluetoothLEDevice, BluetoothMajorClass};
use windows::Devices::Enumeration::DeviceInformation;
use windows::Devices::Radios::{Radio, RadioAccessStatus, RadioKind, RadioState};
use windows::Win32::Devices::DeviceAndDriverInstallation::*;
use windows::Win32::Devices::Properties::{DEVPKEY_Device_FriendlyName, DEVPROPTYPE};
use windows::Win32::Foundation::{DEVPROPKEY, HANDLE};
use windows::Win32::Media::Audio::{DEVICE_STATE, IDeviceTopology, eRender};
use windows::Win32::Media::KernelStreaming::{IKsControl, KSIDENTIFIER, KSIDENTIFIER_0, KSIDENTIFIER_0_0, KSPROPERTY_TYPE_GET};
use windows::Win32::NetworkManagement::WiFi::*;
use windows::Win32::System::Com::CLSCTX_ALL;
use windows::core::{GUID, HSTRING, PCWSTR};

// ---- the radios
fn radio(kind: RadioKind) -> Option<Radio> {
    com();
    let all = Radio::GetRadiosAsync().ok()?.join().ok()?;
    all.into_iter().find(|r| r.Kind() == Ok(kind))
}

fn is_on(r: &Radio) -> bool {
    r.State() == Ok(RadioState::On)
}

fn switch(kind: RadioKind, on: bool, none: &str) -> Result<(), String> {
    let r = radio(kind).ok_or(none)?;
    let set = || r.SetStateAsync(if on { RadioState::On } else { RadioState::Off })?.join();
    match set() { Ok(RadioAccessStatus::Allowed) => Ok(()), _ => Err("Windows didn’t let LapControls switch that. Look in its settings, Privacy & security, Radios".into()) }
}

// ---- Bluetooth
const NONE: &str = "This laptop has no Bluetooth";

/// The names and batteries of all devices that say how full they are.
fn batteries() -> HashMap<String, u8> {
    const LEVEL: DEVPROPKEY = DEVPROPKEY { fmtid: GUID::from_u128(0x104ea319_6ee2_4701_bd47_8ddbf425bbe5), pid: 2 };
    let mut found = HashMap::new();
    for kind in ["BTHENUM", "BTHLE", "BTHLEDEVICE", "HID"] {
        let (kind, how) = (HSTRING::from(kind), CM_GETIDLIST_FILTER_ENUMERATOR | CM_GETIDLIST_FILTER_PRESENT);
        let mut size = 0;
        // SAFETY: first asks how long the list is; each value has room for what is asked
        unsafe {
            if CM_Get_Device_ID_List_SizeW(&mut size, &kind, how) != CR_SUCCESS { continue }
            let mut names = vec![0u16; size as usize];
            if CM_Get_Device_ID_ListW(&kind, &mut names, how) != CR_SUCCESS { continue }
            for one in names.split(|c| *c == 0).filter(|n| !n.is_empty()) {
                let (one, mut node, mut type_, mut level, mut long) = ([one, &[0]].concat(), 0, DEVPROPTYPE(0), 0u8, 1);
                if CM_Locate_DevNodeW(&mut node, PCWSTR(one.as_ptr()), CM_LOCATE_DEVNODE_NORMAL) != CR_SUCCESS
                    || CM_Get_DevNode_PropertyW(node, &LEVEL, &mut type_, Some(&mut level), &mut long, 0) != CR_SUCCESS { continue }
                let (mut name, mut long) = ([0u16; 256], 512);
                if CM_Get_DevNode_PropertyW(node, &DEVPKEY_Device_FriendlyName, &mut type_, Some(name.as_mut_ptr().cast()), &mut long, 0) == CR_SUCCESS {
                    found.insert(until_zero(&name).to_lowercase(), level.min(100));
                }
            }
        }
    }
    found
}

/// Name, picture, and whether it is connected, for all that are paired.
fn paired() -> Vec<(String, &'static str, bool)> {
    com();
    let list = |of: windows::core::Result<HSTRING>| of.and_then(|s| DeviceInformation::FindAllAsyncAqsFilter(&s)?.join()).into_iter().flatten().collect::<Vec<_>>();
    let mut all: Vec<(String, &'static str, bool)> = vec![];
    for info in list(BluetoothDevice::GetDeviceSelectorFromPairingState(true)) {
        let Some(d) = info.Id().ok().and_then(|id| BluetoothDevice::FromIdAsync(&id).ok()?.join().ok()) else { continue };
        let name = d.Name().map(|n| n.to_string()).unwrap_or_default();
        let icon = match d.ClassOfDevice().and_then(|c| c.MajorClass()) {
            Ok(BluetoothMajorClass::Phone) => "phone",
            Ok(BluetoothMajorClass::Computer) => "laptop",
            Ok(BluetoothMajorClass::AudioVideo) => looks(&name, "Bluetooth", false),
            Ok(BluetoothMajorClass::Peripheral) => if name.to_lowercase().contains("keyboard") { "keyboard" } else { "mouse" },
            _ => "bluetooth",
        };
        all.push((name, icon, d.ConnectionStatus() == Ok(BluetoothConnectionStatus::Connected)));
    }
    for info in list(BluetoothLEDevice::GetDeviceSelectorFromPairingState(true)) {
        let Some(d) = info.Id().ok().and_then(|id| BluetoothLEDevice::FromIdAsync(&id).ok()?.join().ok()) else { continue };
        let name = d.Name().map(|n| n.to_string()).unwrap_or_default();
        if !all.iter().any(|(n, ..)| *n == name) {
            let plain = name.to_lowercase();
            let icon = if plain.contains("keyboard") { "keyboard" } else if plain.contains("mouse") { "mouse" } else { "bluetooth" };
            all.push((name, icon, d.ConnectionStatus() == Ok(BluetoothConnectionStatus::Connected)));
        }
    }
    all.retain(|(n, ..)| !n.is_empty());
    all.sort_by_key(|(.., on)| !on);
    all
}

pub fn bluetooth() -> Value {
    let Some(r) = radio(RadioKind::Bluetooth) else { return json!({ "on": null, "list": [] }) };
    let full = batteries();
    // a battery may belong to a part of the device, such as "Buds3 Pro Hands-Free AG"
    let level = |name: &str| { let name = name.to_lowercase(); full.get(&name).or_else(|| full.iter().find(|(n, _)| n.starts_with(&name)).map(|(_, l)| l)).copied() };
    let list: Vec<_> = paired().into_iter().map(|(name, icon, on)| json!({ "level": level(&name).filter(|_| on), "name": name, "icon": icon, "on": on, "charging": false, "case": null })).collect();
    json!({ "on": is_on(&r), "list": list })
}

pub fn ask_bluetooth(what: &str, name: &str) -> Result<(), String> {
    do_bluetooth(what, name)
}

/// `what` is "on", "off", "connect" or "disconnect".
pub fn do_bluetooth(what: &str, name: &str) -> Result<(), String> {
    if ["on", "off"].contains(&what) {
        return switch(RadioKind::Bluetooth, what == "on", NONE);
    }
    match reconnect(name, what == "connect") {
        Some(true) => Ok(()),
        Some(false) => Err(if what == "connect" { "It didn’t answer. Is it switched on and near?" } else { "It didn’t let go" }.into()),
        None => Err("Windows connects this by itself as soon as it is switched on and near".into()),
    }
}

/// Only sound can be connected by a program: the driver behind the output is told to try once.
fn reconnect(name: &str, on: bool) -> Option<bool> {
    const BLUETOOTH_AUDIO: GUID = GUID::from_u128(0x7fa06c40_b8f6_4c7e_8556_e8c33a12e54d);
    const EVERY: DEVICE_STATE = DEVICE_STATE(0xf);
    let (all, mut done) = (super::sound::all()?, None);
    // SAFETY: Windows makes the objects; the wish is a plain structure without an answer
    unsafe {
        let list = all.EnumAudioEndpoints(eRender, EVERY).ok()?;
        for d in (0..list.GetCount().ok()?).filter_map(|n| list.Item(n).ok()) {
            let called = d.OpenPropertyStore(windows::Win32::System::Com::STGM_READ).and_then(|s| s.GetValue(&windows::Win32::Devices::FunctionDiscovery::PKEY_Device_FriendlyName)).map(|v| v.to_string()).unwrap_or_default();
            if !called.contains(name) { continue }
            let driver = || {
                let other = d.Activate::<IDeviceTopology>(CLSCTX_ALL, None)?.GetConnector(0)?.GetDeviceIdConnectedTo()?;
                all.GetDevice(&HSTRING::from(super::taken(other)))?.Activate::<IKsControl>(CLSCTX_ALL, None)
            };
            let Ok(driver) = driver() else { continue };
            let wish = KSIDENTIFIER { Anonymous: KSIDENTIFIER_0 { Anonymous: KSIDENTIFIER_0_0 { Set: BLUETOOTH_AUDIO, Id: u32::from(!on), Flags: KSPROPERTY_TYPE_GET } } };
            let worked = driver.KsProperty(&wish, size_of::<KSIDENTIFIER>() as u32, std::ptr::null_mut(), 0, &mut 0).is_ok();
            done = Some(done.unwrap_or(false) | worked);
        }
    }
    done
}

// ---- Wi-Fi
/// The line to Windows' Wi-Fi, closed again when it is let go.
struct Line(HANDLE, GUID);

impl Drop for Line {
    fn drop(&mut self) {
        // SAFETY: opened by `line`
        unsafe { WlanCloseHandle(self.0, None) };
    }
}

fn line() -> Option<Line> {
    let (mut on, mut list) = (HANDLE::default(), std::ptr::null_mut());
    if !super::has(windows::core::w!("wlanapi.dll")) { return None } // a server without Wi-Fi
    // SAFETY: Windows makes the list, and gets it back
    unsafe {
        if WlanOpenHandle(2, None, &mut 0, &mut on) != 0 { return None }
        let mut line = Line(on, GUID::zeroed());
        if WlanEnumInterfaces(on, None, &mut list) != 0 || list.is_null() { return None }
        let any = (*list).dwNumberOfItems > 0;
        if any { line.1 = (*list).InterfaceInfo[0].InterfaceGuid }
        WlanFreeMemory(list.cast());
        any.then_some(line)
    }
}

fn told<T: Copy>(line: &Line, what: WLAN_INTF_OPCODE) -> Option<T> {
    let (mut size, mut data): (u32, *mut c_void) = (0, std::ptr::null_mut());
    // SAFETY: the answer is copied only if it is long enough, then given back
    unsafe {
        if WlanQueryInterface(line.0, &line.1, what, None, &mut size, &mut data, None) != 0 || data.is_null() { return None }
        let got = (size as usize >= size_of::<T>()).then(|| data.cast::<T>().read_unaligned());
        WlanFreeMemory(data);
        got
    }
}

fn saved(line: &Line) -> Vec<String> {
    let mut list = std::ptr::null_mut();
    // SAFETY: the list says how long it is, and is given back
    unsafe {
        if WlanGetProfileList(line.0, &line.1, None, &mut list) != 0 || list.is_null() { return vec![] }
        let all = std::slice::from_raw_parts((*list).ProfileInfo.as_ptr(), (*list).dwNumberOfItems as usize).iter().map(|p| until_zero(&p.strProfileName)).collect();
        WlanFreeMemory(list.cast());
        all
    }
}

fn band(channel: u32) -> &'static str {
    match channel { 1..=14 => "2.4 GHz", 32..=177 => "5 GHz", _ => "" }
}

/// Saved networks, how good the connection is, and its name.
/// shortcut: since 2024 Windows tells the name only to programs that may know the place, and LapControls doesn't ask for that; without it the tile shows no name
pub fn wifi() -> Value {
    let Some(line) = line() else { return Value::Null };
    let mut all = json!({ "signal": null, "name": null, "rate": 0, "band": "" });
    if let Some(now) = told::<WLAN_CONNECTION_ATTRIBUTES>(&line, wlan_intf_opcode_current_connection).filter(|c| c.isState == wlan_interface_state_connected) {
        let (a, channel) = (now.wlanAssociationAttributes, told::<u32>(&line, wlan_intf_opcode_channel_number).unwrap_or(0));
        let name = String::from_utf8_lossy(&a.dot11Ssid.ucSSID[..(a.dot11Ssid.uSSIDLength as usize).min(32)]).into_owned();
        // the tile thinks in dBm, Windows in percent, from -100 to -50
        all = json!({ "signal": f64::from(a.wlanSignalQuality) / 2.0 - 100.0, "name": name, "rate": a.ulRxRate / 1000, "band": band(channel), "locked": now.wlanSecurityAttributes.bSecurityEnabled.as_bool() });
    }
    all["on"] = radio(RadioKind::WiFi).is_some_and(|r| is_on(&r)).into();
    all["saved"] = saved(&line).into();
    all
}

/// Joins a network this laptop knows.
pub fn join_wifi(name: &str) -> Result<(), String> {
    let line = line().ok_or("This laptop has no Wi-Fi")?;
    if !saved(&line).iter().any(|n| n == name) {
        return Err("Your laptop doesn’t know this network".into());
    }
    let words = HSTRING::from(name);
    let wish = WLAN_CONNECTION_PARAMETERS { wlanConnectionMode: wlan_connection_mode_profile, strProfile: PCWSTR(words.as_ptr()), dot11BssType: dot11_BSS_type_any, ..Default::default() };
    // SAFETY: the words outlive the call
    if unsafe { WlanConnect(line.0, &line.1, &wish, None) } == 0 { Ok(()) } else { Err("The network didn’t answer. Is it near?".into()) }
}

pub fn leave_wifi() -> Result<(), String> {
    let line = line().ok_or("This laptop has no Wi-Fi")?;
    // SAFETY: a plain wish
    if unsafe { WlanDisconnect(line.0, &line.1, None) } == 0 { Ok(()) } else { Err("Windows didn’t let the network go".into()) }
}

pub fn set_wifi(on: bool) -> Result<(), String> {
    switch(RadioKind::WiFi, on, "This laptop has no Wi-Fi")
}
