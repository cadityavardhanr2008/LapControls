//! The Mac's screen on a device: only while its tile is on the page the device shows, only for that device, and never kept.
use crate::hub::Hub;
use crate::os;
use base64::prelude::{BASE64_STANDARD, Engine};
use serde_json::{Value, json};
use std::collections::HashMap;
use std::sync::{Arc, LazyLock, Mutex, MutexGuard};
use std::time::{Duration, Instant};

/// One more screen waits so long for its device, so that a short gap doesn't throw its windows about.
const WAITS: Duration = Duration::from_secs(12);

/// What a tile of a device asked for.
struct Asked {
    /// how many pixels its picture is wide
    wide: u32,
    /// the whole device, in pixels
    room: (u32, u32),
    /// macOS or the person at the Mac ended it. It begins again only when somebody taps for it
    over: bool,
    /// what it gets now, and what for: display with its size, and how
    show: Option<(((String, (u32, u32)), os::Take), os::Show, os::Display)>,
    /// the laptop's extra screen, if this tile is one
    extra: Option<(os::Room, os::Extra)>,
    /// since when the device is away
    gone: Option<Instant>,
}

/// The key of a device, and one of its tiles.
type Who = (String, String);

fn who(key: &str, tile: &str) -> Who {
    (key.into(), tile.into())
}

fn asked() -> MutexGuard<'static, HashMap<Who, Asked>> {
    static ASKED: LazyLock<Mutex<HashMap<Who, Asked>>> = LazyLock::new(Default::default);
    ASKED.lock().unwrap_or_else(|broken| broken.into_inner())
}

/// A device wants the picture, `wide` pixels wide, or a whole one because it lost its way.
pub fn look(hub: &Arc<Hub>, key: &str, tile: &str, value: &Value) -> Result<(), String> {
    if key.is_empty() {
        return Err("Try this on your device".into()); // the preview would show itself in itself
    }
    if !os::may_see() {
        return Err(String::new()); // the tile has a button for that
    }
    if value["wide"] == 0 {
        let ended = asked().remove(&who(key, tile)); // let go of when nobody waits for the list any more
        drop(ended);
        return Ok(());
    }
    let wide = value["wide"].as_u64().unwrap_or(1280).clamp(320, 3840) as u32;
    let side = |n: usize| value["room"][n].as_u64().unwrap_or(0).clamp(640, 7680) as u32;
    let room = (side(0), side(1));
    let mut all = asked();
    match all.get_mut(&who(key, tile)) {
        Some(a) => {
            (a.wide, a.room, a.over) = (wide, room, false);
            a.show.iter().for_each(|(_, show, _)| show.film.again());
        }
        None => drop(all.insert(who(key, tile), Asked { wide, room, over: false, show: None, extra: None, gone: None })),
    }
    drop(all);
    follow(hub);
    Ok(())
}

/// How many pixels one more screen has, and how many of them make a point. "1920x1080" is what people call its resolution; it is drawn with twice as many pixels and stands upright when the device does.
fn shape(option: &str, device: (u32, u32)) -> ((u32, u32), f64) {
    let Some((Ok(long), Ok(short))) = option.split_once('x').map(|(a, b)| (a.parse::<u32>(), b.parse::<u32>())) else {
        return (device, option.parse().unwrap_or(2.0));
    };
    let (long, short) = (long.clamp(640, 3840) * 2, short.clamp(480, 2160) * 2);
    (if device.0 < device.1 { (short, long) } else { (long, short) }, 2.0)
}

