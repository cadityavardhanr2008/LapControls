//! LapControls for the computer: an icon in its menu bar or tray, a settings window, and the connection to the devices.
#![cfg_attr(all(windows, not(debug_assertions)), windows_subsystem = "windows")]
mod actions;
mod agents;
mod asks;
#[cfg(any(test, not(target_os = "macos")))]
mod browser;
mod audio;
mod calls;
mod choices;
mod common;
mod computer;
mod dev;
mod devices;
mod feeds;
mod home;
mod mail;
mod obs;
#[cfg(not(target_os = "macos"))]
mod single;
mod spotify;
mod hooks;
mod hub;
mod keys;
mod later;
mod letters;
mod link;
mod live;
mod lyrics;
mod media;
mod mqtt;
mod net;
#[cfg(target_os = "macos")]
#[path = "mac/mod.rs"]
mod os;
#[cfg(target_os = "linux")]
#[path = "linux/mod.rs"]
mod os;
#[cfg(windows)]
#[path = "windows/mod.rs"]
mod os;
mod people;
mod rules;
mod screen;
#[cfg(any(test, not(target_os = "macos")))]
mod scripts;
mod settings;
mod tools;
mod web;
mod wifi;

use base64::prelude::{BASE64_STANDARD, Engine};
use hub::Hub;
use serde_json::{Value, json};
use settings::Settings;
use std::path::{Component, Path, PathBuf};
use std::process::Child;
use std::sync::atomic::AtomicUsize;
use std::sync::{Arc, LazyLock, Mutex};
use std::thread::spawn;
use std::time::Duration;
use tao::event::{Event, WindowEvent};
use tao::event_loop::{ControlFlow, EventLoopBuilder};
use tao::window::{Theme, WindowBuilder};
use tray_icon::menu::{Menu, MenuEvent, MenuItem};
#[cfg(target_os = "macos")]
use tray_icon::menu::{PredefinedMenuItem as Usual, Submenu};
use tray_icon::{Icon, TrayIconBuilder};
use wifi::Door;
use wry::{WebViewBuilder, http};

/// A file that comes with the program.
pub fn resource(name: &str) -> PathBuf {
    if cfg!(test) {
        return PathBuf::from(env!("CARGO_MANIFEST_DIR")).join(if name.ends_with(".apk") { "../dist" } else { ".." }).join(name);
    }
    let program = std::env::current_exe().unwrap_or_default();
    os::inside(program.parent().unwrap_or(&program)).join(name)
}

/// A picture as an address that needs no network. Only plain picture types: what comes from outside may be anything.
pub fn picture(kind: &str, bytes: &[u8]) -> String {
    let kind = ["image/jpeg", "image/png", "image/webp", "image/gif", "image/svg+xml"].into_iter().find(|k| kind.starts_with(k)).unwrap_or("image/png");
    format!("data:{kind};base64,{}", BASE64_STANDARD.encode(bytes))
}

enum Wake {
    Changed,
    /// somebody started LapControls once more
    #[cfg(not(target_os = "macos"))]
    Show,
    /// something a panel would hear, for the live preview
    Preview(String),
    /// how the frame around the settings should look
    Theme(Option<Theme>),
    Menu(MenuEvent),
    /// the page in the window has just loaded and knows nothing yet
    Loaded,
    /// it has been closed for a while; the number says which closing this is about
    Unload(u32),
}

/// A page nobody sees still takes some 300 MB. It is kept this long, so that Undo survives a short look at the tablet.
const UNLOAD: Duration = Duration::from_secs(60);

/// Three faders: black for macOS to colour, and white on the dark bars of Windows and Linux.
fn icon() -> Option<Icon> {
    const SIZE: i32 = 36;
    let mut pixels = Vec::new();
    for y in 0..SIZE {
        for x in 0..SIZE {
            let on = [(8, 22), (18, 12), (28, 25)].iter().any(|&(fx, fy)| {
                let (dx, dy) = (x - fx, y - fy);
                dx * dx + dy * dy <= 18 || (dx.abs() <= 1 && (4..32).contains(&y) && dx * dx + dy * dy > 36)
            });
            let shade = if cfg!(target_os = "macos") { 0 } else { 235 };
            pixels.extend([shade, shade, shade, if on { 255 } else { 0 }]);
        }
    }
    Icon::from_rgba(pixels, SIZE as u32, SIZE as u32).ok()
}

