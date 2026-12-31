//! A live picture of a display. macOS hands over what changed, the chip's own encoder makes H.264 of it, and whoever asked gets the pieces.
use super::control::hidden;
use crate::common::{Hear, Piece, Room, Take, fit};
use crate::later::run;
use block2::{DynBlock, RcBlock};
use objc2::rc::{Allocated, Retained};
use objc2::runtime::{AnyClass, AnyObject, NSObject};
use objc2::{AnyThread, DefinedClass, MainThreadMarker, define_class, msg_send};
use objc2_app_kit::NSScreen;
use objc2_core_foundation::{CFBoolean, CFDictionary, CFNumber, CFString, CFType, CGPoint, CGRect, CGSize};
use objc2_core_graphics::{CGDisplayBounds, CGDisplayCopyAllDisplayModes, CGDisplayMode, kCGDisplayShowDuplicateLowResolutionModes, CGMainDisplayID, CGPreflightScreenCaptureAccess, CGRequestScreenCaptureAccess};
use objc2_foundation::{NSArray, NSError, NSNumber, NSString, ns_string};
use std::ffi::c_void;
use std::ptr::{null, null_mut};
use std::sync::{Arc, Mutex, MutexGuard, Once};
use std::time::{Duration, Instant};

/// So many pictures may be on their way. A device that is slower gets fewer of them, never old ones.
const AHEAD: u64 = 3;
/// A device that says nothing for this long gets a whole picture, in case a piece was lost.
const LOST: Duration = Duration::from_secs(3);

// ---- displays
pub struct Display {
    id: u32,
    pub name: String,
    /// in points, measured from the top left of the first display
    pub place: CGRect,
    /// pixels
    pub size: (u32, u32),
}

pub fn displays() -> Vec<Display> {
    // SAFETY: only reads the list of screens, which AppKit keeps ready for every thread
    let screens = NSScreen::screens(unsafe { MainThreadMarker::new_unchecked() });
    let Some(tall) = screens.iter().next().map(|s| s.frame().size.height) else { return vec![] };
    let about = |s: Retained<NSScreen>| {
        let (r, scale) = (s.frame(), s.backingScaleFactor());
        // SAFETY: Apple's names and types; the number is there for every screen
        let id = unsafe {
            let facts: Retained<AnyObject> = msg_send![&s, deviceDescription];
            let id: Option<Retained<NSNumber>> = msg_send![&facts, objectForKey: ns_string!("NSScreenNumber")];
            id.map_or_else(CGMainDisplayID, |n| n.as_u32())
        };
        let place = CGRect::new(CGPoint::new(r.origin.x, tall - r.origin.y - r.size.height), r.size);
        Display { id, name: s.localizedName().to_string(), place, size: ((r.size.width * scale) as u32, (r.size.height * scale) as u32) }
    };
    screens.iter().map(about).collect()
}

/// The one with that name, or the first.
pub fn display(name: &str) -> Option<Display> {
    let mut all = displays();
    let at = all.iter().position(|d| d.name == name).unwrap_or(0);
    (!all.is_empty()).then(|| all.swap_remove(at))
}

// ---- one more screen
/// A screen that only a device shows. macOS makes such ones for other laptops and tablets of Apple's; how to ask for one isn't in its documents, so everything is looked for before it is used.
pub struct Extra {
    it: Retained<AnyObject>,
    id: u32,
    room: Room,
    since: Instant,
    /// whether it stands where it belongs
    put: bool,
    /// the main screen before this one came, and its size
    first: u32,
    was: (f64, f64),
}
// SAFETY: nothing of it is used but its number, and to change or let go of it one holder is enough
unsafe impl Send for Extra {}

