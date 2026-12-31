//! Programs: what is installed, what runs, what is in front, and what was copied.
use super::{App, bare_name, com, packed, pictures, registry, registry_inside, taken, until_zero};
use std::sync::atomic::{AtomicBool, Ordering::Relaxed};
use std::sync::{Arc, Mutex, Once};
use std::time::{Duration, Instant};
use windows::Win32::Foundation::{CloseHandle, GlobalFree, HANDLE, HGLOBAL, HWND, LPARAM, PROPERTYKEY, WPARAM};
use windows::Win32::Graphics::Dwm::{DWMWA_CLOAKED, DwmGetWindowAttribute};
use windows::Win32::Graphics::Gdi::DeleteObject;
use windows::Win32::Graphics::Imaging::{GUID_ContainerFormatPng, WICBitmapUsePremultipliedAlpha};
use windows::Win32::Storage::EnhancedStorage::PKEY_AppUserModel_ID;
use windows::Win32::Storage::Packaging::Appx::GetApplicationUserModelId;
use windows::Win32::System::DataExchange::*;
use windows::Win32::System::Memory::{GMEM_MOVEABLE, GlobalAlloc, GlobalLock, GlobalUnlock};
use windows::Win32::System::Ole::CF_UNICODETEXT;
use windows::Win32::System::Power::{DEVICE_NOTIFY_SUBSCRIBE_PARAMETERS, POWERBROADCAST_SETTING, PowerSettingRegisterNotification};
use windows::Win32::System::Registry::HKEY_CURRENT_USER;
use windows::Win32::System::RemoteDesktop::*;
use windows::Win32::System::SystemInformation::GetTickCount;
use windows::Win32::System::SystemServices::GUID_CONSOLE_DISPLAY_STATE;
use windows::Win32::System::Threading::{OpenProcess, PROCESS_NAME_WIN32, PROCESS_QUERY_LIMITED_INFORMATION, QueryFullProcessImageNameW};
use windows::Win32::UI::Input::KeyboardAndMouse::{GetLastInputInfo, LASTINPUTINFO};
use windows::Win32::UI::Shell::PropertiesSystem::{IPropertyStore, SHGetPropertyStoreForWindow};
use windows::Win32::UI::Shell::*;
use windows::Win32::UI::WindowsAndMessaging::*;
use windows::core::{BOOL, GUID, HSTRING, Interface, PWSTR, w};

/// A program in the list of the Start menu.
struct Entry {
    /// how Windows calls it there
    id: String,
    name: String,
    /// the file it starts; those from the Store have none
    file: String,
}

fn stem(file: &str) -> String {
    let last = file.rsplit(['\\', '/']).next().unwrap_or_default();
    last.to_lowercase().trim_end_matches(".exe").to_string()
}

/// Looked up again now and then, because programs come and go.
fn entries() -> Arc<Vec<Entry>> {
    static KNOWN: Mutex<Option<(Instant, Arc<Vec<Entry>>)>> = Mutex::new(None);
    let mut known = KNOWN.lock().unwrap_or_else(|broken| broken.into_inner());
    if let Some((_, all)) = known.as_ref().filter(|(at, _)| at.elapsed() < Duration::from_secs(60)) {
        return all.clone();
    }
    let all = Arc::new(list().unwrap_or_default());
    *known = Some((Instant::now(), all.clone()));
    all
}

fn list() -> Option<Vec<Entry>> {
    const FILE: PROPERTYKEY = PROPERTYKEY { fmtid: GUID::from_u128(0xb9b4b3fc_2b51_4a42_b5d8_324146afcf25), pid: 2 };
    com();
    // SAFETY: Windows makes these objects and the words, which `taken` gives back
    unsafe {
        let folder: IShellItem = SHGetKnownFolderItem(&FOLDERID_AppsFolder, KF_FLAG_DONT_VERIFY, None).ok()?;
        let inside: IEnumShellItems = folder.BindToHandler(None, &BHID_EnumItems).ok()?;
        let mut all = vec![];
        loop {
            let (mut next, mut got) = ([None], 0);
            if inside.Next(&mut next, Some(&mut got)).is_err() || got == 0 { break }
            let Some(one) = next[0].take() else { break };
            let (Ok(id), Ok(name)) = (one.GetDisplayName(SIGDN_PARENTRELATIVEPARSING), one.GetDisplayName(SIGDN_NORMALDISPLAY)) else { continue };
            let file = one.cast::<IShellItem2>().and_then(|i| i.GetString(&FILE)).map(taken).unwrap_or_default();
            all.push(Entry { id: taken(id), name: taken(name), file });
        }
        Some(all)
    }
}

