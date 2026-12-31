//! The laptop's screen on a device, as H.264. GStreamer, which every desktop has for its videos, takes the picture and packs it.
//! shortcut: the processor packs the pictures, which costs a slow laptop a lot; use the graphics chip's encoder once it can be tried on real ones
use super::x::{self, wayland};
use super::{Hear, Piece, Rect, Room, Take, about, fit, portal};
use crate::later::run;
use std::io::{BufRead, BufReader};
use std::os::fd::{AsRawFd, OwnedFd};
use std::process::{Child, Command, Stdio};
use std::sync::{Arc, Condvar, Mutex, MutexGuard, OnceLock};
use std::time::{Duration, Instant};

/// So many pictures may be on their way. A device that is slower gets fewer of them.
const AHEAD: u64 = 3;
/// A device that says nothing for this long gets a whole picture, in case a piece was lost.
const LOST: Duration = Duration::from_secs(3);

pub struct Display {
    /// with Wayland, the number of its picture
    id: u32,
    pub name: String,
    /// measured from the top left of the first display
    pub place: Rect,
    /// pixels
    pub size: (u32, u32),
}

pub fn displays() -> Vec<Display> {
    let of = |id, name: String, place: Rect| Display { id, name, place, size: (place.size.width as u32, place.size.height as u32) };
    if wayland() && portal::ready() {
        return portal::places().into_iter().enumerate().map(|(n, (id, place))| of(id, format!("Screen {}", n + 1), place)).collect();
    }
    x::with(|x| {
        let (randr, mut count) = (x.randr.as_ref()?, 0);
        // SAFETY: X gives a list of `count`, which is copied, then given back
        unsafe {
            let list = (randr.XRRGetMonitors)(x.on, x.root, 1, &mut count);
            if list.is_null() { return None }
            let mut all: Vec<_> = (*std::ptr::slice_from_raw_parts(list, count as usize)).iter().map(|m| (m.primary == 0, of(0, x.name(m.name), Rect::new(m.x.into(), m.y.into(), m.width.into(), m.height.into())))).collect();
            (randr.XRRFreeMonitors)(list);
            all.sort_by_key(|(other, _)| *other);
            Some(all.into_iter().map(|(_, d)| d).collect())
        }
    }).unwrap_or_default()
}

/// The one with that name, or the first.
pub fn display(name: &str) -> Option<Display> {
    let mut all = displays();
    let at = all.iter().position(|d| d.name == name).unwrap_or(0);
    (!all.is_empty()).then(|| all.swap_remove(at))
}

pub fn may_see() -> bool {
    !wayland() || portal::ready()
}

pub fn ask_to_see() {
    if wayland() {
        portal::ask();
    }
}

/// A screen that only a device shows. The desktop makes it, after asking the person.
/// shortcut: it has as many pixels as points, so it is a little soft on a sharp device; give it more once desktops can be told its scale
pub struct Extra {
    room: Room,
    /// the number of its picture, or why there is none
    made: Arc<Mutex<Option<Result<u32, String>>>>,
}

impl Extra {
    pub fn new(room: &Room) -> Result<Self, String> {
        if !wayland() {
            return Err("One more screen needs Wayland. Sign out, and choose the Wayland session with the small wheel where you type your password".into());
        }
        let made = Arc::new(Mutex::new(None));
        let (tell, number) = (made.clone(), room.number);
        std::thread::spawn(move || {
            let said = portal::extra(number);
            *tell.lock().unwrap_or_else(|broken| broken.into_inner()) = Some(said);
            if Arc::strong_count(&tell) == 1 { portal::no_extra(number) } // nobody waits for it any more
        });
        Ok(Self { room: room.clone(), made })
    }

    /// Where it stands is chosen in the desktop's own settings.
    pub fn change(&mut self, room: &Room) -> Result<(), String> {
        self.room = room.clone();
        Ok(())
    }

    pub fn display(&mut self) -> Result<Option<Display>, String> {
        let size = self.room.points();
        let Some(id) = self.made.lock().unwrap_or_else(|broken| broken.into_inner()).clone().transpose()? else { return Ok(None) };
        Ok(portal::resize(self.room.number, size).map(|place| Display { id, name: self.room.name.clone(), place, size }))
    }
}

impl Drop for Extra {
    fn drop(&mut self) {
        portal::no_extra(self.room.number);
    }
}

struct State {
    sent: u64,
    seen: u64,
    heard: Instant,
    over: bool,
    /// the pictures that still come from the old maker are of no use
    anew: bool,
    /// what makes the pictures now, and since when
    maker: Option<(Child, Instant)>,
}

pub struct Film {
    state: Mutex<State>,
    turn: Condvar,
}

