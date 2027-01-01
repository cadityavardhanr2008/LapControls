//! What the parts for macOS, Windows and Linux share: the words they answer with, and the calculating that knows no system.
#![cfg_attr(target_os = "macos", allow(dead_code))] // macOS has types and numbers of its own for some of this
use std::collections::BTreeMap;

/// A program is known by where it is: `/Applications/Safari.app`, `/usr/share/applications/firefox.desktop`, or how Windows calls it in its own list.
#[derive(Clone, Debug, PartialEq)]
pub struct App {
    pub id: String,
    pub name: String,
    pub pid: i32,
}

/// The time where this computer is.
pub struct Now {
    pub day: String,
    /// 0 is Sunday
    pub weekday: u32,
    /// since midnight
    pub minute: u32,
}

/// Something sound goes into or comes out of.
pub struct Way {
    pub uid: String,
    pub name: String,
    /// "speaker", "headphones", "earbuds", "screen", "laptop", "cast" or "mic"
    pub icon: &'static str,
    /// "Bluetooth", "Cable", "USB", "AirPlay", "Screen", or nothing for what is built in
    pub how: &'static str,
    pub on: bool,
    pub level: Option<u8>,
}

/// A program that plays or listens right now.
pub struct Sounding {
    pub bundle: String,
    pub plays: bool,
    pub hears: bool,
}

/// shortcut: no system says what kind of Bluetooth or USB device plays, so its name decides; ask the Bluetooth card when names prove too vague
pub fn looks(name: &str, how: &str, built_in: bool) -> &'static str {
    let name = name.to_lowercase();
    let has = |words: &[&str]| words.iter().any(|w| name.contains(w));
    match how {
        "Screen" => "screen",
        "AirPlay" => "cast",
        "Cable" => "headphones",
        _ if built_in => "laptop",
        _ if has(&["airpods max"]) => "headphones",
        _ if has(&["buds", "airpod", "earpod", "pods", "in-ear"]) => "earbuds",
        _ if has(&["speaker", "sound bar", "soundbar", "soundlink", "boom", "homepod", "echo"]) => "speaker",
        "Bluetooth" => "headphones",
        _ if has(&["headphone", "headset"]) => "headphones",
        _ => "speaker",
    }
}

/// Parts of a screen, from its top left corner: [x, y, width, height].
pub fn spot(place: &str) -> Option<[f64; 4]> {
    const THIRD: f64 = 1.0 / 3.0;
    Some(match place {
        "full" | "next" => [0.0, 0.0, 1.0, 1.0],
        "left" => [0.0, 0.0, 0.5, 1.0],
        "right" => [0.5, 0.0, 0.5, 1.0],
        "top" => [0.0, 0.0, 1.0, 0.5],
        "bottom" => [0.0, 0.5, 1.0, 0.5],
        "top left" => [0.0, 0.0, 0.5, 0.5],
        "top right" => [0.5, 0.0, 0.5, 0.5],
        "bottom left" => [0.0, 0.5, 0.5, 0.5],
        "bottom right" => [0.5, 0.5, 0.5, 0.5],
        "left third" => [0.0, 0.0, THIRD, 1.0],
        "middle third" => [THIRD, 0.0, THIRD, 1.0],
        "right third" => [2.0 * THIRD, 0.0, THIRD, 1.0],
        "left two thirds" => [0.0, 0.0, 2.0 * THIRD, 1.0],
        "right two thirds" => [THIRD, 0.0, 2.0 * THIRD, 1.0],
        "centre" => [0.15, 0.1, 0.7, 0.8],
        _ => return None,
    })
}

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Point {
    pub x: f64,
    pub y: f64,
}

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Size {
    pub width: f64,
    pub height: f64,
}

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Rect {
    pub origin: Point,
    pub size: Size,
}

impl Rect {
    pub fn new(x: f64, y: f64, width: f64, height: f64) -> Self {
        Self { origin: Point { x, y }, size: Size { width, height } }
    }

