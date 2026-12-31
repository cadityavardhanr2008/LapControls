//! What somebody who writes programs has running: servers that wait for a browser, services, and commands that build and test.
use crate::hub::Hub;
use crate::later::{self, later};
use crate::settings::Tile;
use crate::tools::home;
use crate::{computer, os};
use serde_json::{Value, json};
use std::collections::{HashMap, VecDeque};
use std::io::{BufRead, BufReader};
use std::process::Stdio;
use std::sync::{Arc, LazyLock, Mutex, MutexGuard};
use std::time::{Duration, SystemTime};

pub fn reading(hub: &Arc<Hub>, tile: &Tile) -> Option<Value> {
    let got = match tile.kind.as_str() {
        "servers" => later(hub, "servers", Duration::from_secs(4), servers),
        "services" => {
            let names = tile.options.get("names").and_then(Value::as_str).unwrap_or_default().to_string();
            later(hub, &format!("services {names}"), Duration::from_secs(5), move || services(&names))
        }
        "tasks" => return Some(tasks(tile)),
        _ => return None,
    };
    got.map(|(_, value)| (*value).clone())
}

// ---- servers


fn servers() -> Result<Value, String> {
    let own = home().to_string_lossy().into_owned();
    let list = os::servers()?.into_iter().filter(|(pid, ..)| *pid != std::process::id()).map(|(pid, path, folder, ports)| {
        let last = |of: &str| of.rsplit(['/', '\\']).next().unwrap_or_default().to_string();
        let project = folder.len() > own.len() && folder.starts_with(&own) && os::is_project(&path, &folder);
        json!({ "pid": pid, "name": last(&path), "ports": ports, "folder": if project { last(&folder) } else { String::new() }, "project": project })
    });
    Ok(json!({ "list": list.collect::<Vec<_>>() }))
}

/// Only a server that was in the list can be stopped or opened.
pub fn server(what: &str, value: &Value) -> Result<(), String> {
    let list = servers()?;
    let one = list["list"].as_array().into_iter().flatten().find(|s| s["pid"] == value["pid"]).ok_or("It has already ended")?;
    if what == "stop" {
        return computer::end(value["pid"].as_u64().unwrap_or_default() as u32, one["name"].as_str().unwrap_or_default()).map(|_| later::again("servers"));
    }
    let port = one["ports"].as_array().into_iter().flatten().find(|p| **p == value["port"]).ok_or("Nothing listens there any more")?;
    if os::open(&format!("http://localhost:{port}")) { Ok(()) } else { Err("Your browser didn’t open".into()) }
}

// ---- services

fn services(names: &str) -> Result<Value, String> {
    let wanted: Vec<&str> = names.lines().map(str::trim).filter(|n| !n.is_empty() && !n.starts_with('-')).collect();
    Ok(json!({ "list": os::services(&wanted)? }))
}

pub fn service(names: &str, name: &str, what: &str) -> Result<(), String> {
    let known = services(names)?;
    let one = known["list"].as_array().into_iter().flatten().find(|s| s["name"] == name).ok_or("This service isn’t in the list any more")?;
    if !["start", "stop", "restart"].contains(&what) || name.starts_with('-') {
        return Err(String::new());
    }
    let done = os::service(name, &one["from"], what);
    later::again(&format!("services {names}"));
    done
}

// ---- commands that build, test and tidy
/// How a command did the last time, and what it said at the end.
#[derive(Default)]
struct Run {
    pid: u32,
    state: &'static str,
    start: u64,
    end: u64,
    said: VecDeque<String>,
}

fn runs() -> MutexGuard<'static, HashMap<String, Run>> {
    static RUNS: LazyLock<Mutex<HashMap<String, Run>>> = LazyLock::new(Default::default);
    RUNS.lock().unwrap_or_else(|broken| broken.into_inner())
}

fn now() -> u64 {
    SystemTime::now().duration_since(SystemTime::UNIX_EPOCH).map_or(0, |d| d.as_secs())
}

struct Task<'a> {
    name: &'a str,
    command: &'a str,
    folder: &'a str,
}

impl Task<'_> {
    /// Two tiles with the same command share how it went.
    fn key(&self) -> String {
        format!("{}\n{}", self.folder, self.command)
    }
}

fn items(tile: &Tile) -> impl Iterator<Item = Task<'_>> {
    tile.secret.get("items").and_then(Value::as_array).into_iter().flatten().map(|it| {
        let word = |key: &str| it[key].as_str().unwrap_or_default().trim();
        Task { name: word("name"), command: word("command"), folder: word("folder") }
    })
}

