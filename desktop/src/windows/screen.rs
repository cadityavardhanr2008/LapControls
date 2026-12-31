//! The laptop's screen on a device, as H.264. Windows takes the picture, and its own encoder packs it.
//! shortcut: the processor scales and packs the pictures, which costs a slow laptop a lot; use Desktop Duplication and the graphics chip once they can be tried on real ones
use super::{Hear, Piece, Rect, Room, Take, about, com, fit, nv12};
use std::ffi::c_void;
use std::mem::ManuallyDrop;
use std::sync::{Arc, Condvar, Mutex, MutexGuard};
use std::time::{Duration, Instant};
use windows::Win32::Foundation::{LPARAM, RECT};
use windows::Win32::Graphics::Gdi::*;
use windows::Win32::Media::MediaFoundation::*;
use windows::Win32::System::Com::{CLSCTX_INPROC_SERVER, CoCreateInstance};
use windows::Win32::System::Variant::VARIANT;
use windows::Win32::UI::WindowsAndMessaging::{CURSOR_SHOWING, CURSORINFO, DI_NORMAL, DrawIconEx, GetCursorInfo, GetIconInfo, GetSystemMetrics, ICONINFO, MONITORINFOF_PRIMARY, SM_CXCURSOR, SM_CYCURSOR};
use windows::core::{BOOL, GUID, Interface};

/// So many pictures may be on their way. A device that is slower gets fewer of them.
const AHEAD: u64 = 3;
/// A device that says nothing for this long gets a whole picture, in case a piece was lost.
const LOST: Duration = Duration::from_secs(3);

pub struct Display {
    pub name: String,
    /// measured from the top left of the first display
    pub place: Rect,
    /// pixels
    pub size: (u32, u32),
}

/// The first is the main one.
pub fn displays() -> Vec<Display> {
    unsafe extern "system" fn one(screen: HMONITOR, _: HDC, _: *mut RECT, all: LPARAM) -> BOOL {
        let mut about = MONITORINFO { cbSize: size_of::<MONITORINFO>() as u32, ..Default::default() };
        // SAFETY: the list below outlives this
        unsafe {
            if GetMonitorInfoW(screen, &mut about).as_bool() {
                (*(all.0 as *mut Vec<(bool, RECT)>)).push((about.dwFlags & MONITORINFOF_PRIMARY == 0, about.rcMonitor));
            }
        }
        true.into()
    }
    let mut all: Vec<(bool, RECT)> = vec![];
    // SAFETY: Windows calls `one` for every screen, before this returns
    unsafe { _ = EnumDisplayMonitors(None, None, Some(one), LPARAM(&raw mut all as isize)) };
    all.sort_by_key(|(other, _)| *other);
    let of = |(n, (_, r)): (usize, (bool, RECT))| {
        let size = ((r.right - r.left).max(2) as u32, (r.bottom - r.top).max(2) as u32);
        Display { name: format!("Screen {}", n + 1), place: Rect::new(r.left.into(), r.top.into(), size.0.into(), size.1.into()), size }
    };
    all.into_iter().enumerate().map(of).collect()
}

/// The one with that name, or the first.
pub fn display(name: &str) -> Option<Display> {
    let mut all = displays();
    let at = all.iter().position(|d| d.name == name).unwrap_or(0);
    (!all.is_empty()).then(|| all.swap_remove(at))
}

pub fn may_see() -> bool {
    true
}

pub fn ask_to_see() {}

/// Windows adds a screen only for a driver, and that needs a signature from Microsoft. So there is never one of these.
pub struct Extra(std::convert::Infallible);

impl Extra {
    pub fn new(_: &Room) -> Result<Self, String> {
        Err("Windows can’t add a screen by itself. Install a virtual display driver, then choose that screen here under “Which screen”".into())
    }

    pub fn change(&mut self, _: &Room) -> Result<(), String> {
        match self.0 {}
    }

    pub fn display(&mut self) -> Result<Option<Display>, String> {
        match self.0 {}
    }
}

struct State {
    sent: u64,
    seen: u64,
    heard: Instant,
    over: bool,
    /// the next picture has to be a whole one
    whole: bool,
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

