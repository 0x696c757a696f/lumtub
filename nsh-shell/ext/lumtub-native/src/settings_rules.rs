//! How one kept setting is read: its default, and what a stored value of the
//! wrong kind or out of range becomes (lib/app_preferences.dart and
//! lib/player_settings.dart `fromJson`).

use serde_json::{Map, Value};

#[derive(Debug, Clone, Copy)]
pub(crate) enum Rule {
    /// A switch, with its default.
    Flag(bool),
    /// The default, and the ids it may be.
    Choice(&'static str, &'static [&'static str]),
    /// The default, and the ids it may hold, with commas between them.
    List(&'static str, &'static [&'static str]),
    /// The default, and the numbers it may be.
    Among(f64, &'static [u32]),
    /// The default and a range a number is cut to.
    Clamp(f64, f64, f64),
    /// Like [Rule::Clamp] for whole numbers, the fraction dropped.
    Whole(i32, i32, i32),
    /// A whole number: below the range the default, above it the most.
    AtLeast(i32, i32, i32),
    /// The default, and the most characters kept.
    Text(&'static str, usize),
}

impl Rule {
    pub(crate) fn read(self, value: &Value) -> Value {
        let number = value.as_f64();
        match self {
            Rule::Flag(or) => value.as_bool().unwrap_or(or).into(),
            Rule::Choice(or, ids) => {
                let id = value.as_str().filter(|v| ids.contains(v));
                id.unwrap_or(or).into()
            }
            Rule::List(or, ids) => {
                let named = value
                    .as_str()
                    .filter(|v| v.split(',').all(|id| ids.contains(&id)));
                named.unwrap_or(or).into()
            }
            Rule::Among(or, list) => {
                let found = number.filter(|n| list.iter().any(|l| f64::from(*l) == *n));
                found.unwrap_or(or).into()
            }
            Rule::Clamp(or, min, max) => number.map_or(or, |n| n.clamp(min, max)).into(),
            Rule::Whole(or, min, max) => number.map_or(or, |n| (n as i32).clamp(min, max)).into(),
            Rule::AtLeast(or, min, max) => {
                let whole = number.map(|n| n as i32).filter(|n| *n >= min);
                whole.map_or(or, |n| n.min(max)).into()
            }
            Rule::Text(or, max) => {
                let text = value.as_str().filter(|t| t.chars().count() <= max);
                text.unwrap_or(or).into()
            }
        }
    }
}

/// The object [kept] holds; empty when it is none.
pub(crate) fn object(kept: &str) -> Map<String, Value> {
    serde_json::from_str(kept).unwrap_or_default()
}

/// Every setting of [rules] as [kept] has it, or its default.
pub(crate) fn read_all(rules: &[(&str, Rule)], kept: &Map<String, Value>) -> Map<String, Value> {
    rules
        .iter()
        .map(|(key, rule)| {
            let value = kept.get(*key).unwrap_or(&Value::Null);
            ((*key).to_owned(), rule.read(value))
        })
        .collect()
}