#[link(name = "CoreGraphics", kind = "framework")]
unsafe extern "C" {
    fn CGBeginDisplayConfiguration(plan: *mut Ref) -> i32;
    fn CGConfigureDisplayOrigin(plan: Ref, display: u32, x: i32, y: i32) -> i32;
    fn CGConfigureDisplayWithDisplayMode(plan: Ref, display: u32, mode: *const CGDisplayMode, options: Ref) -> i32;
    fn CGConfigureDisplayMirrorOfDisplay(plan: Ref, display: u32, of: u32) -> i32;
    fn CGCompleteDisplayConfiguration(plan: Ref, how: u32) -> i32;
    fn CGDisplayMirrorsDisplay(display: u32) -> u32;
    fn CGGetOnlineDisplayList(most: u32, all: *mut u32, count: *mut u32) -> i32;
}
unsafe extern "C" {
    fn dispatch_get_global_queue(kind: isize, flags: usize) -> *mut NSObject;
}

impl Extra {
    pub fn new(room: &Room) -> Result<Self, String> {
        let first = CGMainDisplayID();
        let was = CGDisplayBounds(first).size;
        let make = || {
            let of = |name| Some(AnyClass::get(name)?);
            let most = room.points().0.max(room.points().1) * 2; // it may be turned
            // SAFETY: names and types as macOS itself lists them for these classes
            unsafe {
                let about: Retained<AnyObject> = msg_send![of(c"CGVirtualDisplayDescriptor")?, new];
                let _: () = msg_send![&about, setQueue: dispatch_get_global_queue(0, 0)];
                let _: () = msg_send![&about, setName: &*NSString::from_str(&room.name)];
                let _: () = msg_send![&about, setMaxPixelsWide: most];
                let _: () = msg_send![&about, setMaxPixelsHigh: most];
                let inch = |v: u32| f64::from(v) / 264.0 * 25.4;
                let _: () = msg_send![&about, setSizeInMillimeters: CGSize::new(inch(room.size.0), inch(room.size.1))];
                let _: () = msg_send![&about, setVendorID: 0x4c61u32];
                let _: () = msg_send![&about, setProductID: 0x7043u32];
                let _: () = msg_send![&about, setSerialNum: room.number];
                let one: Allocated<AnyObject> = msg_send![of(c"CGVirtualDisplay")?, alloc];
                let it: Option<Retained<AnyObject>> = msg_send![one, initWithDescriptor: &*about];
                let it = it?;
                let id: u32 = msg_send![&it, displayID];
                (id != 0).then(|| Self { it, id, room: room.clone(), since: Instant::now(), put: false, first, was: (was.width, was.height) })
            }
        };
        let mut new = super::tidy(make).ok_or("This Mac can’t have one more screen. It needs macOS 11 or later")?;
        new.change(room)?;
        Ok(new)
    }

    pub fn change(&mut self, room: &Room) -> Result<(), String> {
        let (wide, high) = room.points();
        let set = || {
            // SAFETY: as above
            unsafe {
                let mode: Allocated<AnyObject> = msg_send![AnyClass::get(c"CGVirtualDisplayMode")?, alloc];
                let mode: Retained<AnyObject> = msg_send![mode, initWithWidth: wide, height: high, refreshRate: 60.0f64];
                let how: Retained<AnyObject> = msg_send![AnyClass::get(c"CGVirtualDisplaySettings")?, new];
                let _: () = msg_send![&how, setHiDPI: 1u32];
                let _: () = msg_send![&how, setModes: &*NSArray::from_retained_slice(&[mode])];
                let done: bool = msg_send![&self.it, applySettings: &*how];
                done.then_some(())
            }
        };
        super::tidy(set).ok_or("Your Mac didn’t take the extra screen")?;
        (self.since, self.room, self.put) = (Instant::now(), room.clone(), false);
        Ok(())
    }

    /// Nothing while macOS still makes it ready.
    pub fn display(&mut self) -> Result<Option<Display>, String> {
        const SOON: Duration = Duration::from_millis(700);
        if self.since.elapsed() < SOON {
            return Ok(None);
        }
        if !std::mem::replace(&mut self.put, true) {
            super::tidy(|| self.place());
            self.since = Instant::now();
            return Ok(None);
        }
        let place = CGDisplayBounds(self.id);
        Ok((place.size.width > 0.0).then(|| Display { id: self.id, name: self.room.name.clone(), place, size: (place.size.width as u32 * 2, place.size.height as u32 * 2) }))
    }

