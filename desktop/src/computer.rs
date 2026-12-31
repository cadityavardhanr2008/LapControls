//! Everything this computer can measure about itself.
use crate::hub::Hub;
use crate::later::later;
use crate::os;
use crate::settings::Tile;
use serde_json::{Map, Value, json};
use std::collections::{HashMap, VecDeque};
use std::net::{SocketAddr, TcpStream};
use std::path::Path;
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};
use sysinfo::{Components, DiskRefreshKind, Disks, MemoryRefreshKind, Networks, Pid, ProcessRefreshKind, ProcessesToUpdate, Signal, System, UpdateKind};

/// How many points a line gets, and how many seconds of every number are remembered for it.
const POINTS: usize = 120;
const HOUR: usize = 3600;

/// One number for every second.
struct Past {
    last: Instant,
    /// how many there have been, so that averages always cover the same seconds
    count: usize,
    values: VecDeque<f32>,
}

pub struct Computer {
    hub: Arc<Hub>,
    system: System,
    networks: Networks,
    disks: Disks,
    /// when each part was read last, and what it said
    read: HashMap<&'static str, (Instant, Value)>,
    past: HashMap<String, Past>,
}

/// Tenths are enough: a number that only trembles behind the point is not news for the panel.
fn tenth(v: f64) -> f64 {
    (v * 10.0).round() / 10.0
}

/// The same reading can be about one drive, one core or one sensor.
fn key(what: &str, o: &Map<String, Value>) -> String {
    let part = match what {
        "core" => &o.get("core"),
        "disk" => &o.get("drive"),
        "sensor" => &o.get("sensor"),
        _ => &None,
    };
    part.map_or_else(|| what.into(), |part| format!("{what} {part}"))
}

impl Computer {
    pub fn new(hub: &Arc<Hub>) -> Result<Self, sysinfo::Error> {
        let (system, networks, disks) = (System::new()?, Networks::new_with_refreshed_list()?, Disks::new_with_refreshed_list()?);
        Ok(Self { hub: hub.clone(), system, networks, disks, read: HashMap::new(), past: HashMap::new() })
    }

    pub fn reading(&mut self, tile: &Tile) -> Option<Value> {
        let o = &tile.options;
        Some(match tile.kind.as_str() {
            "reading" => {
                let what = o.get("what").and_then(Value::as_str).unwrap_or("cpu");
                let mut now = self.metric(what, o)?;
                if o.get("style").is_some_and(|s| s == "chart") {
                    now["past"] = self.line(what, o);
                }
                now
            }
            "chart" => {
                let lines = lines(tile).into_iter().filter_map(|what| {
                    let mut now = self.metric(&what, o)?;
                    (now["past"], now["what"]) = (self.line(&what, o), json!(what));
                    Some(now)
                });
                json!({ "lines": lines.collect::<Vec<_>>() })
            }
            "memory" => self.memory(),
            "storage" => self.metric("disk", o)?,
            "network" => json!({ "down": self.network()["down"], "up": self.network()["up"], "past": [self.line("down", o), self.line("up", o)] }),
            "meters" => json!({ "memory": self.memory(), "disks": self.disks() }),
            "processor" => {
                let mut all = self.processor();
                (all["heat"], all["up"]) = (self.heat()["chip"].clone(), json!(System::uptime().ok()));
                all
            }
            "graphics" => {
                let mut all = self.fresh("gpu", 1, |_, _| os::graphics());
                all["heat"] = self.heat()["chip"].clone();
                all
            }
            "processes" => self.processes(o),
            "battery" | "care" => self.battery().filter(|b| !b.is_null()).unwrap_or(json!({ "problem": "This computer has no battery" })),
            "batteries" => self.batteries(),
            "pet" => json!({ "busy": (self.processor()["load"].as_f64()? / 10.0).round() / 10.0 }),
            _ => return None,
        })
    }