/// The entry behind the way Windows calls a program, its file, or its bare name.
fn behind<'a>(all: &'a [Entry], names: &[&str]) -> Option<&'a Entry> {
    let find = |test: &dyn Fn(&Entry, &str) -> bool| names.iter().filter(|n| !n.is_empty()).find_map(|n| all.iter().find(|e| test(e, n)));
    find(&|e, n| e.id.eq_ignore_ascii_case(n)).or_else(|| find(&|e, n| e.file.eq_ignore_ascii_case(n)))
        .or_else(|| find(&|e, n| !e.file.is_empty() && stem(&e.file) == stem(n))).or_else(|| find(&|e, n| e.name.eq_ignore_ascii_case(bare_name(n))))
}

/// The file of a program that runs.
pub(super) fn file_of(pid: u32) -> String {
    of_process(pid, |p| {
        let (mut path, mut length) = ([0u16; 1024], 1024);
        // SAFETY: the room for the path is as long as it says
        unsafe { QueryFullProcessImageNameW(p, PROCESS_NAME_WIN32, PWSTR(path.as_mut_ptr()), &mut length).ok()? };
        Some(until_zero(&path))
    }).unwrap_or_default()
}

fn of_process<T>(pid: u32, ask: impl FnOnce(HANDLE) -> Option<T>) -> Option<T> {
    // SAFETY: closes what it opened
    unsafe {
        let process = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, false, pid).ok()?;
        let got = ask(process);
        let _ = CloseHandle(process);
        got
    }
}

fn pid_of(window: HWND) -> u32 {
    let mut pid = 0;
    // SAFETY: only asks
    unsafe { GetWindowThreadProcessId(window, Some(&mut pid)) };
    pid
}

fn class_of(window: HWND) -> String {
    let mut name = [0u16; 256];
    // SAFETY: the room is as long as it says
    unsafe { GetClassNameW(window, &mut name) };
    until_zero(&name)
}

/// The program a window belongs to.
fn about(window: HWND) -> Option<App> {
    com();
    let mut pid = pid_of(window);
    if class_of(window) == "ApplicationFrameWindow" { // programs from the Store are shown inside a window of Windows itself
        pid = within(window).into_iter().map(pid_of).find(|p| *p != pid)?;
    }
    // SAFETY: only asks; the words belong to us
    let own = of_process(pid, |p| unsafe {
        let (mut name, mut length) = ([0u16; 512], 512);
        GetApplicationUserModelId(p, &mut length, Some(PWSTR(name.as_mut_ptr()))).is_ok().then(|| until_zero(&name))
    });
    // SAFETY: only asks
    let marked = own.or_else(|| unsafe { Some(SHGetPropertyStoreForWindow::<IPropertyStore>(window).ok()?.GetValue(&PKEY_AppUserModel_ID).ok()?.to_string()) }).unwrap_or_default();
    let (file, all) = (file_of(pid), entries());
    Some(match behind(&all, &[&marked, &file]) {
        Some(e) => App { id: e.id.clone(), name: e.name.clone(), pid: pid as i32 },
        None if file.is_empty() => return None,
        None => App { name: stem(&file), id: file, pid: pid as i32 },
    })
}

unsafe extern "system" fn gather(window: HWND, all: LPARAM) -> BOOL {
    // SAFETY: the list outlives the call that brought us here
    unsafe { (*(all.0 as *mut Vec<HWND>)).push(window) };
    true.into()
}