    /// The next piece is a whole picture: for a device that begins, or lost its way.
    pub fn again(&self) {
        let mut s = self.state();
        (s.seen, s.heard, s.whole) = (s.sent, Instant::now(), true);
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
        let film = Arc::new(Film { state: Mutex::new(State { sent: 0, seen: 0, heard: Instant::now(), over: false, whole: true }), turn: Condvar::new() });
        let (place, size, way, film_) = (display.place, fit(display.size, way.wide), way.clone(), film.clone());
        std::thread::spawn(move || {
            com();
            if let Err(why) = film_.go(place, size, &way, &hear) {
                hear(Err(format!("Your laptop can’t show its screen right now: {why}")));
            }
        });
        Ok(Self { film })
    }
}

impl Drop for Show {
    fn drop(&mut self) {
        self.film.state().over = true;
        self.film.turn.notify_all();
    }
}

impl Film {
    fn go(&self, place: Rect, size: (u32, u32), way: &Take, hear: &Hear) -> Result<(), String> {
        if !super::has(windows::core::w!("mfplat.dll")) {
            return Err("This Windows came without its media parts. Add the Media Feature Pack in its settings, under Optional features".into());
        }
        let maker = Maker::new(size, way).map_err(|e| e.message())?;
        let mut taker = Taker::new(place, size, way.pointer).ok_or("Windows gave no picture")?;
        let (each, began) = (Duration::from_secs(1) / way.pace.max(1), Instant::now());
        let (mut old, mut flat, mut last) = (vec![], vec![], Instant::now());
        loop {
            std::thread::sleep(each.saturating_sub(last.elapsed()));
            last = Instant::now();
            let whole = {
                let mut s = self.state();
                while s.sent - s.seen >= AHEAD && s.heard.elapsed() < LOST && !s.over && !s.whole {
                    s = self.turn.wait_timeout(s, Duration::from_millis(500)).unwrap_or_else(|broken| broken.into_inner()).0;
                }
                if s.over { return Ok(()) }
                s.whole
            };
            // while Windows is locked, or asks for an administrator, it shows its screen to nobody
            let Some(now) = taker.take() else {
                std::thread::sleep(Duration::from_millis(300));
                continue;
            };
            if now == old && !whole {
                continue;
            }
            old.clear();
            old.extend_from_slice(now);
            nv12(now, size, &mut flat);
            self.state().whole = false;
            for data in maker.pack(&flat, began.elapsed(), each, whole).map_err(|e| e.message())? {
                let (whole, codec) = about(&data);
                let n = {
                    let mut s = self.state();
                    s.sent += 1;
                    s.sent
                };
                hear(Ok(Piece { n, whole, codec, data }));
            }
        }
    }
}

/// Copies a part of the desktop, as large as the device wants it.
struct Taker {
    place: Rect,
    size: (u32, u32),
    pointer: bool,
    screen: HDC,
    page: HDC,
    picture: HBITMAP,
    before: HGDIOBJ,
    /// four bytes for each pixel, inside `picture`
    bytes: *mut c_void,
}

impl Taker {
    fn new(place: Rect, size: (u32, u32), pointer: bool) -> Option<Self> {
        let head = BITMAPINFOHEADER { biSize: size_of::<BITMAPINFOHEADER>() as u32, biWidth: size.0 as i32, biHeight: -(size.1 as i32), biPlanes: 1, biBitCount: 32, ..Default::default() };
        let mut bytes = std::ptr::null_mut();
        // SAFETY: what Windows makes here is given back below
        unsafe {
            let screen = GetDC(None);
            let page = CreateCompatibleDC(Some(screen));
            let picture = CreateDIBSection(Some(screen), &BITMAPINFO { bmiHeader: head, ..Default::default() }, DIB_RGB_COLORS, &mut bytes, None, 0).unwrap_or_default();
            let before = SelectObject(page, picture.into());
            SetStretchBltMode(page, HALFTONE);
            _ = SetBrushOrgEx(page, 0, 0, None);
            let new = Self { place, size, pointer, screen, page, picture, before, bytes };
            (!bytes.is_null()).then_some(new)
        }
    }