    /// macOS shows the same on a new screen as on the first one, and may even make the new one the first. Here they are taken apart.
    fn place(&self) {
        let (wide, high) = self.room.points();
        // SAFETY: the list has room for as many as it says, and a plan that is begun is always completed
        unsafe {
            let (mut all, mut count, mut plan) = ([0u32; 16], 0, null());
            CGGetOnlineDisplayList(16, all.as_mut_ptr(), &mut count);
            if CGBeginDisplayConfiguration(&mut plan) != 0 {
                return;
            }
            for one in &all[..count as usize] {
                if *one == self.id || CGDisplayMirrorsDisplay(*one) == self.id {
                    CGConfigureDisplayMirrorOfDisplay(plan, *one, 0);
                }
            }
            // macOS remembers the size a screen had the last time, which may not be the one that is wanted now
            let both = CFDictionary::<CFString, CFType>::from_slices(&[kCGDisplayShowDuplicateLowResolutionModes], &[CFBoolean::new(true).as_ref()]);
            let modes = CGDisplayCopyAllDisplayModes(self.id, Some(both.as_opaque()));
            for n in 0..modes.as_ref().map_or(0, |m| m.count()) {
                let mode = &*modes.as_ref().unwrap().value_at_index(n).cast::<CGDisplayMode>();
                if (CGDisplayMode::width(Some(mode)), CGDisplayMode::height(Some(mode)), CGDisplayMode::pixel_width(Some(mode))) == (wide as usize, high as usize, wide as usize * 2) {
                    CGConfigureDisplayWithDisplayMode(plan, self.id, mode, null());
                    break;
                }
            }
            CGConfigureDisplayOrigin(plan, self.first, 0, 0);
            let first = CGDisplayBounds(self.first).size;
            let new = CGDisplayMirrorsDisplay(self.first) == self.id || CGMainDisplayID() == self.id;
            let first = if new { self.was } else { (first.width, first.height) };
            let side = if new && self.room.side.is_empty() { Room { side: "right".into(), ..self.room.clone() } } else { self.room.clone() };
            if let Some((x, y)) = side.corner(first, (wide.into(), high.into())) {
                CGConfigureDisplayOrigin(plan, self.id, x as i32, y as i32);
            }
            const THIS_LOGIN: u32 = 1;
            CGCompleteDisplayConfiguration(plan, THIS_LOGIN);
        }
    }
}

// ---- the person's yes
pub fn may_see() -> bool {
    CGPreflightScreenCaptureAccess()
}

/// Shows macOS's question, and the list where the answer is given.
pub fn ask_to_see() {
    if may_see() {
        return;
    }
    static CLEARED: Once = Once::new(); // as for the keys: what an older build was allowed still looks ticked, and stops macOS from asking
    CLEARED.call_once(|| {
        let _ = run("/usr/bin/tccutil", &["reset", "ScreenCapture", "app.lapcontrols"], 5);
    });
    CGRequestScreenCaptureAccess();
    super::open("x-apple.systempreferences:com.apple.preference.security?Privacy_ScreenCapture");
}

// ---- what Apple's libraries are called
#[repr(C)]
#[derive(Clone, Copy)]
struct Time {
    value: i64,
    scale: i32,
    flags: u32,
    epoch: i64,
}
// SAFETY: the layout of CMTime
unsafe impl objc2::Encode for Time {
    const ENCODING: objc2::Encoding = objc2::Encoding::Struct("?", &[objc2::Encoding::LongLong, objc2::Encoding::Int, objc2::Encoding::UInt, objc2::Encoding::LongLong]);
}

type Ref = *const c_void;
type Output = unsafe extern "C" fn(*mut c_void, *mut c_void, i32, u32, Ref);

