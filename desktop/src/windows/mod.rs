//! Everything that only Windows can do: programs, the keyboard, sound, the screen, Bluetooth and Wi-Fi.
//! Written after Microsoft's documents and built, but not tried on a real Windows laptop yet.
mod apps;
mod control;
mod input;
mod mixer;
mod screen;
mod sound;
mod system;
mod wireless;

pub use crate::common::*;
pub use crate::scripts::{plain_letters, spoken, to_latin, to_telugu};
pub use apps::*;
pub use control::*;
pub use input::*;
pub use mixer::*;
pub use screen::*;
pub use sound::*;
pub use system::*;
pub use wireless::*;

use crate::later::{program, run};
use serde_json::{Value, json};
use std::ffi::{CString, c_void};
use std::path::{Path, PathBuf};
use std::sync::Mutex;
use windows::Win32::Devices::DeviceAndDriverInstallation::{CM_GET_DEVICE_INTERFACE_LIST_PRESENT, CM_Get_Device_Interface_List_SizeW, CM_Get_Device_Interface_ListW, CR_SUCCESS};
use windows::Win32::Foundation::{CloseHandle, HANDLE};
use windows::Win32::Graphics::Dxgi::{CreateDXGIFactory1, IDXGIFactory1};
use windows::Win32::Graphics::Imaging::*;
use windows::Win32::Storage::FileSystem::{CreateFileW, FILE_ATTRIBUTE_NORMAL, FILE_SHARE_READ, FILE_SHARE_WRITE, OPEN_EXISTING};
use windows::Win32::System::Com::{CLSCTX_INPROC_SERVER, COINIT_MULTITHREADED, CoCreateInstance, CoInitializeEx, CoTaskMemFree, STREAM_SEEK_SET};
use windows::Win32::System::IO::DeviceIoControl;
use windows::Win32::System::LibraryLoader::{GetProcAddress, LoadLibraryW};
use windows::Win32::System::Performance::*;
use windows::Win32::System::Power::*;
use windows::Win32::System::Registry::*;
use windows::Win32::System::SystemInformation::*;
use windows::Win32::System::Threading::{OpenProcess, PROCESS_QUERY_LIMITED_INFORMATION, WaitForSingleObject};
use windows::Win32::UI::Shell::{SHCreateMemStream, ShellExecuteW};
use windows::Win32::UI::WindowsAndMessaging::{SPI_GETDESKWALLPAPER, SW_SHOWNORMAL, SystemParametersInfoW};
use windows::core::{GUID, HSTRING, Interface, PCSTR, PWSTR, w};

pub const NAME: &str = "This laptop";
/// How the panel knows which computer it belongs to.
pub const SYSTEM: &str = "windows";

/// Windows wants to hear from every thread that it will use its objects.
fn com() {
    thread_local!(static READY: () = {
        // SAFETY: only says how this thread works; one that said something else before keeps to it
        unsafe { _ = CoInitializeEx(None, COINIT_MULTITHREADED) };
    });
    READY.with(|()| ());
}

pub fn tidy<T>(work: impl FnOnce() -> T) -> T {
    com();
    work()
}

/// Words that Windows made for us, which it wants back.
fn taken(words: PWSTR) -> String {
    if words.is_null() {
        return String::new();
    }
    // SAFETY: the words end with a zero, and are given back once they are copied
    unsafe {
        let text = words.to_string().unwrap_or_default();
        CoTaskMemFree(Some(words.0.cast()));
        text
    }
}

/// Words in a list that is longer than they are.
fn until_zero(words: &[u16]) -> String {
    String::from_utf16_lossy(&words[..words.iter().position(|c| *c == 0).unwrap_or(words.len())])
}

// ---- the registry
/// One value: a number, or words.
fn registry(root: HKEY, place: &str, name: &str) -> Option<Value> {
    let (mut kind, mut size) = (REG_NONE, 0);
    let (place, name) = (HSTRING::from(place), HSTRING::from(name));
    let bytes = registry_bytes(root, &place, &name, &mut kind, &mut size)?;
    match kind {
        REG_DWORD => Some(u32::from_le_bytes(bytes.get(..4)?.try_into().ok()?).into()),
        REG_QWORD => Some(u64::from_le_bytes(bytes.get(..8)?.try_into().ok()?).into()),
        _ => Some(until_zero(&bytes.chunks_exact(2).map(|b| u16::from_le_bytes([b[0], b[1]])).collect::<Vec<_>>()).into()),
    }
}