impl Film {
    fn state(&self) -> MutexGuard<'_, State> {
        self.state.lock().unwrap_or_else(|broken| broken.into_inner())
    }

    /// The device has shown picture `n`.
    pub fn seen(&self, n: u64) {
        let mut s = self.state();
        (s.seen, s.heard) = (s.seen.max(n.min(s.sent)), Instant::now());
        self.turn.notify_all();
    }

    /// The next piece is a whole picture: for a device that begins, or lost its way. A new maker always begins with one.
    pub fn again(&self) {
        let mut s = self.state();
        (s.seen, s.heard) = (s.sent, Instant::now());
        if let Some((maker, _)) = s.maker.as_mut().filter(|(_, since)| since.elapsed() > Duration::from_secs(1)) {
            let _ = maker.kill();
            s.anew = true;
        }
        self.turn.notify_all();
    }

    /// Once a second.
    pub fn nudge(&self) {
        let s = self.state();
        if s.sent > s.seen && s.heard.elapsed() > LOST {
            drop(s);
            self.again();
        }
    }
}

/// The picture of a display, for as long as this lives.
pub struct Show {
    pub film: Arc<Film>,
}

impl Show {
    /// Begins to send what `display` shows. Answers right away: what goes wrong is heard later.
    pub fn new(display: &Display, way: &Take, hear: Hear) -> Result<Self, String> {
        let pack = encoder()?;
        let film = Arc::new(Film { state: Mutex::new(State { sent: 0, seen: 0, heard: Instant::now(), over: false, anew: false, maker: None }), turn: Condvar::new() });
        let (place, id, size, film_) = (display.place, display.id, fit(display.size, way.wide), film.clone());
        let way = way.clone();
        std::thread::spawn(move || {
            let mut failed = 0;
            while !film_.state().over && failed < 3 {
                let before = film_.state().sent;
                film_.go(&hear, || maker(place, id, size, &way, pack));
                failed = if film_.state().sent > before { 0 } else { failed + 1 };
            }
            if !film_.state().over {
                hear(Err("Your laptop can’t show its screen right now".into()));
            }
        });
        Ok(Self { film })
    }
}

impl Drop for Show {
    fn drop(&mut self) {
        let mut s = self.film.state();
        s.over = true;
        if let Some((maker, _)) = &mut s.maker {
            let _ = maker.kill();
        }
        self.film.turn.notify_all();
    }
}

impl Film {
    /// Passes on what one maker makes, until it ends.
    fn go(&self, hear: &Hear, start: impl FnOnce() -> Option<Child>) {
        let Some(mut maker) = start() else { return };
        let Some(out) = maker.stdout.take() else { return };
        // SAFETY: only makes the pipe small, so that old pictures don't gather in it
        unsafe { libc::fcntl(out.as_raw_fd(), libc::F_SETPIPE_SZ, 4096) };
        {
            let mut s = self.state();
            (s.maker, s.anew) = (Some((maker, Instant::now())), false);
            if s.over { s.maker.iter_mut().for_each(|(m, _)| _ = m.kill()) }
        }
        let mut out = BufReader::new(out);
        let mut begun = false;
        while let Some(data) = part(&mut out) {
            let (whole, codec) = about(&data);
            begun |= whole;
            let mut s = self.state();
            // as long as nobody reads on, GStreamer waits and drops what is old
            while s.sent - s.seen >= AHEAD && s.heard.elapsed() < LOST && !s.over && !s.anew {
                s = self.turn.wait_timeout(s, Duration::from_millis(500)).unwrap_or_else(|broken| broken.into_inner()).0;
            }
            if s.over || s.anew { break }
            if !begun { continue }
            s.sent += 1;
            let n = s.sent;
            drop(s);
            hear(Ok(Piece { n, whole, codec, data }));
        }
        if let Some((mut maker, _)) = self.state().maker.take() {
            let _ = maker.kill();
            let _ = maker.wait();
        }
    }
}

/// How this laptop packs pictures: Debian and Ubuntu have the first, Fedora the second.
fn encoder() -> Result<&'static str, String> {
    static KNOWN: OnceLock<Option<&str>> = OnceLock::new();
    let find = || ["x264enc", "openh264enc"].into_iter().find(|e| run("gst-inspect-1.0", &["--exists", e], 10).is_ok());
    KNOWN.get_or_init(find).ok_or("Install GStreamer’s H.264 encoder on your laptop to see its screen here: gstreamer1.0-plugins-ugly".into())
}

