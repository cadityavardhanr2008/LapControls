//! Brightness, dark mode, leaving, windows, buttons of other programs, internet radio and MIDI.
use super::apps::{all_windows, file_of};
use super::{Point, Rect, com, registry, says, set_registry, spot, until_zero};
use crate::later::run;
use std::ffi::c_void;
use std::sync::Mutex;
use std::sync::atomic::{AtomicBool, Ordering::Relaxed};
use windows::Devices::Enumeration::DeviceInformation;
use windows::Foundation::{TypedEventHandler, Uri};
use windows::Media::Core::MediaSource;
use windows::Media::Playback::{MediaPlaybackState, MediaPlayer};
use windows::Win32::Foundation::{HWND, LPARAM, RECT, WPARAM};
use windows::Win32::Graphics::Dwm::{DWMWA_EXTENDED_FRAME_BOUNDS, DwmGetWindowAttribute};
use windows::Win32::Graphics::Gdi::{EnumDisplayMonitors, GetMonitorInfoW, HDC, HMONITOR, MONITOR_DEFAULTTONEAREST, MONITORINFO, MonitorFromWindow};
use windows::Win32::Media::Audio::{CALLBACK_NULL, HMIDIOUT, MIDIOUTCAPSW, midiOutGetDevCapsW, midiOutGetNumDevs, midiOutOpen, midiOutShortMsg};
use windows::Win32::System::Com::{CLSCTX_ALL, CoCreateInstance, CoSetProxyBlanket, EOAC_NONE, RPC_C_AUTHN_LEVEL_CALL, RPC_C_IMP_LEVEL_IMPERSONATE};
use windows::Win32::System::Power::SetSuspendState;
use windows::Win32::System::Registry::{HKEY_CURRENT_USER, REG_BINARY, REG_DWORD};
use windows::Win32::System::Rpc::{RPC_C_AUTHN_WINNT, RPC_C_AUTHZ_NONE};
use windows::Win32::System::Shutdown::{EWX_LOGOFF, ExitWindowsEx, LockWorkStation, SHTDN_REASON_FLAG_PLANNED};
use windows::Win32::System::Variant::VARIANT;
use windows::Win32::System::Wmi::{IWbemClassObject, IWbemLocator, IWbemServices, WBEM_FLAG_FORWARD_ONLY, WBEM_FLAG_RETURN_IMMEDIATELY, WBEM_INFINITE, WbemLocator};
use windows::Win32::UI::Accessibility::*;
use windows::Win32::UI::WindowsAndMessaging::*;
use windows::core::{BSTR, HSTRING, PCWSTR, w};

// ---- brightness
/// Asks Windows' own inventory, the only place that knows the light of the built-in screen.
fn inventory(question: &str) -> Option<(IWbemServices, IWbemClassObject)> {
    com();
    // SAFETY: Windows makes the objects
    unsafe {
        let door: IWbemLocator = CoCreateInstance(&WbemLocator, None, CLSCTX_ALL).ok()?;
        let on = door.ConnectServer(&BSTR::from(r"root\WMI"), &BSTR::new(), &BSTR::new(), &BSTR::new(), 0, &BSTR::new(), None).ok()?;
        CoSetProxyBlanket(&on, RPC_C_AUTHN_WINNT, RPC_C_AUTHZ_NONE, None, RPC_C_AUTHN_LEVEL_CALL, RPC_C_IMP_LEVEL_IMPERSONATE, None, EOAC_NONE).ok()?;
        let all = on.ExecQuery(&BSTR::from("WQL"), &BSTR::from(question), WBEM_FLAG_FORWARD_ONLY | WBEM_FLAG_RETURN_IMMEDIATELY, None).ok()?;
        let (mut one, mut got) = ([None], 0);
        all.Next(WBEM_INFINITE, &mut one, &mut got).ok().ok()?;
        Some((on, one[0].take()?))
    }
}

fn asked(one: &IWbemClassObject, what: PCWSTR) -> Option<VARIANT> {
    let mut v = VARIANT::default();
    // SAFETY: the value belongs to us
    unsafe { one.Get(what, 0, &mut v, None, None).ok()? };
    Some(v)
}

pub fn brightness() -> Option<u8> {
    let v = asked(&inventory("SELECT CurrentBrightness FROM WmiMonitorBrightness WHERE Active=TRUE")?.1, w!("CurrentBrightness"))?;
    v.to_string().parse().ok()
}