    pub fn has(&self, p: Point) -> bool {
        p.x >= self.origin.x && p.y >= self.origin.y && p.x < self.origin.x + self.size.width && p.y < self.origin.y + self.size.height
    }

    /// The nearest place to `p` that is still inside.
    pub fn keep(&self, p: Point) -> Point {
        Point { x: p.x.clamp(self.origin.x, self.origin.x + self.size.width - 1.0), y: p.y.clamp(self.origin.y, self.origin.y + self.size.height - 1.0) }
    }
}

// ---- keys, for the systems that number them the way PC keyboards always did
/// Where a key is, by the name browsers give that place. Linux has these numbers, and Windows the same ones up to 88.
pub fn key_code(name: &str) -> Option<u16> {
    const LETTERS: [u16; 26] = [30, 48, 46, 32, 18, 33, 34, 35, 23, 36, 37, 38, 50, 49, 24, 25, 16, 19, 31, 20, 22, 47, 17, 45, 21, 44];
    const PAD: [u16; 10] = [82, 79, 80, 81, 75, 76, 77, 71, 72, 73];
    let one = |rest: &str| rest.bytes().next().filter(|_| rest.len() == 1);
    if let Some(c) = name.strip_prefix("Key").and_then(one).filter(u8::is_ascii_uppercase) {
        return Some(LETTERS[usize::from(c - b'A')]);
    }
    if let Some(c) = name.strip_prefix("Digit").and_then(one).filter(u8::is_ascii_digit) {
        return Some(if c == b'0' { 11 } else { u16::from(c - b'0') + 1 });
    }
    if let Some(c) = name.strip_prefix("Numpad").and_then(one).filter(u8::is_ascii_digit) {
        return Some(PAD[usize::from(c - b'0')]);
    }
    if let Some(n) = name.strip_prefix('F').and_then(|n| n.parse::<u16>().ok()) {
        return match n { 1..=10 => Some(58 + n), 11 | 12 => Some(76 + n), 13..=20 => Some(170 + n), _ => None };
    }
    Some(match name {
        "Escape" => 1, "Minus" => 12, "Equal" => 13, "Backspace" => 14, "Tab" => 15, "BracketLeft" => 26, "BracketRight" => 27, "Enter" => 28,
        "Semicolon" => 39, "Quote" => 40, "Backquote" => 41, "Backslash" => 43, "Comma" => 51, "Period" => 52, "Slash" => 53, "Space" => 57, "IntlBackslash" => 86,
        "NumpadMultiply" => 55, "NumpadSubtract" => 74, "NumpadAdd" => 78, "NumpadDecimal" => 83, "NumpadEnter" => 96, "NumpadDivide" => 98, "NumpadEqual" => 117,
        "Home" => 102, "ArrowUp" => 103, "PageUp" => 104, "ArrowLeft" => 105, "ArrowRight" => 106, "End" => 107, "ArrowDown" => 108, "PageDown" => 109, "Insert" => 110, "Delete" => 111,
        "PrintScreen" => 99, "Meta" => 125,
        _ => return None,
    })
}

/// "ctrl+shift+KeyS" is the key S with two others held. A Mac's "cmd" is Ctrl here, so that shared sets work; "win" is the key with the logo.
pub fn combo(text: &str) -> Option<(Vec<u16>, u16)> {
    let mut parts: Vec<&str> = text.split('+').collect();
    let key = key_code(parts.pop()?)?;
    let mut held: Vec<u16> = parts.into_iter().map(|h| Some(match h { "cmd" | "ctrl" => 29, "shift" => 42, "alt" => 56, "win" => 125, _ => return None })).collect::<Option<_>>()?;
    held.sort_unstable();
    held.dedup();
    Some((held, key))
}

/// The bare name in an identifier from any system, for sets that came from another laptop: "/Applications/Firefox.app" is "Firefox".
pub fn bare_name(id: &str) -> &str {
    let last = id.rsplit(['/', '\\']).next().unwrap_or_default();
    [".app", ".desktop", ".exe"].iter().find_map(|e| last.strip_suffix(e)).unwrap_or(last)
}