/// A message from the settings window.
fn asked(hub: &Arc<Hub>, door: &Door, message: &str) {
    let Ok(mut m) = serde_json::from_str::<Value>(message) else { return };
    let text = |m: &Value, k: &str| m[k].as_str().unwrap_or_default().to_string();
    match text(&m, "do").as_str() {
        "settings" => {
            let Some(new) = Settings::parse(&m["settings"].take().to_string()) else { return };
            let (words, wifi) = ((new.lyrics, new.lyrics_folder.clone(), new.lyrics_server.clone()), new.wifi);
            if let Err(e) = settings::save("settings.json", &new) {
                eprintln!("could not save the settings: {e}");
            }
            let before = hub.read().settings.clone();
            let about = |s: &Settings| (s.accounts.get("agents").cloned(), s.accounts.get("hooks").and_then(|h| h.get("port")).cloned());
            let agents = about(&new);
            hub.change(&["config"], |s| s.set(Some(new), None));
            settings::remove("draft.json");
            connected(hub);
            if agents != about(&before) {
                asks::hook_up(hub);
            }
            if words != (before.lyrics, before.lyrics_folder, before.lyrics_server) {
                media::lyrics_changed(hub);
            }
            door.wifi(hub, wifi);
        }
        // what is not saved yet: only the preview shows it, and it survives a restart
        "draft" => {
            let draft = Settings::parse(&m["settings"].take().to_string());
            match &draft {
                Some(draft) => drop(settings::save("draft.json", draft)),
                None => settings::remove("draft.json"),
            }
            hub.change(&[], |s| s.set(None, draft));
            live::look_through(hub);
            hub.hurry();
        }
        "act" => {
            static SLOW: LazyLock<Arc<AtomicUsize>> = LazyLock::new(Arc::default);
            let say = hub.clone();
            actions::answer(hub, "", m["action"].take(), &SLOW, move |done| say.preview_says(&done));
        }
        // the window asks around while something is being set up: which town, which disk, does this key work
        "fetch" | "list" | "try" | "spotify" | "invite" => {
            let got = match text(&m, "do").as_str() { "spotify" => spotify::sign_in(hub, text(&m, "app").trim()).map(|()| Value::Null), "invite" => web::invite(hub, door, &text(&m, "device")), "list" => choices::of(hub, &text(&m, "what")), "try" => rules::try_it(hub, &m["rule"]), _ => net::fetch(&m["request"]) };
            hub.preview_says(&json!({ "answer": m["id"], "done": got.is_ok(), "value": got.as_ref().ok(), "why": got.as_ref().err() }));
        }
        "keep" => hub.keep(&text(&m, "id"), m["value"].take()),
        "export" => export(&text(&m, "name"), &m["page"]),
        "adb" => devices::fetch_adb(hub),
        #[cfg(not(target_os = "macos"))]
        "browser" => if let Err(why) = browser::make(hub) { hub.link("browser", &why) },
        "allow" => {
            // some questions take as long as the person does
            let id = text(&m, "id");
            std::thread::spawn(move || os::tidy(|| os::permit(if id.is_empty() { "press" } else { &id })));
        }
        "spotify-out" => spotify::sign_out(hub),
        "spotify-page" => drop(os::open("https://developer.spotify.com/dashboard/create")),
        "install" => devices::install(hub, &text(&m, "id"), door),
        "open" => devices::open(hub, &text(&m, "id"), door),
        "forget" => devices::forget(hub, &text(&m, "id")),
        "page" => hub.look_at(&text(&m, "device"), m["value"].as_u64().unwrap_or_default() as usize),
        _ => {}
    }
}

/// Makes what is outside match the settings. MQTT and Home Assistant look at them by themselves.
fn connected(hub: &Arc<Hub>) {
    // a build that is only being tried must not open at login
    if !cfg!(debug_assertions)
        && std::env::var_os("LAPCONTROLS_HOME").is_none()
        && let Err(e) = std::env::current_exe().and_then(|program| os::at_login(hub.read().settings.login.then_some(&*program)))
    {
        eprintln!("could not set whether LapControls opens at login: {e}");
    }
    live::look_through(hub);
    hooks::open(hub);
    hub.hurry();
}

