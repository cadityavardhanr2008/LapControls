//! What Windows does with sound: volume, balance, where it plays, the microphone and the camera.
use super::apps::{file_of, short};
use super::{Sounding, Way, com, looks, registry, registry_inside, taken};
use crate::later;
use std::process::Command;
use std::sync::Once;
use std::sync::atomic::{AtomicBool, Ordering::Relaxed};
use windows::Win32::Devices::FunctionDiscovery::{PKEY_Device_DeviceDesc, PKEY_Device_EnumeratorName, PKEY_Device_FriendlyName};
use windows::Win32::Foundation::PROPERTYKEY;
use windows::Win32::Media::Audio::Endpoints::{IAudioEndpointVolume, IAudioEndpointVolumeCallback, IAudioEndpointVolumeCallback_Impl};
use windows::Win32::Media::Audio::*;
use windows::Win32::Media::Speech::{ISpVoice, SPF_DEFAULT, SPF_IS_NOT_XML, SpVoice};
use windows::Win32::System::Com::{CLSCTX_ALL, CoCreateInstance, STGM_READ};
use windows::Win32::System::Registry::HKEY_CURRENT_USER;
use windows::core::{GUID, HRESULT, HSTRING, IUnknown, Interface, PCWSTR, implement};

pub(super) fn all() -> Option<IMMDeviceEnumerator> {
    com();
    // SAFETY: makes one of Windows' own objects
    unsafe { CoCreateInstance(&MMDeviceEnumerator, None, CLSCTX_ALL).ok() }
}

fn side(input: bool) -> EDataFlow {
    if input { eCapture } else { eRender }
}

/// The output or microphone in use.
pub(super) fn in_use(input: bool) -> Option<IMMDevice> {
    // SAFETY: only asks
    unsafe { all()?.GetDefaultAudioEndpoint(side(input), eConsole).ok() }
}

/// Every output or microphone that is there.
pub(super) fn devices(input: bool) -> Vec<IMMDevice> {
    let list = || {
        // SAFETY: only asks
        unsafe {
            let all = all()?.EnumAudioEndpoints(side(input), DEVICE_STATE_ACTIVE).ok()?;
            Some((0..all.GetCount().ok()?).filter_map(|n| all.Item(n).ok()).collect())
        }
    };
    list().unwrap_or_default()
}

fn device(uid: &str) -> Option<IMMDevice> {
    // SAFETY: the words outlive the call
    unsafe { all()?.GetDevice(&HSTRING::from(uid)).ok() }
}

pub(super) fn uid(d: &IMMDevice) -> String {
    // SAFETY: only asks; `taken` gives the words back
    unsafe { d.GetId().map(taken).unwrap_or_default() }
}

fn knob(d: &IMMDevice) -> Option<IAudioEndpointVolume> {
    // SAFETY: only asks
    unsafe { d.Activate(CLSCTX_ALL, None).ok() }
}

fn level(knob: &IAudioEndpointVolume) -> Option<u8> {
    // SAFETY: only asks
    unsafe { Some(if knob.GetMute().ok()?.as_bool() { 0 } else { (knob.GetMasterVolumeLevelScalar().ok()? * 100.0).round() as u8 }) }
}

fn set_level(knob: &IAudioEndpointVolume, percent: u8) -> bool {
    // SAFETY: plain numbers
    unsafe {
        if percent > 0 { _ = knob.SetMute(false, std::ptr::null()) }
        knob.SetMasterVolumeLevelScalar(f32::from(percent.min(100)) / 100.0, std::ptr::null()).is_ok()
    }
}

/// 0 to 100, or nothing when there is no output.
pub fn volume() -> Option<u8> {
    level(&knob(&in_use(false)?)?)
}

pub fn set_volume(percent: u8) -> bool {
    in_use(false).and_then(|d| knob(&d)).is_some_and(|k| set_level(&k, percent))
}

type Wake = std::sync::Arc<dyn Fn() + Send + Sync>;

/// Hears when somebody turns the volume, and when the sound goes somewhere else.
#[implement(IAudioEndpointVolumeCallback, IMMNotificationClient)]
struct Ear(Wake);