    /// Remembers what a tile that draws a line wants to know, also while its page is not the one on the screen.
    pub fn note(&mut self, tile: &Tile) {
        for what in lines(tile) {
            let key = key(&what, &tile.options);
            let due = self.past.get(&key).is_none_or(|p| p.last.elapsed() >= Duration::from_millis(900));
            if let Some(value) = due.then(|| self.metric(&what, &tile.options)).flatten().and_then(|m| m["value"].as_f64()) {
                let past = self.past.entry(key).or_insert_with(|| Past { last: Instant::now(), count: 0, values: VecDeque::new() });
                (past.last, past.count) = (Instant::now(), past.count + 1);
                past.values.push_back(value as f32);
                if past.values.len() > HOUR {
                    past.values.pop_front();
                }
            }
        }
    }

    /// The last minutes of a number, as at most 120 points.
    fn line(&self, what: &str, o: &Map<String, Value>) -> Value {
        let span = o.get("span").and_then(|s| s.as_u64().or_else(|| s.as_str()?.parse().ok())).unwrap_or(120).clamp(60, HOUR as u64) as usize;
        let Some(past) = self.past.get(&key(what, o)) else { return json!([]) };
        let (step, skip) = (span.div_ceil(POINTS), past.values.len().saturating_sub(span));
        let first = past.count - past.values.len() + skip;
        let mut groups: Vec<(usize, f64, f64)> = vec![];
        for (n, v) in past.values.iter().skip(skip).enumerate() {
            let group = (first + n) / step;
            match groups.last_mut().filter(|g| g.0 == group) {
                Some(g) => (g.1, g.2) = (g.1 + f64::from(*v), g.2 + 1.0),
                None => groups.push((group, f64::from(*v), 1.0)),
            }
        }
        groups.iter().map(|(_, sum, n)| sum / n).map(|v| if v.abs() < 1000.0 { tenth(v) } else { v.round() }).collect()
    }

    /// One number: {value, top, ...} and whatever words need. Units and names are the panel's business.
    /// A reading for rules, in units people write: percent of what there is, and megabits a second.
    pub fn plain(&mut self, what: &str) -> Option<Value> {
        let mut now = self.metric(what, &Map::new())?;
        let value = now["value"].as_f64()?;
        now["value"] = json!(match what {
            "ram" | "swap" | "disk" | "vram" => value * 100.0 / now["top"].as_f64().filter(|t| *t > 0.0)?,
            "down" | "up" => value * 8e-6,
            _ => value,
        });
        Some(now)
    }

    fn metric(&mut self, what: &str, o: &Map<String, Value>) -> Option<Value> {
        let value = match what {
            "cpu" => json!({ "value": self.processor()["load"], "top": 100, "name": self.processor()["name"] }),
            "core" => json!({ "value": self.processor()["cores"].get(o.get("core").and_then(Value::as_u64).unwrap_or(1).max(1) as usize - 1)?, "top": 100 }),
            "load" => json!({ "value": self.processor()["busy"][0], "top": self.processor()["cores"].as_array()?.len() }),
            "heat" => json!({ "value": self.heat()["chip"].as_f64()?, "top": 110 }),
            "sensor" => {
                let (heat, want) = (self.heat(), o.get("sensor").and_then(Value::as_str).unwrap_or_default());
                let all = heat["all"].as_object()?;
                json!({ "value": all.get(want).or(all.values().next())?.as_f64()?, "top": 110 })
            }
            "gpu" => {
                let gpu = self.fresh("gpu", 1, |_, _| os::graphics());
                json!({ "value": gpu["load"].as_f64()?, "top": 100, "name": gpu["name"] })
            }
            "vram" => {
                let gpu = self.fresh("gpu", 1, |_, _| os::graphics());
                json!({ "value": gpu["used"].as_f64()?, "top": gpu["total"] })
            }
            "ram" => json!({ "value": self.memory()["used"], "top": self.memory()["total"] }),
            "swap" => json!({ "value": self.memory()["swap"], "top": self.memory()["swapTotal"] }),
            "disk" => {
                let (disks, want) = (self.disks(), o.get("drive").and_then(Value::as_str).unwrap_or_default());
                let all = disks.as_array()?;
                let d = all.iter().find(|d| !want.is_empty() && (d["name"] == want || d["at"] == want)).or(all.first())?;
                json!({ "value": d["used"], "top": d["total"], "name": d["name"] })
            }
            "read" | "write" => json!({ "value": self.traffic()[what] }),
            "down" | "up" => json!({ "value": self.network()[what] }),
            "ping" => json!({ "value": self.ping()?["ms"].as_f64()?, "top": 200 }),
            "loss" => json!({ "value": self.ping()?["loss"], "top": 100 }),
            "battery" => {
                let b = self.battery().filter(|b| !b.is_null())?;
                json!({ "value": b["level"], "top": 100, "charging": b["charging"], "plugged": b["plugged"], "left": b["left"] })
            }
            "watts" => json!({ "value": self.power()["watts"].as_f64()?, "top": 100 }),
            "fan" => json!({ "value": self.power()["fans"][0][0].as_f64()?, "top": self.power()["fans"][0][1] }),
            "uptime" => json!({ "value": System::uptime().ok()? }),
            _ => return None,
        };
        Some(value)
    }