fn registry_bytes(root: HKEY, place: &HSTRING, name: &HSTRING, kind: &mut REG_VALUE_TYPE, size: &mut u32) -> Option<Vec<u8>> {
    // SAFETY: first asks how long it is, then has room for just that much
    unsafe {
        RegGetValueW(root, place, name, RRF_RT_ANY, Some(kind), None, Some(size)).ok().ok()?;
        let mut bytes = vec![0; *size as usize];
        RegGetValueW(root, place, name, RRF_RT_ANY, Some(kind), Some(bytes.as_mut_ptr().cast()), Some(size)).ok().ok()?;
        bytes.truncate(*size as usize);
        Some(bytes)
    }
}

fn set_registry(place: &str, name: &str, kind: REG_VALUE_TYPE, bytes: &[u8]) -> bool {
    // SAFETY: the bytes outlive the call
    unsafe { RegSetKeyValueW(HKEY_CURRENT_USER, &HSTRING::from(place), &HSTRING::from(name), kind.0, Some(bytes.as_ptr().cast()), bytes.len() as u32).is_ok() }
}

/// Opens the program at login, without its window, or no longer. Windows shows it in the Task Manager, where the person can switch it off too.
pub fn at_login(program: Option<&Path>) -> std::io::Result<()> {
    const RUN: &str = r"Software\Microsoft\Windows\CurrentVersion\Run";
    let Some(program) = program else {
        // SAFETY: the words outlive the call. When there is nothing to take away, that is fine too
        unsafe { _ = RegDeleteKeyValueW(HKEY_CURRENT_USER, &HSTRING::from(RUN), &HSTRING::from("LapControls")) };
        return Ok(());
    };
    let words: Vec<u8> = format!("\"{}\" --hidden\0", program.display()).encode_utf16().flat_map(u16::to_le_bytes).collect();
    if set_registry(RUN, "LapControls", REG_SZ, &words) { Ok(()) } else { Err(std::io::Error::last_os_error()) }
}

/// The names of the folders inside one.
fn registry_inside(place: &str) -> Vec<String> {
    let (mut key, mut all) = (HKEY::default(), vec![]);
    // SAFETY: every name has room for the longest there can be, and the key is closed again
    unsafe {
        if RegOpenKeyExW(HKEY_CURRENT_USER, &HSTRING::from(place), None, KEY_READ, &mut key).is_err() {
            return all;
        }
        for n in 0.. {
            let (mut name, mut length) = ([0u16; 512], 512);
            if RegEnumKeyExW(key, n, Some(PWSTR(name.as_mut_ptr())), &mut length, None, None, None, None).is_err() { break }
            all.push(until_zero(&name));
        }
        let _ = RegCloseKey(key);
    }
    all
}

// ---- the machine
/// How many of the cores are the saving kind.
pub fn slow_cores() -> u32 {
    let mut size = 0;
    // SAFETY: first asks how long the list is; each entry says itself where the next one begins
    unsafe {
        let _ = GetLogicalProcessorInformationEx(RelationProcessorCore, None, &mut size);
        let mut list = vec![0u64; size as usize / 8 + 1];
        if GetLogicalProcessorInformationEx(RelationProcessorCore, Some(list.as_mut_ptr().cast()), &mut size).is_err() {
            return 0;
        }
        let (mut at, mut kinds) = (0, vec![]);
        while at < size as usize {
            let one = &*list.as_ptr().cast::<u8>().add(at).cast::<SYSTEM_LOGICAL_PROCESSOR_INFORMATION_EX>();
            let core = &one.Anonymous.Processor;
            kinds.push((core.EfficiencyClass, core.GroupMask[0].Mask.count_ones()));
            at += (one.Size as usize).max(8);
        }
        let most = kinds.iter().map(|k| k.0).max().unwrap_or(0);
        kinds.iter().filter(|k| k.0 < most).map(|k| k.1).sum()
    }
}