#[link(name = "CoreFoundation", kind = "framework")]
unsafe extern "C" {
    fn CFRetain(it: Ref) -> Ref;
    fn CFRelease(it: Ref);
}
#[link(name = "CoreMedia", kind = "framework")]
unsafe extern "C" {
    fn CMSampleBufferGetImageBuffer(from: Ref) -> Ref;
    fn CMSampleBufferGetDataBuffer(from: Ref) -> Ref;
    fn CMSampleBufferGetFormatDescription(from: Ref) -> Ref;
    fn CMBlockBufferGetDataLength(from: Ref) -> usize;
    fn CMBlockBufferCopyDataBytes(from: Ref, at: usize, size: usize, to: *mut c_void) -> i32;
    fn CMVideoFormatDescriptionGetH264ParameterSetAtIndex(from: Ref, n: usize, data: *mut *const u8, size: *mut usize, count: *mut usize, head: *mut i32) -> i32;
}
#[link(name = "VideoToolbox", kind = "framework")]
unsafe extern "C" {
    static kVTVideoEncoderSpecification_EnableLowLatencyRateControl: &'static CFString;
    static kVTCompressionPropertyKey_RealTime: &'static CFString;
    static kVTCompressionPropertyKey_AllowFrameReordering: &'static CFString;
    static kVTCompressionPropertyKey_PrioritizeEncodingSpeedOverQuality: &'static CFString;
    static kVTCompressionPropertyKey_AverageBitRate: &'static CFString;
    static kVTCompressionPropertyKey_ExpectedFrameRate: &'static CFString;
    static kVTCompressionPropertyKey_MaxKeyFrameInterval: &'static CFString;
    static kVTEncodeFrameOptionKey_ForceKeyFrame: &'static CFString;
    fn VTCompressionSessionCreate(a: Ref, wide: i32, high: i32, codec: u32, spec: Option<&CFDictionary>, source: Ref, b: Ref, output: Output, to: *const c_void, made: *mut Ref) -> i32;
    fn VTSessionSetProperty(session: Ref, key: &CFString, value: &CFType) -> i32;
    fn VTCompressionSessionEncodeFrame(session: Ref, picture: Ref, at: Time, long: Time, options: Option<&CFDictionary>, n: *mut c_void, info: *mut u32) -> i32;
    fn VTCompressionSessionInvalidate(session: Ref);
}

/// Something of Apple's that is given back when nobody needs it any more.
struct Kept(Ref);
// SAFETY: pictures and encoders may be used from any thread, one at a time
unsafe impl Send for Kept {}
impl Drop for Kept {
    fn drop(&mut self) {
        // SAFETY: held once for as long as this lives
        unsafe { CFRelease(self.0) }
    }
}

// ---- pictures into pieces

/// What encoders write between the parts of a picture is its length; what a decoder looks for is a mark. Both take four bytes. Says whether the picture is whole.
fn mark(data: &mut [u8]) -> bool {
    let (mut at, mut whole) = (0, false);
    while let Some(head) = data.get(at..at + 4).and_then(|h| <[u8; 4]>::try_from(h).ok()) {
        data[at..at + 4].copy_from_slice(&[0, 0, 0, 1]);
        whole |= data.get(at + 4).is_some_and(|b| b & 31 == 5);
        at += 4 + u32::from_be_bytes(head) as usize;
    }
    whole
}


/// Runs on the encoder's own thread. `to` is the listener, `n` the number of the picture.
unsafe extern "C" fn encoded(to: *mut c_void, n: *mut c_void, status: i32, _: u32, sample: Ref) {
    if status != 0 || sample.is_null() {
        return; // left out; the device says nothing about it and gets a whole one
    }
    // SAFETY: the listener outlives the encoder (see Film), and Apple's calls get what they ask for
    unsafe {
        let hear = &*to.cast::<Hear>().cast_const();
        let block = CMSampleBufferGetDataBuffer(sample);
        if block.is_null() {
            return;
        }
        let mut data = vec![0; CMBlockBufferGetDataLength(block)];
        if CMBlockBufferCopyDataBytes(block, 0, data.len(), data.as_mut_ptr().cast()) != 0 {
            return;
        }
        let (whole, mut codec) = (mark(&mut data), String::new());
        if whole {
            let (about, mut head) = (CMSampleBufferGetFormatDescription(sample), vec![]);
            for part in 0..2 {
                let (mut bytes, mut size) = (null(), 0);
                if CMVideoFormatDescriptionGetH264ParameterSetAtIndex(about, part, &mut bytes, &mut size, null_mut(), null_mut()) != 0 {
                    return;
                }
                let bytes = std::slice::from_raw_parts(bytes, size);
                if let ([_, a, b, c, ..], 0) = (bytes, part) {
                    codec = format!("avc1.{a:02x}{b:02x}{c:02x}");
                }
                head.extend_from_slice(&[0, 0, 0, 1]);
                head.extend_from_slice(bytes);
            }
            head.append(&mut data);
            data = head;
        }
        hear(Ok(Piece { n: n as u64, whole, codec, data }));
    }
}