pub fn set_brightness(percent: u8) -> bool {
    let set = || {
        let (on, one) = inventory("SELECT * FROM WmiMonitorBrightnessMethods WHERE Active=TRUE")?;
        let place = BSTR::try_from(&asked(&one, w!("__PATH"))?).ok()?;
        let (mut kind, mut words) = (None, None);
        // SAFETY: Windows makes the objects, and the names are those in Microsoft's documents
        unsafe {
            on.GetObject(&BSTR::from("WmiMonitorBrightnessMethods"), Default::default(), None, Some(&mut kind), None).ok()?;
            kind?.GetMethod(w!("WmiSetBrightness"), 0, &mut words, std::ptr::null_mut()).ok()?;
            let words = words?.SpawnInstance(0).ok()?;
            words.Put(w!("Timeout"), 0, &VARIANT::from(0i32), 0).ok()?;
            words.Put(w!("Brightness"), 0, &VARIANT::from(percent.min(100)), 0).ok()?;
            on.ExecMethod(&place, &BSTR::from("WmiSetBrightness"), Default::default(), None, &words, None, None).ok()
        }
    };
    set().is_some()
}

// ---- dark mode and Night light
const COLOURS: &str = r"Software\Microsoft\Windows\CurrentVersion\Themes\Personalize";

pub fn dark() -> Option<bool> {
    registry(HKEY_CURRENT_USER, COLOURS, "AppsUseLightTheme").map(|v| v == 0)
}

pub fn set_dark(on: bool) -> bool {
    let done = ["AppsUseLightTheme", "SystemUsesLightTheme"].iter().filter(|name| set_registry(COLOURS, name, REG_DWORD, &u32::from(!on).to_le_bytes())).count() == 2;
    // SAFETY: the words live as long as the program
    unsafe { SendMessageTimeoutW(HWND_BROADCAST, WM_SETTINGCHANGE, WPARAM(0), LPARAM(w!("ImmersiveColorSet").as_ptr() as isize), SMTO_ABORTIFHUNG, 200, None) };
    done
}

const NIGHT: &str = r"Software\Microsoft\Windows\CurrentVersion\CloudStore\Store\DefaultAccount\Current\default$windows.data.bluelightreduction.bluelightreductionstate\windows.data.bluelightreduction.bluelightreductionstate";

fn night() -> Option<Vec<u8>> {
    super::registry_bytes(HKEY_CURRENT_USER, &HSTRING::from(NIGHT), &HSTRING::from("Data"), &mut Default::default(), &mut 0)
}

/// Windows has no official way to switch Night light. This is how its own switch writes it down: two more bytes and another length while it is on, and a new time each time.
fn night_as(data: &[u8], on: bool) -> Option<Vec<u8>> {
    let (now, mut new) = (is_warm(data)?, data.to_vec());
    if now == on {
        return Some(new);
    }
    if on {
        new[18] = 0x15;
        new.splice(23..23, [0x10, 0x00]);
    } else {
        new[18] = 0x13;
        new.drain(23..25);
    }
    let time = new[10..15].iter_mut().find(|b| **b != 0xff)?;
    *time += 1;
    Some(new)
}

fn is_warm(data: &[u8]) -> Option<bool> {
    match data.get(18).filter(|_| data.len() >= 26)? { 0x15 => Some(true), 0x13 => Some(false), _ => None }
}

pub fn warm() -> Option<bool> {
    is_warm(&night()?)
}

pub fn set_warm(on: bool) -> bool {
    night().and_then(|d| night_as(&d, on)).is_some_and(|d| set_registry(NIGHT, "Data", REG_BINARY, &d))
}

// ---- leaving
pub fn leave(what: &str) -> Result<(), String> {
    // SAFETY: only leaves a message for the desktop
    let ask = |what: u32, how: isize| unsafe { PostMessageW(Some(HWND_BROADCAST), WM_SYSCOMMAND, WPARAM(what as usize), LPARAM(how)) };
    // SAFETY: plain wishes; Windows still asks programs that have unsaved work
    let done = unsafe {
        match what {
            "lock" => LockWorkStation(),
            "screen" => ask(SC_MONITORPOWER, 2),
            "sleep" => if SetSuspendState(false, false, false) { Ok(()) } else { Err(windows::core::Error::from_thread()) },
            "saver" => PostMessageW(Some(GetDesktopWindow()), WM_SYSCOMMAND, WPARAM(0xf140), LPARAM(0)),
            "restart" => return run("shutdown.exe", &["/r", "/t", "0"], 10).map(drop),
            "off" => return run("shutdown.exe", &["/s", "/t", "0"], 10).map(drop),
            "out" => ExitWindowsEx(EWX_LOGOFF, SHTDN_REASON_FLAG_PLANNED),
            _ => return Err(String::new()),
        }
    };
    done.map_err(|e| e.message().to_string())
}