pub fn graphics() -> Value {
    if let Some(text) = program("nvidia-smi").and_then(|p| run(p, &["--query-gpu=name,utilization.gpu,memory.used,memory.total", "--format=csv,noheader,nounits"], 5).ok()) {
        let parts: Vec<&str> = text.lines().next().unwrap_or_default().split(", ").collect();
        if let [name, load, used, total] = parts[..] {
            let bytes = |mb: &str| mb.trim().parse::<u64>().ok().map(|mb| mb << 20);
            return json!({ "name": name, "load": load.parse::<u64>().ok(), "used": bytes(used), "total": bytes(total) });
        }
    }
    // SAFETY: the structure belongs to us
    let card = unsafe { CreateDXGIFactory1::<IDXGIFactory1>().and_then(|all| all.EnumAdapters1(0)).and_then(|one| one.GetDesc1()) };
    let Ok(card) = card else { return Value::Null };
    json!({ "name": until_zero(&card.Description), "load": gpu_load(), "used": null, "total": Some(card.DedicatedVideoMemory as u64).filter(|m| *m > 0) })
}

/// How busy the part is that draws, in percent, added up over all programs, as the Task Manager does it.
fn gpu_load() -> Option<f64> {
    static ASKED: Mutex<Option<(usize, usize)>> = Mutex::new(None);
    let mut asked = ASKED.lock().unwrap_or_else(|broken| broken.into_inner());
    // SAFETY: the question stays open for good, and the list has the room that was asked for
    unsafe {
        if asked.is_none() {
            let (mut question, mut counter) = (PDH_HQUERY::default(), PDH_HCOUNTER::default());
            if PdhOpenQueryW(None, 0, &mut question) != 0 || PdhAddEnglishCounterW(question, w!("\\GPU Engine(*engtype_3D)\\Utilization Percentage"), 0, &mut counter) != 0 {
                return None;
            }
            PdhCollectQueryData(question);
            *asked = Some((question.0 as usize, counter.0 as usize));
        }
        let (question, counter) = (*asked)?;
        PdhCollectQueryData(PDH_HQUERY(question as _));
        let (mut size, mut count) = (0, 0);
        PdhGetFormattedCounterArrayW(PDH_HCOUNTER(counter as _), PDH_FMT_DOUBLE, &mut size, &mut count, None);
        let mut list = vec![0u64; size as usize / 8 + 1];
        let first = list.as_mut_ptr().cast::<PDH_FMT_COUNTERVALUE_ITEM_W>();
        if size == 0 || PdhGetFormattedCounterArrayW(PDH_HCOUNTER(counter as _), PDH_FMT_DOUBLE, &mut size, &mut count, Some(first)) != 0 {
            return None;
        }
        Some(std::slice::from_raw_parts(first, count as usize).iter().map(|i| i.FmtValue.Anonymous.doubleValue).sum::<f64>().min(100.0).round())
    }
}

fn battery_state() -> Option<SYSTEM_BATTERY_STATE> {
    let mut b = SYSTEM_BATTERY_STATE::default();
    // SAFETY: Windows fills in just this structure
    let done = unsafe { CallNtPowerInformation(SystemBatteryState, None, 0, Some((&raw mut b).cast()), size_of_val(&b) as u32) };
    (done.is_ok() && b.BatteryPresent).then_some(b)
}

/// Watts the battery gives. Windows doesn't tell how fast fans turn.
pub fn power() -> Value {
    let watts = battery_state().map(|b| -f64::from(b.Rate as i32) / 1000.0).filter(|w| *w > 0.0 && *w < 1000.0);
    json!({ "watts": watts.map(|w| (w * 10.0).round() / 10.0), "fans": [] })
}

pub fn battery() -> Value {
    let Some(b) = battery_state() else { return Value::Null };
    let charging = b.Charging;
    let left = if charging { (f64::from(b.MaxCapacity) - f64::from(b.RemainingCapacity)) / f64::from(b.Rate as i32) * 3600.0 } else { f64::from(b.EstimatedTime) };
    let (cycles, health) = cell().unwrap_or_default();
    json!({ "level": (f64::from(b.RemainingCapacity) / f64::from(b.MaxCapacity.max(1)) * 100.0).round().min(100.0), "charging": charging, "plugged": b.AcOnLine,
        "left": Some(left).filter(|s| s.is_finite() && *s > 0.0 && *s < 360_000.0).map(f64::round), "cycles": cycles, "health": health })
}

