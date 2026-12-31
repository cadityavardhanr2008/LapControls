//! What only Linux knows, for the rest of the program to use without unsafe code. What a desktop doesn't offer gives nothing, and the tiles say so.
mod apps;
mod bus;
mod control;
mod input;
mod mixer;
mod portal;
mod screen;
mod sound;
mod system;
mod wireless;
mod x;

pub use crate::common::*;
pub use crate::scripts::{plain_letters, spoken, to_latin, to_telugu};
pub use apps::*;
pub use control::*;
pub use input::*;
pub use mixer::*;
pub use screen::*;
pub use sound::*;
pub use system::*;
pub use wireless::*;

use crate::later::{program, run};
use serde_json::{Value, json};
use std::ffi::{CString, c_void};
use std::path::{Path, PathBuf};

pub const NAME: &str = "This laptop";
/// How the panel knows which computer it belongs to.
pub const SYSTEM: &str = "linux";

/// Nothing to tidy up here.
pub fn tidy<T>(work: impl FnOnce() -> T) -> T {
    work()
}

/// The first line of a file that the system writes.
fn line(path: impl AsRef<Path>) -> Option<String> {
    std::fs::read_to_string(path).ok().map(|t| t.trim().to_string()).filter(|t| !t.is_empty())
}

fn number(path: impl AsRef<Path>) -> Option<f64> {
    line(path)?.parse().ok()
}

/// What is in a folder, in a fixed order.
fn inside_of(folder: &str) -> Vec<PathBuf> {
    let mut all: Vec<_> = std::fs::read_dir(folder).into_iter().flatten().flatten().map(|f| f.path()).collect();
    all.sort();
    all
}

/// How many of the cores are the saving kind: those that can't run as fast as the fastest.
pub fn slow_cores() -> u32 {
    let speeds: Vec<f64> = inside_of("/sys/devices/system/cpu").iter().filter_map(|c| number(c.join("cpu_capacity")).or_else(|| number(c.join("cpufreq/cpuinfo_max_freq")))).collect();
    let most = speeds.iter().copied().fold(0.0, f64::max);
    speeds.iter().filter(|s| **s < most * 0.8).count() as u32
}

pub fn graphics() -> Value {
    if let Some(text) = program("nvidia-smi").and_then(|p| run(p, &["--query-gpu=name,utilization.gpu,memory.used,memory.total", "--format=csv,noheader,nounits"], 5).ok()) {
        let parts: Vec<&str> = text.lines().next().unwrap_or_default().split(", ").collect();
        if let [name, load, used, total] = parts[..] {
            let bytes = |mb: &str| mb.trim().parse::<u64>().ok().map(|mb| mb << 20);
            return json!({ "name": name, "load": load.parse::<u64>().ok(), "used": bytes(used), "total": bytes(total) });
        }
    }
    // Intel's driver tells how fast its chip runs, not how busy it is, so only AMD's is asked
    let card = inside_of("/sys/class/drm").into_iter().map(|c| c.join("device")).find(|d| d.join("gpu_busy_percent").exists());
    let Some(card) = card else { return Value::Null };
    json!({ "name": "AMD graphics", "load": number(card.join("gpu_busy_percent")), "used": number(card.join("mem_info_vram_used")), "total": number(card.join("mem_info_vram_total")) })
}

/// Watts the battery gives, and each fan with the most it can do.
pub fn power() -> Value {
    let round = |v: f64| (v * 10.0).round() / 10.0;
    let fans: Vec<_> = inside_of("/sys/class/hwmon").iter().flat_map(|h| (1..=6).filter_map(|n| Some([number(h.join(format!("fan{n}_input")))?, number(h.join(format!("fan{n}_max"))).unwrap_or(6000.0)])).collect::<Vec<_>>()).collect();
    let watts = cell().and_then(|b| number(b.join("power_now")).or_else(|| Some(number(b.join("current_now"))? * number(b.join("voltage_now"))? / 1e6)).map(|w| w / 1e6));
    json!({ "watts": watts.filter(|w| *w > 0.0).map(round), "fans": fans })
}

const SUPPLY: &str = "/sys/class/power_supply";

/// The laptop's own battery.
fn cell() -> Option<PathBuf> {
    inside_of(SUPPLY).into_iter().find(|b| line(b.join("type")).as_deref() == Some("Battery") && line(b.join("scope")).as_deref() != Some("Device"))
}

pub fn battery() -> Value {
    let Some(b) = cell() else { return Value::Null };
    battery_of(&b, inside_of(SUPPLY).iter().any(|s| line(s.join("type")).as_deref() == Some("Mains") && number(s.join("online")) == Some(1.0)))
}

fn battery_of(b: &Path, mains: bool) -> Value {
    let of = |names: [&str; 2]| names.iter().find_map(|n| number(b.join(n)));
    let (now, full, new) = (of(["energy_now", "charge_now"]), of(["energy_full", "charge_full"]), of(["energy_full_design", "charge_full_design"]));
    let level = number(b.join("capacity")).or_else(|| Some((now? / full? * 100.0).round()));
    let state = line(b.join("status")).unwrap_or_default();
    let charging = state == "Charging";
    let left = of(["power_now", "current_now"]).filter(|p| *p > 0.0).and_then(|p| Some(if charging { full? - now? } else { now? } / p * 3600.0)).filter(|s| *s < 360_000.0 && (charging || state == "Discharging"));
    let health = full.zip(new).map(|(full, new)| (full / new * 100.0).round().min(100.0));
    json!({ "level": level, "charging": charging, "plugged": mains || charging || state == "Full", "left": left.map(f64::round), "cycles": number(b.join("cycle_count")).filter(|c| *c > 0.0), "health": health })
}

