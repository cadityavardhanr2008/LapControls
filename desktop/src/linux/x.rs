//! One connection to the X server, which most desktops have and those with Wayland offer to older programs.
use std::ffi::{CStr, CString};
use std::os::raw::{c_int, c_long, c_ulong};
use std::ptr::{null_mut, slice_from_raw_parts};
use std::sync::Mutex;
use std::sync::atomic::{AtomicUsize, Ordering::Relaxed};
use x11_dl::{xlib, xrandr, xss, xtest};

pub struct X {
    pub lib: xlib::Xlib,
    pub test: Option<xtest::Xf86vmode>,
    pub randr: Option<xrandr::Xrandr>,
    pub saver: Option<xss::Xss>,
    pub on: *mut xlib::Display,
    pub root: xlib::Window,
}
// SAFETY: only used by one thread at a time; the lock around it sees to that
unsafe impl Send for X {}

type Handler = unsafe extern "C" fn(*mut xlib::Display, *mut xlib::XErrorEvent) -> c_int;
/// Our connection, and what answered to errors before us.
static OURS: [AtomicUsize; 2] = [AtomicUsize::new(0), AtomicUsize::new(0)];

/// A window may be gone before we ask about it. Without this, X would end the whole program for that.
unsafe extern "C" fn forgive(on: *mut xlib::Display, what: *mut xlib::XErrorEvent) -> c_int {
    let before = OURS[1].load(Relaxed);
    if on as usize == OURS[0].load(Relaxed) || before == 0 {
        return 0;
    }
    // SAFETY: it is what X itself gave us for this
    unsafe { std::mem::transmute::<usize, Handler>(before)(on, what) }
}

/// Does something with the X server, if there is one.
pub fn with<T>(work: impl FnOnce(&X) -> Option<T>) -> Option<T> {
    static X11: Mutex<Option<X>> = Mutex::new(None);
    let mut known = X11.lock().unwrap_or_else(|broken| broken.into_inner());
    if known.is_none() {
        let lib = xlib::Xlib::open().ok()?;
        // SAFETY: no name means the display of this session
        let (on, root) = unsafe {
            (lib.XInitThreads)();
            let on = (lib.XOpenDisplay)(std::ptr::null());
            if on.is_null() {
                return None;
            }
            (on, (lib.XDefaultRootWindow)(on))
        };
        OURS[0].store(on as usize, Relaxed);
        *known = Some(X { lib, test: xtest::Xf86vmode::open().ok(), randr: xrandr::Xrandr::open().ok(), saver: xss::Xss::open().ok(), on, root });
    }
    let x = known.as_ref()?;
    // SAFETY: GTK sets its own again and again, so ours goes in front each time
    unsafe {
        let before = (x.lib.XSetErrorHandler)(Some(forgive)).map_or(0, |f| f as usize);
        if before != forgive as *const () as usize {
            OURS[1].store(before, Relaxed);
        }
        let done = work(x);
        (x.lib.XSync)(x.on, 0);
        done
    }
}

impl X {
    pub fn atom(&self, name: &str) -> c_ulong {
        let name = CString::new(name).unwrap_or_default();
        // SAFETY: the name outlives the call
        unsafe { (self.lib.XInternAtom)(self.on, name.as_ptr(), 0) }
    }

    fn property(&self, of: xlib::Window, name: &str) -> Option<(c_int, Vec<u8>)> {
        let (mut kind, mut format, mut count, mut left, mut data) = (0, 0, 0, 0, null_mut());
        // SAFETY: everything that is filled in outlives the call; what X gives is copied, then given back
        unsafe {
            let status = (self.lib.XGetWindowProperty)(self.on, of, self.atom(name), 0, 1 << 16, 0, xlib::AnyPropertyType as c_ulong, &mut kind, &mut format, &mut count, &mut left, &mut data);
            if status != 0 || data.is_null() {
                return None;
            }
            let size = match format { 32 => size_of::<c_long>(), 16 => 2, _ => 1 };
            let bytes = (*slice_from_raw_parts(data, count as usize * size)).to_vec();
            (self.lib.XFree)(data.cast());
            Some((format, bytes)).filter(|(_, b)| !b.is_empty())
        }
    }

    pub fn numbers(&self, of: xlib::Window, name: &str) -> Vec<c_ulong> {
        let Some((32, bytes)) = self.property(of, name) else { return vec![] };
        bytes.chunks_exact(size_of::<c_ulong>()).filter_map(|b| b.try_into().ok()).map(c_ulong::from_ne_bytes).collect()
    }

    pub fn words(&self, of: xlib::Window, name: &str) -> Vec<String> {
        let bytes = self.property(of, name).filter(|(f, _)| *f == 8).map(|(_, b)| b).unwrap_or_default();
        bytes.split(|b| *b == 0).filter(|w| !w.is_empty()).map(|w| String::from_utf8_lossy(w).into_owned()).collect()
    }

    /// Asks the window manager for something, the way task bars do.
    pub fn tell(&self, window: xlib::Window, what: &str, data: [c_long; 5]) {
        let mut l = xlib::ClientMessageData::new();
        for (n, v) in data.into_iter().enumerate() {
            l.set_long(n, v);
        }
        let mut event = xlib::XEvent { client_message: xlib::XClientMessageEvent { type_: xlib::ClientMessage, serial: 0, send_event: 1, display: self.on, window, message_type: self.atom(what), format: 32, data: l } };
        // SAFETY: the event outlives the call
        unsafe { (self.lib.XSendEvent)(self.on, self.root, 0, xlib::SubstructureRedirectMask | xlib::SubstructureNotifyMask, &mut event) };
    }

    pub fn active(&self) -> Option<xlib::Window> {
        self.numbers(self.root, "_NET_ACTIVE_WINDOW").first().copied().filter(|w| *w != 0)
    }

    pub fn name(&self, atom: c_ulong) -> String {
        // SAFETY: X gives a string that is copied, then given back
        unsafe {
            let name = (self.lib.XGetAtomName)(self.on, atom);
            if name.is_null() {
                return String::new();
            }
            let words = CStr::from_ptr(name).to_string_lossy().into_owned();
            (self.lib.XFree)(name.cast());
            words
        }
    }
}

/// Programs for Wayland are only known to the desktop itself, which tells nobody about them.
pub fn wayland() -> bool {
    std::env::var("XDG_SESSION_TYPE").is_ok_and(|t| t == "wayland") || std::env::var_os("WAYLAND_DISPLAY").is_some()
}
