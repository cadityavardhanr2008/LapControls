//! Signs in to Spotify with an app that the person made there themself. The keys it gives are kept in a file of their own on this computer.
use crate::hub::Hub;
use crate::{later, net, os, settings, wifi};
use base64::Engine;
use base64::engine::general_purpose::URL_SAFE_NO_PAD;
use serde::{Deserialize, Serialize};
use serde_json::json;
use std::io::{Read, Write};
use std::net::TcpListener;
use std::sync::atomic::{AtomicU64, Ordering::Relaxed};
use std::sync::{Arc, Mutex, PoisonError};
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

const FILE: &str = "spotify.json";
const ACCOUNTS: &str = "https://accounts.spotify.com";
/// The address to write down at Spotify. It can only be reached from this computer.
const PORT: u16 = 8797;
const MAY: &str = "playlist-read-private playlist-read-collaborative user-library-read user-library-modify user-read-playback-state user-modify-playback-state";

#[derive(Clone, Default, Serialize, Deserialize)]
#[serde(default)]
struct Keys {
    app: String,
    access: String,
    refresh: String,
    /// seconds since 1970
    until: u64,
}
static KEYS: Mutex<Option<Keys>> = Mutex::new(None);
/// Which sign-in is the newest. The ones before it give up.
static TURN: AtomicU64 = AtomicU64::new(0);

fn now() -> u64 {
    SystemTime::now().duration_since(UNIX_EPOCH).map_or(0, |d| d.as_secs())
}

/// The key for one question, renewed when it ran out.
pub fn key() -> Result<String, String> {
    let mut keys = KEYS.lock().unwrap_or_else(PoisonError::into_inner);
    let had = keys.get_or_insert_with(|| settings::load(FILE).unwrap_or_default());
    if had.refresh.is_empty() {
        return Err("Sign in to Spotify in the Mac app, under Connections".into());
    }
    if had.until < now() + 60 {
        let body = format!("grant_type=refresh_token&client_id={}&refresh_token={}", net::escaped(&had.app), net::escaped(&had.refresh));
        *had = took(ACCOUNTS, had, body)?;
    }
    Ok(had.access.clone())
}

fn took(at: &str, had: &Keys, body: String) -> Result<Keys, String> {
    let got = net::fetch(&json!({ "url": format!("{at}/api/token"), "method": "POST", "headers": { "content-type": "application/x-www-form-urlencoded" }, "body": body })).map_err(why)?;
    let word = |name: &str| got[name].as_str().map(str::to_string);
    let new = Keys { app: had.app.clone(), access: word("access_token").ok_or("Spotify gave no key")?, refresh: word("refresh_token").unwrap_or_else(|| had.refresh.clone()), until: now() + got["expires_in"].as_u64().unwrap_or(3600) };
    settings::save(FILE, &new).map_err(|e| e.to_string())?;
    Ok(new)
}

/// Only Spotify’s own no means that somebody has to sign in again. Without internet it is enough to wait.
fn why(e: String) -> String {
    if e.ends_with("error 400") { "Spotify refused this. Sign in again in the Mac app, under Connections".into() } else { e }
}

pub fn state(hub: &Hub) {
    let known = settings::load::<Keys>(FILE).is_some_and(|k| !k.refresh.is_empty());
    hub.link("spotify", if known { "on" } else { "" });
}

pub fn sign_out(hub: &Hub) {
    settings::remove(FILE);
    *KEYS.lock().unwrap_or_else(PoisonError::into_inner) = None;
    hub.link("spotify", "");
}

/// Opens Spotify’s own page in the browser and waits for its answer, three minutes at most.
pub fn sign_in(hub: &Arc<Hub>, app: &str) -> Result<(), String> {
    if app.len() != 32 || !app.bytes().all(|b| b.is_ascii_hexdigit()) {
        return Err("The client ID has 32 letters and digits".into());
    }
    let (secret, mark) = (wifi::random().ok_or("no random numbers")?, wifi::random().ok_or("no random numbers")?);
    let turn = TURN.fetch_add(1, Relaxed) + 1;
    let bind = |_| TcpListener::bind(("127.0.0.1", PORT)).inspect_err(|_| std::thread::sleep(Duration::from_millis(100))).ok();
    let door = (0..30).find_map(bind).ok_or("Another program uses the port 8797, where Spotify’s answer comes to")?; // an older sign-in needs a moment to let go
    let back = net::escaped(&format!("http://127.0.0.1:{PORT}/spotify"));
    let url = format!("{ACCOUNTS}/authorize?response_type=code&client_id={app}&scope={}&code_challenge_method=S256&code_challenge={}&redirect_uri={back}&state={mark}", net::escaped(MAY), challenge(&secret));
    if !os::open(&url) {
        return Err("The browser didn’t open".into());
    }
    let code = answer(&door, &mark, Duration::from_secs(180), turn)?;
    let body = format!("grant_type=authorization_code&client_id={app}&code={}&redirect_uri={back}&code_verifier={secret}", net::escaped(&code));
    let new = took(ACCOUNTS, &Keys { app: app.into(), ..Keys::default() }, body)?;
    *KEYS.lock().unwrap_or_else(PoisonError::into_inner) = Some(new);
    hub.link("spotify", "on");
    later::all_again(); // the tiles need not wait
    hub.hurry();
    Ok(())
}