/// shortcut: Windows keeps its own Do Not Disturb to itself, so this switches the pop-ups of all programs; use the real one once Microsoft opens it
pub fn do_not_disturb() -> Result<(), String> {
    const PLACE: &str = r"Software\Microsoft\Windows\CurrentVersion\PushNotifications";
    let quiet = registry(HKEY_CURRENT_USER, PLACE, "ToastEnabled").is_some_and(|v| v == 0);
    if set_registry(PLACE, "ToastEnabled", REG_DWORD, &u32::from(quiet).to_le_bytes()) { Ok(()) } else { Err("Do Not Disturb didn’t switch".into()) }
}

/// Apple's Shortcuts app has no counterpart here.
pub fn shortcuts() -> Vec<String> {
    vec![]
}

pub fn shortcut(_: &str) -> Result<(), String> {
    Err("Apple’s Shortcuts only work on a Mac. Use a command instead".into())
}

// ---- buttons of other programs
/// Where Windows shows a call that comes in, whoever rings.
pub const BANNERS: &str = "ShellExperienceHost";

/// Finds a button by its words in the windows of a program, and presses it if asked, the way screen readers do. Nothing but buttons is read.
pub fn button(app: &str, words: &[&str], press: bool) -> bool {
    let mine = |w: &HWND| {
        let mut pid = 0;
        // SAFETY: only asks
        unsafe { IsWindowVisible(*w).as_bool() && GetWindowThreadProcessId(*w, Some(&mut pid)) != 0 && super::bare_name(&file_of(pid)).trim_end_matches(".EXE").eq_ignore_ascii_case(app) }
    };
    com();
    all_windows().into_iter().filter(mine).find_map(|w| look(w, words, press)).unwrap_or(false)
}

/// `None` if there is no such button.
fn look(window: HWND, words: &[&str], press: bool) -> Option<bool> {
    // SAFETY: Windows makes the objects; a window that is gone only gives an error
    unsafe {
        let all: IUIAutomation = CoCreateInstance(&CUIAutomation, None, CLSCTX_ALL).ok()?;
        let kind = |k: UIA_CONTROLTYPE_ID| all.CreatePropertyCondition(UIA_ControlTypePropertyId, &VARIANT::from(k.0));
        let buttons = all.CreateOrCondition(&all.CreateOrCondition(&kind(UIA_ButtonControlTypeId).ok()?, &kind(UIA_CheckBoxControlTypeId).ok()?).ok()?, &kind(UIA_SplitButtonControlTypeId).ok()?).ok()?;
        // the names come along with the list, so nothing has to be asked one by one
        let with = all.CreateCacheRequest().ok()?;
        with.AddProperty(UIA_NamePropertyId).ok()?;
        let found = all.ElementFromHandle(window).ok()?.FindAllBuildCache(TreeScope_Descendants, &buttons, &with).ok()?;
        let one = (0..found.Length().ok()?).filter_map(|n| found.GetElement(n).ok()).find(|b| b.CachedName().is_ok_and(|n| says(&n.to_string(), words)))?;
        Some(!press || one.GetCurrentPatternAs::<IUIAutomationInvokePattern>(UIA_InvokePatternId).and_then(|p| p.Invoke())
            .or_else(|_| one.GetCurrentPatternAs::<IUIAutomationTogglePattern>(UIA_TogglePatternId).and_then(|p| p.Toggle())).is_ok())
    }
}

// ---- windows
unsafe extern "system" fn gather(one: HMONITOR, _: HDC, _: *mut RECT, all: LPARAM) -> windows::core::BOOL {
    // SAFETY: the list outlives the call that brought us here
    unsafe { (*(all.0 as *mut Vec<HMONITOR>)).push(one) };
    true.into()
}