/// Whether an identifier means this program. Another system's says at least its name.
pub fn means(id: &str, app: &App) -> bool {
    app.id == id || !id.is_empty() && bare_name(id).eq_ignore_ascii_case(&app.name)
}

/// "Leave call (⌘D)" says "leave call", but "Leave a comment" doesn't.
pub fn says(button: &str, words: &[&str]) -> bool {
    let plain = button.split(['(', ',']).next().unwrap_or_default().trim().to_lowercase();
    words.contains(&&*plain)
}

// ---- sound
/// The middle of each of the equalizer's bands, in Hz.
pub const BANDS: [f32; 10] = [32.0, 64.0, 125.0, 250.0, 500.0, 1000.0, 2000.0, 4000.0, 8000.0, 16000.0];

/// One band of the equalizer: lifts or lowers what is around `hz`.
#[derive(Clone, Copy, Default)]
#[cfg_attr(windows, allow(dead_code))]
pub struct Band {
    pub db: f32,
    c: [f32; 5],
    before: [[f32; 4]; 2],
}

#[cfg_attr(not(target_os = "macos"), allow(dead_code))] // Windows has no equalizer
impl Band {
    pub fn tune(&mut self, db: f32, hz: f32, rate: f32) {
        self.db = db;
        let (a, w) = (10f32.powf(db / 40.0), std::f32::consts::TAU * hz.min(rate * 0.45) / rate);
        let alpha = w.sin() / 2.0 / 1.1;
        let a0 = 1.0 + alpha / a;
        self.c = [(1.0 + alpha * a) / a0, -2.0 * w.cos() / a0, (1.0 - alpha * a) / a0, -2.0 * w.cos() / a0, (1.0 - alpha / a) / a0];
    }

    pub fn pass(&mut self, side: usize, x: f32) -> f32 {
        let ([b0, b1, b2, a1, a2], [x1, x2, y1, y2]) = (self.c, self.before[side]);
        let y = b0 * x + b1 * x1 + b2 * x2 - a1 * y1 - a2 * y2;
        self.before[side] = [x, x1, y, y1];
        y
    }
}

/// What the person wants to hear.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Wish {
    /// 0 to 1.5, by program; those that are missing are as loud as they are
    pub volumes: BTreeMap<String, f32>,
    pub eq: [f32; BANDS.len()],
    /// the program whose voice makes the others quieter, and how much of them is left
    pub voice: Option<(String, f32)>,
    /// somebody looks at the levels or listens
    pub watch: bool,
    /// the sound is on a device instead of here
    pub elsewhere: bool,
}

/// How loud the sound is from low to high, 0 to 1 for each of `out`, worked out from 2048 moments.
pub fn spectrum(samples: &[f32], rate: f32, count: usize) -> Vec<f32> {
    const N: usize = 2048;
    let mut re: Vec<f32> = (0..N).map(|i| samples.get(i).copied().unwrap_or(0.0) * (0.5 - 0.5 * (std::f32::consts::TAU * i as f32 / N as f32).cos())).collect();
    let mut im = vec![0f32; N];
    for i in 0..N {
        let j = i.reverse_bits() >> (usize::BITS - N.trailing_zeros());
        if i < j {
            re.swap(i, j);
        }
    }
    let mut size = 2;
    while size <= N {
        let turn = -std::f32::consts::TAU / size as f32;
        for start in (0..N).step_by(size) {
            for k in 0..size / 2 {
                let (sin, cos) = (turn * k as f32).sin_cos();
                let (a, b) = (start + k, start + k + size / 2);
                let (x, y) = (re[b] * cos - im[b] * sin, re[b] * sin + im[b] * cos);
                (re[b], im[b]) = (re[a] - x, im[a] - y);
                (re[a], im[a]) = (re[a] + x, im[a] + y);
            }
        }
        size *= 2;
    }
    let bin = |hz: f32| hz * N as f32 / rate;
    let edge = |i: usize| 40.0 * (16000f32 / 40.0).powf(i as f32 / count as f32);
    (0..count)
        .map(|i| {
            let (from, to) = (bin(edge(i)).floor().max(1.0) as usize, bin(edge(i + 1)).ceil() as usize);
            let most = (from..to.max(from + 1).min(N / 2)).map(|b| re[b].hypot(im[b])).fold(0f32, f32::max) * 4.0 / N as f32;
            // high sounds are quieter in music, so they count for more
            ((20.0 * most.max(1e-6).log10() + 62.0 + 14.0 * i as f32 / count as f32) / 62.0).clamp(0.0, 1.0)
        })
        .collect()
}