struct Work {
    encoder: Option<Kept>,
    /// the latest picture, and whether it still has to go out
    last: Option<Kept>,
    waiting: bool,
    /// how often a picture that stays is sent again: each time it gets sharper
    settle: u8,
    whole: bool,
    sent: u64,
    seen: u64,
    heard: Instant,
    began: Instant,
}

/// Turns pictures into pieces, as fast as the device takes them.
pub struct Film {
    work: Mutex<Work>,
    hear: Box<Hear>,
}

impl Film {
    fn new(size: (u32, u32), way: &Take, hear: Hear) -> Result<Self, String> {
        let hear = Box::new(hear); // stays at its address while the encoder knows it
        let mut made: Ref = null();
        // SAFETY: every value has the type its name asks for, and the listener lives in the same struct as the encoder
        unsafe {
            let quick = CFDictionary::from_slices(&[kVTVideoEncoderSpecification_EnableLowLatencyRateControl], &[CFBoolean::new(true)]);
            let mut make = |how: Option<&CFDictionary>| VTCompressionSessionCreate(null(), size.0 as i32, size.1 as i32, u32::from_be_bytes(*b"avc1"), how, null(), null(), encoded, (&raw const *hear).cast(), &mut made);
            // older Macs don't have the quick way
            if make(Some(quick.as_opaque())) != 0 && make(None) != 0 {
                return Err("This Mac can’t send its picture".into());
            }
            let number = |n: u32| CFNumber::new_i32(n as i32);
            let bits = way.bits(size, 6e7);
            for (key, value) in [(kVTCompressionPropertyKey_RealTime, true), (kVTCompressionPropertyKey_AllowFrameReordering, false), (kVTCompressionPropertyKey_PrioritizeEncodingSpeedOverQuality, true)] {
                VTSessionSetProperty(made, key, CFBoolean::new(value).as_ref());
            }
            for (key, value) in [(kVTCompressionPropertyKey_AverageBitRate, bits), (kVTCompressionPropertyKey_ExpectedFrameRate, way.pace), (kVTCompressionPropertyKey_MaxKeyFrameInterval, 1 << 20)] {
                VTSessionSetProperty(made, key, number(value).as_ref());
            }
        }
        let now = Instant::now();
        Ok(Self { work: Mutex::new(Work { encoder: Some(Kept(made)), last: None, waiting: false, settle: 0, whole: true, sent: 0, seen: 0, heard: now, began: now }), hear })
    }

    fn work(&self) -> MutexGuard<'_, Work> {
        self.work.lock().unwrap_or_else(|broken| broken.into_inner())
    }

    /// A new picture. It goes out now, or as soon as the device has caught up, unless a newer one comes first.
    fn show(&self, picture: Kept) {
        let mut w = self.work();
        (w.last, w.waiting, w.settle) = (Some(picture), true, 3);
        w.go();
    }

    /// The device has shown picture `n`.
    pub fn seen(&self, n: u64) {
        let mut w = self.work();
        (w.seen, w.heard) = (w.seen.max(n.min(w.sent)), Instant::now());
        w.go();
    }

    /// The next piece is a whole picture: for a device that begins, or lost its way.
    pub fn again(&self) {
        let mut w = self.work();
        (w.whole, w.waiting, w.seen, w.heard) = (true, true, w.sent, Instant::now());
        w.go();
    }

    /// Once a second.
    pub fn nudge(&self) {
        let mut w = self.work();
        if w.sent > w.seen && w.heard.elapsed() > LOST {
            drop(w);
            return self.again();
        }
        if w.settle > 0 && !w.waiting {
            w.settle -= 1;
            w.waiting = true;
            w.go();
        }
    }
}

