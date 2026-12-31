//! Programs and their icons, the clipboard, and whether somebody is here.
use crate::common::App;
use objc2::rc::autoreleasepool;
use objc2::{AnyThread, MainThreadMarker};
use objc2_app_kit::{NSApplicationActivationPolicy, NSBitmapImageFileType, NSBitmapImageRep, NSPasteboard, NSPasteboardTypeString, NSRunningApplication, NSScreen, NSWorkspace};
use objc2_core_foundation::{CFBoolean, CFString};
use objc2_core_graphics::{CGDisplayIsAsleep, CGEventSource, CGEventSourceStateID, CGEventType, CGMainDisplayID, CGSessionCopyCurrentDictionary};
use objc2_foundation::{NSBundle, NSDictionary, NSPoint, NSRect, NSSize, NSString, NSUserDefaults};
use std::collections::BTreeMap;
use std::io::Write;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::{LazyLock, Mutex};


/// macOS keeps what a background thread was given until somebody clears up.
pub fn tidy<T>(work: impl FnOnce() -> T) -> T {
    autoreleasepool(|_| work())
}

fn about(app: &NSRunningApplication) -> Option<App> {
    let id = app.bundleURL()?.path()?.to_string();
    let name = app.localizedName().map_or_else(|| Path::new(&id).file_stem().unwrap_or_default().to_string_lossy().into_owned(), |n| n.to_string());
    Some(App { id, name, pid: app.processIdentifier() })
}

pub fn desktop_picture() -> Option<PathBuf> {
    // SAFETY: only reads the list of screens, which AppKit keeps ready for every thread
    let screen = NSScreen::screens(unsafe { MainThreadMarker::new_unchecked() }).iter().next()?;
    Some(PathBuf::from(NSWorkspace::sharedWorkspace().desktopImageURLForScreen(&screen)?.path()?.to_string()))
}

pub fn front() -> Option<App> {
    about(&*NSWorkspace::sharedWorkspace().frontmostApplication()?)
}

/// Those with a place in the Dock.
pub fn running() -> Vec<App> {
    let all = NSWorkspace::sharedWorkspace().runningApplications();
    all.iter().filter(|a| a.activationPolicy() == NSApplicationActivationPolicy::Regular).filter_map(|a| about(&a)).collect()
}

/// The name of the program behind an identifier. A helper such as `com.example.browser.helper` belongs to the program it helps.
pub fn name_of(id: &str) -> Option<String> {
    Some(Path::new(&place_of(id)?).file_stem()?.to_string_lossy().into())
}

/// Where that program is, which is how the rest of LapControls knows it.
pub fn place_of(id: &str) -> Option<String> {
    let mut id = id;
    loop {
        let url = NSWorkspace::sharedWorkspace().URLForApplicationWithBundleIdentifier(&NSString::from_str(id));
        if let Some(path) = url.and_then(|u| u.path()) {
            return Some(path.to_string());
        }
        id = id.rsplit_once('.').filter(|(rest, _)| rest.contains('.'))?.0;
    }
}

/// The number of a running program with exactly this identifier.
pub(super) fn pid_of(bundle: &str) -> Option<i32> {
    NSRunningApplication::runningApplicationsWithBundleIdentifier(&NSString::from_str(bundle)).iter().next().map(|a| a.processIdentifier())
}

/// Brings a program to the front, and only presses the keys once it really is there.
pub fn press_in(app: &str, keys: &str) -> Result<(), String> {
    let there = || front().is_some_and(|a| a.id == app);
    if !there() {
        open_app(app);
        (0..20).take_while(|_| !there()).for_each(|_| std::thread::sleep(std::time::Duration::from_millis(100)));
    }
    if there() { super::press(keys, None) } else { Err("The program didn’t come to the front".into()) }
}

/// Everything in the usual folders, by name.
pub fn installed() -> Vec<App> {
    let home = PathBuf::from(std::env::var_os("HOME").unwrap_or_default());
    // Safari is updated apart from the system, and lives where only the system looks
    let mut folders = vec![PathBuf::from("/Applications"), "/System/Applications".into(), "/System/Volumes/Preboot/Cryptexes/App/System/Applications".into(), home.join("Applications")];
    let mut all = vec![];
    for depth in 0..2 {
        for folder in std::mem::take(&mut folders) {
            for path in std::fs::read_dir(folder).into_iter().flatten().flatten().map(|f| f.path()) {
                if path.extension().is_some_and(|e| e == "app") {
                    all.push(App { name: path.file_stem().unwrap_or_default().to_string_lossy().into(), id: path.to_string_lossy().into(), pid: 0 });
                } else if depth == 0 && path.is_dir() {
                    folders.push(path);
                }
            }
        }
    }
    all.sort_by_cached_key(|a| a.name.to_lowercase());
    all
}