/// Keyboards, mice and headphones that tell how full they are.
pub fn accessories() -> Vec<Value> {
    let mut all: Vec<Value> = bluetooth()["list"].as_array().into_iter().flatten().filter(|d| d["level"].is_number()).cloned().collect();
    for one in inside_of(SUPPLY).iter().filter(|b| line(b.join("scope")).as_deref() == Some("Device")) {
        let (name, level) = (line(one.join("model_name")).unwrap_or_default(), number(one.join("capacity")));
        if level.is_some() && !all.iter().any(|a| a["name"] == name.as_str()) {
            all.push(json!({ "name": name, "icon": if name.to_lowercase().contains("keyboard") { "keyboard" } else { "mouse" }, "level": level }));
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
    !what.starts_with('-') && std::process::Command::new("xdg-open").arg(what).status().is_ok_and(|s| s.success())
}

pub fn steam() -> PathBuf {
    let home = crate::tools::home();
    [".local/share/Steam", ".steam/steam", ".var/app/com.valvesoftware.Steam/.local/share/Steam", "snap/steam/common/.local/share/Steam"].iter().map(|p| home.join(p)).find(|p| p.is_dir()).unwrap_or(home.join(".local/share/Steam"))
}

/// The picture on the desktop, as GNOME and those like it, or KDE, keep it.
pub fn wallpaper() -> Option<PathBuf> {
    let file = |address: &str| Some(PathBuf::from(gtk::glib::Uri::unescape_string(address.trim().trim_matches('\'').trim_start_matches("file://"), None)?.as_str())).filter(|p| p.is_absolute() && p.is_file());
    let key = if dark() == Some(true) { "picture-uri-dark" } else { "picture-uri" };
    let gnome = [("org.gnome.desktop.background", key), ("org.gnome.desktop.background", "picture-uri"), ("org.cinnamon.desktop.background", "picture-uri"), ("org.mate.background", "picture-filename")];
    let kde = || {
        let all = std::fs::read_to_string(crate::tools::home().join(".config/plasma-org.kde.plasma.desktop-appletsrc")).ok()?;
        all.lines().filter_map(|l| l.strip_prefix("Image=")).find_map(file)
    };
    if desktop().contains("KDE") { kde() } else { gnome.iter().find_map(|(place, key)| file(&setting(place, key)?)) }
}

/// Which desktop this is: "GNOME", "KDE", "ubuntu:GNOME" …
fn desktop() -> String {
    std::env::var("XDG_CURRENT_DESKTOP").unwrap_or_default()
}

/// One of the settings that GNOME and its relatives keep. Nothing if this desktop has no such setting.
fn setting(place: &str, key: &str) -> Option<String> {
    run("gsettings", &["get", place, key], 5).ok().map(|t| t.trim().to_string()).filter(|t| !t.is_empty())
}

fn set_setting(place: &str, key: &str, value: &str) -> bool {
    setting(place, key).is_some() && run("gsettings", &["set", place, key, value], 5).is_ok()
}

/// A photo of any kind as a JPEG with at most `side` pixels on its longer side.
pub fn smaller(photo: &Path, side: u32) -> Option<Vec<u8>> {
    use gtk::gdk_pixbuf::Pixbuf;
    let (_, wide, high) = Pixbuf::file_info(photo)?;
    let side = side.min(wide.max(high).max(1) as u32) as i32;
    let small = Pixbuf::from_file_at_scale(photo, side, side, true).ok()?;
    let small = small.apply_embedded_orientation().unwrap_or(small);
    small.save_to_bufferv("jpeg", &[("quality", "82")]).ok()
}

/// A way to find functions in ICU, which has its version in every name.
pub fn icu() -> Option<impl Fn(&str) -> Option<*mut c_void>> {
    // SAFETY: only loads a library that the web view uses too, and looks up names in it
    let (library, version) = (50..100).rev().find_map(|v| unsafe {
        let library = libc::dlopen(CString::new(format!("libicui18n.so.{v}")).ok()?.as_ptr(), libc::RTLD_LAZY);
        (!library.is_null()).then_some((library, v))
    })?;
    Some(move |name: &str| {
        let name = CString::new(format!("{name}_{version}")).ok()?;
        // SAFETY: as above
        Some(unsafe { libc::dlsym(library, name.as_ptr()) }).filter(|f| !f.is_null())
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_battery_is_read_from_its_files() {
        let here = std::env::temp_dir().join(format!("lap-battery-{}", std::process::id()));
        std::fs::create_dir_all(&here).unwrap();
        for (name, value) in [("capacity", "80"), ("status", "Discharging"), ("energy_now", "40000000"), ("energy_full", "50000000"), ("energy_full_design", "60000000"), ("power_now", "10000000"), ("cycle_count", "12")] {
            std::fs::write(here.join(name), format!("{value}\n")).unwrap();
        }
        let got = battery_of(&here, false);
        std::fs::remove_dir_all(here).unwrap();
        assert_eq!(got, json!({ "level": 80.0, "charging": false, "plugged": false, "left": 14400.0, "cycles": 12.0, "health": 83.0 }));
    }

    #[test]
    fn other_scripts_are_read_with_icu() {
        assert_eq!(crate::scripts::to_latin("Привет"), "Privet");
        assert!(crate::letters::letters(&["我爱你"])[0][0].starts_with("Wo"));
    }
}