impl Work {
    fn go(&mut self) {
        let (Some(encoder), Some(last)) = (&self.encoder, &self.last) else { return };
        if !self.waiting || self.sent - self.seen >= AHEAD {
            return;
        }
        if self.sent == self.seen {
            self.heard = Instant::now(); // it had nothing to answer until now
        }
        self.sent += 1;
        let (at, none) = (Time { value: self.began.elapsed().as_micros() as i64, scale: 1_000_000, flags: 1, epoch: 0 }, Time { value: 0, scale: 0, flags: 0, epoch: 0 });
        // SAFETY: encoder and picture are held, and the number is only carried along
        unsafe {
            let whole = self.whole.then(|| CFDictionary::from_slices(&[kVTEncodeFrameOptionKey_ForceKeyFrame], &[CFBoolean::new(true)]));
            VTCompressionSessionEncodeFrame(encoder.0, last.0, at, none, whole.as_ref().map(|d| d.as_opaque()), self.sent as *mut c_void, null_mut());
        }
        (self.waiting, self.whole) = (false, false);
    }
}

impl Drop for Film {
    fn drop(&mut self) {
        if let Some(encoder) = self.work().encoder.take() {
            // SAFETY: waits for the encoder's last call, so that nobody uses the listener afterwards
            unsafe { VTCompressionSessionInvalidate(encoder.0) };
        }
    }
}

// ---- pictures from macOS
define_class!(
    // SAFETY: NSObject asks nothing of those that build on it
    #[unsafe(super(NSObject))]
    #[name = "LapControlsScreenEar"]
    #[ivars = Arc<Film>]
    struct Ear;

    impl Ear {
        #[unsafe(method(stream:didOutputSampleBuffer:ofType:))]
        fn picture(&self, _stream: &AnyObject, sample: *const Opaque, kind: isize) {
            // SAFETY: a sample from macOS; without a picture in it nothing has changed
            unsafe {
                let picture = CMSampleBufferGetImageBuffer(sample.cast());
                if kind == 0 && !picture.is_null() {
                    self.ivars().show(Kept(CFRetain(picture)));
                }
            }
        }

        #[unsafe(method(stream:didStopWithError:))]
        fn stopped(&self, _stream: &AnyObject, _why: &NSError) {
            (self.ivars().hear)(Err("Your Mac stopped sharing its screen".into()));
        }
    }
);

#[repr(C)]
struct Opaque(u8);
// SAFETY: how Objective-C writes a pointer to a CMSampleBuffer
unsafe impl objc2::RefEncode for Opaque {
    const ENCODING_REF: objc2::Encoding = objc2::Encoding::Pointer(&objc2::Encoding::Struct("opaqueCMSampleBuffer", &[]));
}

struct Stream {
    stream: Retained<AnyObject>,
    _ear: Retained<Ear>,
}
// SAFETY: a stream may be started and stopped from any thread
unsafe impl Send for Stream {}

/// The picture of a display, for as long as this lives.
pub struct Show {
    pub film: Arc<Film>,
    /// none until macOS has answered; `Err` once nobody wants it any more
    stream: Arc<Mutex<Result<Option<Stream>, ()>>>,
}

impl Show {
    /// Begins to send what `display` shows. Answers right away: what goes wrong is heard later.
    pub fn new(display: &Display, way: &Take, hear: Hear) -> Result<Self, String> {
        let id = display.id;
        Self::of(display.size, way, hear, move |content| {
            // SAFETY: Apple's names and types
            unsafe {
                let all: Retained<NSArray<AnyObject>> = msg_send![content, displays];
                let one = all.iter().find(|d| { let is: u32 = msg_send![&**d, displayID]; is == id })?;
                let (none, filter): (Retained<NSArray<AnyObject>>, Allocated<AnyObject>) = (NSArray::new(), msg_send![class(c"SCContentFilter")?, alloc]);
                Some(msg_send![filter, initWithDisplay: &*one, excludingWindows: &*none])
            }
        }, false)
    }