    fn take(&mut self) -> Option<&[u8]> {
        let ((wide, high), from, full) = (self.size, self.place.origin, self.place.size);
        // SAFETY: both pages live as long as this, and the bytes are read only after Windows has written them all
        unsafe {
            StretchBlt(self.page, 0, 0, wide as i32, high as i32, Some(self.screen), from.x as i32, from.y as i32, full.width as i32, full.height as i32, SRCCOPY | CAPTUREBLT).ok().ok()?;
            if self.pointer {
                self.draw_pointer(f64::from(wide) / full.width);
            }
            _ = GdiFlush();
            Some(std::slice::from_raw_parts(self.bytes.cast(), wide as usize * high as usize * 4))
        }
    }

    fn draw_pointer(&self, part: f64) {
        let mut now = CURSORINFO { cbSize: size_of::<CURSORINFO>() as u32, ..Default::default() };
        let mut about = ICONINFO::default();
        // SAFETY: the two pictures that come with it are given back
        unsafe {
            if GetCursorInfo(&mut now).is_err() || now.flags != CURSOR_SHOWING || GetIconInfo(now.hCursor.into(), &mut about).is_err() {
                return;
            }
            _ = DeleteObject(about.hbmMask.into());
            _ = DeleteObject(about.hbmColor.into());
            let at = |v: i32, hot: u32, from: f64| ((f64::from(v) - f64::from(hot) - from) * part) as i32;
            let long = |v| (f64::from(GetSystemMetrics(v)) * part).max(8.0) as i32;
            _ = DrawIconEx(self.page, at(now.ptScreenPos.x, about.xHotspot, self.place.origin.x), at(now.ptScreenPos.y, about.yHotspot, self.place.origin.y), now.hCursor.into(), long(SM_CXCURSOR), long(SM_CYCURSOR), 0, None, DI_NORMAL);
        }
    }
}

impl Drop for Taker {
    fn drop(&mut self) {
        // SAFETY: gives back what `new` got, and nothing uses it any more
        unsafe {
            SelectObject(self.page, self.before);
            _ = DeleteObject(self.picture.into());
            _ = DeleteDC(self.page);
            ReleaseDC(None, self.screen);
        }
    }
}

/// Windows' own H.264 encoder.
struct Maker {
    on: IMFTransform,
    knobs: ICodecAPI,
    /// how large a packed picture can get
    room: u32,
}

impl Maker {
    fn new(size: (u32, u32), way: &Take) -> windows::core::Result<Self> {
        let two = |a: u32, b: u32| u64::from(a) << 32 | u64::from(b);
        let kind = |of: &GUID| -> windows::core::Result<IMFMediaType> {
            // SAFETY: Windows makes the object, and only plain numbers go into it
            unsafe {
                let t = MFCreateMediaType()?;
                t.SetGUID(&MF_MT_MAJOR_TYPE, &MFMediaType_Video)?;
                t.SetGUID(&MF_MT_SUBTYPE, of)?;
                t.SetUINT64(&MF_MT_FRAME_SIZE, two(size.0, size.1))?;
                t.SetUINT64(&MF_MT_FRAME_RATE, two(way.pace, 1))?;
                t.SetUINT64(&MF_MT_PIXEL_ASPECT_RATIO, two(1, 1))?;
                t.SetUINT32(&MF_MT_INTERLACE_MODE, MFVideoInterlace_Progressive.0 as u32)?;
                t.SetUINT32(&MF_MT_YUV_MATRIX, MFVideoTransferMatrix_BT709.0 as u32)?;
                t.SetUINT32(&MF_MT_VIDEO_NOMINAL_RANGE, MFNominalRange_16_235.0 as u32)?;
                Ok(t)
            }
        };
        // SAFETY: the objects count for themselves who uses them
        unsafe {
            MFStartup(MF_VERSION, MFSTARTUP_LITE)?;
            let on: IMFTransform = CoCreateInstance(&CLSID_MSH264EncoderMFT, None, CLSCTX_INPROC_SERVER)?;
            let knobs: ICodecAPI = on.cast()?;
            knobs.SetValue(&CODECAPI_AVLowLatencyMode, &VARIANT::from(true))?; // or it would keep the last pictures back
            let _ = knobs.SetValue(&CODECAPI_AVEncMPVGOPSize, &VARIANT::from(way.pace * 60));
            let packed = kind(&MFVideoFormat_H264)?;
            packed.SetUINT32(&MF_MT_AVG_BITRATE, way.bits(size, 3e7))?;
            packed.SetUINT32(&MF_MT_MPEG2_PROFILE, eAVEncH264VProfile_Main.0 as u32)?;
            on.SetOutputType(0, &packed, 0)?;
            on.SetInputType(0, &kind(&MFVideoFormat_NV12)?, 0)?;
            on.ProcessMessage(MFT_MESSAGE_NOTIFY_BEGIN_STREAMING, 0)?;
            on.ProcessMessage(MFT_MESSAGE_NOTIFY_START_OF_STREAM, 0)?;
            let room = on.GetOutputStreamInfo(0)?.cbSize.max(size.0 * size.1 * 3 / 2);
            Ok(Self { on, knobs, room })
        }
    }

