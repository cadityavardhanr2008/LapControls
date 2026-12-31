//! The way in without a cable: over Wi-Fi a device's browser gets the panel from here, and on Android the app itself,
//! which then takes over and connects the way it does after a cable (wifi.rs). iPhones and iPads stay in the browser.
//! Safari takes no certificate that this computer made itself, so the page comes unprotected. Everything after it is sealed
//! with the device's own key, which it reads from the code on this screen and which never crosses the network.
use crate::hub::{Device, Hub};
use crate::link::{self, Wire};
use crate::wifi::{Door, random};
use crate::{devices, kind_of, resource};
use aws_lc_rs::aead::{Aad, CHACHA20_POLY1305, LessSafeKey, Nonce, UnboundKey};
use serde_json::{Value, json};
use std::collections::BTreeMap;
use std::io::{BufRead, BufReader, Read, Write};
use std::net::{Ipv4Addr, TcpStream};
use std::path::PathBuf;
use std::sync::{Arc, LazyLock};
use tungstenite::protocol::{Role, WebSocketConfig};
use tungstenite::{Message, WebSocket, handshake::derive_accept_key};

const HEAD: u64 = 8 << 10;
/// How the ids of these devices begin. The others have the serial number that adb knows.
const ID: &str = "web-";

fn sealer(key: &[u8]) -> Option<LessSafeKey> {
    UnboundKey::new(&CHACHA20_POLY1305, key).ok().map(LessSafeKey::new)
}

/// A fresh key out of a key and a random salt: what the cipher makes of nothing but zeros.
fn turn(key: &[u8], salt: &[u8]) -> Option<Vec<u8>> {
    let mut new = vec![0; 32];
    sealer(key)?.seal_in_place_append_tag(Nonce::try_assume_unique_for_key(salt).ok()?, Aad::empty(), &mut new).ok()?;
    new.truncate(32);
    Some(new)
}

/// The messages of each side are counted, so none can be left out, repeated or sent back.
struct Count(u8, u64);

impl Count {
    fn next(&mut self) -> Nonce {
        let mut nonce = [0; 12];
        nonce[0] = self.0;
        nonce[4..].copy_from_slice(&self.1.to_le_bytes());
        self.1 += 1;
        Nonce::assume_unique_for_key(nonce)
    }

    fn seal(&mut self, key: &LessSafeKey, text: String) -> Option<Vec<u8>> {
        let mut data = text.into_bytes();
        key.seal_in_place_append_tag(self.next(), Aad::empty(), &mut data).ok()?;
        Some(data)
    }

    fn open(&mut self, key: &LessSafeKey, data: &[u8]) -> Option<String> {
        let mut data = data.to_vec();
        let text = key.open_in_place(self.next(), Aad::empty(), &mut data).ok()?;
        String::from_utf8(text.to_vec()).ok()
    }
}

fn unhex(text: &str) -> Vec<u8> {
    text.as_bytes().chunks(2).filter_map(|two| u8::from_str_radix(std::str::from_utf8(two).ok()?, 16).ok()).collect()
}

/// The panel's files. Nothing that is not on this list is ever read. The mark changes with them, so an open page notices an update.
static FILES: LazyLock<(BTreeMap<String, PathBuf>, String)> = LazyLock::new(|| {
    let (mut files, mut folders) = (BTreeMap::new(), vec![(String::new(), resource("panel"))]);
    while let Some((at, folder)) = folders.pop() {
        for one in std::fs::read_dir(folder).into_iter().flatten().flatten() {
            let name = format!("{at}/{}", one.file_name().to_string_lossy());
            if one.path().is_dir() { folders.push((name, one.path())) } else { drop(files.insert(name, one.path())) }
        }
    }
    files.insert("/LapControls.apk".into(), resource("LapControls.apk"));
    let all: Vec<u8> = files.values().filter(|f| f.extension().is_none_or(|e| e != "woff2")).flat_map(|f| std::fs::read(f).unwrap_or_default()).collect();
    let mark = format!("{:016x}", devices::sum(&all));
    (files, mark)
});

