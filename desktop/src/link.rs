//! The panel's connection, always encrypted. The cable brings it to a port only this computer can reach; Wi-Fi has its own.
//! The wire under it also leads the other way, to servers this computer asks (mqtt.rs, home.rs).
use crate::{actions, devices, hub::Hub};
use rustls::{ClientConfig, ClientConnection, Connection, RootCertStore, ServerConfig, ServerConnection};
use serde_json::Value;
use std::io::{self, ErrorKind, Read, Write};
use std::net::{Shutdown, TcpListener, TcpStream, ToSocketAddrs};
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering::SeqCst};
use std::sync::mpsc::{Receiver, RecvTimeoutError, Sender, SyncSender, channel};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};
use tungstenite::protocol::{Role, WebSocketConfig};
use tungstenite::{Message, WebSocket, accept_with_config};

/// Listens until the flag it returns is raised and somebody knocks. `serve` gets each visitor, in a thread of its own.
pub fn listen(at: &str, port: u16, serve: impl Fn(TcpStream) + Send + Sync + 'static) -> io::Result<(u16, Arc<AtomicBool>)> {
    let listener = TcpListener::bind((at, port))?;
    let port = listener.local_addr()?.port();
    let closing = Arc::new(AtomicBool::new(false));
    let close = closing.clone();
    std::thread::spawn(move || {
        let (serve, open) = (Arc::new(serve), Arc::new(AtomicUsize::new(0))); // counted for each way in, so a crowd on Wi-Fi cannot lock out the cable
        for stream in listener.incoming() {
            if close.load(SeqCst) {
                break;
            }
            let Ok(stream) = stream else {
                std::thread::sleep(Duration::from_millis(200)); // out of file handles, for example
                continue;
            };
            if open.load(SeqCst) >= 64 { // a browser alone comes with six at a time
                continue; // closes it
            }
            open.fetch_add(1, SeqCst);
            let (serve, open) = (serve.clone(), open.clone());
            std::thread::spawn(move || {
                serve(stream);
                open.fetch_sub(1, SeqCst);
            });
        }
    });
    Ok((port, closing))
}

/// One connection that can be read and written at the same time: the waiting happens outside the lock. Without a session it is plain.
#[derive(Clone)]
pub struct Wire {
    pub tcp: Arc<TcpStream>,
    session: Option<Arc<Mutex<Connection>>>,
}

impl Wire {
    /// Somebody who came to us, without TLS.
    pub fn plain(tcp: TcpStream) -> Option<Self> {
        tcp.set_write_timeout(Some(PING)).ok()?;
        tcp.set_nodelay(true).ok()?;
        Some(Self { tcp: Arc::new(tcp), session: None })
    }

    /// Calls a server somewhere else. With `tls` it has to prove that it is who it says, as for a browser.
    pub fn to(host: &str, port: u16, tls: bool) -> Result<Self, String> {
        let nobody = |_| format!("{host} doesn’t answer");
        let places = (host, port).to_socket_addrs().map_err(|_| format!("{host} can’t be found"))?;
        let mut tcp = Err(io::Error::from(ErrorKind::NotFound));
        for place in places {
            tcp = TcpStream::connect_timeout(&place, PING);
            if tcp.is_ok() {
                break;
            }
        }
        let tcp = tcp.map_err(nobody)?;
        tcp.set_nodelay(true).and(tcp.set_write_timeout(Some(PING))).and(tcp.set_read_timeout(Some(PING * 2))).map_err(nobody)?;
        let session = || {
            let known = RootCertStore { roots: webpki_roots::TLS_SERVER_ROOTS.to_vec() };
            let config = ClientConfig::builder_with_provider(Arc::new(rustls::crypto::aws_lc_rs::default_provider())).with_safe_default_protocol_versions().ok()?;
            let config = config.with_root_certificates(known).with_no_client_auth();
            Some(Arc::new(Mutex::new(ClientConnection::new(Arc::new(config), host.to_string().try_into().ok()?).ok()?.into())))
        };
        let session = if tls { Some(session().ok_or("This address isn’t right")?) } else { None };
        Ok(Self { tcp: Arc::new(tcp), session })
    }

