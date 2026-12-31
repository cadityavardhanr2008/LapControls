//! Sound settings that outlive a tap: each program's volume, the equalizer, whose voice goes first, and which device listens along.
use crate::hub::Hub;
use crate::{media, os};
use base64::prelude::{BASE64_STANDARD, Engine};
use serde_json::{Value, json};
use std::sync::{Arc, Condvar, LazyLock, Mutex, MutexGuard};
use std::time::{Duration, Instant};

const SAVED: &str = ":sound";
/// The last part of the sleep timer, in which the music gets quieter.
const FADE: f64 = 30.0;

#[derive(Default)]
struct Sound {
    wish: os::Wish,
    /// changed since it was last saved
    fresh: bool,
    /// the key of the device that plays the Mac's sound, since when it was not seen, and whether the Mac stays quiet
    listener: Option<(String, Option<Instant>, bool)>,
    /// when the music stops, and how loud the Mac was before it began to fade
    sleep: Option<(Instant, Option<u8>)>,
    works: bool,
}

static SOUND: LazyLock<(Mutex<Sound>, Condvar)> = LazyLock::new(Default::default);

fn sound() -> MutexGuard<'static, Sound> {
    SOUND.0.lock().unwrap_or_else(|broken| broken.into_inner())
}

fn change(change: impl FnOnce(&mut Sound)) {
    change(&mut sound());
    SOUND.1.notify_one();
}

/// macOS asks once before a program may touch the sound of others. Until then nothing here changes anything.
fn allowed(hub: &Arc<Hub>) -> Result<(), String> {
    if os::may_hear() == Some(true) {
        return Ok(());
    }
    let hub = hub.clone();
    os::ask_to_hear(move |_| hub.hurry())?;
    Err("Your Mac asks whether LapControls may hear its sound. Allow it, then try again".into())
}

fn load(saved: &Value) -> os::Wish {
    let volumes = saved["volumes"].as_object().into_iter().flatten().filter_map(|(app, v)| Some((app.clone(), v.as_f64()?.clamp(0.0, 1.5) as f32)));
    let mut wish = os::Wish { volumes: volumes.collect(), ..Default::default() };
    for (band, db) in wish.eq.iter_mut().zip(saved["eq"].as_array().into_iter().flatten()) {
        *band = db.as_f64().unwrap_or(0.0).clamp(-12.0, 12.0) as f32;
    }
    wish.voice = saved["voice"][0].as_str().map(|app| (app.into(), saved["voice"][1].as_f64().unwrap_or(0.3).clamp(0.0, 1.0) as f32));
    wish
}

/// Follows the wishes for as long as the program runs, and feeds the tiles that move with the sound.
pub fn watch(hub: Arc<Hub>) {
    change(|s| s.wish = load(&hub.kept(SAVED)));
    let mut mixer = os::Mixer::new();
    let mut slow = Instant::now() - Duration::from_secs(1);
    loop {
        let bars = hub.sees("spectrum");
        let (wish, listener) = {
            let mut s = sound();
            if let Some((key, gone, _)) = &mut s.listener {
                // over Wi-Fi a device may be away for a moment
                *gone = if hub.has(key) { None } else { gone.or(Some(Instant::now())) };
                if gone.is_some_and(|g| g.elapsed().as_secs() > 15) {
                    s.listener = None;
                }
            }
            s.wish.watch = bars || s.listener.is_some();
            s.wish.elsewhere = s.listener.as_ref().is_some_and(|l| l.2 && l.1.is_none());
            (s.wish.clone(), s.listener.as_ref().map(|l| l.0.clone()))
        };
        if slow.elapsed() >= Duration::from_millis(900) || !wish.watch {
            slow = Instant::now();
            mixer.follow(&wish);
            let saved = {
                let mut s = sound(); // let go of before anything else asks for it
                s.works = mixer.works();
                std::mem::take(&mut s.fresh).then(|| json!({ "volumes": s.wish.volumes, "eq": s.wish.eq, "voice": s.wish.voice }))
            };
            if let Some(saved) = saved {
                hub.keep(SAVED, saved);
            }
            fall_asleep(&hub);
        }
        if bars && let Some(levels) = mixer.levels(48) {
            hub.quick("spectrum", &json!({ "levels": levels.iter().map(|l| (l * 100.0).round() as u8).collect::<Vec<_>>() }));
        }
        if let Some(key) = &listener
            && let Some((bytes, rate)) = mixer.sound().filter(|(b, _)| !b.is_empty())
        {
            hub.whisper(key, &json!({ "sound": { "rate": rate, "data": BASE64_STANDARD.encode(bytes) } }));
        }
        let rest = Duration::from_millis(if wish.watch { 40 } else { 1000 });
        let _ = SOUND.1.wait_timeout(sound(), rest);
    }
}

/// The sleep timer: quieter and quieter, then a pause, then the volume from before.
fn fall_asleep(hub: &Arc<Hub>) {
    let Some((end, before)) = sound().sleep else { return };
    let left = end.saturating_duration_since(Instant::now()).as_secs_f64();
    if left > FADE {
        return;
    }
    let before = before.or_else(os::volume);
    if left > 0.0 {
        sound().sleep = Some((end, before));
        if let Some(v) = before {
            os::set_volume((f64::from(v) * left / FADE).max(1.0) as u8);
        }
        return;
    }
    media::act(hub, "pause", 0.0);
    os::radio(None);
    std::thread::sleep(Duration::from_millis(700)); // what is playing takes a moment to stop
    if let Some(v) = before {
        os::set_volume(v);
    }
    sound().sleep = None;
    hub.hurry();
}

