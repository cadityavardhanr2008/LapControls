//! What only macOS knows, for the rest of the program to use without unsafe code.
mod apps;
mod control;
mod input;
mod iokit;
mod letters;
mod mixer;
mod screen;
mod sound;
mod system;
mod wireless;

pub use apps::*;
pub use control::*;
pub use input::*;
pub use letters::*;
pub use mixer::*;
pub use screen::*;
pub use sound::*;
pub use system::*;
pub use wireless::*;

pub use crate::common::*;
use crate::later::run;
use iokit::{Smc, find};
use serde_json::{Value, json};
use std::cell::OnceCell;

pub const NAME: &str = "This Mac";
/// How the panel knows which computer it belongs to.
pub const SYSTEM: &str = "mac";

/// How many of the cores are the saving kind.
pub fn slow_cores() -> u32 {
    let (mut count, mut size) = (0u32, size_of::<u32>());
    // SAFETY: `count` has the size that is given, and both outlive the call
    unsafe { libc::sysctlbyname(c"hw.perflevel1.logicalcpu".as_ptr(), (&raw mut count).cast(), &mut size, std::ptr::null_mut(), 0) };
    count
}

pub fn graphics() -> Value {
    let all = find("IOAccelerator");
    let Some(gpu) = all.iter().find(|g| g["PerformanceStatistics"].is_object()) else { return Value::Null };
    let now = &gpu["PerformanceStatistics"];
    // on Apple's own chips, graphics can use most of the computer's memory
    let total = gpu["VRAM,totalMB"].as_u64().map(|mb| mb << 20);
    json!({ "name": gpu["model"], "cores": gpu["gpu-core-count"], "load": now["Device Utilization %"], "used": now["In use system memory"].as_u64().or(now["vramUsedBytes"].as_u64()).map(|b| b / 10_485_760 * 10_485_760), "total": total })
}

/// Watts for the whole computer, and each fan with the most it can do.
pub fn power() -> Value {
    thread_local!(static CHIP: OnceCell<Option<Smc>> = const { OnceCell::new() });
    CHIP.with(|chip| {
        let Some(chip) = chip.get_or_init(Smc::open) else { return Value::Null };
        let round = |v: f64| (v * 10.0).round() / 10.0;
        let fan = |n: u8| Some([chip.read(&[b'F', b'0' + n, b'A', b'c'])?.round(), chip.read(&[b'F', b'0' + n, b'M', b'x']).unwrap_or(6000.0)]);
        let fans: Vec<_> = (0..chip.read(b"FNum").unwrap_or(0.0) as u8).filter_map(fan).collect();
        json!({ "watts": chip.read(b"PSTR").filter(|w| *w > 0.0).map(round), "fans": fans })
    })
}

pub fn battery() -> Value {
    let all = find("AppleSmartBattery");
    let Some(b) = all.first().filter(|b| b["CurrentCapacity"].is_number()) else { return Value::Null };
    let (charging, plugged) = (b["IsCharging"] == true, b["ExternalConnected"] == true);
    let minutes = if charging { &b["AvgTimeToFull"] } else { &b["AvgTimeToEmpty"] }.as_u64().filter(|m| *m < 6000 && (charging || !plugged));
    let cells = &b["BatteryData"];
    let health = cells["NominalChargeCapacity"].as_f64().zip(cells["DesignCapacity"].as_f64()).map(|(now, new)| (now / new * 100.0).round().min(100.0));
    json!({ "level": b["CurrentCapacity"], "charging": charging, "plugged": plugged, "left": minutes.map(|m| m * 60), "cycles": b["CycleCount"], "health": health })
}

/// Keyboards, mice and headphones that tell how full they are.
pub fn accessories() -> Vec<Value> {
    let mut all: Vec<Value> = bluetooth()["list"].as_array().into_iter().flatten().filter(|d| d["level"].is_number()).cloned().collect();
    let more = find("AppleDeviceManagementHIDEventService").into_iter().filter(|d| d["BatteryPercent"].is_number()).map(|d| json!({ "name": d["Product"], "icon": "mouse", "level": d["BatteryPercent"] }));
    for one in more {
        if !all.iter().any(|a| a["name"] == one["name"]) {
            all.push(one);
        }
    }
    all
}


