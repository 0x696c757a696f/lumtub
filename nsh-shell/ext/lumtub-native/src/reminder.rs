//! When to ask, now and then, whether someone would like to support Lumtub
//! (lib/support_reminder.dart `SupportReminder`), in
//! `config/support_reminder.json` beside the Flutter app's.
//!
//! The first time comes after Lumtub was used on seven different days and
//! at least 14 days after the first of them; later ones come 60 days after
//! the last. Once, after seven days of use over at least seven days, it
//! asks instead for a star on GitHub. Turning it off stops both for good.

use std::collections::BTreeSet;
use std::path::PathBuf;
use std::sync::Mutex;

use nsh_core::prelude::*;
use serde_json::{Value, json};

const DAYS_USED: usize = 7;
const DAY_MS: f64 = 86_400_000.0;
const FIRST_AFTER: f64 = 14.0 * DAY_MS;
const EVERY: f64 = 60.0 * DAY_MS;
const STAR_AFTER: f64 = 7.0 * DAY_MS;
/// How far apart the star and the support questions keep.
const APART: f64 = 7.0 * DAY_MS;
/// The most days read back from the file.
const MAX_DAYS: usize = 1000;

#[derive(Default)]
struct Kept {
    first: Option<f64>,
    last: Option<f64>,
    star: Option<f64>,
    days: BTreeSet<String>,
    off: bool,
}

static KEPT: Mutex<Option<Kept>> = Mutex::new(None);

fn file() -> Option<PathBuf> {
    Some(
        crate::ytdlp::app_root()?
            .join("config")
            .join("support_reminder.json"),
    )
}

fn read() -> Kept {
    let data = file()
        .and_then(|f| std::fs::read_to_string(f).ok())
        .and_then(|text| serde_json::from_str::<Value>(&text).ok());
    let Some(data) = data.filter(Value::is_object) else {
        return Kept::default();
    };
    let time = |key: &str| data.get(key).and_then(Value::as_f64);
    Kept {
        first: time("first"),
        last: time("last"),
        star: time("star"),
        days: data
            .get("days")
            .and_then(Value::as_array)
            .into_iter()
            .flatten()
            .filter_map(Value::as_str)
            .take(MAX_DAYS)
            .map(str::to_owned)
            .collect(),
        off: data.get("off") == Some(&json!(true)),
    }
}

fn with_kept<T>(f: impl FnOnce(&mut Kept) -> T) -> T {
    let mut kept = KEPT
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner);
    f(kept.get_or_insert_with(read))
}

fn save(kept: &Kept) -> Result<(), String> {
    let file = file().ok_or("There is no config folder.")?;
    if let Some(folder) = file.parent() {
        std::fs::create_dir_all(folder).map_err(|e| e.to_string())?;
    }
    let mut text = json!({ "days": kept.days });
    for (key, value) in [
        ("first", kept.first),
        ("last", kept.last),
        ("star", kept.star),
    ] {
        if let Some(value) = value {
            text[key] = json!(value as i64);
        }
    }
    if kept.off {
        text["off"] = json!(true);
    }
    let temp = file.with_extension("json.tmp");
    std::fs::write(&temp, text.to_string()).map_err(|e| e.to_string())?;
    std::fs::rename(&temp, &file).map_err(|e| e.to_string())
}

impl Kept {
    fn used(&mut self, now: f64, day: String) -> bool {
        let first = self.first.is_none();
        self.first.get_or_insert(now);
        // Only the count matters, and only up to the days needed.
        if self.days.len() >= DAYS_USED && !first {
            return false;
        }
        self.days.insert(day) || first
    }

    fn due(&self, now: f64) -> &'static str {
        let Some(first) = self.first else { return "" };
        if self.off || self.days.len() < DAYS_USED {
            return "";
        }
        let star_due = self.star.is_none()
            && now - first >= STAR_AFTER
            && self.last.is_none_or(|last| now - last >= APART);
        if star_due {
            return "star";
        }
        if self.star.is_some_and(|star| now - star < APART) {
            return "";
        }
        let support = match self.last {
            None => now - first >= FIRST_AFTER,
            Some(last) => now - last >= EVERY,
        };
        if support { "support" } else { "" }
    }
}

/// The reminder to support Lumtub or star it on GitHub.
#[module]
pub struct Reminder;

#[module]
impl Reminder {
    /// Counts [day] (`YYYY-M-D`, local) at [now] (milliseconds since 1970)
    /// as one Lumtub was used on.
    pub fn used(now: f64, day: String) {
        if day.len() > 10 {
            return;
        }
        with_kept(|kept| {
            if kept.used(now, day) {
                let _ = save(kept);
            }
        });
    }

    /// What to ask at [now]: `star`, `support` or nothing.
    pub fn due(now: f64) -> String {
        with_kept(|kept| kept.due(now)).to_owned()
    }

    /// The `star` or `support` question was asked at [now]: the star is
    /// never asked again, the support question 60 days later.
    pub fn asked(kind: String, now: f64) {
        with_kept(|kept| {
            if kind == "star" {
                kept.star = Some(now);
            } else {
                kept.last = Some(now);
            }
            let _ = save(kept);
        });
    }

    /// Whether the reminder asks at all.
    pub fn enabled() -> bool {
        with_kept(|kept| !kept.off)
    }

    /// Turns the reminder on or off for good.
    pub fn set_enabled(on: bool) -> Result<(), String> {
        with_kept(|kept| {
            if kept.off == on {
                kept.off = !on;
                save(kept)?;
            }
            Ok(())
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn asks_by_the_flutter_apps_timing() {
        let mut kept = Kept::default();
        for d in 0..7 {
            kept.used(d as f64 * DAY_MS, format!("2026-1-{d}"));
        }
        // Seven days of use, 6 days in: not yet a week after the first.
        assert_eq!(kept.due(6.0 * DAY_MS), "");
        assert_eq!(kept.due(8.0 * DAY_MS), "star");
        kept.star = Some(8.0 * DAY_MS);
        // The star was asked: the support question keeps a week apart.
        assert_eq!(kept.due(10.0 * DAY_MS), "");
        assert_eq!(kept.due(15.0 * DAY_MS), "support");
        kept.last = Some(15.0 * DAY_MS);
        assert_eq!(kept.due(70.0 * DAY_MS), "");
        assert_eq!(kept.due(75.0 * DAY_MS), "support");
        kept.off = true;
        assert_eq!(kept.due(500.0 * DAY_MS), "");
    }
}
