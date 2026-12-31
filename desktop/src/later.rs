//! Things that take a while are done out of the way, once for everyone who wants to know, and remembered.
use crate::hub::Hub;
use serde_json::{Value, json};
use std::collections::HashMap;
use std::process::{Command, Stdio};
use std::sync::atomic::{AtomicU64, Ordering::Relaxed};
use std::sync::{Arc, LazyLock, Mutex, MutexGuard};
use std::time::{Duration, Instant};

const DAY: Duration = Duration::from_secs(86400);

#[derive(Default)]
struct Known {
    asked: Option<Instant>,
    busy: bool,
    failed: bool,
    value: Arc<Value>,
    /// a new number for every new value, no two alike
    version: u64,
}

fn known() -> MutexGuard<'static, HashMap<String, Known>> {
    static KNOWN: LazyLock<Mutex<HashMap<String, Known>>> = LazyLock::new(Default::default);
    KNOWN.lock().unwrap_or_else(|broken| broken.into_inner())
}

/// What `work` found last time, and a number that changes when that does. Once it is older than `every`, it is done again.
/// Should it fail, the old answer stays; without one there is `{problem: why}`.
pub fn later(hub: &Arc<Hub>, key: &str, every: Duration, work: impl FnOnce() -> Result<Value, String> + Send + 'static) -> Option<(u64, Arc<Value>)> {
    static VERSION: AtomicU64 = AtomicU64::new(1);
    let mut all = known();
    all.retain(|_, k| k.busy || k.asked.is_some_and(|t| t.elapsed() < DAY));
    let one = all.entry(key.into()).or_default();
    let age = one.asked.map(|t| t.elapsed());
    if !one.busy && age.is_none_or(|age| age >= if one.failed { every.min(Duration::from_secs(60)) } else { every }) {
        (one.busy, one.asked) = (true, Some(Instant::now()));
        let (hub, key) = (hub.clone(), key.to_string());
        std::thread::spawn(move || {
            let got = work();
            let mut all = known();
            let one = all.entry(key).or_default();
            (one.busy, one.failed) = (false, got.is_err());
            let old = !one.value.is_null() && one.value["problem"].is_null();
            let new = match got {
                Ok(new) => Some(new),
                Err(why) => (!old).then(|| json!({ "problem": why })),
            };
            if let Some(new) = new.filter(|new| *new != *one.value) {
                (one.value, one.version) = (Arc::new(new), VERSION.fetch_add(1, Relaxed));
            }
            drop(all);
            hub.hurry();
        });
    }
    (one.version > 0).then(|| (one.version, one.value.clone()))
}

/// Something was just changed there, so what was known about it is old.
pub fn again(key: &str) {
    if let Some(one) = known().get_mut(key) {
        one.asked = None;
    }
}

/// All of it is old.
pub fn all_again() {
    known().values_mut().for_each(|one| one.asked = None);
}

/// Starts a program that nobody sees. Windows would open a black window for each.
pub fn quiet(program: impl AsRef<std::ffi::OsStr>) -> Command {
    #[allow(unused_mut)]
    let mut command = Command::new(program);
    #[cfg(windows)]
    std::os::windows::process::CommandExt::creation_flags(&mut command, 0x0800_0000); // CREATE_NO_WINDOW
    command
}

/// Runs a program and gives what it wrote, or the last line it complained with. It gets `seconds`, then it is stopped.
pub fn run(program: impl AsRef<std::ffi::OsStr>, words: &[&str], seconds: u64) -> Result<String, String> {
    let mut command = quiet(program);
    command.args(words);
    finish(command, seconds)
}

pub fn finish(mut command: Command, seconds: u64) -> Result<String, String> {
    use std::io::Read;
    let mut child = command.stdin(Stdio::null()).stdout(Stdio::piped()).stderr(Stdio::piped()).spawn().map_err(|e| e.to_string())?;
    let read = |from: Option<Box<dyn Read + Send>>| {
        std::thread::spawn(move || {
            let mut all = vec![];
            let _ = from.map(|f| f.take(4 << 20).read_to_end(&mut all));
            String::from_utf8_lossy(&all).into_owned()
        })
    };
    let (out, err) = (read(child.stdout.take().map(|p| Box::new(p) as _)), read(child.stderr.take().map(|p| Box::new(p) as _)));
    let start = Instant::now();
    let status = loop {
        match child.try_wait() {
            Ok(Some(status)) => break status,
            Ok(None) if start.elapsed().as_secs() < seconds => std::thread::sleep(Duration::from_millis(15)),
            _ => {
                let _ = child.kill();
                let _ = child.wait();
                return Err("It took too long".into());
            }
        }
    };
    let (out, err) = (out.join().unwrap_or_default(), err.join().unwrap_or_default());
    if status.success() { Ok(out) } else { Err(out.lines().chain(err.lines()).rfind(|l| !l.trim().is_empty()).unwrap_or("It didn’t work").trim().into()) }
}

/// Where a program is that somebody installed: an app does not always get the terminal's search path.
pub fn program(name: &str) -> Option<std::path::PathBuf> {
    let own = [".docker/bin", ".orbstack/bin", ".local/bin", ".cargo/bin", "bin"].map(|p| crate::tools::home().join(p));
    let path = std::env::var_os("PATH").unwrap_or_default();
    let places = crate::os::PLACES.iter().map(std::path::PathBuf::from).chain(own).chain(std::env::split_paths(&path));
    let name = format!("{name}{}", std::env::consts::EXE_SUFFIX);
    places.map(|p| p.join(&name)).find(|p| p.is_file())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    #[cfg_attr(windows, ignore = "uses programs that macOS and Linux have")]
    fn programs_are_run_stopped_and_heard() {
        assert_eq!(run("/bin/echo", &["a b"], 5).unwrap(), "a b\n");
        assert_eq!(run("/bin/sh", &["-c", "echo one; echo two >&2; exit 3"], 5).unwrap_err(), "two");
        let start = Instant::now();
        assert_eq!(run("/bin/sleep", &["9"], 1).unwrap_err(), "It took too long");
        assert!(start.elapsed().as_secs() < 3);
        assert!(run("/no/such/program", &[], 1).is_err());
        assert!(program("ls").is_some() && program("no-such-program").is_none());
    }
}
