//! The add-on for browsers. On Windows and Linux no program may look into a browser the way a Mac allows it, so a small one of ours inside does it:
//! it says which film plays, and runs the scripts of tools.rs in that page. It gets no other site to see, and hears only this program on this computer.
use crate::hub::Hub;
use crate::{link, resource, settings, tools, wifi};
use serde_json::{Value, json};
use std::net::TcpStream;
use std::path::PathBuf;
use std::sync::atomic::{AtomicU64, Ordering::SeqCst};
use std::sync::mpsc::{RecvTimeoutError, Sender, channel};
use std::sync::{Arc, Mutex};
use std::time::Duration;
use tungstenite::handshake::server::{ErrorResponse, Request, Response};
use tungstenite::{Message, WebSocket};

/// Fixed, because the add-on has to know it. Spotify's answer comes to the next one.
const PORT: u16 = 8796;
const KEYS: &str = "browser.json";
/// The longest wish looks for an episode for 20 seconds.
const LONG: Duration = Duration::from_secs(25);

type Ask = (Value, Sender<String>);
static LINES: Mutex<Vec<(u64, Sender<Ask>)>> = Mutex::new(Vec::new());

fn lines() -> std::sync::MutexGuard<'static, Vec<(u64, Sender<Ask>)>> {
    LINES.lock().unwrap_or_else(|broken| broken.into_inner())
}

/// What the add-on says to be believed, and what we answer to be believed by it.
fn keys() -> Option<(String, String)> {
    if let Some(keys) = settings::load(KEYS) {
        return Some(keys);
    }
    let keys = (wifi::random()?, wifi::random()?);
    settings::write(KEYS, serde_json::to_string(&keys).ok()?.as_bytes()).ok()?;
    Some(keys)
}

/// Asks every browser that has the add-on. `nothing` is what one says that doesn't play it.
pub fn ask(wish: Value, nothing: &str) -> Result<String, String> {
    let all: Vec<_> = lines().iter().map(|(_, line)| line.clone()).collect();
    if all.is_empty() {
        return Ok("refused".into());
    }
    let answers: Vec<_> = all.iter().filter_map(|line| { let (say, heard) = channel(); line.send((wish.clone(), say)).ok().map(|()| heard) }).collect();
    let said = answers.into_iter().filter_map(|heard| heard.recv_timeout(LONG).ok()).find(|said| said != nothing);
    Ok(said.unwrap_or_else(|| nothing.into()))
}

pub fn start(hub: &Arc<Hub>) {
    // only when it was ever asked for: before that there is nobody to listen to
    static ONCE: Mutex<bool> = Mutex::new(false);
    let mut on = ONCE.lock().unwrap_or_else(|broken| broken.into_inner());
    if *on || settings::load::<Value>(KEYS).is_none() {
        return;
    }
    let to = hub.clone();
    match link::listen("127.0.0.1", PORT, move |tcp| { serve(&to, tcp); }) {
        Ok(_) => *on = true,
        Err(_) => hub.link("browser", &format!("Another program uses the port {PORT}, where the add-on comes to")),
    }
}

fn serve(hub: &Hub, tcp: TcpStream) -> Option<()> {
    tcp.set_read_timeout(Some(Duration::from_secs(5))).ok()?;
    // a page of the web could try it too, but not under the name of an add-on
    #[allow(clippy::result_large_err)]
    let known = |request: &Request, answer: Response| {
        let from = request.headers().get("origin").and_then(|o| o.to_str().ok()).unwrap_or_default();
        if from.starts_with("chrome-extension://") || from.starts_with("moz-extension://") { Ok(answer) } else { Err(ErrorResponse::new(None)) }
    };
    let mut socket = tungstenite::accept_hdr(tcp, known).ok()?;
    let (theirs, ours) = keys()?;
    if socket.read().ok()?.to_text().ok()? != theirs {
        return None;
    }
    socket.send(Message::text(ours)).ok()?;
    static NEXT: AtomicU64 = AtomicU64::new(1);
    let (id, (line, wishes)) = (NEXT.fetch_add(1, SeqCst), channel::<Ask>());
    lines().push((id, line));
    hub.link("browser", "on");
    talk(&mut socket, &wishes);
    lines().retain(|(n, _)| *n != id);
    if lines().is_empty() {
        hub.link("browser", "");
    }
    Some(())
}