/// Answers one request: a file of the panel, or the connection that the page then opens. `known` is what the app needs to know of this computer.
pub fn serve(hub: &Arc<Hub>, tcp: TcpStream, name: &str, known_by: &str) -> Option<()> {
    let wire = Wire::plain(tcp)?;
    let known = link::hurry(&wire);
    let (mut lines, mut from) = (vec![], BufReader::new(wire.clone().take(HEAD)));
    loop {
        let mut line = String::new();
        from.read_line(&mut line).ok().filter(|size| *size > 0)?;
        match line.trim_end() {
            "" => break,
            line => lines.push(line.to_string()),
        }
    }
    let head = |name: &str| lines[1..].iter().filter_map(|l| l.split_once(':')).find(|(n, _)| n.eq_ignore_ascii_case(name)).map_or("", |(_, v)| v.trim());
    let mut first = lines.first()?.split(' ');
    let (method, path) = (first.next()?, first.next()?.split('?').next()?);
    // another website could give its own name this address; then it is not this computer that was asked for
    let host = head("host");
    let ours = host.split(':').next().is_some_and(|h| h.parse::<Ipv4Addr>().is_ok() || h.eq_ignore_ascii_case(&format!("lapcontrols-{name}.local")));
    if method != "GET" || !ours || host.contains(|c: char| !c.is_ascii_alphanumeric() && !".:-".contains(c)) {
        return say(&wire, "403 Forbidden", "text/plain", b"");
    }
    if path == "/ws" && head("upgrade").eq_ignore_ascii_case("websocket") {
        if head("origin") != format!("http://{host}") {
            return say(&wire, "403 Forbidden", "text/plain", b"");
        }
        write!(&mut wire.clone(), "HTTP/1.1 101 Switching Protocols\r\nupgrade: websocket\r\nconnection: Upgrade\r\nsec-websocket-accept: {}\r\n\r\n", derive_accept_key(head("sec-websocket-key").as_bytes())).ok()?;
        return connect(hub, wire, known);
    }
    let path = if path == "/" { "/index.html" } else { path };
    let Some(file) = FILES.0.get(path) else { return say(&wire, "404 Not Found", "text/plain", b"") };
    let mut body = crate::with_system(file, std::fs::read(file).ok()?);
    drop(known);
    if path == "/index.html" {
        // the page learns where it came from, and may talk to nobody else
        let page = String::from_utf8(body).ok()?;
        body = page.replacen("<html lang=\"en\">", &format!("<html lang=\"en\" data-mac=\"{}\" data-app=\"{}/{known_by}\">", FILES.1, wire.tcp.local_addr().ok()?.ip()), 1).replacen("ws://127.0.0.1:*", &format!("ws://{host}"), 1).into_bytes();
    }
    say(&wire, "200 OK", kind_of(file), &body)
}

fn say(wire: &Wire, status: &str, kind: &str, body: &[u8]) -> Option<()> {
    let mut wire = wire.clone();
    write!(wire, "HTTP/1.1 {status}\r\ncontent-type: {kind}\r\ncontent-length: {}\r\ncache-control: no-store\r\nx-content-type-options: nosniff\r\nx-frame-options: DENY\r\nreferrer-policy: no-referrer\r\nconnection: close\r\n\r\n", body.len()).ok()?;
    wire.write_all(body).ok()
}

/// The device says who it is and both sides add a salt. Its first sealed message then proves that it has the key.
fn connect(hub: &Arc<Hub>, wire: Wire, known: std::sync::mpsc::Sender<()>) -> Option<()> {
    let small = WebSocketConfig::default().max_message_size(Some(4096)).max_frame_size(Some(4096));
    let mut socket = WebSocket::from_raw_socket(wire.clone(), Role::Server, Some(small));
    let hello = socket.read().ok()?.into_data();
    let (id, theirs) = hello.split_at_checked(8).filter(|(_, salt)| salt.len() == 12)?;
    let mut mine = [0; 12];
    getrandom::fill(&mut mine).ok()?;
    socket.send(Message::binary([&mine, FILES.1.as_bytes()].concat())).ok()?;
    let id = format!("{ID}{}", std::str::from_utf8(id).ok()?);
    let (secret, new) = hub.read().devices.get(&id).map(|d| (d.key.clone(), d.state == "invited"))?;
    let key = Arc::new(sealer(&turn(&turn(&unhex(&secret), theirs)?, &mine)?)?);
    let (mut from, mut to) = (Count(0, 0), Count(1, 0));
    let first: Value = serde_json::from_str(&from.open(&key, &socket.read().ok()?.into_data())?).ok()?;
    if new {
        let is = ["iPhone", "iPad"].into_iter().find(|n| first["name"] == *n).unwrap_or("Browser");
        devices::arrived(hub, &secret, is, "");
    }
    let joined = hub.join(&secret, Some(wire.tcp.clone()), true)?;
    drop(known);
    let sealing = key.clone();
    let seal = move |text| to.seal(&sealing, text).map(Message::binary);
    let open = move |message| match message {
        Message::Binary(data) => from.open(&key, &data),
        Message::Text(_) => None,
        _ => Some(String::new()),
    };
    link::talk(hub, &secret, joined, wire, socket, seal, open)
}