impl IAudioEndpointVolumeCallback_Impl for Ear_Impl {
    fn OnNotify(&self, _: *mut AUDIO_VOLUME_NOTIFICATION_DATA) -> windows::core::Result<()> {
        (self.0)();
        Ok(())
    }
}

impl IMMNotificationClient_Impl for Ear_Impl {
    fn OnDeviceStateChanged(&self, _: &PCWSTR, _: DEVICE_STATE) -> windows::core::Result<()> {
        (self.0)();
        Ok(())
    }
    fn OnDeviceAdded(&self, _: &PCWSTR) -> windows::core::Result<()> {
        Ok(())
    }
    fn OnDeviceRemoved(&self, _: &PCWSTR) -> windows::core::Result<()> {
        Ok(())
    }
    fn OnDefaultDeviceChanged(&self, _: EDataFlow, _: ERole, _: &PCWSTR) -> windows::core::Result<()> {
        CHANGED.store(true, Relaxed);
        (self.0)();
        Ok(())
    }
    fn OnPropertyValueChanged(&self, _: &PCWSTR, _: &PROPERTYKEY) -> windows::core::Result<()> {
        Ok(())
    }
}

/// There is another output now, whose volume has to be listened to.
static CHANGED: AtomicBool = AtomicBool::new(true);

/// Calls `wake` as soon as somebody turns the volume, mutes, or plays on something else, with whatever they do it.
pub fn hear_volume(wake: impl Fn() + Send + Sync + 'static) {
    static ON: Once = Once::new();
    ON.call_once(|| drop(std::thread::spawn(move || {
        let wake: Wake = std::sync::Arc::new(wake);
        let Some(all) = all() else { return };
        let ear: IMMNotificationClient = Ear(wake.clone()).into();
        // SAFETY: both stay for as long as this thread, which never ends
        unsafe { _ = all.RegisterEndpointNotificationCallback(&ear) };
        let mut now: Option<(IAudioEndpointVolume, IAudioEndpointVolumeCallback)> = None;
        loop {
            if CHANGED.swap(false, Relaxed) {
                // SAFETY: takes back exactly what was given
                if let Some((knob, ear)) = now.take() { unsafe { _ = knob.UnregisterControlChangeNotify(&ear) } }
                now = in_use(false).and_then(|d| knob(&d)).map(|k| (k, Ear(wake.clone()).into()));
                // SAFETY: `now` keeps both
                if let Some((knob, ear)) = &now { unsafe { _ = knob.RegisterControlChangeNotify(ear) } }
            }
            std::thread::sleep(std::time::Duration::from_millis(500));
        }
    })));
}

fn about(d: &IMMDevice, key: &PROPERTYKEY) -> String {
    // SAFETY: only asks
    unsafe { d.OpenPropertyStore(STGM_READ).and_then(|s| s.GetValue(key)).map(|v| v.to_string()).unwrap_or_default() }
}

fn way(d: &IMMDevice, input: bool, on: bool) -> Way {
    let (name, maker, plug) = (about(d, &PKEY_Device_FriendlyName), about(d, &PKEY_Device_EnumeratorName), about(d, &PKEY_Device_DeviceDesc));
    let form = about(d, &PKEY_AudioEndpoint_FormFactor).parse::<i32>().unwrap_or(-1);
    let how = how(&maker, form);
    // Windows writes "Headphones (Mira's Buds3 Pro)", where the name is what counts
    let short = name.split_once(" (").and_then(|(_, n)| n.strip_suffix(')')).filter(|_| how == "Bluetooth" || how == "USB").unwrap_or(&name).to_string();
    let icon = if input { "mic" } else { looks(&short, how, how.is_empty()) };
    Way { uid: uid(d), name: if short.is_empty() { plug } else { short }, icon, how, on, level: knob(d).and_then(|k| level(&k)) }
}

fn how(maker: &str, form: i32) -> &'static str {
    match maker {
        m if m.starts_with("BTH") => "Bluetooth",
        _ if form == DigitalAudioDisplayDevice.0 => "Screen",
        "USB" => "USB",
        _ if form == Headphones.0 || form == Headset.0 => "Cable",
        _ => "",
    }
}

/// Every output, or every microphone.
pub fn ways(input: bool) -> Vec<Way> {
    let now = in_use(input).map(|d| uid(&d));
    devices(input).iter().map(|d| way(d, input, now == Some(uid(d)))).collect()
}