fn tasks(tile: &Tile) -> Value {
    let runs = runs();
    let list = items(tile).map(|task| {
        let run = runs.get(&task.key());
        let name = if task.name.is_empty() { task.command.lines().next().unwrap_or_default() } else { task.name };
        json!({ "name": name, "ready": !task.command.is_empty(), "state": run.map_or("", |r| r.state), "start": run.map(|r| r.start), "end": run.map(|r| r.end), "said": run.map(|r| r.said.iter().cloned().collect::<Vec<_>>().join("\n")) })
    });
    json!({ "list": list.collect::<Vec<_>>() })
}

/// Starts the command with this number, unless it runs already. It may take as long as it wants.
pub fn start(hub: &Arc<Hub>, tile: &Tile, n: usize) -> Result<(), String> {
    let task = items(tile).nth(n).filter(|t| !t.command.is_empty()).ok_or("Write a command in the settings")?;
    let key = task.key();
    let mut all = runs();
    if all.get(&key).is_some_and(|r| r.state == "runs") {
        return Err("It is still running".into());
    }
    let folder = task.folder.strip_prefix('~').map_or_else(|| task.folder.into(), |rest| format!("{}{rest}", home().display()));
    let mut shell = os::shell(task.command);
    shell.current_dir(if folder.is_empty() { home() } else { folder.into() });
    os::apart(&mut shell);
    let mut child = shell.stdin(Stdio::null()).stdout(Stdio::piped()).stderr(Stdio::piped()).spawn().map_err(|_| "It couldn’t start. Is its folder right?")?;
    let (out, err) = (child.stdout.take(), child.stderr.take());
    all.insert(key.clone(), Run { pid: child.id(), state: "runs", start: now(), ..Default::default() });
    drop(all);
    let listen = |from: Box<dyn std::io::Read + Send>| {
        let key = key.clone();
        std::thread::spawn(move || {
            for line in BufReader::new(from).split(b'\n').map_while(Result::ok) {
                if let Some(run) = runs().get_mut(&key) {
                    run.said.push_back(String::from_utf8_lossy(&line).trim_end().chars().take(400).collect());
                    if run.said.len() > 60 {
                        run.said.pop_front();
                    }
                }
            }
        })
    };
    let both = [out.map(|o| listen(Box::new(o))), err.map(|e| listen(Box::new(e)))];
    let hub = hub.clone();
    std::thread::spawn(move || {
        let done = child.wait().is_ok_and(|s| s.success());
        both.into_iter().flatten().for_each(|t| drop(t.join()));
        if let Some(run) = runs().get_mut(&key) {
            (run.end, run.state) = (now(), if run.state == "stopping" { "stopped" } else if done { "done" } else { "failed" });
        }
        hub.hurry();
    });
    Ok(())
}

pub fn stop(tile: &Tile, n: usize) -> Result<(), String> {
    let key = items(tile).nth(n).ok_or("")?.key();
    let mut all = runs();
    let run = all.get_mut(&key).filter(|r| r.state == "runs").ok_or("It isn’t running")?;
    run.state = "stopping";
    os::end_all(run.pid);
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn servers_are_found_by_their_ports() {
        let door = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        let port = door.local_addr().unwrap().port();
        assert!(os::servers().unwrap().iter().any(|(pid, _, _, ports)| *pid == std::process::id() && ports.contains(&port)), "{port}: {:?}", os::servers());
        assert!(servers().unwrap()["list"].is_array());
    }

    #[test]
    #[cfg_attr(windows, ignore = "uses programs that macOS and Linux have")]
    fn a_task_runs_says_how_it_went_and_can_be_stopped() {
        let hub = Hub::new(Default::default(), || {});
        let tile: Tile = serde_json::from_value(json!({ "id": "a", "kind": "tasks", "secret": { "items": [{ "name": "Good", "command": "echo fine; echo bad >&2" }, { "command": "exit 3" }, { "command": "sleep 30 & sleep 30" }, { "command": "" }] } })).unwrap();
        let state = |n: usize| tasks(&tile)["list"][n]["state"].as_str().unwrap().to_string();
        let ends = |n: usize, as_: &str| { for _ in 0..600 { if state(n) == as_ { return } std::thread::sleep(Duration::from_millis(10)) } panic!("{n} is {}", state(n)) };
        (0..3).for_each(|n| start(&hub, &tile, n).unwrap());
        assert!(start(&hub, &tile, 2).is_err() && start(&hub, &tile, 3).is_err() && start(&hub, &tile, 9).is_err());
        ends(0, "done");
        ends(1, "failed");
        let said = tasks(&tile)["list"][0]["said"].as_str().unwrap().to_string();
        assert!(said.contains("fine") && said.contains("bad"));
        assert_eq!(state(2), "runs");
        stop(&tile, 2).unwrap();
        ends(2, "stopped");
        assert!(!tasks(&tile).to_string().contains("command"), "the commands stay here");
    }
}