/// How long until the music stops, in seconds.
pub fn sleeping() -> Option<u64> {
    sound().sleep.map(|(end, _)| end.saturating_duration_since(Instant::now()).as_secs())
}

/// Pauses the music in so many minutes. 0 calls it off.
pub fn sleep(minutes: f64) {
    let before = sound().sleep.take().and_then(|s| s.1);
    if let Some(v) = before {
        os::set_volume(v); // it had begun to fade
    }
    if minutes > 0.0 {
        change(|s| s.sleep = Some((Instant::now() + Duration::from_secs_f64((minutes * 60.0).min(86400.0)), None)));
    }
}

/// `device` hears what the Mac plays, over the panel's connection; `quiet` keeps the Mac itself silent meanwhile.
pub fn listen(hub: &Arc<Hub>, device: &str, on: bool, quiet: bool) -> Result<(), String> {
    if on {
        if device.is_empty() {
            return Err("Try this on your device".into());
        }
        allowed(hub)?;
    }
    change(|s| {
        if on {
            s.listener = Some((device.into(), None, quiet));
        } else if s.listener.as_ref().is_some_and(|l| l.0 == device) {
            s.listener = None;
        }
    });
    Ok(())
}

pub fn set_app(hub: &Arc<Hub>, app: &str, percent: f64) -> Result<(), String> {
    if app.is_empty() {
        return Err("Choose a program in the settings".into());
    }
    allowed(hub)?;
    change(|s| {
        s.fresh = true;
        if (percent - 100.0).abs() < 0.5 { s.wish.volumes.remove(app) } else { s.wish.volumes.insert(app.into(), (percent / 100.0).clamp(0.0, 1.5) as f32) };
    });
    Ok(())
}

pub fn app_level(app: &str) -> u8 {
    sound().wish.volumes.get(app).map_or(100, |v| (v * 100.0).round() as u8)
}

/// One band in decibels, or all ten.
pub fn set_bands(hub: &Arc<Hub>, value: &Value) -> Result<(), String> {
    allowed(hub)?;
    change(|s| {
        s.fresh = true;
        let one = value["band"].as_u64().map(|b| b as usize);
        for (n, band) in s.wish.eq.iter_mut().enumerate() {
            let new = if one.is_some() { value["value"].as_f64().filter(|_| one == Some(n)) } else { value[n].as_f64() };
            *band = new.map_or(*band, |db| db.clamp(-12.0, 12.0) as f32);
        }
    });
    Ok(())
}

/// While this program is heard, the others are only as loud as `left` percent.
pub fn set_voice(hub: &Arc<Hub>, app: Option<(&str, f64)>) -> Result<(), String> {
    if app.is_some() {
        allowed(hub)?;
    }
    change(|s| {
        s.fresh = true;
        s.wish.voice = app.map(|(app, left)| (app.into(), (left / 100.0).clamp(0.0, 1.0) as f32));
    });
    Ok(())
}

pub fn ask(hub: &Arc<Hub>) -> Result<(), String> {
    allowed(hub).or_else(|why| if os::may_hear().is_none() { Ok(()) } else { Err(why) })
}

/// Programs that play something, or were made louder or quieter.
fn programs() -> Vec<Value> {
    let volumes = sound().wish.volumes.clone();
    let known = os::Mixer::playing().into_iter().filter(|(app, on)| os::has_place(&app.id) && (*on || volumes.contains_key(&app.id)));
    known.map(|(app, on)| json!({ "id": app.id, "name": app.name.trim_matches(['\u{200e}', ' ']), "value": app_level(&app.id), "on": on })).collect()
}

/// What the tiles about sound show.
pub fn reading(kind: &str) -> Option<Value> {
    let may = os::may_hear();
    let s = sound();
    let mut new = match kind {
        "equalizer" if cfg!(windows) => return Some(json!({ "why": "Windows lets no program change the sound of all the others without a driver. The volume of each program works, on the Mixer tile" })),
        "equalizer" => json!({ "bands": s.wish.eq }),
        "ducking" => json!({ "voice": s.wish.voice.as_ref().map(|v| &v.0) }),
        "spectrum" => json!({}),
        "listen" => json!({ "on": s.listener.is_some() }),
        "mixer" => {
            drop(s);
            json!({ "apps": programs(), "volume": os::volume() })
        }
        _ => return None,
    };
    new["may"] = json!(may);
    Some(new)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn what_was_saved_is_read_with_care() {
        let wish = load(&json!({ "volumes": { "/a.app": 0.5, "/b.app": 9, "/c.app": "loud" }, "eq": [3, -99, "x"], "voice": ["/v.app", 0.2] }));
        assert_eq!(wish.volumes.into_iter().collect::<Vec<_>>(), [("/a.app".to_string(), 0.5), ("/b.app".to_string(), 1.5)]);
        assert_eq!(wish.eq[..4], [3.0, -12.0, 0.0, 0.0]);
        assert_eq!(wish.voice, Some(("/v.app".into(), 0.2)));
        assert_eq!(load(&Value::Null), os::Wish::default());
    }
}