/// How often the battery was charged, and how much of it is left compared to a new one.
fn cell() -> Option<(Option<u32>, Option<f64>)> {
    const BATTERY: GUID = GUID::from_u128(0x72631e54_78a4_11d0_bcf7_00aa00b7b32a);
    // SAFETY: the sizes given are those of the structures
    unsafe {
        let mut size = 0;
        if CM_Get_Device_Interface_List_SizeW(&mut size, &BATTERY, None, CM_GET_DEVICE_INTERFACE_LIST_PRESENT) != CR_SUCCESS { return None }
        let mut names = vec![0u16; size as usize];
        if CM_Get_Device_Interface_ListW(&BATTERY, None, &mut names, CM_GET_DEVICE_INTERFACE_LIST_PRESENT) != CR_SUCCESS || names.first() == Some(&0) { return None }
        let file = CreateFileW(&HSTRING::from(until_zero(&names)), 0xc000_0000, FILE_SHARE_READ | FILE_SHARE_WRITE, None, OPEN_EXISTING, FILE_ATTRIBUTE_NORMAL, None).ok()?;
        let ask = |code, with: *const c_void, long: usize, into: *mut c_void, room: usize| DeviceIoControl(file, code, Some(with), long as u32, Some(into), room as u32, Some(&mut 0), None).is_ok();
        let (wait, mut question, mut told) = (0u32, BATTERY_QUERY_INFORMATION::default(), BATTERY_INFORMATION::default());
        let known = ask(IOCTL_BATTERY_QUERY_TAG, (&raw const wait).cast(), 4, (&raw mut question.BatteryTag).cast(), 4)
            && ask(IOCTL_BATTERY_QUERY_INFORMATION, (&raw const question).cast(), size_of_val(&question), (&raw mut told).cast(), size_of_val(&told));
        let _ = CloseHandle(file);
        let health = (f64::from(told.FullChargedCapacity) / f64::from(told.DesignedCapacity.max(1)) * 100.0).round().min(100.0);
        known.then_some((Some(told.CycleCount).filter(|c| *c > 0), Some(health).filter(|h| *h > 0.0)))
    }
}

/// Keyboards, mice and headphones that tell how full they are.
pub fn accessories() -> Vec<Value> {
    bluetooth()["list"].as_array().into_iter().flatten().filter(|d| d["level"].is_number()).cloned().collect()
}

/// Whether that program still runs.
pub fn alive(pid: i32) -> bool {
    // SAFETY: only asks, and closes what it opened
    pid > 0 && unsafe {
        OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION | windows::Win32::System::Threading::PROCESS_SYNCHRONIZE, false, pid as u32).is_ok_and(|p: HANDLE| {
            let runs = WaitForSingleObject(p, 0) == windows::Win32::Foundation::WAIT_TIMEOUT;
            let _ = CloseHandle(p);
            runs
        })
    }
}

pub fn now() -> Now {
    // SAFETY: only asks
    let t = unsafe { GetLocalTime() };
    Now { day: format!("{}-{:02}-{:02}", t.wYear, t.wMonth, t.wDay), weekday: t.wDayOfWeek.into(), minute: u32::from(t.wHour) * 60 + u32::from(t.wMinute) }
}

/// Opens an address or a file with whatever is meant for it.
pub fn open(what: &str) -> bool {
    com();
    // SAFETY: the words outlive the call; anything above 32 means it worked
    !what.starts_with('-') && unsafe { ShellExecuteW(None, w!("open"), &HSTRING::from(what), None, None, SW_SHOWNORMAL).0 as usize > 32 }
}

pub fn steam() -> PathBuf {
    let known = registry(HKEY_CURRENT_USER, r"Software\Valve\Steam", "SteamPath").and_then(|p| Some(PathBuf::from(p.as_str()?)));
    known.unwrap_or_else(|| r"C:\Program Files (x86)\Steam".into())
}

pub fn wallpaper() -> Option<PathBuf> {
    let mut path = [0u16; 1024];
    // SAFETY: the room for the path is as long as it says
    unsafe { SystemParametersInfoW(SPI_GETDESKWALLPAPER, path.len() as u32, Some(path.as_mut_ptr().cast()), Default::default()).ok()? };
    Some(PathBuf::from(until_zero(&path))).filter(|p| p.is_file())
}