/// Starts and stops what is sent, once a second and whenever something changed.
pub fn follow(hub: &Arc<Hub>) {
    if asked().is_empty() {
        return;
    }
    let away = hub.read().away;
    let (mut old, mut spare) = (vec![], vec![]); // let go of when nobody waits for the list any more
    let mut all = asked();
    all.retain(|(key, id), a| {
        if !hub.has(key) {
            old.extend(a.show.take());
            let stay = a.extra.is_some() && a.gone.get_or_insert_with(Instant::now).elapsed() < WAITS;
            if !stay { spare.extend(a.extra.take()) }
            return stay;
        }
        a.gone = None;
        if a.extra.is_some() && !hub.read().tile(key, id).is_some_and(|t| t.options["use"] == "more") {
            spare.extend(a.extra.take());
        }
        let tile = hub.read().looking_at(key, id).filter(|_| !away && !a.over);
        let Some(tile) = tile else {
            old.extend(a.show.take());
            return true;
        };
        let option = |name: &str| tile.options.get(name).and_then(Value::as_str).unwrap_or_default();
        let display = if option("use") == "more" {
            let name = hub.read().device_name(key).unwrap_or_else(|| "LapControls".into());
            let number = who(key, id).0.bytes().chain(id.bytes()).fold(0x811c_9dc5_u32, |n, b| (n ^ u32::from(b)).wrapping_mul(0x0100_0193));
            let (size, scale) = shape(option("room"), a.room);
            let room = os::Room { name, number, size, scale, side: option("side").into() };
            let made = match &mut a.extra {
                Some((has, _)) if *has == room => Ok(()),
                Some((has, extra)) => extra.change(&room).map(|()| *has = room),
                None => os::Extra::new(&room).map(|extra| a.extra = Some((room, extra))),
            };
            match made.and_then(|()| a.extra.as_mut().map_or(Ok(None), |(_, extra)| extra.display())) {
                Ok(display) => display,
                Err(why) => {
                    a.over = true;
                    old.extend(a.show.take());
                    spare.extend(a.extra.take());
                    hub.whisper(key, &json!({ "screen": { "tile": id, "over": why } }));
                    return true;
                }
            }
        } else {
            os::display(option("display"))
        };
        let Some(display) = display else { return true };
        let fine = if option("sharp") == "best" { 2.5 } else { 1.0 };
        let way = os::Take { wide: a.wide, pace: option("pace").parse().unwrap_or(30).clamp(5, 120), fine, pointer: tile.options.get("pointer") != Some(&json!(false)) };
        let want = ((display.name.clone(), display.size), way);
        if let Some((has, show, place)) = &mut a.show
            && *has == want
        {
            *place = display; // it may have been put somewhere else
            show.film.nudge();
            return true;
        }
        old.extend(a.show.take());
        let size = os::fit(display.size, a.wide);
        let (say, whom) = (hub.clone(), who(key, id));
        let hear = move |piece: Result<os::Piece, String>| {
            let news = match piece {
                Ok(p) => json!({ "tile": whom.1, "n": p.n, "whole": p.whole, "codec": p.codec, "size": size, "data": BASE64_STANDARD.encode(p.data) }),
                Err(why) => {
                    // from macOS's own threads, so never while this list is held by somebody waiting for them
                    let ended = whom.clone();
                    std::thread::spawn(move || asked().get_mut(&ended).into_iter().for_each(|a| a.over = true));
                    json!({ "tile": whom.1, "over": why })
                }
            };
            say.whisper(&whom.0, &json!({ "screen": news }));
        };
        match os::Show::new(&display, &want.1, Box::new(hear)) {
            Ok(show) => a.show = Some((want, show, display)),
            Err(why) => {
                a.over = true;
                hub.whisper(key, &json!({ "screen": { "tile": id, "over": why } }));
            }
        }
        true
    });
    drop(all);
}

/// The device has shown a picture.
pub fn seen(key: &str, tile: &str, n: u64) {
    if let Some((_, show, _)) = asked().get(&who(key, tile)).and_then(|a| a.show.as_ref()) {
        show.film.seen(n);
    }
}

/// Where on the desktop a finger is, which says how far right and down it is on the picture, from 0 to 1.
pub fn spot(key: &str, tile: &str, at: &Value) -> Option<(f64, f64)> {
    let place = asked().get(&who(key, tile))?.show.as_ref()?.2.place;
    let part = |n: usize| at[n].as_f64().map(|v| v.clamp(0.0, 1.0));
    // the last point still belongs to this display
    Some((place.origin.x + part(0)? * (place.size.width - 1.0), place.origin.y + part(1)? * (place.size.height - 1.0)))
}

/// How far to scroll, so that what is under the finger stays under it.
pub fn far(key: &str, tile: &str, by: &Value) -> Option<(f64, f64)> {
    let size = asked().get(&who(key, tile))?.show.as_ref()?.2.place.size;
    Some((by[0].as_f64()? * size.width, by[1].as_f64()? * size.height))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn one_more_screen_has_the_resolution_that_was_chosen() {
        let device = (2880, 1800);
        assert_eq!([shape("1920x1080", device), shape("1920x1080", (1080, 2340)), shape("2", device), shape("", device), shape("x", device)], [((3840, 2160), 2.0), ((2160, 3840), 2.0), (device, 2.0), (device, 2.0), (device, 2.0)]);
    }

    #[test]
    fn the_preview_and_strangers_see_nothing() {
        let hub = Hub::new(Default::default(), || {});
        assert!(look(&hub, "", "t", &json!({})).is_err());
        assert!(!asked().contains_key(&who("", "t")));
        assert_eq!(spot("nobody", "t", &json!([0.5, 0.5])), None);
        // a device that isn't connected is forgotten, and nothing was begun for it
        asked().insert(who("gone", "t"), Asked { wide: 800, room: (800, 600), over: false, show: None, extra: None, gone: None });
        follow(&hub);
        assert!(!asked().contains_key(&who("gone", "t")));
    }
}
