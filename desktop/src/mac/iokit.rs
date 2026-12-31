//! macOS's device tree: graphics, battery, keyboards and mice, and the chip that knows fans and power.
use objc2_core_foundation::{CFArray, CFBoolean, CFDictionary, CFMutableDictionary, CFNumber, CFRetained, CFString, CFType};
use objc2_io_kit::{
    IOConnectCallStructMethod, IOIteratorNext, IOObjectRelease, IORegistryEntryCreateCFProperties, IOServiceGetMatchingService, IOServiceGetMatchingServices, IOServiceMatching, IOServiceOpen,
    kIOMainPortDefault,
};
use serde_json::{Map, Value, json};
use std::ffi::CString;
use std::ptr::{NonNull, null_mut};

pub fn json(v: &CFType) -> Value {
    if let Some(text) = v.downcast_ref::<CFString>() {
        json!(text.to_string())
    } else if let Some(yes) = v.downcast_ref::<CFBoolean>() {
        json!(yes.as_bool())
    } else if let Some(n) = v.downcast_ref::<CFNumber>() {
        n.as_i64().map_or_else(|| json!(n.as_f64()), |n| json!(n))
    } else if let Some(list) = v.downcast_ref::<CFArray>() {
        // SAFETY: property lists only hold CF objects
        unsafe { list.cast_unchecked::<CFType>() }.iter().map(|v| json(&v)).collect()
    } else if let Some(d) = v.downcast_ref::<CFDictionary>() {
        // SAFETY: property lists are keyed by strings
        let (keys, values) = unsafe { d.cast_unchecked::<CFString, CFType>() }.to_vecs();
        keys.iter().zip(&values).map(|(k, v)| (k.to_string(), json(v))).collect::<Map<_, _>>().into()
    } else {
        Value::Null
    }
}

/// The properties of everything of this class.
pub fn find(class: &str) -> Vec<Value> {
    let (Ok(class), mut all, mut found) = (CString::new(class), 0, vec![]) else { return vec![] };
    // SAFETY: what is passed outlives the calls, and every object handed over is released once
    unsafe {
        let matching = IOServiceMatching(class.as_ptr()).map(|m| CFRetained::cast_unchecked(m));
        if IOServiceGetMatchingServices(kIOMainPortDefault, matching, &mut all) != 0 {
            return found;
        }
        loop {
            let one = IOIteratorNext(all);
            if one == 0 {
                break;
            }
            let mut properties: *mut CFMutableDictionary = null_mut();
            IORegistryEntryCreateCFProperties(one, &mut properties, None, 0);
            if let Some(p) = NonNull::new(properties) {
                found.push(json(&CFRetained::from_raw(p)));
            }
            IOObjectRelease(one);
        }
        IOObjectRelease(all);
    }
    found
}

/// The chip that runs the fans and measures power. Its values have names of four letters.
pub struct Smc(u32);

#[repr(C)]
#[derive(Clone, Copy, Default)]
struct Question {
    key: u32,
    version: [u8; 8],
    limits: [u32; 4],
    size: u32,
    kind: u32,
    attributes: [u8; 4],
    result: u8,
    status: u8,
    what: u8,
    index: u32,
    bytes: [u8; 32],
}

impl Smc {
    pub fn open() -> Option<Self> {
        let mut door = 0;
        // SAFETY: `door` outlives the call
        let status = unsafe {
            let service = IOServiceGetMatchingService(kIOMainPortDefault, IOServiceMatching(c"AppleSMC".as_ptr()).map(|m| CFRetained::cast_unchecked(m)));
            #[allow(deprecated)] // libc points to another crate for this one number
            IOServiceOpen(service, libc::mach_task_self(), 0, &mut door)
        };
        (status == 0).then_some(Self(door))
    }

    fn ask(&self, question: Question) -> Option<Question> {
        let (mut answer, mut size) = (Question::default(), size_of::<Question>());
        // SAFETY: both structures have the 80 bytes the chip's driver expects, and outlive the call
        let status = unsafe { IOConnectCallStructMethod(self.0, 2, (&raw const question).cast(), size, (&raw mut answer).cast(), &mut size) };
        (status == 0 && answer.result == 0).then_some(answer)
    }

    pub fn read(&self, name: &[u8; 4]) -> Option<f64> {
        let key = u32::from_be_bytes(*name);
        let about = self.ask(Question { key, what: 9, ..Question::default() })?;
        let b = self.ask(Question { key, what: 5, size: about.size, ..Question::default() })?.bytes;
        Some(match &about.kind.to_be_bytes() {
            b"flt " => f32::from_le_bytes([b[0], b[1], b[2], b[3]]).into(),
            b"fpe2" => f64::from(u16::from_be_bytes([b[0], b[1]])) / 4.0,
            b"sp78" => f64::from(i16::from_be_bytes([b[0], b[1]])) / 256.0,
            b"ui8 " => b[0].into(),
            _ => return None,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    #[ignore = "prints what this Mac has"]
    fn shows_what_is_there() {
        let gpu = find("IOAccelerator");
        println!("{} {} cores {}", gpu[0]["model"], gpu[0]["gpu-core-count"], gpu[0]["PerformanceStatistics"]);
        let b = find("AppleSmartBattery");
        println!("battery {} {} {} {}", b[0]["CurrentCapacity"], b[0]["IsCharging"], b[0]["CycleCount"], b[0]["PowerTelemetryData"]["SystemLoad"]);
        let smc = Smc::open().unwrap();
        for key in [b"FNum", b"F0Ac", b"F0Mx", b"F1Ac", b"PSTR", b"PDTR", b"PPBR", b"TB0T"] {
            println!("{} {:?}", String::from_utf8_lossy(key), smc.read(key));
        }
        let start = std::time::Instant::now();
        let mut parts = sysinfo::Components::new_with_refreshed_list().unwrap();
        println!("{} sensors, first look {:?}", parts.len(), start.elapsed());
        let start = std::time::Instant::now();
        parts.refresh(false);
        println!("again {:?}", start.elapsed());
        for c in &parts {
            print!("{}={:?} ", c.label(), c.temperature());
        }
        let start = std::time::Instant::now();
        find("IOAccelerator");
        println!("\nfind {:?}", start.elapsed());
    }
}