pub(super) fn monitors() -> Vec<HMONITOR> {
    let mut all: Vec<HMONITOR> = vec![];
    // SAFETY: the list outlives the call
    unsafe { _ = EnumDisplayMonitors(None, None, Some(gather), LPARAM(&raw mut all as isize)) };
    all
}

pub(super) fn rect(r: RECT) -> Rect {
    Rect::new(r.left.into(), r.top.into(), (r.right - r.left).into(), (r.bottom - r.top).into())
}

/// The room for windows on a screen, without the taskbar.
fn room(on: HMONITOR) -> Option<Rect> {
    let mut about = MONITORINFO { cbSize: size_of::<MONITORINFO>() as u32, ..Default::default() };
    // SAFETY: only fills in the structure
    unsafe { GetMonitorInfoW(on, &mut about).as_bool().then(|| rect(about.rcWork)) }
}

/// Puts the window in front somewhere: "left", "top right", "centre", "next" for the next screen, and so on.
pub fn place_window(place: &str) -> Result<(), String> {
    let part = spot(place).ok_or("Choose a place in the settings")?;
    let put = || {
        // SAFETY: a window that is gone only gives an error
        unsafe {
            let window = GetForegroundWindow();
            if window.is_invalid() || GetWindowLongPtrW(window, GWL_STYLE) as u32 & WS_CAPTION.0 == 0 { return None }
            let (all, now) = (monitors(), MonitorFromWindow(window, MONITOR_DEFAULTTONEAREST));
            let at = all.iter().position(|m| *m == now).unwrap_or(0);
            let room = room(*all.get(if place == "next" { (at + 1) % all.len().max(1) } else { at })?)?;
            if IsZoomed(window).as_bool() { _ = ShowWindow(window, SW_RESTORE) } // what fills the screen can't be moved
            // a window has an invisible edge to grab, which counts as part of it
            let (mut full, mut seen) = (RECT::default(), RECT::default());
            GetWindowRect(window, &mut full).ok()?;
            if DwmGetWindowAttribute(window, DWMWA_EXTENDED_FRAME_BOUNDS, (&raw mut seen).cast(), size_of::<RECT>() as u32).is_err() { seen = full }
            let from = Point { x: room.origin.x + part[0] * room.size.width, y: room.origin.y + part[1] * room.size.height };
            let edge = [seen.left - full.left, seen.top - full.top, full.right - seen.right, full.bottom - seen.bottom];
            SetWindowPos(window, None, from.x.round() as i32 - edge[0], from.y.round() as i32 - edge[1], (part[2] * room.size.width).round() as i32 + edge[0] + edge[2],
                (part[3] * room.size.height).round() as i32 + edge[1] + edge[3], SWP_NOZORDER | SWP_NOACTIVATE | SWP_ASYNCWINDOWPOS).ok()
        }
    };
    put().ok_or("The program in front has no window that can be moved".into())
}

// ---- internet radio, and files
fn player(address: &str) -> windows::core::Result<MediaPlayer> {
    com();
    let player = MediaPlayer::new()?;
    player.CommandManager()?.SetIsEnabled(false)?; // or Windows would show it as what plays
    player.SetSource(&MediaSource::CreateFromUri(&Uri::CreateUri(&HSTRING::from(address))?)?)?;
    Ok(player)
}

/// The address, what plays it, and whether it failed.
static RADIO: Mutex<Option<(String, MediaPlayer)>> = Mutex::new(None);
static FAILED: AtomicBool = AtomicBool::new(false);

/// Plays an address here, or stops with `None`.
pub fn radio(address: Option<&str>) -> bool {
    let mut radio = RADIO.lock().unwrap_or_else(|broken| broken.into_inner());
    if let Some((_, old)) = radio.take() {
        let _ = old.Close();
    }
    let Some(address) = address.filter(|a| a.starts_with("http://") || a.starts_with("https://")) else { return false };
    FAILED.store(false, Relaxed);
    let begin = || {
        let player = player(address)?;
        player.MediaFailed(&TypedEventHandler::new(|_, _| { FAILED.store(true, Relaxed); Ok(()) }))?;
        player.Play()?;
        windows::core::Result::Ok(player)
    };
    *radio = begin().ok().map(|p| (address.into(), p));
    radio.is_some()
}