/// Installed programs that call themselves a game.
pub fn games() -> Vec<App> {
    let game = |a: &App| tidy(|| {
        let kind = NSBundle::bundleWithPath(&NSString::from_str(&a.id)).and_then(|b| b.objectForInfoDictionaryKey(&NSString::from_str("LSApplicationCategoryType")));
        kind.is_some_and(|k| k.downcast_ref::<NSString>().is_some_and(|k| k.to_string().contains("game")))
    });
    installed().into_iter().filter(|a| !a.id.starts_with("/System/")).filter(game).collect()
}

fn is_app(id: &str) -> bool {
    id.starts_with('/') && id.ends_with(".app") && Path::new(id).is_dir()
}

/// Where the program is. An identifier from another system is looked up by its name.
fn path_of(id: &str) -> Option<String> {
    let here = |folder| format!("{folder}/{}.app", super::bare_name(id));
    [id.to_string(), here("/Applications"), here("/System/Applications")].into_iter().find(|p| is_app(p))
}

/// How macOS colours all icons: light, dark, clear or tinted.
pub fn style() -> String {
    let all = NSUserDefaults::standardUserDefaults();
    ["AppleIconAppearanceTheme", "AppleIconAppearanceTintColor", "AppleIconAppearanceCustomTintColor", "AppleInterfaceStyle"].map(|k| all.stringForKey(&NSString::from_str(k)).map_or_else(String::new, |v| v.to_string())).join(" ")
}

/// A program's icon as a PNG of 128 by 128.
pub fn icon(id: &str) -> Option<Vec<u8>> {
    let now = style();
    if *BEGAN == now {
        return drawn(id);
    }
    let kept = { let fresh = FRESH.lock().unwrap_or_else(|broken| broken.into_inner()); if fresh.0 == now { fresh.1.get(id).cloned() } else { None } };
    kept.unwrap_or_else(|| icons(&[id.into()]).pop().flatten())
}

static BEGAN: LazyLock<String> = LazyLock::new(style);
/// The icons in the style that was chosen since LapControls began.
static FRESH: Mutex<(String, BTreeMap<String, Option<Vec<u8>>>)> = Mutex::new((String::new(), BTreeMap::new()));

/// Many at once. A program that runs keeps getting icons in the style that it began with, a new one doesn't: so then a new one draws them all.
pub fn icons(ids: &[String]) -> Vec<Option<Vec<u8>>> {
    let now = style();
    let new = (*BEGAN != now).then(|| {
        let mut child = Command::new(std::env::current_exe().ok()?).arg("--icons").stdin(Stdio::piped()).stdout(Stdio::piped()).spawn().ok()?;
        child.stdin.take()?.write_all(ids.join("\n").as_bytes()).ok()?;
        let all = child.wait_with_output().ok()?.stdout;
        let (mut rest, mut icons) = (&all[..], vec![]);
        while let Some((long, more)) = rest.split_first_chunk() {
            let (png, after) = more.split_at_checked(u32::from_le_bytes(*long) as usize)?;
            icons.push(Some(png.to_vec()).filter(|png| !png.is_empty()));
            rest = after;
        }
        (icons.len() == ids.len()).then_some(icons)
    });
    let Some(icons) = new.flatten() else { return ids.iter().map(|id| drawn(id)).collect() };
    let mut fresh = FRESH.lock().unwrap_or_else(|broken| broken.into_inner());
    if fresh.0 != now {
        *fresh = (now, BTreeMap::new());
    }
    fresh.1.extend(ids.iter().cloned().zip(icons.iter().cloned()));
    icons
}