/// Whether that program still runs.
pub fn alive(pid: i32) -> bool {
    // SAFETY: signal 0 only asks, nothing is sent
    pid > 0 && unsafe { libc::kill(pid, 0) == 0 }
}

pub fn now() -> Now {
    // SAFETY: both structures outlive the calls, and an empty one is a valid one
    let t = unsafe {
        let (seconds, mut t) = (libc::time(std::ptr::null_mut()), std::mem::zeroed::<libc::tm>());
        libc::localtime_r(&seconds, &mut t);
        t
    };
    Now { day: format!("{}-{:02}-{:02}", t.tm_year + 1900, t.tm_mon + 1, t.tm_mday), weekday: t.tm_wday as u32, minute: (t.tm_hour * 60 + t.tm_min) as u32 }
}

/// Opens an address or a file with whatever is meant for it.
pub fn open(what: &str) -> bool {
    !what.starts_with('-') && std::process::Command::new("/usr/bin/open").arg(what).status().is_ok_and(|s| s.success())
}

pub fn steam() -> std::path::PathBuf {
    crate::tools::home().join("Library/Application Support/Steam")
}

/// The picture, or the film, on the desktop of the first screen.
/// shortcut: where every Space has an Apple film of its own, this shows Apple's standard picture; read `Spaces` in the same file for that.
pub fn wallpaper() -> Option<std::path::PathBuf> {
    let file = desktop_picture()?;
    if !file.ends_with("DefaultDesktop.heic") {
        return Some(file);
    }
    // for Apple's moving wallpapers macOS names a stand-in. Which film it is stands in a file, in a file inside it
    let folder = std::path::PathBuf::from(std::env::var_os("HOME")?).join("Library/Application Support/com.apple.wallpaper");
    let script = r#"plutil -extract AllSpacesAndDisplays.Desktop.Content.Choices.0.Configuration raw -o - "$1" | base64 -d | plutil -extract assetID raw -o - -"#;
    let film = run("/bin/sh", &["-c", script, "sh", &folder.join("Store/Index.plist").to_string_lossy()], 5).unwrap_or_default();
    let film = film.trim();
    let places = [format!("aerials/videos/{film}.mov"), format!("aerials/thumbnails/{film}.png")];
    Some(places.iter().map(|p| folder.join(p)).find(|p| !film.is_empty() && !film.contains('/') && p.is_file()).unwrap_or(file))
}

/// One picture of a film.
fn still(film: &std::path::Path) -> Option<std::path::PathBuf> {
    let folder = std::env::temp_dir().join(format!("lapcontrols-film-{}-{:x}", std::process::id(), getrandom::u64().ok()?));
    std::fs::create_dir(&folder).ok()?;
    let _ = run("/usr/bin/qlmanage", &["-t", "-s", "1920", "-o", &folder.to_string_lossy(), &film.to_string_lossy()], 20);
    std::fs::read_dir(&folder).ok()?.flatten().map(|f| f.path()).next()
}

/// A photo of any kind as a JPEG with at most `side` pixels on its longer side.
pub fn smaller(photo: &std::path::Path, side: u32) -> Option<Vec<u8>> {
    if photo.extension().is_some_and(|e| e.eq_ignore_ascii_case("mov")) {
        let still = still(photo)?;
        let small = smaller(&still, side);
        let _ = std::fs::remove_dir_all(still.parent()?);
        return small;
    }
    let new = std::env::temp_dir().join(format!("lapcontrols-photo-{}-{:x}.jpg", std::process::id(), getrandom::u64().ok()?));
    let done = std::process::Command::new("/usr/bin/sips").args(["-s", "format", "jpeg", "-s", "formatOptions", "82", "-Z", &side.to_string()]).arg(photo).arg("--out").arg(&new).output();
    let bytes = done.ok().filter(|d| d.status.success()).and_then(|_| std::fs::read(&new).ok());
    let _ = std::fs::remove_file(new);
    bytes
}