/// Where this laptop plays right now.
pub fn playing_on() -> Option<Way> {
    Some(way(&in_use(false)?, false, true))
}

/// Windows shows this choice only in its own settings. Every program that switches outputs does it with this object, which has no name in the documents.
pub fn choose_way(uid: &str, _: bool) -> bool {
    const POLICY: GUID = GUID::from_u128(0x870af99c_171d_4f9e_af0d_e63df40c2bc9);
    const CONFIG: GUID = GUID::from_u128(0xf8679f50_850a_41cf_9c72_430f290290c8);
    /// `SetDefaultEndpoint`, behind the three every object has and ten others
    const PLACE: usize = 13;
    type Set = unsafe extern "system" fn(*mut std::ffi::c_void, PCWSTR, ERole) -> HRESULT;
    if device(uid).is_none() {
        return false;
    }
    let uid = HSTRING::from(uid);
    // SAFETY: the object says itself that it is of this kind, whose list of functions hasn't changed since Windows 7; it is let go again
    unsafe {
        let Ok(one) = CoCreateInstance::<_, IUnknown>(&POLICY, None, CLSCTX_ALL) else { return false };
        let mut config = std::ptr::null_mut();
        if one.query(&CONFIG, &mut config).is_err() || config.is_null() {
            return false;
        }
        let set: Set = std::mem::transmute(*(*config.cast::<*const usize>()).add(PLACE));
        let done = [eConsole, eMultimedia, eCommunications].into_iter().filter(|role| set(config, PCWSTR(uid.as_ptr()), *role).is_ok()).count() == 3;
        drop(IUnknown::from_raw(config));
        done
    }
}

pub fn set_way(uid: &str, _: bool, percent: u8) -> bool {
    device(uid).and_then(|d| knob(&d)).is_some_and(|k| set_level(&k, percent))
}

/// Mutes, or unmutes, the output in use.
pub fn mute(on: bool) -> bool {
    // SAFETY: a plain number
    in_use(false).and_then(|d| knob(&d)).is_some_and(|k| unsafe { k.SetMute(on, std::ptr::null()).is_ok() })
}

pub fn muted() -> bool {
    // SAFETY: only asks
    in_use(false).and_then(|d| knob(&d)).is_some_and(|k| unsafe { k.GetMute().is_ok_and(|m| m.as_bool()) })
}

/// -100 is all left, 100 all right. Nothing for an output that can't lean to one side.
pub fn balance() -> Option<i32> {
    let k = knob(&in_use(false)?)?;
    // SAFETY: only asks
    let [left, right] = unsafe {
        if k.GetChannelCount().ok()? != 2 { return None }
        [k.GetChannelVolumeLevelScalar(0).ok()?, k.GetChannelVolumeLevelScalar(1).ok()?]
    };
    let most = left.max(right);
    Some(if most <= 0.0 { 0 } else if left > right { ((right / most - 1.0) * 100.0).round() as i32 } else { ((1.0 - left / most) * 100.0).round() as i32 })
}

pub fn set_balance(to: i32) -> bool {
    let set = || {
        let (k, to) = (knob(&in_use(false)?)?, to.clamp(-100, 100) as f32 / 100.0);
        // SAFETY: plain numbers
        unsafe {
            let loud = k.GetMasterVolumeLevelScalar().ok()?;
            k.SetChannelVolumeLevelScalar(0, loud * (1.0 - to).min(1.0), std::ptr::null()).ok()?;
            k.SetChannelVolumeLevelScalar(1, loud * (1.0 + to).min(1.0), std::ptr::null()).ok()
        }
    };
    set().is_some()
}

/// Is the microphone in use silenced? Nothing when there is none.
pub fn mic_off() -> Option<bool> {
    // SAFETY: only asks
    unsafe { Some(knob(&in_use(true)?)?.GetMute().ok()?.as_bool()) }
}

/// It was this program that silenced them.
static SILENT: AtomicBool = AtomicBool::new(false);

/// Called when LapControls ends: nothing that it changed for itself may stay behind.
pub fn free_mic() {
    if SILENT.load(Relaxed) && mic_off() == Some(true) {
        set_mic(false);
    }
    super::mixer::let_go();
}