/// The address that plays here, and whether it is heard yet. A station that failed is let go.
pub fn on_air() -> Option<(String, bool)> {
    let mut radio = RADIO.lock().unwrap_or_else(|broken| broken.into_inner());
    if FAILED.swap(false, Relaxed) {
        *radio = None;
    }
    let (address, player) = radio.as_ref()?;
    Some((address.clone(), player.PlaybackSession().and_then(|s| s.PlaybackState()).is_ok_and(|s| s == MediaPlaybackState::Playing)))
}

/// `LapControls --play FILE LOUD` plays one file and ends: a program of its own can be stopped like any other.
pub const PLAY_FILE: &str = "--play";

pub fn play_file(file: &str, loud: &str, outs: &[String]) -> i32 {
    let (say, hear) = std::sync::mpsc::channel();
    let play = |out: Option<&String>| {
        let player = player(&format!("file:///{}", file.replace('\\', "/").replace('%', "%25").replace('#', "%23").replace('?', "%3F")))?;
        player.SetVolume(loud.parse::<f64>().unwrap_or(1.0).clamp(0.0, 1.0))?;
        if let Some(out) = out {
            // the same output has a longer name here than in the mixer
            let name = format!(r"\\?\SWD#MMDEVAPI#{out}#{{e6327cad-dcec-4949-ae8a-991e976a79d2}}");
            player.SetAudioDevice(&DeviceInformation::CreateFromIdAsync(&HSTRING::from(name))?.join()?)?;
        }
        let (good, bad) = (say.clone(), say.clone());
        player.MediaEnded(&TypedEventHandler::new(move |_, _| { let _ = good.send(0); Ok(()) }))?;
        player.MediaFailed(&TypedEventHandler::new(move |_, _| { let _ = bad.send(1); Ok(()) }))?;
        player.Play()?;
        windows::core::Result::Ok(player)
    };
    let all: Vec<_> = if outs.is_empty() { play(None).into_iter().collect() } else { outs.iter().filter_map(|o| play(Some(o)).ok()).collect() };
    let failed: i32 = all.iter().map(|_| hear.recv().unwrap_or(1)).sum();
    i32::from(all.is_empty() || failed == all.len() as i32)
}

// ---- notes for instruments and other programs
/// Windows makes no cable between programs by itself, so the notes go to one that the person made, named LapControls or loopMIDI.
pub fn midi(bytes: [u8; 3]) -> Result<(), String> {
    static CABLE: Mutex<usize> = Mutex::new(0);
    let mut known = CABLE.lock().unwrap_or_else(|broken| broken.into_inner());
    // SAFETY: the structures outlive the calls, and the cable stays open for good
    unsafe {
        if *known == 0 {
            let named = |n: &u32| {
                let mut about = MIDIOUTCAPSW::default();
                midiOutGetDevCapsW(*n as usize, &mut about, size_of::<MIDIOUTCAPSW>() as u32) == 0 && { let words = about.szPname; ["lapcontrols", "loopmidi"].iter().any(|w| until_zero(&words).to_lowercase().starts_with(w)) }
            };
            let n = (0..midiOutGetNumDevs()).find(named).ok_or("Windows needs a cable between programs for this: install loopMIDI and make a port called LapControls")?;
            let mut out = HMIDIOUT::default();
            if midiOutOpen(&mut out, n, None, None, CALLBACK_NULL) != 0 {
                return Err("Another program uses the MIDI port".into());
            }
            *known = out.0 as usize;
        }
        let done = midiOutShortMsg(HMIDIOUT(*known as *mut c_void), u32::from_le_bytes([bytes[0], bytes[1], bytes[2], 0]));
        if done == 0 { Ok(()) } else { *known = 0; Err("The MIDI port is gone. Try again".into()) }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn night_light_is_switched_the_way_windows_writes_it() {
        let mut off: Vec<u8> = (0..41).collect();
        off[18] = 0x13;
        let on = night_as(&off, true).unwrap();
        assert_eq!((is_warm(&on), on.len(), &on[22..26], on[10]), (Some(true), 43, &[22, 0x10, 0, 23][..], 11));
        let again = night_as(&on, false).unwrap();
        assert_eq!((is_warm(&again), again.len(), again[23], again[10]), (Some(false), 41, 23, 12));
        assert!(night_as(&[0; 41], true).is_none() && night_as(&[], true).is_none());
    }
}