/// Puts a page in the Downloads folder and shows it there.
fn export(name: &str, page: &Value) {
    let name: String = name.chars().map(|c| if c.is_alphanumeric() || c == ' ' { c } else { '-' }).take(60).collect();
    let folder = tools::home().join("Downloads");
    let free = (1..).map(|n| folder.join(if n == 1 { format!("{name}.json") } else { format!("{name} {n}.json") })).find(|f| !f.exists());
    if let Some(file) = free
        && std::fs::write(&file, format!("{page:#}")).is_ok()
    {
        os::reveal(&file);
    }
}

/// What a browser has to know about a file.
pub fn kind_of(file: &Path) -> &'static str {
    match file.extension().and_then(|e| e.to_str()) {
        Some("html") => "text/html; charset=utf-8",
        Some("js") => "text/javascript; charset=utf-8",
        Some("css") => "text/css; charset=utf-8",
        Some("txt") => "text/plain; charset=utf-8",
        Some("woff2") => "font/woff2",
        Some("png") => "image/png",
        Some("apk") => "application/vnd.android.package-archive",
        _ => "application/octet-stream",
    }
}

/// The settings window and the panel in it are files inside the app. Nothing outside those two folders can be reached.
/// The panel's texts and keys fit the system; this file has to know it before the others are read.
pub fn with_system(file: &Path, mut body: Vec<u8>) -> Vec<u8> {
    if file.ends_with("panel/words.js") {
        body.splice(0..0, format!("window.lapSystem='{}';", os::SYSTEM).into_bytes());
    }
    body
}

fn serve(path: &str) -> http::Response<Vec<u8>> {
    let inside = Path::new(path.trim_start_matches('/'));
    let safe = (inside.starts_with("window") || inside.starts_with("panel")) && inside.components().all(|c| matches!(c, Component::Normal(_)));
    let file = safe.then(|| std::fs::read(resource("").join(inside)).ok()).flatten();
    let answer = http::Response::builder().status(if file.is_some() { 200 } else { 404 }).header("content-type", kind_of(inside));
    answer.body(file.map(|body| with_system(inside, body)).unwrap_or_default()).unwrap_or_default()
}

