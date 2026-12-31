//! Choices for the settings window that depend on this computer: its disks, its sensors, its programs.
use crate::hub::Hub;
use crate::{computer, home, live, os};
use serde_json::{Value, json};
use sysinfo::Disks;

/// `[[value, words], ...]`; without words the value says it all.
pub fn of(hub: &Hub, what: &str) -> Result<Value, String> {
    Ok(match what {
        "drives" => computer::drives(&Disks::new_with_refreshed_list().map_err(|e| e.to_string())?).iter().map(|d| json!([d["name"]])).collect(),
        "sensors" => {
            let mut all: Vec<_> = computer::sensors()?.into_iter().map(|(name, _)| name).collect();
            all.sort();
            all.dedup();
            all.iter().map(|name| json!([name])).collect()
        }
        "apps" => os::installed().iter().map(|a| json!([a.id, a.name])).collect(),
        "shortcuts" => os::shortcuts().iter().map(|name| json!([name])).collect(),
        "home" => home::things(hub)?,
        "hook" | "mqtt" => live::names(&format!("{what}:")).iter().map(|name| json!([name])).collect(),
        "devices" => hub.read().devices.iter().filter(|(_, d)| !d.key.is_empty()).map(|(id, d)| json!([id, d.name])).collect(),
        "outputs" | "inputs" => os::ways(what == "inputs").iter().map(|w| json!([w.uid, w.name])).collect(),
        "displays" => os::displays().iter().map(|d| json!([d.name])).collect(),
        "pages" => {
            let moves = [(":next", "The next one"), (":previous", "The one before"), (":back", "The one that was open last")].map(|(id, name)| json!([id, name]));
            hub.read().newest().every_page().filter_map(|p| p.rest.get("name")).map(|name| json!([name])).chain(moves).collect()
        }
        "sets" => {
            let state = hub.read();
            std::iter::once(json!([":next", "The next one"])).chain(state.newest().sets().into_iter().map(|(id, name)| json!([if id.is_empty() { ":first" } else { id }, name]))).collect()
        }
        "sounds" => {
            let mut all = os::sounds();
            all.sort();
            all.iter().map(|name| json!([name])).collect()
        }
        _ => return Err(String::new()),
    })
}

#[cfg(test)]
mod tests {
    #[test]
    fn this_computer_has_something_to_choose_from() {
        let hub = crate::hub::Hub::new(Default::default(), || {});
        for what in ["drives", "apps", "pages", "sets", "sounds"] {
            assert!(!super::of(&hub, what).unwrap().as_array().unwrap().is_empty(), "{what}");
        }
        assert!(super::of(&hub, "nonsense").is_err());
    }
}