// ---- pictures
fn pictures() -> Option<IWICImagingFactory> {
    com();
    // SAFETY: makes one of Windows' own objects
    unsafe { CoCreateInstance(&CLSID_WICImagingFactory, None, CLSCTX_INPROC_SERVER).ok() }
}

/// Packs a picture as PNG or JPEG.
fn packed(all: &IWICImagingFactory, picture: &IWICBitmapSource, kind: &GUID) -> Option<Vec<u8>> {
    // SAFETY: every object is one that Windows made, and the bytes are read once all is written
    unsafe {
        let stream = SHCreateMemStream(None)?;
        let encoder = all.CreateEncoder(kind, std::ptr::null()).ok()?;
        encoder.Initialize(&stream, WICBitmapEncoderNoCache).ok()?;
        let mut page = None;
        encoder.CreateNewFrame(&mut page, std::ptr::null_mut()).ok()?;
        let page = page?;
        page.Initialize(None).ok()?;
        page.WriteSource(picture, std::ptr::null()).ok()?;
        page.Commit().ok()?;
        encoder.Commit().ok()?;
        let mut end = 0;
        stream.Seek(0, windows::Win32::System::Com::STREAM_SEEK_END, Some(&mut end)).ok()?;
        stream.Seek(0, STREAM_SEEK_SET, None).ok()?;
        let (mut bytes, mut got) = (vec![0u8; end as usize], 0);
        stream.Read(bytes.as_mut_ptr().cast(), bytes.len() as u32, Some(&mut got)).ok().ok()?;
        (got as u64 == end).then_some(bytes)
    }
}

/// A photo of any kind as a JPEG with at most `side` pixels on its longer side.
pub fn smaller(photo: &Path, side: u32) -> Option<Vec<u8>> {
    let all = pictures()?;
    // SAFETY: as above
    unsafe {
        let page = all.CreateDecoderFromFilename(&HSTRING::from(photo), None, windows::Win32::Foundation::GENERIC_READ, WICDecodeMetadataCacheOnDemand).ok()?.GetFrame(0).ok()?;
        let (mut wide, mut high) = (0, 0);
        page.GetSize(&mut wide, &mut high).ok()?;
        let by = f64::from(side.min(wide.max(high))) / f64::from(wide.max(high).max(1));
        let small = all.CreateBitmapScaler().ok()?;
        small.Initialize(&page, ((f64::from(wide) * by).round() as u32).max(1), ((f64::from(high) * by).round() as u32).max(1), WICBitmapInterpolationModeFant).ok()?;
        // which way up the camera was
        let turned = page.GetMetadataQueryReader().ok().and_then(|r| { let mut v = Default::default(); r.GetMetadataByName(w!("/app1/ifd/{ushort=274}"), &mut v).ok()?; u16::try_from(&v).ok() });
        let turn = match turned { Some(3) => WICBitmapTransformRotate180, Some(6) => WICBitmapTransformRotate90, Some(8) => WICBitmapTransformRotate270, _ => WICBitmapTransformRotate0 };
        let upright = all.CreateBitmapFlipRotator().ok()?;
        upright.Initialize(&all.CreateBitmapFromSource(&small, WICBitmapCacheOnLoad).ok()?, turn).ok()?;
        packed(&all, &upright.cast().ok()?, &GUID_ContainerFormatJpeg)
    }
}

/// Whether this kind of Windows has that library. What is loaded late by `tools/build-windows.sh` may only be used after asking.
fn has(library: windows::core::PCWSTR) -> bool {
    // SAFETY: only loads one of Windows' own libraries
    unsafe { LoadLibraryW(library).is_ok() }
}

/// A way to find functions in ICU, which comes with Windows 10 since 2019.
pub fn icu() -> Option<impl Fn(&str) -> Option<*mut c_void>> {
    // SAFETY: only loads one of Windows' own libraries
    let library = unsafe { LoadLibraryW(w!("icu.dll")).ok()? };
    Some(move |name: &str| {
        let name = CString::new(name).ok()?;
        // SAFETY: looks up a name in it
        unsafe { GetProcAddress(library, PCSTR(name.as_ptr().cast())).map(|f| f as *mut c_void) }
    })
}
