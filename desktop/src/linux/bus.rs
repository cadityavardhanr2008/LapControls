//! Talks to other programs over D-Bus, and turns what they say into JSON.
use gtk::gio::prelude::*;
use gtk::gio::{BusType, Cancellable, DBusCallFlags, DBusConnection, bus_get_sync};
use gtk::glib::{Variant, VariantTy};
use serde_json::{Map, Value, json};

pub fn session() -> Option<DBusConnection> {
    bus_get_sync(BusType::Session, None::<&Cancellable>).ok()
}

pub fn system() -> Option<DBusConnection> {
    bus_get_sync(BusType::System, None::<&Cancellable>).ok()
}

/// Asks and waits for the answer, for so many seconds at most.
pub fn ask(on: &DBusConnection, who: &str, path: &str, of: &str, what: &str, with: Option<&Variant>, seconds: i32) -> Result<Variant, String> {
    let words = |e: gtk::glib::Error| e.message().split_once(": ").map_or(e.message().to_string(), |(_, why)| why.to_string());
    on.call_sync(Some(who), path, of, what, with, None::<&VariantTy>, DBusCallFlags::NONE, seconds * 1000, None::<&Cancellable>).map_err(words)
}

pub fn property(on: &DBusConnection, who: &str, path: &str, of: &str, name: &str) -> Option<Value> {
    ask(on, who, path, "org.freedesktop.DBus.Properties", "Get", Some(&(of, name).to_variant()), 3).ok().map(|v| plain(&v)[0].take())
}

pub fn set_property(on: &DBusConnection, who: &str, path: &str, of: &str, name: &str, value: &Variant) -> Result<(), String> {
    ask(on, who, path, "org.freedesktop.DBus.Properties", "Set", Some(&(of, name, value).to_variant()), 10).map(drop)
}

/// Any value as JSON: lists of pairs with a name become objects, and what is wrapped is unwrapped.
pub fn plain(v: &Variant) -> Value {
    match v.type_().as_str() {
        "s" | "o" | "g" => v.str().into(),
        "b" => v.get::<bool>().into(),
        "d" => v.get::<f64>().into(),
        "y" => v.get::<u8>().into(),
        "n" => v.get::<i16>().into(),
        "q" => v.get::<u16>().into(),
        "i" => v.get::<i32>().into(),
        "u" => v.get::<u32>().into(),
        "x" => v.get::<i64>().into(),
        "t" => v.get::<u64>().into(),
        "v" => v.as_variant().map_or(Value::Null, |v| plain(&v)),
        t if t.starts_with("a{") => {
            let pair = |p: Variant| Some((match plain(&p.child_value(0)) { Value::String(s) => s, other => other.to_string() }, plain(&p.child_value(1))));
            Value::Object(v.iter().filter_map(pair).collect::<Map<_, _>>())
        }
        _ if v.is_container() => v.iter().map(|v| plain(&v)).collect(),
        _ => json!(null),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::HashMap;

    #[test]
    fn answers_become_plain_values() {
        let inner = HashMap::from([("Metadata".to_string(), HashMap::from([("xesam:artist".to_string(), vec!["Ann", "Bo"].to_variant()), ("mpris:length".to_string(), 5_000_000i64.to_variant())]).to_variant())]);
        assert_eq!(plain(&(inner,).to_variant()), json!([{ "Metadata": { "xesam:artist": ["Ann", "Bo"], "mpris:length": 5_000_000 } }]));
    }
}