// ---- the picture of a screen
pub struct Piece {
    pub n: u64,
    /// a whole picture; the others only say what changed
    pub whole: bool,
    /// such as "avc1.640028", only with a whole one
    pub codec: String,
    pub data: Vec<u8>,
}

pub type Hear = Box<dyn Fn(Result<Piece, String>) + Send + Sync>;

/// How a device wants the picture.
#[derive(Clone, Debug, PartialEq)]
pub struct Take {
    /// pixels, at most
    pub wide: u32,
    /// pictures a second, at most
    pub pace: u32,
    /// how much may be sent for each pixel: 1 is usual
    pub fine: f64,
    pub pointer: bool,
}

impl Take {
    /// Bits a second for a picture of this size.
    pub fn bits(&self, size: (u32, u32), most: f64) -> u32 {
        (f64::from(size.0) * f64::from(size.1) * f64::from(self.pace) * 0.09 * self.fine).clamp(1e6, most) as u32
    }
}

/// One more screen for the laptop, which only a device shows.
#[derive(Clone, Debug, PartialEq)]
pub struct Room {
    /// what the device calls itself, so that people find it among their screens
    pub name: String,
    /// the same for this device every time, so that the laptop knows it again
    pub number: u32,
    /// the device's own pixels
    pub size: (u32, u32),
    /// pixels for each point: more makes words and buttons larger
    pub scale: f64,
    /// "right", "left", "above" or "below" the first screen, or empty for wherever the person put it
    pub side: String,
}

#[cfg_attr(not(target_os = "macos"), allow(dead_code))] // the others place it, or have none
impl Room {
    pub fn points(&self) -> (u32, u32) {
        let part = |v: u32| ((f64::from(v) / self.scale.clamp(1.0, 4.0)) as u32).clamp(320, 3840) & !1;
        (part(self.size.0), part(self.size.1))
    }

    /// Where its top left corner belongs, beside the middle of the first screen.
    pub fn corner(&self, first: (f64, f64), own: (f64, f64)) -> Option<(f64, f64)> {
        let middle = |a: f64, b: f64| ((a - b) / 2.0).round();
        Some(match self.side.as_str() {
            "right" => (first.0, middle(first.1, own.1)),
            "left" => (-own.0, middle(first.1, own.1)),
            "above" => (middle(first.0, own.0), -own.1),
            "below" => (middle(first.0, own.0), first.1),
            _ => return None,
        })
    }
}

/// Encoders want even numbers, and more pixels than the display has help nobody.
pub fn fit(full: (u32, u32), wide: u32) -> (u32, u32) {
    let wide = wide.clamp(320, 3840).min(full.0.max(2));
    (wide & !1, ((u64::from(full.1) * u64::from(wide) / u64::from(full.0.max(1))) as u32).max(2) & !1)
}