    /// Reads a part of the computer, unless that was done moments ago: several tiles can show the same.
    fn fresh(&mut self, part: &'static str, seconds: u64, read: impl FnOnce(&mut Self, f64) -> Value) -> Value {
        let before = self.read.get(part).map(|(at, _)| at.elapsed());
        if let (Some(before), Some((_, value))) = (before, self.read.get(part))
            && before < Duration::from_millis(seconds * 1000 - 100)
        {
            return value.clone();
        }
        let value = read(self, before.map_or(0.0, |d| d.as_secs_f64()));
        self.read.insert(part, (Instant::now(), value.clone()));
        value
    }

    fn processor(&mut self) -> Value {
        self.fresh("cpu", 1, |s, _| {
            s.system.refresh_cpu_usage();
            let (cores, busy) = (s.system.cpus(), System::load_average());
            json!({
                "load": tenth(s.system.global_cpu_usage().into()), "cores": cores.iter().map(|c| c.usage().round()).collect::<Vec<_>>(),
                "name": cores.first().map(|c| c.brand()), "slow": os::slow_cores(), "busy": busy.map(|b| [tenth(b.one), tenth(b.five), tenth(b.fifteen)]).ok(),
            })
        })
    }

    fn memory(&mut self) -> Value {
        self.fresh("memory", 1, |s, _| {
            s.system.refresh_memory_specifics(MemoryRefreshKind::everything());
            // rounded to 10 MB, or it would be news every second
            let round = |bytes: u64| bytes / 10_485_760 * 10_485_760;
            json!({ "used": round(s.system.used_memory()), "total": s.system.total_memory(), "swap": round(s.system.used_swap()), "swapTotal": s.system.total_swap() })
        })
    }

    fn disks(&mut self) -> Value {
        self.fresh("disks", 20, |s, _| {
            s.disks.refresh_specifics(true, DiskRefreshKind::nothing().with_storage());
            drives(&s.disks).into()
        })
    }

    fn traffic(&mut self) -> Value {
        self.fresh("traffic", 1, |s, seconds| {
            s.disks.refresh_specifics(false, DiskRefreshKind::nothing().with_io_usage());
            // the parts of one disk all count the same bytes, so only the largest number is right
            let most = s.disks.iter().map(|d| d.usage()).fold((0, 0), |(r, w), u| (r.max(u.read_bytes), w.max(u.written_bytes)));
            let speed = |bytes: u64| if seconds > 0.0 { (bytes as f64 / seconds).round() } else { 0.0 };
            json!({ "read": speed(most.0), "write": speed(most.1) })
        })
    }

