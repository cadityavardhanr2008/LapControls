//! Works out what the tiles somebody is looking at should show, once a second. Tiles nobody sees cost next to nothing.
use crate::computer::Computer;
use crate::hub::Hub;
use crate::people::People;
use crate::{agents, calls, dev, home, keys, live, net, os, rules, screen, tools};
use serde_json::Map;
use std::collections::HashMap;
use std::sync::Arc;
use std::time::{Duration, Instant};

pub fn watch(hub: Arc<Hub>) {
    let mut computer = match Computer::new(&hub) {
        Ok(computer) => computer,
        Err(e) => return eprintln!("cannot measure this computer: {e}"),
    };
    let mut people = People::new();
    let mut seen: HashMap<String, u64> = HashMap::new();
    let mut last = Instant::now();
    let mut permits: Option<Instant> = None;
    loop {
        hub.rest();
        // however much arrives from outside, this is done 25 times a second at most
        std::thread::sleep(Duration::from_millis(40).saturating_sub(last.elapsed()));
        last = Instant::now();
        os::tidy(|| {
            let wake = hub.clone();
            os::hear_volume(move || wake.hurry());
            let (volume, out) = (os::volume(), os::playing_on().map(|w| (w.name, w.icon, w.how)));
            let same = { let state = hub.read(); state.media.volume == volume && state.media.out == out };
            if !same {
                hub.change(&["media"], |s| (s.media.volume, s.media.out) = (volume, out));
            }
            crate::media::quit(&hub);
            let locked = os::locked();
            let away = locked || os::asleep();
            let same = { let state = hub.read(); (state.away, state.locked) == (away, locked) };
            if !same {
                hub.change(&["away", "locked"], |s| (s.away, s.locked) = (away, locked));
            }
            let may = os::can_press();
            if hub.read().may_press != may {
                hub.change(&[], |s| s.may_press = may);
            }
            if permits.is_none_or(|at| at.elapsed() > Duration::from_secs(1)) {
                let now = os::permits();
                // once all is given, a look now and then is enough
                permits = Some(Instant::now() + if now.iter().all(|(_, has)| *has) { Duration::from_secs(60) } else { Duration::ZERO });
                if hub.read().permits != now {
                    hub.change(&[], |s| s.permits = now);
                }
            }
            people.watch(&hub);
            keys::let_go(&hub);
            for what in live::used("mac:") {
                if let Some(now) = computer.plain(&what) {
                    let _ = live::set(&hub, &format!("mac:{what}"), now, None, false);
                }
            }
            calls::look(&hub);
            rules::look(&hub);
            tools::wallpaper(&hub);
            screen::follow(&hub);
            let (shown, open) = {
                let state = hub.read();
                seen.retain(|id, _| state.knows(id)); // a tile whose answer was forgotten gets it again
                (state.shown(), state.open())
            };
            open.iter().for_each(|tile| computer.note(tile));
            let mut new = Map::new();
            for tile in &shown {
                let got = match &tile.net {
                    net if net["get"].as_array().is_some_and(|get| !get.is_empty()) => net::answers(&hub, net, seen.entry(tile.id.clone()).or_default()),
                    _ => computer.reading(tile).or_else(|| people.reading(&hub, tile)).or_else(|| live::reading(tile)).or_else(|| home::reading(&hub, tile)).or_else(|| agents::reading(&hub, tile)).or_else(|| dev::reading(&hub, tile)).or_else(|| tools::reading(&hub, tile)),
                };
                new.extend(got.map(|value| (tile.id.clone(), value)));
            }
            hub.data(new);
        });
    }
}