fn within(window: HWND) -> Vec<HWND> {
    let mut all: Vec<HWND> = vec![];
    // SAFETY: the list outlives the call
    unsafe { _ = EnumChildWindows(Some(window), Some(gather), LPARAM(&raw mut all as isize)) };
    all
}

/// Every window at all, the front ones first.
pub(super) fn all_windows() -> Vec<HWND> {
    let mut all: Vec<HWND> = vec![];
    // SAFETY: the list outlives the call
    unsafe { _ = EnumWindows(Some(gather), LPARAM(&raw mut all as isize)) };
    all
}

/// Those a person would call a window: the ones in the taskbar.
fn windows() -> Vec<HWND> {
    // SAFETY: only asks each window about itself
    all_windows().into_iter().filter(|w| unsafe {
        let style = WINDOW_EX_STYLE(GetWindowLongPtrW(*w, GWL_EXSTYLE) as u32);
        let mut hidden = 0u32;
        let _ = DwmGetWindowAttribute(*w, DWMWA_CLOAKED, (&raw mut hidden).cast(), 4);
        let bar = style.contains(WS_EX_APPWINDOW) || (!style.contains(WS_EX_TOOLWINDOW) && GetWindow(*w, GW_OWNER).is_err());
        IsWindowVisible(*w).as_bool() && hidden == 0 && bar && GetWindowTextLengthW(*w) > 0
    }).collect()
}

pub fn front() -> Option<App> {
    // SAFETY: only asks
    let window = unsafe { GetForegroundWindow() };
    if window.is_invalid() || ["Progman", "WorkerW", "Shell_TrayWnd"].contains(&&*class_of(window)) { None } else { about(window) }
}

/// Those with a window.
pub fn running() -> Vec<App> {
    let mut all: Vec<App> = vec![];
    for app in windows().into_iter().filter_map(about) {
        if !all.iter().any(|a| a.id == app.id) {
            all.push(app);
        }
    }
    all
}

pub fn name_of(id: &str) -> Option<String> {
    behind(&entries(), &[id]).map(|e| e.name.clone())
}

/// How Windows calls it in its own list, which is how the rest of LapControls knows it.
pub fn place_of(id: &str) -> Option<String> {
    behind(&entries(), &[id]).map(|e| e.id.clone())
}

/// The short name of the program's file, such as "chrome", for a name out of Windows' list.
pub(super) fn short(id: &str) -> String {
    behind(&entries(), &[id]).map(|e| stem(&e.file)).filter(|s| !s.is_empty()).unwrap_or_else(|| stem(id))
}

/// Brings a program to the front, and only presses the keys once it really is there.
pub fn press_in(app: &str, keys: &str) -> Result<(), String> {
    let there = || front().is_some_and(|a| a.id == app);
    if !there() {
        open_app(app);
        (0..20).take_while(|_| !there()).for_each(|_| std::thread::sleep(Duration::from_millis(100)));
    }
    if there() { super::press(keys, None) } else { Err("The program didn’t come to the front".into()) }
}

fn listed(wanted: impl Fn(&Entry) -> bool) -> Vec<App> {
    let help = |e: &Entry| e.id.starts_with("http") || ["uninstall", "readme"].iter().any(|w| e.name.to_lowercase().contains(w));
    let mut all: Vec<App> = entries().iter().filter(|e| !help(e) && wanted(e)).map(|e| App { id: e.id.clone(), name: e.name.clone(), pid: 0 }).collect();
    all.sort_by_cached_key(|a| a.name.to_lowercase());
    all
}

/// Everything in the Start menu, by name.
pub fn installed() -> Vec<App> {
    listed(|_| true)
}

/// Those that Windows itself took for a game when they ran.
pub fn games() -> Vec<App> {
    const PLACE: &str = r"System\GameConfigStore\Children";
    let known: Vec<String> = registry_inside(PLACE).iter().filter_map(|k| Some(registry(HKEY_CURRENT_USER, &format!(r"{PLACE}\{k}"), "MatchedExeFullPath")?.as_str()?.to_lowercase())).collect();
    listed(|e| !e.file.is_empty() && known.contains(&e.file.to_lowercase()))
}