/// The colours of a picture the way encoders want them: how light each pixel is, then the colour of every four (BT.709).
#[cfg(any(test, windows))]
pub fn nv12(bgra: &[u8], size: (u32, u32), to: &mut Vec<u8>) {
    let (wide, high) = (size.0 as usize, size.1 as usize);
    let of = |at: usize| [i32::from(bgra[at + 2]), i32::from(bgra[at + 1]), i32::from(bgra[at])];
    to.clear();
    to.reserve(wide * high * 3 / 2);
    to.extend(bgra[..wide * high * 4].chunks_exact(4).map(|p| (((47 * i32::from(p[2]) + 157 * i32::from(p[1]) + 16 * i32::from(p[0]) + 128) >> 8) + 16) as u8));
    for y in (0..high).step_by(2) {
        for x in (0..wide).step_by(2) {
            let at = (y * wide + x) * 4;
            let four = [of(at), of(at + 4), of(at + wide * 4), of(at + wide * 4 + 4)];
            let [r, g, b] = [0, 1, 2].map(|n| four.iter().map(|p| p[n]).sum::<i32>());
            to.extend([(((-26 * r - 87 * g + 112 * b + 512) >> 10) + 128).clamp(0, 255) as u8, (((112 * r - 102 * g - 10 * b + 512) >> 10) + 128).clamp(0, 255) as u8]);
        }
    }
}

/// Whether it is a whole picture, and what a player has to know about it.
pub fn about(data: &[u8]) -> (bool, String) {
    let (mut whole, mut codec) = (false, String::new());
    for at in (0..data.len().saturating_sub(7)).filter(|at| data[*at..].starts_with(&[0, 0, 1])) {
        match data[at + 3] & 31 {
            7 => codec = format!("avc1.{:02x}{:02x}{:02x}", data[at + 4], data[at + 5], data[at + 6]),
            5 => { whole = true; break }
            1 => break,
            _ => {}
        }
    }
    (whole, codec)
}