fn main() -> Result<(), Box<dyn std::error::Error>> {
    // the second one that `os::ask_bluetooth` starts
    if let [_, flag, what, name] = &std::env::args().collect::<Vec<_>>()[..] && flag == "--bluetooth" {
        return os::do_bluetooth(what, name).map_err(|why| { eprintln!("{why}"); std::process::exit(1) });
    }
    #[cfg(not(target_os = "linux"))] // the player that `os::player` starts
    if let [_, flag, file, loud, outs @ ..] = &std::env::args().collect::<Vec<_>>()[..] && flag == os::PLAY_FILE {
        std::process::exit(os::play_file(file, loud, outs));
    }
    // for looking into trouble: open -n -W --stdout /tmp/allowed -a LapControls --args --permits
    if std::env::args().nth(1).as_deref() == Some("--permits") {
        return Ok(println!("{:?}", os::permits()));
    }
    #[cfg(target_os = "macos")] // the one that `os::icons` starts
    if std::env::args().nth(1).as_deref() == Some("--icons") {
        return Ok(os::draw_icons()?);
    }
    let hidden = std::env::args().any(|a| a == "--hidden");
    let mut events = EventLoopBuilder::<Wake>::with_user_event();
    #[cfg(target_os = "linux")]
    tao::platform::unix::EventLoopBuilderExtUnix::with_app_id(&mut events, "app.lapcontrols");
    #[cfg_attr(not(target_os = "macos"), allow(unused_mut))]
    let mut events = events.build();
    #[cfg(not(target_os = "macos"))]
    {
        let wake = events.create_proxy();
        if single::there(hidden, move || drop(wake.send_event(Wake::Show))) {
            return Ok(());
        }
    }
    #[cfg(target_os = "macos")] // no picture in the Dock
    tao::platform::macos::EventLoopExtMacOS::set_activation_policy(&mut events, tao::platform::macos::ActivationPolicy::Accessory);

    let wake = events.create_proxy();
    let hub = Hub::new(Settings::load(), move || {
        let _ = wake.send_event(Wake::Changed);
    });
    devices::load(&hub);
    let door = Arc::new(Door::new(&hub)?);
    let wifi = hub.read().settings.wifi;
    door.wifi(&hub, wifi);
    let helpers: [Arc<Mutex<Option<Child>>>; 2] = Default::default();
    let [music, usb] = helpers.clone();
    connected(&hub);
    if hub.read().settings.accounts.get("agents").is_some_and(|a| a.get("on") == Some(&true.into()) || a.get("limits") == Some(&true.into())) {
        hub.link("agents", "on");
    }
    let (a, b, c, d, e, f) = (hub.clone(), hub.clone(), hub.clone(), hub.clone(), hub.clone(), hub.clone());
    spawn(move || media::watch(a, music));
    let way_in = door.clone();
    spawn(move || devices::watch(b, way_in, usb));
    spawn(move || feeds::watch(c));
    spawn(move || audio::watch(d));
    spawn(move || mqtt::watch(e));
    spotify::state(&hub);
    let g = hub.clone();
    spawn(move || home::watch(f));
    spawn(move || obs::watch(g));
    let h = hub.clone();
    spawn(move || tools::icons(&h));
    #[cfg(not(target_os = "macos"))]
    browser::start(&hub);

    let window = WindowBuilder::new()
        .with_visible(!hidden)
        .with_title("LapControls")
        .with_theme(Some(Theme::Dark))
        .with_inner_size(tao::dpi::LogicalSize::new(1180.0, 740.0))
        .with_min_inner_size(tao::dpi::LogicalSize::new(860.0, 540.0))
        .build(&events)?;
    // what changes something happens in the order it was asked for; what only asks may take a while
    let (in_order, orders) = std::sync::mpsc::channel::<String>();
    let (asking, there) = (hub.clone(), door.clone());
    spawn(move || orders.iter().for_each(|message| asked(&asking, &there, &message)));
    let (asking, frame) = (hub.clone(), events.create_proxy());
    let window = std::rc::Rc::new(window);
    let shell = window.clone();
    let load = move || {
        let (asking, frame, door, in_order) = (asking.clone(), frame.clone(), door.clone(), in_order.clone());
        let page = WebViewBuilder::new()
            .with_custom_protocol("lap".into(), |_, request| serve(request.uri().path()).map(Into::into))
            .with_url("lap://app/window/index.html")
            .with_navigation_handler(|to| to.starts_with("lap://app/") || (cfg!(windows) && to.starts_with("http://lap.app/"))) // how Windows writes the same
            .with_ipc_handler(move |request| {
                let (hub, door, message) = (asking.clone(), door.clone(), request.into_body());
                if let Some(rest) = message.strip_prefix(r#"{"do":"theme","value":""#) {
                    let theme = if rest.starts_with("mac") { None } else if rest.starts_with("light") { Some(Theme::Light) } else { Some(Theme::Dark) };
                    let _ = frame.send_event(Wake::Theme(theme));
                } else if message.starts_with(r#"{"do":"state""#) {
                    let _ = frame.send_event(Wake::Loaded);
                } else if ["settings", "draft", "keep", "page"].iter().any(|what| message.starts_with(&format!(r#"{{"do":"{what}""#))) {
                    let _ = in_order.send(message);
                } else {
                    spawn(move || asked(&hub, &door, &message));
                }
            });
        #[cfg(target_os = "linux")]
        let page = {
            use {tao::platform::unix::WindowExtUnix, wry::WebViewBuilderExtUnix};
            page.build_gtk(shell.default_vbox().expect("a window has room for its page"))
        };
        #[cfg(not(target_os = "linux"))]
        let page = page.build(&*shell);
        page.inspect_err(|e| eprintln!("the settings window stays empty: {e}")).ok()
    };
    // macOS clears up by itself only once the events run. A page made before that would be held, with all its memory, until LapControls quits
    let mut page = if hidden { None } else { os::tidy(&load) };
    if !hidden {
        window.set_focus();
    }

    let wake = events.create_proxy();
    MenuEvent::set_event_handler(Some(Arc::new(move |e| {
        let _ = wake.send_event(Wake::Menu(e));
    })));
    let (settings, quit) = (MenuItem::new("Settings…", true, None), MenuItem::new("Quit LapControls", true, cfg!(target_os = "macos").then(|| "Cmd+Q".parse().expect("a key"))));
    let menu = Menu::with_items(&[&settings, &quit])?;
    // never seen, but without it the window knows no ⌘Q, ⌘W, ⌘C, ⌘V and so on
    #[cfg(target_os = "macos")]
    let edit = Submenu::with_items("Edit", true, &[&Usual::undo(None), &Usual::redo(None), &Usual::cut(None), &Usual::copy(None), &Usual::paste(None), &Usual::select_all(None)])?;
    #[cfg(target_os = "macos")]
    let bar = Menu::with_items(&[&Submenu::with_items("LapControls", true, &[&Usual::hide(None), &quit])?, &edit, &Submenu::with_items("Window", true, &[&Usual::close_window(None), &Usual::minimize(None)])?])?;
    #[cfg(target_os = "macos")]
    bar.init_for_nsapp();
    let mut tray = None;

    // the preview is worked out only while the window is open
    let look = events.create_proxy();
    let watching = hub.clone();
    let preview = move |device: &str| {
        let (id, news) = watching.preview(device);
        let look = look.clone();
        spawn(move || {
            for text in news {
                let _ = look.send_event(Wake::Preview(text));
            }
        });
        id
    };
    let later = events.create_proxy();
    let (mut open, mut closed): (Option<u64>, u32) = (None, 0);
    events.run(move |event, _, flow| {
        *flow = ControlFlow::Wait;
        if let Event::UserEvent(Wake::Unload(n)) = event {
            if n == closed && open.is_none() {
                page = None;
            }
            return;
        }
        let mut show = || {
            window.set_visible(true);
            window.set_focus();
            closed += 1;
            if page.is_none() {
                page = load();
            } else {
                open.get_or_insert_with(|| preview(""));
                hub.change(&[], |_| {}); // it heard nothing while it was closed
            }
        };
        match event {
            Event::NewEvents(tao::event::StartCause::Init) => {
                let mut new = TrayIconBuilder::new().with_menu(Box::new(menu.clone())).with_tooltip("LapControls");
                if let Some(icon) = icon() {
                    #[cfg(target_os = "macos")]
                    { new = new.with_icon_templated(icon) }
                    #[cfg(not(target_os = "macos"))]
                    { new = new.with_icon(icon) }
                }
                tray = new.build().ok();
            }
            // a phone or tablet that LapControls isn't on yet: the window comes and offers to put it there
            Event::UserEvent(Wake::Changed) if std::mem::take(&mut hub.read().greet) => show(),
            Event::UserEvent(Wake::Changed) => {
                if let Some(page) = page.as_ref().filter(|_| open.is_some()) {
                    let state = hub.read().window();
                    let _ = page.evaluate_script(&format!("window.show?.({state})"));
                }
            }
            Event::UserEvent(Wake::Preview(text)) => {
                if let Some(page) = &page {
                    let _ = page.evaluate_script(&format!("window.heard?.({text})"));
                }
            }
            Event::UserEvent(Wake::Loaded) if window.is_visible() => {
                if let Some(id) = open.replace(preview("")) {
                    hub.left(id, "");
                }
                hub.change(&[], |_| {});
            }
            Event::UserEvent(Wake::Theme(theme)) => window.set_theme(theme),
            Event::UserEvent(Wake::Menu(e)) if e.id == *settings.id() => show(),
            Event::UserEvent(Wake::Menu(e)) if e.id == *quit.id() => *flow = ControlFlow::Exit,
            Event::Reopen { .. } => show(),
            #[cfg(not(target_os = "macos"))]
            Event::UserEvent(Wake::Show) => show(),
            Event::WindowEvent { event: WindowEvent::CloseRequested, .. } => {
                window.set_visible(false);
                if let Some(page) = &page {
                    let _ = page.evaluate_script("document.activeElement?.blur()"); // what is being typed goes into the draft, before the page is given up
                }
                if let Some(id) = open.take() {
                    hub.left(id, "");
                }
                closed += 1;
                let (later, n) = (later.clone(), closed);
                spawn(move || {
                    std::thread::sleep(UNLOAD);
                    let _ = later.send_event(Wake::Unload(n));
                });
            }
            Event::LoopDestroyed => {
                tray.take();
                keys::let_all_go();
                devices::close_all(&hub);
                for helper in &helpers {
                    if let Some(mut child) = helper.lock().ok().and_then(|mut h| h.take()) {
                        let _ = child.kill();
                    }
                }
            }
            _ => {}
        }
    })
}
