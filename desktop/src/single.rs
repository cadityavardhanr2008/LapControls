//! Windows and Linux would start a second LapControls when somebody opens it again. That one only asks the first to show its window, and ends.
use crate::settings;
use std::io::{Read, Write};
use std::net::{Ipv4Addr, TcpListener, TcpStream};
use std::time::Duration;

const FILE: &str = "running";
const HELLO: &[u8; 16] = b"LapControls show";
const HIDDEN: &[u8; 16] = b"LapControls here";

/// True if there is one already. If not, `show` is called whenever another one is started later.
pub fn there(hidden: bool, show: impl Fn() + Send + 'static) -> bool {
    let known = std::fs::read_to_string(settings::folder().join(FILE)).ok().and_then(|port| port.trim().parse::<u16>().ok());
    if known.is_some_and(|port| ask(port, if hidden { HIDDEN } else { HELLO }).is_some()) {
        return true;
    }
    let Ok(door) = TcpListener::bind((Ipv4Addr::LOCALHOST, 0)) else { return false };
    if let Ok(place) = door.local_addr() {
        let _ = settings::write(FILE, place.port().to_string().as_bytes());
    }
    std::thread::spawn(move || {
        for mut tcp in door.incoming().flatten() {
            let mut said = [0; 16];
            let _ = tcp.set_read_timeout(Some(Duration::from_millis(500)));
            if tcp.read_exact(&mut said).is_err() || (said != *HELLO && said != *HIDDEN) {
                continue;
            }
            let _ = tcp.write_all(b"yes");
            if said == *HELLO {
                show();
            }
        }
    });
    false
}

/// Something else may use that port by now, so only the right answer counts.
fn ask(port: u16, words: &[u8]) -> Option<()> {
    let mut tcp = TcpStream::connect_timeout(&(Ipv4Addr::LOCALHOST, port).into(), Duration::from_millis(500)).ok()?;
    tcp.set_read_timeout(Some(Duration::from_secs(2))).ok()?;
    tcp.write_all(words).ok()?;
    let mut said = [0; 3];
    tcp.read_exact(&mut said).ok()?;
    (said == *b"yes").then_some(())
}