    fn pack(&self, flat: &[u8], at: Duration, long: Duration, whole: bool) -> windows::core::Result<Vec<Vec<u8>>> {
        let ticks = |d: Duration| (d.as_nanos() / 100) as i64;
        let mut all = vec![];
        // SAFETY: each buffer is as large as Windows is told, and is only touched between Lock and Unlock
        unsafe {
            if whole {
                self.knobs.SetValue(&CODECAPI_AVEncVideoForceKeyFrame, &VARIANT::from(1u32))?;
            }
            let (page, sample, mut to) = (MFCreateMemoryBuffer(flat.len() as u32)?, MFCreateSample()?, std::ptr::null_mut());
            page.Lock(&mut to, None, None)?;
            std::ptr::copy_nonoverlapping(flat.as_ptr(), to, flat.len());
            page.Unlock()?;
            page.SetCurrentLength(flat.len() as u32)?;
            sample.AddBuffer(&page)?;
            sample.SetSampleTime(ticks(at))?;
            sample.SetSampleDuration(ticks(long))?;
            self.on.ProcessInput(0, &sample, 0)?;
            loop {
                let out = MFCreateSample()?;
                out.AddBuffer(&MFCreateMemoryBuffer(self.room)?)?;
                let mut one = [MFT_OUTPUT_DATA_BUFFER { pSample: ManuallyDrop::new(Some(out)), ..Default::default() }];
                let done = self.on.ProcessOutput(0, &mut one, &mut 0);
                let [MFT_OUTPUT_DATA_BUFFER { pSample, pEvents, .. }] = one;
                drop(ManuallyDrop::into_inner(pEvents));
                let out = ManuallyDrop::into_inner(pSample);
                match done {
                    Err(e) if e.code() == MF_E_TRANSFORM_NEED_MORE_INPUT => return Ok(all),
                    Err(e) => return Err(e),
                    Ok(()) => {}
                }
                let Some(page) = out.and_then(|o| o.ConvertToContiguousBuffer().ok()) else { continue };
                let (mut from, mut length) = (std::ptr::null_mut(), 0);
                page.Lock(&mut from, None, Some(&mut length))?;
                let data = std::slice::from_raw_parts(from, length as usize).to_vec();
                page.Unlock()?;
                all.push(self.begun(data));
            }
        }
    }

    /// A whole picture carries what a player has to know about it. Not every version of Windows puts it there by itself.
    fn begun(&self, data: Vec<u8>) -> Vec<u8> {
        if !matches!(about(&data), (true, codec) if codec.is_empty()) {
            return data;
        }
        // SAFETY: the bytes are copied by Windows into a list as long as it says
        let head = unsafe {
            self.on.GetOutputCurrentType(0).and_then(|t| {
                let mut head = vec![0; t.GetBlobSize(&MF_MT_MPEG_SEQUENCE_HEADER)? as usize];
                t.GetBlob(&MF_MT_MPEG_SEQUENCE_HEADER, &mut head, None).map(|()| head)
            })
        };
        [head.unwrap_or_default(), data].concat()
    }
}