fn maker(place: Rect, id: u32, size: (u32, u32), way: &Take, pack: &str) -> Option<Child> {
    let (bits, pace) = (way.bits(size, 3e7), way.pace);
    let mut words: Vec<String> = vec!["-q".into()];
    let pictures: Option<OwnedFd> = if wayland() { Some(portal::pictures(id)?) } else { None };
    match &pictures {
        // SAFETY: the file belongs to us; without this mark it stays open for the program that is started
        Some(file) => unsafe {
            libc::fcntl(file.as_raw_fd(), libc::F_SETFD, 0);
            words.extend(["pipewiresrc".into(), format!("fd={}", file.as_raw_fd()), format!("path={id}"), "do-timestamp=true".into(), "keepalive-time=1000".into()]);
            // an extra screen gets its size from who shows it
            if place.origin.x >= portal::FAR { words.extend(["!".into(), format!("video/x-raw,width={},height={}", place.size.width, place.size.height)]) }
        },
        None => {
            let (o, s) = (place.origin, place.size);
            words.extend(["ximagesrc".into(), "use-damage=false".into(), format!("show-pointer={}", way.pointer), format!("startx={}", o.x), format!("starty={}", o.y), format!("endx={}", o.x + s.width - 1.0), format!("endy={}", o.y + s.height - 1.0)]);
        }
    }
    let pack = match pack {
        "x264enc" => format!("x264enc tune=zerolatency speed-preset=superfast bitrate={} key-int-max={}", bits / 1000, pace * 60),
        _ => format!("openh264enc complexity=low rate-control=bitrate usage-type=screen bitrate={bits} gop-size={}", pace * 60),
    };
    let rest = format!("! videorate drop-only=true ! video/x-raw,framerate={pace}/1 ! queue max-size-buffers=1 leaky=downstream ! videoscale ! videoconvert ! video/x-raw,format=I420,width={},height={},pixel-aspect-ratio=1/1 ! {pack} ! video/x-h264,stream-format=byte-stream,alignment=au ! multipartmux boundary=lap ! fdsink sync=false", size.0, size.1);
    words.extend(rest.split(' ').map(String::from));
    Command::new("gst-launch-1.0").args(words).stdin(Stdio::null()).stdout(Stdio::piped()).stderr(Stdio::null()).spawn().ok()
}

/// One picture: `--lap`, a few lines that say how long it is, and then the picture itself.
fn part(from: &mut impl BufRead) -> Option<Vec<u8>> {
    let (mut length, mut line) = (None, String::new());
    loop {
        line.clear();
        if from.read_line(&mut line).ok()? == 0 {
            return None;
        }
        if let Some(n) = line.to_ascii_lowercase().strip_prefix("content-length:") {
            length = n.trim().parse::<usize>().ok();
        } else if line.trim().is_empty() && let Some(length) = length.filter(|l| *l < 1 << 25) {
            let mut data = vec![0; length];
            from.read_exact(&mut data).ok()?;
            return Some(data);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn pictures_are_told_apart() {
        let mut from = &b"--lap\r\nContent-Type: video/x-h264\r\nContent-Length: 4\r\n\r\nabcd\r\n--lap\r\nContent-Length: 2\r\n\r\n\r\n\r\n"[..];
        assert_eq!([part(&mut from), part(&mut from), part(&mut from)], [Some(b"abcd".to_vec()), Some(b"\r\n".to_vec()), None]);
        assert_eq!(about(&[0, 0, 0, 1, 0x67, 0x42, 0xc0, 0x1f, 0, 0, 1, 0x65, 1, 2, 3, 4, 5, 6]), (true, "avc1.42c01f".into()));
        assert_eq!(about(&[0, 0, 0, 1, 0x41, 1, 2, 3, 4, 5, 6]), (false, String::new()));
    }

    /// Run with: xvfb-run cargo test the_screen_is_filmed -- --ignored
    #[test]
    #[ignore = "needs an X server"]
    fn the_screen_is_filmed() {
        let one = display("").unwrap();
        let (say, got) = std::sync::mpsc::channel();
        let show = Show::new(&one, &Take { wide: 640, pace: 30, fine: 1.0, pointer: true }, Box::new(move |p| _ = say.send(p))).unwrap();
        let next = || got.recv_timeout(Duration::from_secs(8)).unwrap().unwrap();
        let first = next();
        assert!(first.whole && first.n == 1 && first.codec.starts_with("avc1.") && first.data.starts_with(&[0, 0, 0, 1]));
        for n in 2..=3 { assert_eq!(next().n, n); }
        assert!(got.recv_timeout(Duration::from_millis(600)).is_err(), "a slow device gets no more");
        show.film.seen(3);
        assert!(!next().whole);
        std::thread::sleep(Duration::from_millis(1200));
        show.film.again();
        assert!((0..5).any(|_| { let p = next(); show.film.seen(p.n); p.whole }), "a lost device gets a whole picture");
    }
}