    /// `choose` picks what is shown. With `own` macOS offers only this program's windows, and needs no yes for that.
    fn of(full: (u32, u32), way: &Take, hear: Hear, choose: impl Fn(&AnyObject) -> Option<Retained<AnyObject>> + 'static, own: bool) -> Result<Self, String> {
        let contents = class(c"SCShareableContent").ok_or("This needs macOS 12.3 or later")?;
        let (size, way) = (fit(full, way.wide), way.clone());
        let film = Arc::new(Film::new(size, &way, hear)?);
        let show = Self { film: film.clone(), stream: Arc::new(Mutex::new(Ok(None))) };
        let stream = show.stream.clone();
        let ready = RcBlock::new(move |content: *mut AnyObject, _: *mut NSError| {
            // SAFETY: macOS gives something or nothing
            let begun = unsafe { content.as_ref() }.and_then(&choose).ok_or(()).and_then(|filter| begin(&filter, size, &way, &film).ok_or(()));
            let mut place = stream.lock().unwrap_or_else(|broken| broken.into_inner());
            match begun {
                Ok(new) if place.is_ok() => *place = Ok(Some(new)),
                Ok(new) => stop(&new),
                Err(()) => (film.hear)(Err("Your Mac can’t show its screen right now".into())),
            }
        });
        let ready: &DynBlock<dyn Fn(*mut AnyObject, *mut NSError)> = &ready;
        // SAFETY: Apple's names and types
        unsafe {
            if own {
                let _: () = msg_send![contents, getCurrentProcessShareableContentWithCompletionHandler: ready];
            } else {
                let _: () = msg_send![contents, getShareableContentExcludingDesktopWindows: true, onScreenWindowsOnly: true, completionHandler: ready];
            }
        }
        Ok(show)
    }
}

impl Drop for Show {
    fn drop(&mut self) {
        let mut place = self.stream.lock().unwrap_or_else(|broken| broken.into_inner());
        if let Ok(Some(stream)) = std::mem::replace(&mut *place, Err(())) {
            stop(&stream);
        }
    }
}


/// ScreenCaptureKit isn't there on macOS before 12.3, so it is looked for and not linked.
fn class(name: &std::ffi::CStr) -> Option<&'static AnyClass> {
    static LOADED: Once = Once::new();
    // SAFETY: only loads the framework; the name asked for is one of its own
    LOADED.call_once(|| {
        let _: Option<*mut c_void> = unsafe { hidden("/System/Library/Frameworks/ScreenCaptureKit.framework/ScreenCaptureKit", c"OBJC_CLASS_$_SCStream") };
    });
    AnyClass::get(name)
}

fn begin(filter: &AnyObject, size: (u32, u32), way: &Take, film: &Arc<Film>) -> Option<Stream> {
    let ear = Ear::alloc().set_ivars(film.clone());
    // SAFETY: Apple's names and types
    unsafe {
        let ear: Retained<Ear> = msg_send![super(ear), init];
        let how: Retained<AnyObject> = msg_send![class(c"SCStreamConfiguration")?, new];
        let _: () = msg_send![&how, setWidth: size.0 as usize];
        let _: () = msg_send![&how, setHeight: size.1 as usize];
        let _: () = msg_send![&how, setMinimumFrameInterval: Time { value: 1, scale: way.pace as i32, flags: 1, epoch: 0 }];
        let _: () = msg_send![&how, setPixelFormat: u32::from_be_bytes(*b"420v")];
        let _: () = msg_send![&how, setQueueDepth: 6isize];
        let _: () = msg_send![&how, setShowsCursor: way.pointer];
        let made: Allocated<AnyObject> = msg_send![class(c"SCStream")?, alloc];
        let stream: Retained<AnyObject> = msg_send![made, initWithFilter: filter, configuration: &*how, delegate: &*ear];
        let heard: bool = msg_send![&stream, addStreamOutput: &*ear, type: 0isize, sampleHandlerQueue: null_mut::<NSObject>(), error: null_mut::<*mut NSError>()];
        if !heard {
            return None;
        }
        let film = film.clone();
        let started = RcBlock::new(move |why: *mut NSError| {
            if !why.is_null() {
                (film.hear)(Err("Your Mac can’t show its screen right now".into()));
            }
        });
        let started: &DynBlock<dyn Fn(*mut NSError)> = &started;
        let _: () = msg_send![&stream, startCaptureWithCompletionHandler: started];
        Some(Stream { stream, _ear: ear })
    }
}