/// Silences every microphone, or lets them all hear again.
pub fn set_mic(off: bool) -> bool {
    SILENT.store(off, Relaxed);
    for mic in devices(true).iter().filter_map(knob) {
        // SAFETY: a plain number
        unsafe { _ = mic.SetMute(off, std::ptr::null()) };
    }
    mic_off() == Some(off)
}

/// What programs do with one output or microphone: which process, its own volume, and whether it is heard this moment.
pub(super) fn streams(d: &IMMDevice) -> Vec<(u32, ISimpleAudioVolume, bool)> {
    let list = || {
        // SAFETY: only asks
        unsafe {
            let all = d.Activate::<IAudioSessionManager2>(CLSCTX_ALL, None).ok()?.GetSessionEnumerator().ok()?;
            Some((0..all.GetCount().ok()?).filter_map(|n| {
                let one: IAudioSessionControl2 = all.GetSession(n).ok()?.cast().ok()?;
                let pid = one.GetProcessId().ok().filter(|p| *p != 0 && *p != std::process::id())?;
                let state = one.GetState().ok()?;
                (state != AudioSessionStateExpired).then(|| Some((pid, one.cast().ok()?, state == AudioSessionStateActive)))?
            }).collect())
        }
    };
    list().unwrap_or_default()
}

pub fn sounding() -> Vec<Sounding> {
    let of = |input: bool| devices(input).iter().flat_map(streams).filter(|(.., on)| *on).map(|(pid, ..)| short(&file_of(pid))).filter(|n| !n.is_empty()).collect::<Vec<_>>();
    let one = |bundle: String, plays| Sounding { bundle, plays, hears: !plays };
    of(false).into_iter().map(|b| one(b, true)).chain(of(true).into_iter().map(|b| one(b, false))).collect()
}

/// Who uses "microphone" or "webcam" right now: Windows writes down when each program began and stopped, and 0 for those that haven't yet.
fn users(what: &str) -> Vec<String> {
    let place = format!(r"Software\Microsoft\Windows\CurrentVersion\CapabilityAccessManager\ConsentStore\{what}");
    let busy = |at: &str| registry(HKEY_CURRENT_USER, at, "LastUsedTimeStop").is_some_and(|v| v == 0);
    let store = registry_inside(&place).into_iter().filter(|n| busy(&format!(r"{place}\{n}")));
    // here the program's file is the name of the folder, with # for every \
    let others = registry_inside(&format!(r"{place}\NonPackaged")).into_iter().filter(|n| busy(&format!(r"{place}\NonPackaged\{n}"))).map(|n| n.replace('#', r"\"));
    let own = std::env::current_exe().map(|p| p.to_string_lossy().to_lowercase()).unwrap_or_default();
    store.chain(others).filter(|n| n.to_lowercase() != own).map(|n| short(&n)).collect()
}

/// The programs that listen to a microphone right now.
pub fn listeners() -> Vec<String> {
    users("microphone")
}

/// Whether one of this person's programs has a camera open.
pub fn camera_on() -> bool {
    !users("webcam").is_empty()
}

/// What plays a file, on these outputs at once or where everything plays: LapControls itself. `loud` is 1 for as loud as it is.
pub fn player(file: &str, loud: f64, outs: &[String]) -> Vec<Command> {
    let mut player = later::quiet(std::env::current_exe().unwrap_or_default());
    player.args([super::PLAY_FILE, file, &loud.to_string()]).args(outs);
    vec![player]
}

pub fn say(text: &str) -> Result<(), String> {
    com();
    // SAFETY: the words outlive the call, which waits until all is said
    unsafe {
        CoCreateInstance::<_, ISpVoice>(&SpVoice, None, CLSCTX_ALL).and_then(|v| v.Speak(&HSTRING::from(text), (SPF_DEFAULT.0 | SPF_IS_NOT_XML.0) as u32, None))
    }.map_err(|_| "Windows has no voice to speak with".into())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn outputs_are_told_apart() {
        assert_eq!([how("BTHHFENUM", 5), how("HDAUDIO", 1), how("HDAUDIO", 3), how("HDAUDIO", 9), how("USB", 1)], ["Bluetooth", "", "Cable", "Screen", "USB"]);
    }
}