/// Makes a file say just this, or takes it away. One that is right already stays untouched: macOS tells the person about every new one.
#[cfg(any(test, not(windows)))] // Windows has its registry for this
pub fn keep_file(file: &std::path::Path, words: Option<&str>) -> std::io::Result<()> {
    match words {
        Some(words) if std::fs::read_to_string(file).is_ok_and(|now| now == words) => Ok(()),
        Some(words) => {
            file.parent().map_or(Ok(()), std::fs::create_dir_all)?;
            std::fs::write(file, words)
        }
        None => std::fs::remove_file(file).or_else(|e| if e.kind() == std::io::ErrorKind::NotFound { Ok(()) } else { Err(e) }),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const RATE: f32 = 48000.0;

    #[test]
    fn colours_become_what_encoders_want() {
        let mut to = vec![];
        for (bgr, want) in [([0, 0, 0], [16, 128, 128]), ([255, 255, 255], [235, 128, 128]), ([0, 0, 255], [63, 102, 240]), ([255, 0, 0], [32, 240, 118])] {
            nv12(&[bgr[0], bgr[1], bgr[2], 0].repeat(8), (4, 2), &mut to);
            assert_eq!(to.len(), 12);
            for (got, want) in [(to[7], want[0]), (to[10], want[1]), (to[11], want[2])] { assert!(got.abs_diff(want) <= 1, "{bgr:?} {to:?}") }
        }
    }

    #[test]
    fn one_more_screen_stands_where_it_was_put() {
        let of = |scale, side: &str| Room { name: "Pad".into(), number: 1, size: (2880, 1800), scale, side: side.into() };
        assert_eq!((of(2.0, "").points(), of(3.3, "").points(), of(0.0, "").points()), ((1440, 900), (872, 544), (2880, 1800)));
        let at = |side: &str| of(2.0, side).corner((1512.0, 982.0), (1440.0, 900.0));
        assert_eq!([at("right"), at("left"), at("above"), at("below"), at("")], [Some((1512.0, 41.0)), Some((-1440.0, 41.0)), Some((36.0, -900.0)), Some((36.0, 982.0)), None]);
        let way = Take { wide: 1280, pace: 30, fine: 1.0, pointer: true };
        assert_eq!([way.bits((1280, 800), 4e7), way.bits((100, 100), 4e7), way.bits((3840, 2400), 2e7)], [2_764_800, 1_000_000, 20_000_000]);
    }

    #[test]
    fn every_place_is_on_the_screen() {
        for place in ["full", "left", "right third", "left two thirds", "right two thirds", "centre", "bottom right"] {
            let [x, y, w, h] = spot(place).unwrap();
            assert!(x >= 0.0 && y >= 0.0 && x + w <= 1.0001 && y + h <= 1.0001, "{place}");
        }
    }

    #[test]
    fn headphones_and_speakers_get_their_own_picture() {
        for (name, how, built_in, icon) in [("Mira's Buds3 Pro", "Bluetooth", false, "earbuds"), ("AirPods Max", "Bluetooth", false, "headphones"), ("Bose QC", "Bluetooth", false, "headphones"), ("JBL Boombox", "Bluetooth", false, "speaker"), ("External Headphones", "Cable", true, "headphones"), ("MacBook Pro Speakers", "", true, "laptop"), ("USB Headset", "USB", false, "headphones"), ("Living room", "AirPlay", false, "cast")] {
            assert_eq!(looks(name, how, built_in), icon, "{name}");
        }
    }

    #[test]
    fn a_tone_shows_up_where_it_belongs() {
        let tone = |hz: f32| (0..2048).map(|n| (std::f32::consts::TAU * hz * n as f32 / RATE).sin() * 0.5).collect::<Vec<_>>();
        let top = |all: Vec<f32>| all.iter().enumerate().max_by(|a, b| a.1.total_cmp(b.1)).unwrap().0;
        let (low, mid, high) = (top(spectrum(&tone(80.0), RATE, 24)), top(spectrum(&tone(800.0), RATE, 24)), top(spectrum(&tone(9000.0), RATE, 24)));
        assert!(low < 5 && (10..14).contains(&mid) && high > 19, "{low} {mid} {high}");
        assert!(spectrum(&[0.0; 2048], RATE, 24).iter().all(|v| *v == 0.0));
    }

    #[test]
    fn encoders_get_even_numbers() {
        assert_eq!([fit((3024, 1964), 1601), fit((1000, 700), 5000), fit((0, 0), 900)], [(1600, 1038), (1000, 700), (2, 2)]);
    }

    #[test]
    fn keys_have_the_places_of_pc_keyboards() {
        assert_eq!(combo("cmd+shift+KeyS"), Some((vec![29, 42], 31)));
        assert_eq!(combo("ctrl+cmd+win+ArrowLeft"), Some((vec![29, 125], 105)));
        assert_eq!([key_code("Digit0"), key_code("F1"), key_code("F12"), key_code("F20"), key_code("Numpad9"), key_code("KeyZ")], [Some(11), Some(59), Some(88), Some(190), Some(73), Some(44)]);
        for wrong in ["", "cmd", "hyper+KeyA", "Keya", "KeyAB", "F0", "F21", "cmd+", "Digit12"] {
            assert_eq!(combo(wrong), None, "{wrong}");
        }
        let firefox = App { id: "firefox.desktop".into(), name: "Firefox".into(), pid: 0 };
        assert!(means("firefox.desktop", &firefox) && means("/Applications/Firefox.app", &firefox) && !means("", &firefox) && !means("Fire", &firefox));
        assert_eq!([bare_name("/Applications/Firefox.app"), bare_name("/usr/share/applications/gimp.desktop"), bare_name("Zoom")], ["Firefox", "gimp", "Zoom"]);
    }

    #[test]
    fn a_file_is_written_once_and_taken_away_again() {
        let file = std::env::temp_dir().join(format!("lapcontrols-login-{}/deep/it", std::process::id()));
        let when = || std::fs::metadata(&file).unwrap().modified().unwrap();
        keep_file(&file, Some("one")).unwrap();
        let first = when();
        std::thread::sleep(std::time::Duration::from_millis(20));
        keep_file(&file, Some("one")).unwrap();
        assert_eq!(when(), first, "the same words are not written again");
        keep_file(&file, Some("two")).unwrap();
        assert_eq!(std::fs::read_to_string(&file).unwrap(), "two");
        keep_file(&file, None).unwrap();
        keep_file(&file, None).unwrap();
        assert!(!file.exists());
        std::fs::remove_dir_all(file.parent().unwrap().parent().unwrap()).unwrap();
    }
}