    /// Bits in a second.
    fn network(&mut self) -> Value {
        self.fresh("network", 1, |s, seconds| {
            s.networks.refresh(true);
            let real = s.networks.iter().filter(|(name, _)| os::real_card(&name.to_string_lossy()));
            let (down, up) = real.fold((0, 0), |(d, u), (_, n)| (d + n.received(), u + n.transmitted()));
            // the first time, and after a long break, there is nothing to divide by yet
            let speed = |bytes: u64| if seconds > 0.0 { (bytes as f64 * 8.0 / seconds).round() } else { 0.0 };
            json!({ "down": speed(down), "up": speed(up) })
        })
    }

    /// Asking all sensors takes a tenth of a second, so that happens out of the way.
    fn heat(&mut self) -> Arc<Value> {
        later(&self.hub, "heat", Duration::from_secs(4), || {
            let real = sensors()?;
            let chip: Vec<f64> = real.iter().filter(|(name, _)| ["tdie", "CPU", "Tctl", "Package"].iter().any(|n| name.contains(n))).map(|(_, t)| *t).collect();
            Ok(json!({ "chip": (!chip.is_empty()).then(|| (chip.iter().sum::<f64>() / chip.len() as f64).round()), "all": real.into_iter().collect::<HashMap<_, _>>() }))
        })
        .map_or_else(Default::default, |(_, v)| v)
    }

    fn power(&mut self) -> Value {
        self.fresh("power", 2, |_, _| os::power())
    }

    /// Nothing at all for a computer without one.
    fn battery(&mut self) -> Option<Value> {
        Some(self.fresh("battery", 5, |_, _| os::battery()))
    }

    /// How long a far-away server takes to pick up, and how often it did not lately.
    fn ping(&mut self) -> Option<Arc<Value>> {
        static LATELY: Mutex<VecDeque<bool>> = Mutex::new(VecDeque::new());
        later(&self.hub, "ping", Duration::from_secs(5), || {
            let start = Instant::now();
            let there = TcpStream::connect_timeout(&SocketAddr::from(([1, 1, 1, 1], 443)), Duration::from_secs(3)).is_ok();
            let mut lately = LATELY.lock().unwrap_or_else(|broken| broken.into_inner());
            lately.push_back(there);
            if lately.len() > 60 {
                lately.pop_front();
            }
            let lost = lately.iter().filter(|ok| !**ok).count() * 100 / lately.len();
            Ok(json!({ "ms": there.then(|| start.elapsed().as_millis() as u64), "loss": lost }))
        })
        .map(|(_, v)| v)
    }

    fn processes(&mut self, o: &Map<String, Value>) -> Value {
        let all = self.fresh("processes", 2, |s, _| {
            let what = ProcessRefreshKind::nothing().with_cpu().with_memory().with_exe(UpdateKind::OnlyIfNotSet);
            s.system.refresh_processes_specifics(ProcessesToUpdate::All, true, what);
            let one = |(pid, p): (&Pid, &sysinfo::Process)| {
                let app = p.exe().and_then(|e| e.ancestors().filter(|a| a.extension().is_some_and(|x| x == "app")).last()).map(|a| a.to_string_lossy());
                json!({ "pid": pid.as_u32(), "name": p.name().to_string_lossy(), "app": app, "cpu": p.cpu_usage().round(), "memory": p.memory() / 1_048_576 * 1_048_576 })
            };
            s.system.processes().iter().filter(|(_, p)| p.thread_kind().is_none()).map(one).collect()
        });
        let (by, group) = (o.get("sort").and_then(Value::as_str).unwrap_or("cpu"), o.get("group").and_then(Value::as_bool) != Some(false));
        let mut list: Vec<Value> = all.as_array().cloned().unwrap_or_default();
        if group {
            let mut apps: HashMap<String, Value> = HashMap::new();
            for p in list {
                let id = p["app"].as_str().map_or_else(|| p["pid"].to_string(), String::from);
                match apps.get_mut(&id) {
                    Some(a) => {
                        a["cpu"] = json!(a["cpu"].as_f64().unwrap_or(0.0) + p["cpu"].as_f64().unwrap_or(0.0));
                        a["memory"] = json!(a["memory"].as_u64().unwrap_or(0) + p["memory"].as_u64().unwrap_or(0));
                        a["count"] = json!(a["count"].as_u64().unwrap_or(1) + 1);
                    }
                    None => {
                        let mut p = p;
                        if let Some(stem) = p["app"].as_str().and_then(|a| Path::new(a).file_stem()) {
                            p["name"] = json!(stem.to_string_lossy());
                        }
                        apps.insert(id, p);
                    }
                }
            }
            list = apps.into_values().collect();
        }
        let size = |p: &Value| p[by].as_f64().unwrap_or(0.0);
        list.sort_by(|a, b| size(b).total_cmp(&size(a)).then_with(|| a["pid"].as_u64().cmp(&b["pid"].as_u64())));
        list.truncate(40);
        json!({ "list": list, "count": all.as_array().map(Vec::len) })
    }