fn talk(socket: &mut WebSocket<TcpStream>, wishes: &std::sync::mpsc::Receiver<Ask>) -> Option<()> {
    for n in 1u64.. {
        // a word now and then, or the browser puts the add-on to sleep
        let wish = match wishes.recv_timeout(Duration::from_secs(20)) {
            Ok(wish) => Some(wish),
            Err(RecvTimeoutError::Timeout) => None,
            Err(_) => return None,
        };
        let mut words = wish.as_ref().map_or_else(|| json!({}), |(wish, _)| wish.clone());
        if wish.is_some() {
            words["n"] = n.into();
        }
        socket.get_ref().set_read_timeout(Some(LONG)).ok()?;
        socket.send(Message::text(words.to_string())).ok()?;
        let answer: Value = serde_json::from_str(socket.read().ok()?.to_text().ok()?).ok()?;
        if let Some((_, say)) = wish {
            let _ = say.send(answer["said"].as_str().unwrap_or("none").into());
        }
    }
    None
}

/// Puts the add-on into a folder, with this computer's keys, for the browser to load, and shows the folder.
pub fn make(hub: &Arc<Hub>) -> Result<(), String> {
    let sorry = || "The add-on couldn’t be written".to_string();
    let (theirs, ours) = keys().ok_or_else(sorry)?;
    let folder = folder();
    std::fs::create_dir_all(&folder).map_err(|_| sorry())?;
    for file in ["manifest.json", "background.js", "icon.png"] {
        std::fs::copy(resource(if cfg!(test) { "desktop/browser" } else { "browser" }).join(file), folder.join(file)).map_err(|_| sorry())?;
    }
    std::fs::write(folder.join("pages.js"), pages(&theirs, &ours)).map_err(|_| sorry())?;
    start(hub);
    #[cfg(not(test))]
    crate::os::open(&folder.to_string_lossy());
    Ok(())
}

pub fn folder() -> PathBuf {
    settings::folder().join("Browser add-on")
}

fn pages(theirs: &str, ours: &str) -> String {
    let scripts: Vec<_> = tools::PAGES.iter().map(|(name, script, with)| format!("{name}: function ({}) {{ return {script}; }}", with.join(", "))).collect();
    let named = tools::NAMED;
    format!("'use strict';\n// Written by LapControls for this computer. The keys are nobody else’s business.\nvar LAP = {{\n  port: {PORT}, mine: '{theirs}', theirs: '{ours}',\n  tube: /^https:\\/\\/(www|m|music)\\.youtube\\.com\\/watch\\?/, film: {},\n  named: (title) => {named},\n  pages: {{\n{}\n  }},\n}};\n", tools::FILMS, scripts.join(",\n"))
}

#[cfg(test)]
mod tests {
    use super::*;
    use tungstenite::client::IntoClientRequest;