/// The addresses to put into the code: for a new device, or once more for one that is known.
pub fn invite(hub: &Hub, door: &Door, id: &str) -> Result<Value, String> {
    let port = door.web().ok_or("Switch on “Connect over Wi-Fi” at the end of this page and press Save, then try again")?;
    let (id, key) = if id.is_empty() {
        let new = || Some((format!("{ID}{}", &random()?[..8]), random()?));
        let (id, key) = new().ok_or("There are no random numbers")?;
        let device = Device { name: String::new(), state: "invited", key: key.clone(), back: None, facts: Value::Null };
        hub.change(&[], |s| {
            s.devices.retain(|_, d| d.state != "invited"); // a code that nobody used
            s.devices.insert(id.clone(), device);
        });
        (id, key)
    } else {
        let key = hub.read().devices.get(id).filter(|_| id.starts_with(ID)).map(|d| d.key.clone());
        (id.to_string(), key.ok_or("This device is no longer known")?)
    };
    let at = |host: String| format!("http://{host}:{port}/#{}.{key}", &id[ID.len()..]);
    Ok(json!({ "id": id, "name": at(format!("lapcontrols-{}.local", door.who().name)), "address": Door::address().map(|a| at(a.to_string())) }))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::settings::Settings;
    use std::time::Duration;

    fn start() -> (Arc<Hub>, Door, u16) {
        let folder = std::env::temp_dir().join(format!("lapcontrols-cargo-test-{}", std::process::id()));
        // SAFETY: every test sets the same value, before anything here reads it
        unsafe { std::env::set_var("LAPCONTROLS_HOME", folder) };
        let hub = Hub::new(Settings::default(), || {});
        let door = Door::new(&hub).unwrap();
        assert!(invite(&hub, &door, "").is_err(), "no code while Wi-Fi is off");
        door.wifi(&hub, true);
        let port = door.web().unwrap();
        (hub, door, port)
    }

    fn get(port: u16, path: &str, more: &str) -> String {
        let mut tcp = TcpStream::connect(("127.0.0.1", port)).unwrap();
        tcp.set_read_timeout(Some(Duration::from_secs(3))).unwrap();
        write!(tcp, "GET {path} HTTP/1.1\r\n{more}\r\n\r\n").unwrap();
        let mut got = vec![];
        let _ = tcp.read_to_end(&mut got);
        String::from_utf8_lossy(&got).into_owned()
    }

    struct Panel {
        socket: WebSocket<TcpStream>,
        key: LessSafeKey,
        to: Count,
        from: Count,
    }

    impl Panel {
        /// Knocks the way panel/web.js does.
        fn dial(port: u16, address: &str) -> Self {
            let (id, secret) = address.split_once('#').unwrap().1.split_once('.').unwrap();
            let tcp = TcpStream::connect(("127.0.0.1", port)).unwrap();
            tcp.set_read_timeout(Some(Duration::from_secs(3))).unwrap();
            let request = tungstenite::http::Request::builder().uri("ws://127.0.0.1/ws").header("host", "127.0.0.1").header("origin", "http://127.0.0.1").header("upgrade", "websocket").header("connection", "Upgrade").header("sec-websocket-version", "13").header("sec-websocket-key", "dGhlIHNhbXBsZSBub25jZQ==").body(()).unwrap();
            let (mut socket, _) = tungstenite::client(request, tcp).unwrap();
            let salt = [7; 12];
            socket.send(Message::binary([id.as_bytes(), &salt].concat())).unwrap();
            let theirs = socket.read().unwrap().into_data();
            assert_eq!(&theirs[12..], FILES.1.as_bytes());
            let key = sealer(&turn(&turn(&unhex(secret), &salt).unwrap(), &theirs[..12]).unwrap()).unwrap();
            Self { socket, key, to: Count(0, 0), from: Count(1, 0) }
        }

        fn say(&mut self, text: &str) -> Vec<u8> {
            let data = self.to.seal(&self.key, text.into()).unwrap();
            self.socket.send(Message::binary(data.clone())).unwrap();
            data
        }

        fn hear(&mut self) -> Option<Value> {
            loop {
                match self.socket.read().ok()? {
                    Message::Binary(data) => return serde_json::from_str(&self.from.open(&self.key, &data)?).ok(),
                    Message::Close(_) => return None,
                    _ => {}
                }
            }
        }
    }

    #[test]
    fn a_browser_gets_the_panels_files_and_nothing_else() {
        let (hub, _door, port) = start();
        let page = get(port, "/", "host: 127.0.0.1:5000");
        assert!(page.starts_with("HTTP/1.1 200 OK") && page.contains(&format!("data-mac=\"{}\"", FILES.1)) && page.contains("connect-src ws://127.0.0.1:5000;"));
        assert!(get(port, "/tiles/music.js", "host: 192.168.1.5").contains("text/javascript"));
        for path in ["/../Cargo.toml", "/tiles/../../desktop/Cargo.toml", "/%2e%2e/README.md", "//etc/passwd", "/tiles", "/identity.json", "/window/index.html", "index.html"] {
            assert!(get(port, path, "host: 127.0.0.1").starts_with("HTTP/1.1 404"), "{path}");
        }
        for host in ["host: evil.example", "host: localhost", "x: y", "host: 1.2.3.4:\"><b>"] {
            assert!(get(port, "/", host).starts_with("HTTP/1.1 403"), "{host}");
        }
        assert!(get(port, "/ws", "host: 127.0.0.1\r\nupgrade: websocket\r\norigin: http://evil.example\r\nsec-websocket-key: x").starts_with("HTTP/1.1 403"));
        assert_eq!(get(port, "/", &"x: y\r\n".repeat(3000)), "", "an endless request");
        assert!(hub.read().devices.is_empty());
    }

    #[test]
    fn only_the_code_opens_the_panel_and_nothing_can_be_changed_or_sent_twice() {
        let (hub, door, port) = start();
        let old = invite(&hub, &door, "").unwrap()["name"].as_str().unwrap().to_string();
        let code = invite(&hub, &door, "").unwrap();
        let (id, address) = (code["id"].as_str().unwrap(), code["name"].as_str().unwrap());
        assert!(hub.read().window()["devices"].as_array().unwrap().is_empty(), "not on the list until it came");
        let wrong = format!("{}{}", &address[..address.len() - 1], if address.ends_with('0') { '1' } else { '0' });
        for bad in [old.as_str(), wrong.as_str()] {
            let mut panel = Panel::dial(port, bad);
            panel.say(r#"{"name":"iPad"}"#);
            assert!(panel.hear().is_none(), "{bad} got in");
        }
        let mut panel = Panel::dial(port, address);
        panel.say(r#"{"name":"iPad"}"#);
        assert_eq!(panel.hear().unwrap()["status"], "Connected over Wi-Fi");
        assert_eq!(hub.read().window()["devices"][0]["name"], "iPad");
        assert_eq!(hub.read().window()["devices"][0]["old"], false);
        let sent = panel.say(r#"{"id":1,"type":"device","value":{"screen":[1194,834]}}"#);
        assert_eq!(panel.hear().unwrap(), json!({ "answer": 1, "done": true }));
        hub.change(&[], |s| s.unplugged(id)); // what happens to cables is not its business
        assert_eq!(hub.read().devices[id].state, "wifi");
        panel.socket.send(Message::binary(sent)).unwrap();
        assert!(panel.hear().is_none(), "the same message twice");

        let mut second = Panel::dial(port, invite(&hub, &door, "").unwrap()["name"].as_str().unwrap());
        second.say(r#"{"name":"iPad"}"#);
        second.hear().unwrap();
        assert!(hub.read().devices.values().any(|d| d.name == "iPad 2"));
        let again = invite(&hub, &door, id).unwrap();
        assert_eq!(again["name"], address, "the same code as before");
        let mut panel = Panel::dial(port, address);
        panel.say("{}");
        panel.hear().unwrap();
        devices::forget(&hub, id);
        assert!(panel.hear().is_none(), "a forgotten device stays connected");
        assert!(invite(&hub, &door, id).is_err());
        door.wifi(&hub, false);
        assert!(second.hear().is_none(), "Wi-Fi was switched off");
        std::thread::sleep(Duration::from_millis(100));
        assert!(TcpStream::connect(("127.0.0.1", port)).is_err());
    }

    /// `cargo test -- --ignored open_for_a_browser --nocapture`: a panel for a real browser to open, for as long as LAP_OPEN says in seconds.
    #[test]
    #[ignore]
    fn open_for_a_browser() {
        let (hub, door, port) = start();
        let code = invite(&hub, &door, "").unwrap();
        println!("OPEN http://127.0.0.1:{port}/#{}", code["name"].as_str().unwrap().split_once('#').unwrap().1);
        println!("CODE {code}");
        std::thread::sleep(Duration::from_secs(std::env::var("LAP_OPEN").ok().and_then(|s| s.parse().ok()).unwrap_or(30)));
        println!("DEVICES {}", hub.read().window()["devices"]);
    }
}