fn stop(stream: &Stream) {
    // SAFETY: Apple's name; nobody waits for the answer
    unsafe {
        let _: () = msg_send![&stream.stream, stopCaptureWithCompletionHandler: None::<&DynBlock<dyn Fn(*mut NSError)>>];
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::mpsc::channel;

    #[link(name = "CoreVideo", kind = "framework")]
    unsafe extern "C" {
        fn CVPixelBufferCreate(a: Ref, wide: usize, high: usize, format: u32, how: Ref, made: *mut Ref) -> i32;
    }

    fn made_up() -> Kept {
        let mut picture = null();
        // SAFETY: Apple's own call, which fills the pointer
        assert_eq!(unsafe { CVPixelBufferCreate(null(), 640, 400, u32::from_be_bytes(*b"420v"), null(), &mut picture) }, 0);
        Kept(picture)
    }

    /// Run by hand: for two seconds this Mac has one more, empty screen. Nothing is filmed.
    #[test]
    #[ignore = "changes the screens of this Mac for a moment"]
    fn one_more_screen_comes_and_goes() {
        let mut room = Room { name: "LapControls test".into(), number: 7, size: (2880, 1800), scale: 2.0, side: "right".into() };
        let main = CGMainDisplayID();
        let mut extra = Extra::new(&room).unwrap();
        let wait = |e: &mut Extra| (0..60).find_map(|_| { std::thread::sleep(Duration::from_millis(50)); e.display().unwrap() }).unwrap();
        let one = wait(&mut extra);
        assert_eq!((one.place.size.width, one.place.size.height, one.size), (1440.0, 900.0, (2880, 1800)));
        assert!(one.place.origin.x > 0.0, "it stands on the right");
        assert_eq!((CGMainDisplayID(), unsafe { CGDisplayMirrorsDisplay(main) }), (main, 0), "the first screen stays the first, with its own picture");
        (room.size, room.side) = ((1800, 2880), "above".into());
        extra.change(&room).unwrap();
        let turned = wait(&mut extra);
        assert_eq!((turned.place.size.width, turned.place.origin.y < 0.0), (900.0, true));
    }

    #[test]
    fn lengths_become_marks_and_a_whole_picture_is_known() {
        let mut data = vec![0, 0, 0, 2, 0x06, 9, 0, 0, 0, 3, 0x65, 1, 2];
        assert!(mark(&mut data));
        assert_eq!(data, [0, 0, 0, 1, 0x06, 9, 0, 0, 0, 1, 0x65, 1, 2]);
        assert!(!mark(&mut [0, 0, 0, 2, 0x41, 9]));
        assert!(!mark(&mut [255, 255, 255, 255, 0x41])); // a length that lies ends it
    }

    /// The pictures are made up: no test looks at a real display.
    #[test]
    fn a_slow_device_gets_fewer_pictures_and_a_lost_one_a_whole_one() {
        let (say, hear) = channel();
        let film = Film::new((640, 400), &Take { wide: 640, pace: 30, fine: 1.0, pointer: true }, Box::new(move |p| drop(say.send(p)))).unwrap();
        let next = || hear.recv_timeout(Duration::from_secs(5)).unwrap().unwrap();
        for _ in 0..10 {
            film.show(made_up());
        }
        let first = next();
        assert!(first.whole && first.n == 1 && first.codec.starts_with("avc1.") && first.data.starts_with(&[0, 0, 0, 1]) && first.data[4] & 31 == 7, "{} {}", first.n, first.codec);
        let rest = [next(), next()];
        assert!(rest.iter().all(|p| !p.whole), "only the first is whole");
        assert!(hear.recv_timeout(Duration::from_millis(300)).is_err(), "nothing more until the device answers");
        film.seen(3);
        assert_eq!(next().n, 4, "then the latest one, once");
        assert!(hear.recv_timeout(Duration::from_millis(300)).is_err());
        film.again();
        assert!(next().whole);
        film.seen(5);
        film.nudge();
        assert_eq!(next().n, 6, "a picture that stays gets sharper");
    }
}
