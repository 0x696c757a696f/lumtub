//! The subscription groups on this device (lib/library_store.dart
//! `ChannelGroup`): a name and the followed channels in it, kept as
//! `[{name, channels}]`. An id only tells a group apart while the app runs.

use std::collections::HashSet;
use std::sync::atomic::{AtomicU64, Ordering};

use nsh_core::prelude::*;
use serde_json::{Value, json};

/// The most groups kept, and the longest name, in characters.
const MAX_GROUPS: usize = 200;
const MAX_NAME: usize = 100;

#[derive(Debug, Clone, PartialEq, JsObject)]
pub struct Group {
    pub id: f64,
    pub name: String,
    pub channels: Vec<String>,
}

fn next_id() -> f64 {
    static NEXT: AtomicU64 = AtomicU64::new(0);
    NEXT.fetch_add(1, Ordering::Relaxed) as f64
}

fn kept(value: &Value) -> Option<Group> {
    let name = Groups::name(value["name"].as_str()?.to_owned())?;
    let mut seen = HashSet::new();
    let channels = value["channels"]
        .as_array()?
        .iter()
        .filter_map(Value::as_str)
        .filter(|c| seen.insert(*c))
        .map(str::to_owned)
        .collect();
    Some(Group {
        id: next_id(),
        name,
        channels,
    })
}

/// The subscription groups.
#[module]
pub struct Groups;

#[module]
impl Groups {
    /// The groups kept as `text`; entries of the wrong shape are dropped.
    pub fn parse(text: String) -> Vec<Group> {
        let value: Value = serde_json::from_str(&text).unwrap_or_default();
        value
            .as_array()
            .map(|all| all.iter().filter_map(kept).take(MAX_GROUPS).collect())
            .unwrap_or_default()
    }

    /// `groups` as they are kept.
    pub fn encode(groups: Vec<Group>) -> String {
        let kept: Vec<Value> = groups
            .iter()
            .map(|g| json!({"name": g.name, "channels": g.channels}))
            .collect();
        Value::Array(kept).to_string()
    }

    /// `name` as kept: trimmed and cut; none when nothing is left.
    pub fn name(name: String) -> Option<String> {
        let name: String = name.trim().chars().take(MAX_NAME).collect();
        (!name.is_empty()).then_some(name)
    }

    /// A new group beside `count` others; none when the name is empty or
    /// there are too many.
    pub fn create(name: String, channels: Vec<String>, count: f64) -> Option<Group> {
        let name = Self::name(name)?;
        (count < MAX_GROUPS as f64).then(|| Group {
            id: next_id(),
            name,
            channels,
        })
    }

    /// `channels` with `channel` in or out; none when it was so already.
    pub fn set_in(channels: Vec<String>, channel: String, in_group: bool) -> Option<Vec<String>> {
        let mut channels = channels;
        if channels.contains(&channel) == in_group {
            return None;
        }
        if in_group {
            channels.push(channel);
        } else {
            channels.retain(|c| *c != channel);
        }
        Some(channels)
    }

    /// `groups` without the channels `ids`, no longer followed; none when no
    /// group held one.
    pub fn leave(groups: Vec<Group>, ids: Vec<String>) -> Option<Vec<Group>> {
        let gone: HashSet<&str> = ids.iter().map(String::as_str).collect();
        let mut left = false;
        let mut groups = groups;
        for group in &mut groups {
            let before = group.channels.len();
            group.channels.retain(|c| !gone.contains(c.as_str()));
            left |= group.channels.len() != before;
        }
        left.then_some(groups)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn list(of: &[&str]) -> Vec<String> {
        of.iter().map(|&c| c.to_owned()).collect()
    }

    #[test]
    fn kept_groups_round_trip_without_bad_entries() {
        let groups = Groups::parse(
            r#"[{"name":" News ","channels":["a","a",1,"b"]},
              {"name":" ","channels":[]},{"name":"x"}]"#
                .into(),
        );
        assert_eq!(groups.len(), 1);
        assert_eq!(
            Groups::encode(groups),
            r#"[{"name":"News","channels":["a","b"]}]"#
        );
        assert!(Groups::parse("no".into()).is_empty());
    }

    #[test]
    fn channels_join_and_leave() {
        assert_eq!(Groups::set_in(list(&["a"]), "a".into(), true), None);
        assert_eq!(
            Groups::set_in(list(&["a"]), "b".into(), true),
            Some(list(&["a", "b"]))
        );
        assert_eq!(
            Groups::set_in(list(&["a"]), "a".into(), false),
            Some(Vec::new())
        );
        let group = Groups::create("g".into(), list(&["a", "b"]), 0.0).unwrap();
        assert!(Groups::leave(vec![group.clone()], list(&["z"])).is_none());
        let left = Groups::leave(vec![group], list(&["a"])).unwrap();
        assert_eq!(left[0].channels, list(&["b"]));
        assert!(Groups::create("g".into(), Vec::new(), MAX_GROUPS as f64).is_none());
    }
}