fn challenge(secret: &str) -> String {
    let hash = rustls::crypto::aws_lc_rs::cipher_suite::TLS13_AES_128_GCM_SHA256.tls13().map(|s| s.common.hash_provider.hash(secret.as_bytes()));
    URL_SAFE_NO_PAD.encode(hash.as_ref().map_or(&[][..], |h| h.as_ref()))
}

/// The browser comes back here with a code. Whatever doesn’t carry our mark is not for us.
fn answer(door: &TcpListener, mark: &str, long: Duration, turn: u64) -> Result<String, String> {
    let end = Instant::now() + long;
    door.set_nonblocking(true).map_err(|e| e.to_string())?;
    while Instant::now() < end {
        if TURN.load(Relaxed) != turn {
            return Err("You began anew".into());
        }
        let Ok((mut tcp, _)) = door.accept() else {
            std::thread::sleep(Duration::from_millis(100));
            continue;
        };
        let _ = tcp.set_nonblocking(false).and(tcp.set_read_timeout(Some(Duration::from_secs(2))));
        let mut said = [0; 4096];
        let size = tcp.read(&mut said).unwrap_or_default();
        let line = String::from_utf8_lossy(&said[..size]).lines().next().unwrap_or_default().to_string();
        let part = |name: &str| line.split(['?', '&', ' ']).find_map(|p| p.strip_prefix(name)).unwrap_or_default().to_string();
        let ours = line.starts_with("GET /spotify?") && part("state=") == mark;
        let words = if !ours { "Nothing is here." } else if part("code=").is_empty() { "Spotify was not connected. You can close this page." } else { "Spotify is connected. You can close this page." };
        let _ = write!(tcp, "HTTP/1.1 {}\r\nContent-Type: text/plain; charset=utf-8\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{words}", if ours { "200 OK" } else { "404 Not Found" }, words.len());
        if ours {
            return Some(part("code=")).filter(|c| !c.is_empty()).ok_or("You didn’t allow it at Spotify".into());
        }
    }
    Err("Nobody signed in at Spotify".into())
}

/// Spotify’s own addresses get the key, and nothing else ever does.
pub fn is_theirs(url: &str) -> bool {
    url.starts_with("https://api.spotify.com/v1/")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn takes_only_the_answer_with_its_own_mark() {
        let door = TcpListener::bind("127.0.0.1:0").unwrap();
        let place = door.local_addr().unwrap();
        let visit = move |path: &str| {
            let mut tcp = std::net::TcpStream::connect(place).unwrap();
            write!(tcp, "GET {path} HTTP/1.1\r\n\r\n").unwrap();
            let mut said = String::new();
            let _ = tcp.read_to_string(&mut said);
            said
        };
        let there = std::thread::spawn(move || (visit("/spotify?code=evil&state=other"), visit("/spotify?code=good&state=mine")));
        assert_eq!(answer(&door, "mine", Duration::from_secs(5), 0).unwrap(), "good");
        let (first, second) = there.join().unwrap();
        assert!(first.contains("404") && second.contains("connected"));
        let start = Instant::now(); // a second try ends the first at once
        assert!(answer(&door, "mine", Duration::from_secs(5), 9).is_err() && start.elapsed().as_secs() < 1);
        assert!(why("accounts.spotify.com answered with error 400".into()).contains("Sign in again") && !why("accounts.spotify.com doesn’t answer".into()).contains("Sign in"));
        assert!(!is_theirs("https://api.spotify.com.example.com/v1/") && is_theirs("https://api.spotify.com/v1/me"));
        assert_eq!(challenge("dBjftJeZ4CVP-mB92K27uhbUJU1p1r_wW1gFWFOEjXk"), "E9Melhoa2OwvFrEMTJguCHaoeK1t8URWbuGJSstw-cM");
    }

    #[test]
    fn asks_for_a_key_the_way_spotify_wants_it() {
        let door = TcpListener::bind("127.0.0.1:0").unwrap();
        let at = format!("http://{}", door.local_addr().unwrap());
        let there = std::thread::spawn(move || {
            let (mut tcp, _) = door.accept().unwrap();
            tcp.set_read_timeout(Some(Duration::from_millis(300))).unwrap();
            let (mut said, mut part) = (vec![], [0; 1024]);
            while let Ok(size @ 1..) = tcp.read(&mut part) {
                said.extend_from_slice(&part[..size]);
            }
            write!(tcp, "HTTP/1.1 400 Bad Request\r\nContent-Length: 0\r\nConnection: close\r\n\r\n").unwrap();
            String::from_utf8(said).unwrap()
        });
        assert!(took(&at, &Keys::default(), "grant_type=refresh_token&client_id=a".into()).err().unwrap().contains("Sign in again"));
        let said = there.join().unwrap().to_lowercase();
        assert!(said.starts_with("post /api/token") && said.contains("content-type: application/x-www-form-urlencoded") && said.ends_with("\r\n\r\ngrant_type=refresh_token&client_id=a"), "{said}");
    }
}