pub fn icons(ids: &[String]) -> Vec<Option<Vec<u8>>> {
    ids.iter().map(|id| icon(id)).collect()
}

/// Windows has one style for all of them.
pub fn style() -> String {
    String::new()
}

/// A program's icon as a PNG of 128 by 128.
pub fn icon(id: &str) -> Option<Vec<u8>> {
    let (id, all) = (place_of(id)?, pictures()?);
    // SAFETY: Windows makes the picture, and gets it back once it is packed
    unsafe {
        let one: IShellItemImageFactory = SHCreateItemFromParsingName(&HSTRING::from(format!(r"shell:AppsFolder\{id}")), None).ok()?;
        let picture = one.GetImage(windows::Win32::Foundation::SIZE { cx: 128, cy: 128 }, SIIGBF_ICONONLY | SIIGBF_RESIZETOFIT).ok()?;
        let page = all.CreateBitmapFromHBITMAP(picture, Default::default(), WICBitmapUsePremultipliedAlpha).ok();
        let done = page.and_then(|p| packed(&all, &p.cast().ok()?, &GUID_ContainerFormatPng));
        let _ = DeleteObject(picture.into());
        done
    }
}

/// Starts a program, or brings it to the front.
pub fn open_app(id: &str) -> bool {
    let Some(id) = place_of(id) else { return false };
    match windows().into_iter().find(|w| about(*w).is_some_and(|a| a.id == id)) {
        // SAFETY: the window may be gone by now, and then nothing happens
        Some(window) => unsafe {
            if IsIconic(window).as_bool() { _ = ShowWindow(window, SW_RESTORE) }
            super::nothing_key(); // Windows lets only the program come forward that had the last key
            SetForegroundWindow(window).as_bool()
        },
        None => super::open(&format!(r"shell:AppsFolder\{id}")),
    }
}

/// Asks a program to quit by closing its windows: it may still ask about unsaved work.
pub fn quit_app(id: &str) -> bool {
    // SAFETY: only leaves a message for the window
    windows().into_iter().filter(|w| about(*w).is_some_and(|a| a.id == id)).filter(|w| unsafe { PostMessageW(Some(*w), WM_CLOSE, WPARAM(0), LPARAM(0)).is_ok() }).count() > 0
}

/// How long nobody has touched mouse or keyboard, in seconds.
pub fn idle() -> f64 {
    let mut last = LASTINPUTINFO { cbSize: size_of::<LASTINPUTINFO>() as u32, dwTime: 0 };
    // SAFETY: only asks
    unsafe { if GetLastInputInfo(&mut last).as_bool() { f64::from(GetTickCount().wrapping_sub(last.dwTime)) / 1000.0 } else { 0.0 } }
}

/// The screen is locked, so nobody has said who they are.
pub fn locked() -> bool {
    let (mut told, mut size) = (PWSTR::null(), 0);
    // SAFETY: Windows makes the structure, and gets it back
    unsafe {
        if WTSQuerySessionInformationW(None, WTS_CURRENT_SESSION, WTSSessionInfoEx, &mut told, &mut size).is_err() || told.is_null() {
            return false;
        }
        let about = &*told.0.cast::<WTSINFOEXW>();
        let locked = about.Level == 1 && about.Data.WTSInfoExLevel1.SessionFlags == WTS_SESSIONSTATE_LOCK as i32;
        WTSFreeMemory(told.0.cast());
        locked
    }
}

static DARK: AtomicBool = AtomicBool::new(false);

unsafe extern "system" fn screen_changed(_: *const std::ffi::c_void, _: u32, setting: *const std::ffi::c_void) -> u32 {
    // SAFETY: Windows gives this structure with every change: 0 is off, 1 on, 2 dimmed
    DARK.store(unsafe { (*setting.cast::<POWERBROADCAST_SETTING>()).Data[0] } == 0, Relaxed);
    0
}