    fn flush_out(&self, session: &mut Connection) -> io::Result<()> {
        while session.wants_write() {
            session.write_tls(&mut &*self.tcp)?;
        }
        Ok(())
    }
}

impl Read for Wire {
    fn read(&mut self, out: &mut [u8]) -> io::Result<usize> {
        let broken = |_| io::Error::from(ErrorKind::BrokenPipe);
        let Some(session) = &self.session else { return (&*self.tcp).read(out) };
        loop {
            match session.lock().map_err(broken)?.reader().read(out) {
                Err(e) if e.kind() == ErrorKind::WouldBlock => {} // nothing has been decrypted yet
                done => return done,
            }
            let mut wire = [0; 4096];
            let size = (&*self.tcp).read(&mut wire)?;
            if size == 0 {
                return Ok(0);
            }
            let (mut session, mut got) = (session.lock().map_err(broken)?, &wire[..size]);
            while !got.is_empty() {
                session.read_tls(&mut got)?;
                session.process_new_packets().map_err(|e| io::Error::new(ErrorKind::InvalidData, e))?;
            }
            self.flush_out(&mut session)?;
        }
    }
}

impl Write for Wire {
    fn write(&mut self, data: &[u8]) -> io::Result<usize> {
        let Some(session) = &self.session else { return (&*self.tcp).write(data) };
        let mut session = session.lock().map_err(|_| io::Error::from(ErrorKind::BrokenPipe))?;
        let size = session.writer().write(data)?;
        self.flush_out(&mut session)?;
        Ok(size)
    }

    fn flush(&mut self) -> io::Result<()> {
        Ok(())
    }
}

const PING: Duration = Duration::from_secs(5);

/// Whoever it is has five seconds in all to show a key, however slowly they talk. Dropping what this returns says that they did.
pub fn hurry(wire: &Wire) -> Sender<()> {
    let (known, waiting) = channel();
    let late = wire.tcp.clone();
    std::thread::spawn(move || {
        if waiting.recv_timeout(PING) == Err(RecvTimeoutError::Timeout) {
            let _ = late.shutdown(Shutdown::Both);
        }
    });
    known
}

pub fn serve(hub: &Arc<Hub>, tcp: TcpStream, tls: Arc<ServerConfig>, wifi: bool) -> Option<()> {
    let wire = Wire { session: Some(Arc::new(Mutex::new(ServerConnection::new(tls).ok()?.into()))), ..Wire::plain(tcp)? };
    let known = hurry(&wire);
    let small = WebSocketConfig::default().max_message_size(Some(4096)).max_frame_size(Some(4096));
    let mut socket = accept_with_config(wire.clone(), Some(small)).ok()?;
    let hello: Value = serde_json::from_str(socket.read().ok()?.to_text().ok()?).ok()?;
    let key = hello["key"].as_str()?.to_string();
    devices::arrived(hub, &key, hello["name"].as_str().unwrap_or("Android device"), hello["was"].as_str().unwrap_or_default());
    let joined = hub.join(&key, Some(wire.tcp.clone()), wifi)?;
    drop(known);
    talk(hub, &key, joined, wire, socket, |text| Some(Message::text(text)), |message| Some(message.to_text().unwrap_or_default().to_string()))
}