    #[test]
    fn only_the_add_on_with_the_key_is_believed_and_its_answers_come_back() {
        let hub = Hub::new(settings::Settings::default(), || {});
        let to = hub.clone();
        let (port, _) = link::listen("127.0.0.1", 0, move |tcp| { serve(&to, tcp); }).unwrap();
        let knock = |origin: &str| {
            let mut request = format!("ws://127.0.0.1:{port}/").into_client_request().unwrap();
            request.headers_mut().insert("origin", origin.parse().unwrap());
            tungstenite::client(request, TcpStream::connect(("127.0.0.1", port)).unwrap())
        };
        assert!(knock("https://evil.example").is_err());
        let (mut wrong, _) = knock("chrome-extension://abc").unwrap();
        wrong.send(Message::text("guess")).unwrap();
        assert!(wrong.read().is_err());
        assert_eq!(ask(json!({ "do": "find" }), "[]"), Ok("refused".into()), "no add-on yet");
        let (mine, theirs) = keys().unwrap();
        let (mut right, _) = knock("moz-extension://abc").unwrap();
        right.send(Message::text(mine)).unwrap();
        assert_eq!(right.read().unwrap().to_text().unwrap(), theirs);
        let there = std::thread::spawn(move || {
            let wish: Value = serde_json::from_str(right.read().unwrap().to_text().unwrap()).unwrap();
            right.send(Message::text(json!({ "n": wish["n"], "said": format!("[\"{}\"]", wish["title"].as_str().unwrap()) }).to_string())).unwrap();
            right
        });
        let mut said = Ok("refused".into());
        for _ in 0..100 { // it is on the list a moment after its greeting
            said = ask(json!({ "do": "find", "title": "Fog" }), "[]");
            if said != Ok("refused".into()) { break; }
            std::thread::sleep(Duration::from_millis(20));
        }
        assert_eq!(said, Ok("[\"Fog\"]".into()));
        drop(there.join());
    }

    #[test]
    #[ignore = "needs a browser with the add-on: node tests/browser.mjs starts both"]
    fn a_real_browser_plays_along() {
        let hub = Hub::new(settings::Settings::default(), || {});
        make(&hub).unwrap();
        println!("FOLDER {}", folder().display());
        let end = std::time::Instant::now() + Duration::from_secs(40);
        while lines().is_empty() {
            assert!(std::time::Instant::now() < end, "no browser came");
            std::thread::sleep(Duration::from_millis(100));
        }
        std::thread::sleep(Duration::from_secs(3)); // the pages open
        let find = |title: &str| ask(json!({ "do": "find", "title": title }), "[]").unwrap();
        let there = |page: &str, with: Value| ask(json!({ "do": "tab", "title": "Netflix", "url": "", "page": page, "with": with }), "gone").unwrap();
        assert_eq!(find("Netflix"), "[\"https://www.netflix.com/watch/70001\"]");
        assert_eq!(find("My bank"), "[\"https://www.netflix.com/watch/70001\"]", "the title of another site is never seen: only the film is there");
        assert_eq!((there("move", json!([10, 70])).as_str(), there("evil", json!([])).as_str()), ("done", "none"));
        assert_eq!(there("read", json!([])), "none");
        assert_eq!(ask(json!({ "do": "tab", "title": "Netflix", "url": "https://evil.example/" }), "gone").unwrap(), "none");
        assert_eq!(ask(json!({ "do": "tab", "title": "Netflix", "url": "https://www.netflix.com/watch/70002" }), "gone").unwrap(), "done");
        std::thread::sleep(Duration::from_secs(1));
        assert_eq!(find("Netflix"), "[\"https://www.netflix.com/watch/70002\"]");
    }

    #[test]
    fn the_add_on_may_see_every_site_that_is_looked_at_and_no_other() {
        let sites: Value = serde_json::from_slice(&std::fs::read(resource("desktop/browser/manifest.json")).unwrap()).unwrap();
        let sites: Vec<_> = sites["host_permissions"].as_array().unwrap().iter().filter_map(|s| s.as_str()?.strip_prefix("https://*.")?.strip_suffix("/*")).collect();
        assert!(sites.len() > 80 && sites.iter().all(|s| s.contains('.') && !s.contains('*')));
        // the written-out names have to follow when a site is added to the list
        for site in sites.iter().filter(|s| **s != "youtube.com") {
            assert!(tools::FILMS.contains(site.split('.').next().unwrap()), "{site}");
        }
        assert_eq!(sites.len(), 96, "FILMS has changed: change desktop/browser/manifest.json too");
    }
}