/// Its screen is dark, locked or not.
pub fn asleep() -> bool {
    static HEARING: Once = Once::new();
    HEARING.call_once(|| {
        let how = Box::leak(Box::new(DEVICE_NOTIFY_SUBSCRIBE_PARAMETERS { Callback: Some(screen_changed), Context: std::ptr::null_mut() }));
        let mut line = std::ptr::null_mut();
        // SAFETY: what is given stays for good
        unsafe { _ = PowerSettingRegisterNotification(&GUID_CONSOLE_DISPLAY_STATE, DEVICE_NOTIFY_CALLBACK, HANDLE((how as *mut DEVICE_NOTIFY_SUBSCRIBE_PARAMETERS).cast()), &mut line) };
    });
    DARK.load(Relaxed)
}

/// Another program may be using it, so it is tried a few times.
fn clipboard<T>(work: impl FnOnce() -> Option<T>) -> Option<T> {
    // SAFETY: closed again in every case
    unsafe {
        (0..10).find(|_| OpenClipboard(None).is_ok() || { std::thread::sleep(Duration::from_millis(20)); false })?;
        let got = work();
        let _ = CloseClipboard();
        got
    }
}

/// What was copied, if that is new since `seen`. Password managers mark what nobody should keep.
pub fn copied(seen: &mut isize) -> Option<String> {
    // SAFETY: only asks
    let now = unsafe { GetClipboardSequenceNumber() } as isize;
    if std::mem::replace(seen, now) == now {
        return None;
    }
    // SAFETY: the words belong to the clipboard, which stays open until they are copied
    let text = clipboard(|| unsafe {
        if IsClipboardFormatAvailable(RegisterClipboardFormatW(w!("ExcludeClipboardContentFromMonitorProcessing"))).is_ok() || IsClipboardFormatAvailable(RegisterClipboardFormatW(w!("Clipboard Viewer Ignore"))).is_ok() {
            return None;
        }
        let words = HGLOBAL(GetClipboardData(CF_UNICODETEXT.0.into()).ok()?.0);
        let first = GlobalLock(words).cast::<u16>();
        let text = (!first.is_null()).then(|| PWSTR(first).to_string().ok())?;
        let _ = GlobalUnlock(words);
        text
    });
    text.filter(|s| !s.trim().is_empty())
}

pub fn copy(text: &str) -> bool {
    let words: Vec<u16> = text.encode_utf16().chain([0]).collect();
    // SAFETY: the memory is as long as the words, and belongs to Windows once it took it
    clipboard(|| unsafe {
        EmptyClipboard().ok()?;
        let room = GlobalAlloc(GMEM_MOVEABLE, words.len() * 2).ok()?;
        let first = GlobalLock(room).cast::<u16>();
        if !first.is_null() {
            first.copy_from_nonoverlapping(words.as_ptr(), words.len());
            let _ = GlobalUnlock(room);
        }
        SetClipboardData(CF_UNICODETEXT.0.into(), Some(HANDLE(room.0))).map_err(|_| GlobalFree(Some(room))).ok()
    }).is_some()
}

/// Whether this is one from the Start menu, rather than only a file that runs.
pub fn has_place(id: &str) -> bool {
    entries().iter().any(|e| e.id == id)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn programs_are_found_by_what_is_known_of_them() {
        let one = |id: &str, name: &str, file: &str| Entry { id: id.into(), name: name.into(), file: file.into() };
        let all = [one("Chrome", "Google Chrome", r"C:\Program Files\Google\Chrome\Application\chrome.exe"), one("308046B0AF4A39CB", "Firefox", r"C:\Program Files\Mozilla Firefox\firefox.exe"), one("Microsoft.WindowsCalculator_8wekyb3d8bbwe!App", "Calculator", "")];
        let find = |names: &[&str]| behind(&all, names).map(|e| e.name.as_str());
        assert_eq!([find(&["308046B0AF4A39CB"]), find(&["", r"c:\program files\google\chrome\application\CHROME.EXE"]), find(&["/Applications/Firefox.app"]), find(&["Calculator"]), find(&["x.exe"])], [Some("Firefox"), Some("Google Chrome"), Some("Firefox"), Some("Calculator"), None]);
    }
}