/// Carries messages both ways until one side hangs up. `seal` makes of a text what goes over the wire and `open` turns it back;
/// when either cannot, the connection ends.
pub fn talk(
    hub: &Arc<Hub>, key: &str, (id, answer, updates): (u64, SyncSender<String>, Receiver<String>), wire: Wire, mut socket: WebSocket<Wire>,
    mut seal: impl FnMut(String) -> Option<Message> + Send + 'static, mut open: impl FnMut(Message) -> Option<String>,
) -> Option<()> {
    socket.set_config(|c| (c.max_message_size, c.max_frame_size) = (Some(1 << 16), Some(1 << 16))); // room for a long note
    // a device that left the Wi-Fi says no goodbye, but it stops answering pings
    let _ = wire.tcp.set_read_timeout(Some(PING * 3));

    // one thread writes and this one reads; answers go through the writer, so the two never mix
    let out = wire.clone();
    let writer = std::thread::spawn(move || {
        let mut out = WebSocket::from_raw_socket(out, Role::Server, None);
        let mut ping = Instant::now() + PING;
        loop {
            let message = match updates.recv_timeout(ping.saturating_duration_since(Instant::now())) {
                Ok(text) => match seal(text) {
                    Some(sealed) => sealed,
                    None => break,
                },
                Err(RecvTimeoutError::Timeout) => {
                    ping = Instant::now() + PING;
                    Message::Ping(Default::default())
                }
                Err(RecvTimeoutError::Disconnected) => break,
            };
            if out.send(message).is_err() {
                break;
            }
        }
        let _ = out.get_ref().tcp.shutdown(Shutdown::Both);
    });
    let slow = Arc::default();
    while let Some(text) = socket.read().ok().and_then(&mut open) {
        let Ok(action) = serde_json::from_str::<Value>(&text) else { continue };
        let answer = answer.clone();
        actions::answer(hub, key, action, &slow, move |done| {
            let _ = answer.send(done.to_string());
        });
    }
    drop(answer);
    hub.left(id, key);
    let _ = writer.join();
    Some(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{hub::Device, settings::Settings, wifi::Door};
    use rustls::pki_types::CertificateDer;
    use rustls::StreamOwned;
    use serde_json::json;

    type Socket = WebSocket<StreamOwned<ClientConnection, TcpStream>>;

    /// Connects the way a device does: only to the computer whose certificate it was given.
    fn dial(port: u16, trusted: &[u8]) -> Option<Socket> {
        let mut only = RootCertStore::empty();
        only.add(CertificateDer::from(trusted.to_vec())).unwrap();
        let config = ClientConfig::builder_with_provider(Arc::new(rustls::crypto::aws_lc_rs::default_provider()))
            .with_protocol_versions(&[&rustls::version::TLS13])
            .unwrap()
            .with_root_certificates(only)
            .with_no_client_auth();
        let tcp = TcpStream::connect(("127.0.0.1", port)).ok()?;
        tcp.set_read_timeout(Some(Duration::from_secs(8))).unwrap();
        let session = ClientConnection::new(Arc::new(config), "lapcontrols".try_into().unwrap()).unwrap();
        tungstenite::client("ws://lapcontrols/", StreamOwned::new(session, tcp)).inspect_err(|e| eprintln!("could not connect: {e}")).ok().map(|(socket, _)| socket)
    }

    fn next(socket: &mut Socket) -> Option<Value> {
        loop {
            match socket.read().ok()? {
                Message::Text(text) => return serde_json::from_str(&text).ok(),
                Message::Ping(_) => {}
                _ => return None,
            }
        }
    }

    /// True once the other side has hung up. Saying nothing is not enough.
    fn hung_up(socket: &mut Socket) -> bool {
        let started = Instant::now();
        while started.elapsed() < Duration::from_secs(4) {
            match socket.read() {
                Ok(Message::Close(_)) => return true,
                Err(tungstenite::Error::Io(e)) => return !matches!(e.kind(), ErrorKind::WouldBlock | ErrorKind::TimedOut),
                Err(_) => return true,
                Ok(_) => {}
            }
        }
        false
    }

    fn start() -> (Arc<Hub>, Door) {
        let folder = std::env::temp_dir().join(format!("lapcontrols-cargo-test-{}", std::process::id()));
        // SAFETY: every test sets the same value, before anything here reads it
        unsafe { std::env::set_var("LAPCONTROLS_HOME", folder) };
        let hub = Hub::new(Settings::default(), || {});
        hub.change(&[], |s| {
            s.devices.insert("a".into(), Device { name: "Pad".into(), state: "away", key: "secret".into(), back: None, facts: Value::Null });
        });
        let door = Door::new(&hub).unwrap();
        (hub, door)
    }

    #[test]
    fn a_key_is_needed_and_actions_are_answered() {
        let (hub, door) = start();
        let cert = door.who().cert;
        for bad in [r#"{"key":"guess"}"#, r#"{"key":""}"#, "nonsense"] {
            let mut socket = dial(door.cable, &cert).unwrap();
            socket.send(Message::text(bad)).unwrap();
            assert!(hung_up(&mut socket), "{bad} got in");
        }
        let mut panel = dial(door.cable, &cert).unwrap();
        panel.send(Message::text(r#"{"key":"secret"}"#)).unwrap();
        assert_eq!(next(&mut panel).unwrap()["status"], "");
        panel.send(Message::text(r#"{"id":7,"type":"format the disk"}"#)).unwrap();
        assert_eq!(next(&mut panel).unwrap(), json!({ "answer": 7, "done": false, "why": "" }));
        panel.send(Message::text(r#"{"id":8,"tile":"nowhere","type":"keep","value":1}"#)).unwrap();
        assert_eq!(next(&mut panel).unwrap()["done"], false, "a tile that is not on its pages");
        panel.send(Message::text(json!({ "id": 9, "tile": "timer", "type": "keep", "value": { "end": 5, "note": "x".repeat(9000) } }).to_string())).unwrap();
        assert_eq!(next(&mut panel).unwrap()["kept"]["timer"]["end"], 5);
        assert_eq!(next(&mut panel).unwrap()["done"], true);
        hub.change(&["config"], |s| s.settings.glass = 0.25);
        assert_eq!(next(&mut panel).unwrap()["config"]["glass"], 0.25);
        hub.change(&[], |s| s.unplugged("a"));
        assert!(hung_up(&mut panel), "an unplugged device stays connected");
    }

    #[test]
    fn wifi_opens_and_closes_with_its_switch_and_nobody_else_can_be_this_computer() {
        let (hub, door) = start();
        let (port, cert) = (door.who().port, door.who().cert);
        assert!(dial(port, &cert).is_none(), "closed until it is switched on");
        let _neighbour = TcpListener::bind(("127.0.0.1", port)); // takes the number, so another has to be found
        crate::asked(&hub, &door, r#"{"do":"settings","settings":{"wifi":true}}"#);
        assert_ne!(port, door.who().port);
        let port = door.who().port;
        let mut panel = dial(port, &cert).unwrap();
        panel.send(Message::text(r#"{"key":"secret"}"#)).unwrap();
        assert!(next(&mut panel).is_some());
        assert_eq!(hub.read().devices["a"].state, "wifi");
        let stranger = rcgen::generate_simple_self_signed(vec!["lapcontrols".to_string()]).unwrap();
        assert!(dial(port, stranger.cert.der()).is_none(), "a device must refuse any other certificate");
        crate::asked(&hub, &door, r#"{"do":"settings","settings":{"wifi":false}}"#);
        assert!(hung_up(&mut panel), "switching off ends what was connected");
        std::thread::sleep(Duration::from_millis(100));
        assert!(dial(port, &cert).is_none(), "the port is closed again");

        crate::asked(&hub, &door, r#"{"do":"forget","id":"a"}"#);
        let mut panel = dial(door.cable, &cert).unwrap();
        panel.send(Message::text(r#"{"key":"secret"}"#)).unwrap();
        assert!(hung_up(&mut panel), "a forgotten device's key still works");
    }

    #[test]
    fn someone_who_talks_too_slowly_is_cut_off_and_big_covers_arrive_whole() {
        let (hub, door) = start();
        let mut slow = TcpStream::connect(("127.0.0.1", door.cable)).unwrap();
        slow.set_read_timeout(Some(Duration::from_secs(8))).unwrap();
        let started = Instant::now();
        // one byte a second would keep a plain read timeout happy for ever
        while slow.write_all(b"\x16").is_ok() && started.elapsed() < Duration::from_secs(9) {
            std::thread::sleep(Duration::from_millis(700));
        }
        assert!(started.elapsed() < Duration::from_secs(8), "still open after {:?}", started.elapsed());

        let mut panel = dial(door.cable, &door.who().cert).unwrap();
        panel.send(Message::text(r#"{"key":"secret"}"#)).unwrap();
        next(&mut panel).unwrap();
        let art = "x".repeat(3_000_000);
        hub.change(&["art"], |s| s.art = Some(art.clone()));
        assert_eq!(next(&mut panel).unwrap()["art"], json!(art));
    }
}
