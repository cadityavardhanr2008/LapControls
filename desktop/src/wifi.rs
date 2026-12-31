//! Who this computer is to its devices, and the way in over Wi-Fi.
//! A device trusts this computer by its certificate, which it gets through the cable. This computer trusts a device by its key.
use crate::{hub::Hub, link, settings, web};
use mdns_sd::{IfKind, ServiceDaemon, ServiceInfo};
use rustls::ServerConfig;
use rustls::pki_types::{CertificateDer, PrivatePkcs8KeyDer};
use serde::{Deserialize, Serialize};
use std::error::Error;
use std::net::{IpAddr, TcpListener, TcpStream, UdpSocket};
use std::sync::atomic::{AtomicBool, Ordering::SeqCst};
use std::sync::{Arc, Mutex};

const SERVICE: &str = "_lapcontrols._tcp.local.";

/// 64 letters and digits nobody can guess.
pub fn random() -> Option<String> {
    let mut bytes = [0u8; 32];
    getrandom::fill(&mut bytes).ok()?;
    Some(hex(&bytes))
}

pub fn hex(bytes: &[u8]) -> String {
    bytes.iter().map(|b| format!("{b:02x}")).collect()
}

#[derive(Clone, Serialize, Deserialize)]
pub struct Identity {
    pub cert: Vec<u8>,
    secret: Vec<u8>,
    /// how devices recognise this computer among others on the network
    pub name: String,
    pub port: u16,
    /// where browsers find the panel, which the code on the screen says (web.rs)
    #[serde(default)]
    pub web: u16,
}

impl Identity {
    fn new() -> Result<Self, Box<dyn Error>> {
        let made = rcgen::generate_simple_self_signed(vec!["lapcontrols".to_string()])?;
        let random = random().ok_or("no random numbers")?;
        // from the range nothing else is given for good
        let port = 49152 + u16::from_str_radix(&random[..4], 16)? % 16000;
        Ok(Self { cert: made.cert.der().to_vec(), secret: made.signing_key.serialize_der(), name: random[4..20].to_string(), port, web: 0 })
    }

    fn tls(&self) -> Result<Arc<ServerConfig>, rustls::Error> {
        let cert = CertificateDer::from(self.cert.clone());
        let secret = PrivatePkcs8KeyDer::from(self.secret.clone());
        let config = ServerConfig::builder_with_provider(Arc::new(rustls::crypto::aws_lc_rs::default_provider()))
            .with_protocol_versions(&[&rustls::version::TLS13])?
            .with_no_client_auth()
            .with_single_cert(vec![cert], secret.into())?;
        Ok(Arc::new(config))
    }
}

struct Open {
    /// the one for the app and the one for browsers: their ports, and the flags that close them
    ways: Vec<Way>,
    found_by: Option<ServiceDaemon>,
}

type Way = (u16, Arc<AtomicBool>);

fn close(ways: &[Way]) {
    for (port, closing) in ways {
        closing.store(true, SeqCst);
        let _ = TcpStream::connect(("127.0.0.1", *port)); // it notices when somebody knocks
    }
}

/// The two ways in: a port only this computer can reach, where the cable arrives, and one for the network, if it is switched on.
pub struct Door {
    who: Mutex<Identity>,
    tls: Arc<ServerConfig>,
    pub cable: u16,
    wifi: Mutex<Option<Open>>,
}

impl Door {
    pub fn new(hub: &Arc<Hub>) -> Result<Self, Box<dyn Error>> {
        let saved = settings::load::<Identity>("identity.json").and_then(|who| Some((who.tls().ok()?, who)));
        let (tls, who) = match saved {
            Some(saved) => saved,
            None => {
                let who = Identity::new()?;
                settings::save("identity.json", &who)?;
                (who.tls()?, who)
            }
        };
        let (here, way) = (hub.clone(), tls.clone());
        let (cable, _) = link::listen("127.0.0.1", 0, move |tcp| { link::serve(&here, tcp, way.clone(), false); })?;
        Ok(Self { who: Mutex::new(who), tls, cable, wifi: Mutex::new(None) })
    }

    pub fn who(&self) -> Identity {
        self.who.lock().unwrap().clone()
    }

    /// This computer's address on the network. Nothing is sent: it only asks which way a packet would leave.
    pub fn address() -> Option<IpAddr> {
        let socket = UdpSocket::bind("0.0.0.0:0").ok()?;
        socket.connect("192.0.2.1:9").ok()?;
        socket.local_addr().ok().map(|a| a.ip()).filter(|ip| !ip.is_unspecified() && !ip.is_loopback())
    }

    /// The port for browsers, while Wi-Fi is on.
    pub fn web(&self) -> Option<u16> {
        self.wifi.lock().unwrap().as_ref().map(|open| open.ways[1].0)
    }

    /// Makes the way in over Wi-Fi match the switch.
    pub fn wifi(&self, hub: &Arc<Hub>, on: bool) {
        let mut open = self.wifi.lock().unwrap();
        if on == open.is_some() {
            return;
        }
        let problem = if on {
            self.open(hub).map(|now| *open = Some(now)).err().map(|e| e.to_string())
        } else {
            if let Some(was) = open.take() {
                close(&was.ways);
                let _ = was.found_by.map(|d| d.shutdown());
            }
            None
        };
        hub.change(&[], |s| {
            s.wifi_problem = problem;
            if !on {
                s.wifi_off();
            }
        });
    }

    fn open(&self, hub: &Arc<Hub>) -> Result<Open, Box<dyn Error>> {
        let mut who = self.who.lock().unwrap();
        // the usual port, so that a device's saved address keeps working; if it is taken, any other
        let listen = |usual, serve: Arc<dyn Fn(TcpStream) + Send + Sync>| {
            let at = |port| {
                TcpListener::bind(("127.0.0.1", port))?; // a program that listens only there would go unnoticed, and get the knock that closes ours
                let serve = serve.clone();
                link::listen("0.0.0.0", port, move |tcp| serve(tcp))
            };
            at(usual).or_else(|_| at(0))
        };
        let (here, tls) = (hub.clone(), self.tls.clone());
        let app = listen(who.port, Arc::new(move |tcp| { link::serve(&here, tcp, tls.clone(), true); }))?;
        let (here, name) = (hub.clone(), who.name.clone());
        let known = format!("{name}/{}/{}", app.0, hex(&who.cert)); // what the app needs to trust this computer, see panel/web.js
        let browser = listen(who.web, Arc::new(move |tcp| { web::serve(&here, tcp, &name, &known); })).inspect_err(|_| close(std::slice::from_ref(&app)))?;
        let (port, new) = (app.0, (app.0, browser.0));
        let ways = vec![app, browser];
        if new != (who.port, who.web) {
            (who.port, who.web) = new;
            settings::save("identity.json", &*who).inspect_err(|_| close(&ways))?;
        }
        // devices that saved an old address find the new one by name; without this only the saved one works
        let found_by = announce(&who.name, port).inspect_err(|e| eprintln!("devices cannot look for this computer: {e}")).ok();
        Ok(Open { ways, found_by })
    }
}

fn announce(name: &str, port: u16) -> Result<ServiceDaemon, mdns_sd::Error> {
    let daemon = ServiceDaemon::new()?;
    daemon.disable_interface(vec![IfKind::IPv6, IfKind::LoopbackV4])?; // the way in listens on IPv4, and a device cannot use 127.0.0.1
    let nothing: [(&str, &str); 0] = [];
    daemon.register(ServiceInfo::new(SERVICE, name, &format!("lapcontrols-{name}.local."), "", port, &nothing[..])?.enable_addr_auto())?;
    Ok(daemon)
}