/// What the new one does: ids come in, line by line, and each icon goes out behind its length.
pub fn draw_icons() -> std::io::Result<()> {
    let (ids, mut out) = (std::io::read_to_string(std::io::stdin())?, std::io::stdout().lock());
    for id in ids.split('\n') {
        let png = drawn(id).unwrap_or_default();
        out.write_all(&(png.len() as u32).to_le_bytes())?;
        out.write_all(&png)?;
    }
    Ok(())
}

fn drawn(id: &str) -> Option<Vec<u8>> {
    let id = &path_of(id).filter(|_| !BEGAN.is_empty())?;
    tidy(|| {
        let icon = NSWorkspace::sharedWorkspace().iconForFile(&NSString::from_str(id));
        let mut size = NSRect::new(NSPoint::new(0.0, 0.0), NSSize::new(128.0, 128.0));
        // SAFETY: `size` outlives the call, and there are neither hints nor properties that could be of a wrong type
        unsafe {
            let picture = icon.CGImageForProposedRect_context_hints(&mut size, None, None)?;
            let bitmap = NSBitmapImageRep::initWithCGImage(NSBitmapImageRep::alloc(), &picture);
            bitmap.representationUsingType_properties(NSBitmapImageFileType::PNG, &NSDictionary::new()).map(|d| d.to_vec())
        }
    })
}

/// Starts a program, or brings it to the front.
pub fn open_app(id: &str) -> bool {
    path_of(id).is_some_and(|id| Command::new("/usr/bin/open").arg("-a").arg(id).status().is_ok_and(|s| s.success()))
}

/// Asks a program to quit, the way its own menu does: it may still ask about unsaved work.
pub fn quit_app(id: &str) -> bool {
    let all = NSWorkspace::sharedWorkspace().runningApplications();
    all.iter().any(|a| about(&a).is_some_and(|app| app.id == id) && a.terminate())
}

/// How long nobody has touched mouse or keyboard, in seconds.
pub fn idle() -> f64 {
    CGEventSource::seconds_since_last_event_type(CGEventSourceStateID::CombinedSessionState, CGEventType(u32::MAX))
}

/// The screen is locked, so nobody has said who they are.
pub fn locked() -> bool {
    CGSessionCopyCurrentDictionary().is_some_and(|session| {
        // SAFETY: the keys of this dictionary are strings
        let session = unsafe { session.cast_unchecked::<CFString, objc2_core_foundation::CFType>() };
        session.get(&CFString::from_static_str("CGSSessionScreenIsLocked")).is_some_and(|v| v.downcast_ref::<CFBoolean>().is_some_and(CFBoolean::as_bool))
    })
}

/// Its screen is dark, locked or not.
pub fn asleep() -> bool {
    CGDisplayIsAsleep(CGMainDisplayID())
}

/// What was copied, if that is new since `seen`. Password managers mark what nobody should keep.
pub fn copied(seen: &mut isize) -> Option<String> {
    let board = NSPasteboard::generalPasteboard();
    let now = board.changeCount();
    if std::mem::replace(seen, now) == now {
        return None;
    }
    let private = ["org.nspasteboard.ConcealedType", "org.nspasteboard.TransientType", "org.nspasteboard.AutoGeneratedType", "com.agilebits.onepassword"];
    if board.types()?.iter().any(|t| private.contains(&t.to_string().as_str())) {
        return None;
    }
    // SAFETY: a constant of the system
    board.stringForType(unsafe { NSPasteboardTypeString }).map(|s| s.to_string()).filter(|s| !s.trim().is_empty())
}

pub fn copy(text: &str) -> bool {
    let board = NSPasteboard::generalPasteboard();
    board.clearContents();
    // SAFETY: a constant of the system
    board.setString_forType(&NSString::from_str(text), unsafe { NSPasteboardTypeString })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn programs_and_their_icons_are_found() {
        let all = installed();
        let finder = all.iter().find(|a| a.name == "Calculator").expect("every Mac has a calculator");
        let icon = icon(&finder.id).unwrap();
        assert!(icon.starts_with(b"\x89PNG") && icon.len() > 1000);
        assert!(super::icon("/etc/passwd").is_none() && super::icon("/Applications/../etc.app").is_none() && !open_app("/usr/bin/true"));
        assert!(idle() >= 0.0 && !running().is_empty());
        assert_eq!(name_of("com.apple.calculator.some.helper").as_deref(), Some("Calculator"));
        assert!(name_of("no.such.program").is_none());
    }
}