    fn batteries(&mut self) -> Value {
        let mut all: Vec<Value> = self.battery().filter(|b| !b.is_null()).map(|b| json!({ "name": os::NAME, "icon": "laptop", "level": b["level"], "charging": b["charging"] })).into_iter().collect();
        all.extend(self.hub.read().batteries());
        let more = later(&self.hub, "batteries", Duration::from_secs(60), || Ok([os::accessories(), crate::devices::batteries()].concat().into()));
        for one in more.iter().flat_map(|(_, v)| v.as_array().into_iter().flatten()) {
            if !all.iter().any(|a| a["name"] == one["name"]) {
                all.push(one.clone());
            }
        }
        json!({ "list": all })
    }
}

/// The computer's own disk first, then what is plugged in. The hidden parts of a disk are left out.
pub fn drives(all: &Disks) -> Vec<Value> {
    let shown = |d: &&sysinfo::Disk| d.mount_point() == Path::new("/") || !d.mount_point().starts_with("/System/Volumes") && d.total_space() > 1 << 28;
    let mut all: Vec<_> = all.iter().filter(shown).collect();
    all.sort_by_key(|d| d.mount_point() != Path::new("/"));
    // on Windows most drives have no name of their own
    let name = |d: &sysinfo::Disk| Some(d.name().to_string_lossy().into_owned()).filter(|n| !n.is_empty()).unwrap_or_else(|| d.mount_point().to_string_lossy().trim_end_matches('\\').into());
    let one = |d: &sysinfo::Disk| json!({ "name": name(d), "at": d.mount_point().to_string_lossy(), "total": d.total_space(), "used": d.total_space().saturating_sub(d.available_space()) });
    all.into_iter().map(one).collect()
}

/// Every temperature sensor that says something sensible.
pub fn sensors() -> Result<Vec<(String, f64)>, String> {
    let all = Components::new_with_refreshed_list().map_err(|e| e.to_string())?;
    Ok(all.iter().filter_map(|c| Some((c.label().to_string(), tenth(c.temperature()?.into())))).filter(|(_, t)| (1.0..150.0).contains(t)).collect())
}

/// What a tile draws as lines over time.
fn lines(tile: &Tile) -> Vec<String> {
    let text = |name: &str| tile.options.get(name).and_then(Value::as_str);
    match tile.kind.as_str() {
        "network" => vec!["down".into(), "up".into()],
        "reading" if text("style") == Some("chart") => vec![text("what").unwrap_or("cpu").into()],
        "chart" => match tile.options.get("series").and_then(Value::as_array) {
            Some(all) => all.iter().filter_map(Value::as_str).map(String::from).collect(),
            None => vec!["cpu".into(), "ram".into()],
        },
        _ => vec![],
    }
}

/// Asks a process to stop. Its name has to match too: by the time of the tap, the number may belong to another one.
pub fn end(pid: u32, name: &str) -> Result<Value, String> {
    let (pid, mut system) = (Pid::from_u32(pid), System::new().map_err(|e| e.to_string())?);
    system.refresh_processes_specifics(ProcessesToUpdate::Some(&[pid]), true, ProcessRefreshKind::nothing());
    let process = system.process(pid).filter(|p| p.name().to_string_lossy() == name).ok_or("It has already ended")?;
    if pid.as_u32() < 2 || pid.as_u32() == std::process::id() || !process.kill_with(Signal::Term).unwrap_or_else(|| process.kill()) {
        return Err("Your computer doesn’t allow that".into());
    }
    Ok(Value::Null)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::settings::Settings;

    fn tile(kind: &str, options: Value) -> Tile {
        Tile { id: "t".into(), kind: kind.into(), options: options.as_object().unwrap().clone(), ..Tile::default() }
    }

    #[test]
    fn a_line_keeps_its_points_in_place_while_time_goes_on() {
        let hub = Hub::new(Settings::default(), || {});
        let mut computer = Computer::new(&hub).unwrap();
        computer.past.insert("cpu".into(), Past { last: Instant::now(), count: 700, values: (100..700).map(|n| n as f32).collect() });
        let span = |s: u64| json!({ "span": s }).as_object().unwrap().clone();
        let two_minutes = computer.line("cpu", &span(120));
        assert_eq!((two_minutes.as_array().unwrap().len(), &two_minutes[119]), (120, &json!(699.0)));
        let ten = computer.line("cpu", &span(600));
        assert_eq!((ten.as_array().unwrap().len(), &ten[0]), (120, &json!(102.0)));
        let past = computer.past.get_mut("cpu").unwrap();
        past.values.push_back(700.0);
        past.count += 1;
        let next = computer.line("cpu", &span(600));
        assert_eq!(next[50], ten[50], "older points do not move");
        assert_eq!(computer.line("other", &span(600)), json!([]));
    }

    #[test]
    fn this_computer_can_be_measured() {
        let hub = Hub::new(Settings::default(), || {});
        let mut computer = Computer::new(&hub).unwrap();
        let mut at = |kind: &str, options: Value| computer.reading(&tile(kind, options));
        at("processor", json!({}));
        std::thread::sleep(Duration::from_millis(1000));
        let cpu = at("processor", json!({})).unwrap();
        assert!((0.0..=100.0).contains(&cpu["load"].as_f64().unwrap()) && !cpu["cores"].as_array().unwrap().is_empty(), "{cpu}");
        let memory = at("memory", json!({})).unwrap();
        assert!(memory["used"].as_u64().unwrap() > 1 << 28 && memory["total"].as_u64() > memory["used"].as_u64(), "{memory}");
        let disk = at("reading", json!({ "what": "disk" })).unwrap();
        assert!(disk["value"].as_u64().unwrap() > 0 && disk["top"].as_u64() > disk["value"].as_u64(), "{disk}");
        let list = at("processes", json!({ "group": true, "sort": "memory" })).unwrap();
        let sizes: Vec<_> = list["list"].as_array().unwrap().iter().map(|p| p["memory"].as_u64().unwrap()).collect();
        assert!(sizes.len() > 3 && sizes.is_sorted_by(|a, b| a >= b), "{sizes:?}");
        assert!(at("reading", json!({ "what": "nonsense" })).is_none() && at("clock", json!({})).is_none());
    }

    #[test]
    #[cfg_attr(windows, ignore = "uses programs that macOS and Linux have")]
    fn only_the_process_that_was_meant_is_ended() {
        let mut child = std::process::Command::new("/bin/sleep").arg("30").spawn().unwrap();
        assert!(end(child.id(), "something else").is_err());
        assert!(child.try_wait().unwrap().is_none());
        end(child.id(), "sleep").unwrap();
        assert!(!child.wait().unwrap().success());
        assert!(end(1, "launchd").is_err());
    }
}
