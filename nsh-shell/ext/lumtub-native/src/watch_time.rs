//! 观看统计 (lib/watch_time.dart `WatchTime`): how long videos played each
//! day, per channel, in `data/watch_time.json` beside the Flutter app's,
//! on this computer only; the totals worked out by lumtub_core.

use lumtub_subtitle::insights;
use nsh_core::prelude::*;
use serde_json::{Map, Value, json};

use std::path::PathBuf;
use std::sync::Mutex;

/// Days kept; older ones are dropped.
const KEPT_DAYS: usize = 400;
/// The longest channel key and name kept.
const MAX_TEXT: usize = 200;

#[derive(Default)]
struct Kept {
    days: Map<String, Value>,
    names: Map<String, Value>,
}

static KEPT: Mutex<Option<Kept>> = Mutex::new(None);

fn file() -> Option<PathBuf> {
    Some(
        crate::ytdlp::app_root()?
            .join("data")
            .join("watch_time.json"),
    )
}

/// The kept watch time, read once; a file of the wrong shape counts as none.
fn with_kept<T>(f: impl FnOnce(&mut Kept) -> T) -> T {
    let mut kept = KEPT.lock().expect("lock poisoned by a panic");
    let kept = kept.get_or_insert_with(|| {
        let read = file()
            .and_then(|f| std::fs::read_to_string(f).ok())
            .and_then(|text| {
                serde_json::from_str::<Value>(&text)
                    .inspect_err(|_| {
                        if let Some(f) = file() {
                            crate::downloads::set_aside(&f);
                        }
                    })
                    .ok()
            });
        let map = |key: &str| {
            read.as_ref()
                .and_then(|r| r.get(key))
                .and_then(Value::as_object)
                .cloned()
                .unwrap_or_default()
        };
        Kept {
            days: map("days"),
            names: map("names"),
        }
    });
    f(kept)
}

/// Writes [kept], its oldest days and the names no day uses left out.
fn save(kept: &mut Kept) -> Result<(), String> {
    let mut days: Vec<String> = kept.days.keys().cloned().collect();
    days.sort_unstable_by(|a, b| b.cmp(a));
    for old in days.into_iter().skip(KEPT_DAYS) {
        kept.days.remove(&old);
    }
    let used: std::collections::HashSet<&String> = kept
        .days
        .values()
        .filter_map(Value::as_object)
        .flat_map(Map::keys)
        .collect();
    let names: Map<String, Value> = kept
        .names
        .iter()
        .filter(|(channel, _)| used.contains(channel))
        .map(|(k, v)| (k.clone(), v.clone()))
        .collect();
    kept.names = names;
    let file = file().ok_or("There is no data folder.")?;
    if let Some(folder) = file.parent() {
        std::fs::create_dir_all(folder).map_err(|e| e.to_string())?;
    }
    let text = json!({ "days": kept.days, "names": kept.names }).to_string();
    crate::learning_store::write_atomic(&file, &text).map_err(|e| e.to_string())
}

/// A day of the span: what `WatchStats.days` holds.
#[derive(Debug, Clone, JsObject)]
pub struct DayWatched {
    /// `YYYY-MM-DD`.
    pub day: String,
    pub seconds: f64,
}

/// A channel watched most: what `WatchStats.top` holds.
#[derive(Debug, Clone, JsObject)]
pub struct ChannelWatched {
    /// The channel's id, or `name:` and its name.
    pub key: String,
    pub name: String,
    pub seconds: f64,
}

/// The watch statistics, in seconds.
#[derive(Debug, Clone, JsObject)]
pub struct WatchStats {
    pub today: f64,
    pub week: f64,
    pub month: f64,
    pub total: f64,
    /// A day's average over the span.
    pub average: f64,
    /// The last week against the one before, in percent; none when nothing
    /// was watched then.
    pub change: Option<f64>,
    /// The top of the chart of [WatchStats::days]; 0 when they are empty.
    pub scale: f64,
    /// Each day of the span, oldest first.
    pub days: Vec<DayWatched>,
    /// The channels watched most in the span, most first.
    pub top: Vec<ChannelWatched>,
}

/// 观看统计.
#[module]
pub struct WatchTime;

#[module]
impl WatchTime {
    /// Adds [seconds] of [channel] (its key, named [name]) to [day]
    /// (`YYYY-MM-DD`, local) and writes the file, off the interface's thread.
    pub async fn add(
        channel: String,
        name: String,
        seconds: f64,
        day: String,
    ) -> Result<(), String> {
        if !(1.0..=86_400.0).contains(&seconds)
            || channel.is_empty()
            || channel.len() > MAX_TEXT
            || day.len() != 10
        {
            return Ok(());
        }
        let count = move |kept: &mut Kept| {
            let entry = kept
                .days
                .entry(day)
                .or_insert_with(|| Value::Object(Map::new()));
            if let Value::Object(watched) = entry {
                let before = watched.get(&channel).and_then(Value::as_u64).unwrap_or(0);
                watched.insert(channel.clone(), json!(before + seconds.round() as u64));
            }
            if !name.is_empty() {
                kept.names.insert(
                    channel,
                    json!(name.chars().take(MAX_TEXT).collect::<String>()),
                );
            }
            save(kept)
        };
        lumtub_net::http::runtime()
            .spawn_blocking(move || with_kept(count))
            .await
            .map_err(|e| e.to_string())?
    }

    /// The totals over the last [span] days up to [today] (`YYYY-MM-DD`).
    pub fn stats(today: String, span: f64) -> WatchStats {
        let input = with_kept(
            |kept| json!({ "days": kept.days, "names": kept.names, "today": today, "span": span.clamp(1.0, 366.0) as i64 }),
        );
        let out = insights::watch_stats(&input);
        let number = |v: Option<&Value>| v.and_then(Value::as_f64).unwrap_or(0.0);
        let list = |key: &str| {
            out.get(key)
                .and_then(Value::as_array)
                .cloned()
                .unwrap_or_default()
        };
        WatchStats {
            today: number(out.get("today")),
            week: number(out.get("week")),
            month: number(out.get("month")),
            total: number(out.get("total")),
            average: number(out.get("average")),
            change: out.get("change").and_then(Value::as_f64),
            scale: number(out.get("scale")),
            days: list("days")
                .iter()
                .map(|d| DayWatched {
                    day: d.get(0).and_then(Value::as_str).unwrap_or("").to_owned(),
                    seconds: number(d.get(1)),
                })
                .collect(),
            top: list("top")
                .iter()
                .map(|t| ChannelWatched {
                    key: t.get(0).and_then(Value::as_str).unwrap_or("").to_owned(),
                    name: t.get(1).and_then(Value::as_str).unwrap_or("").to_owned(),
                    seconds: number(t.get(2)),
                })
                .collect(),
        }
    }

    /// Deletes the daily watch time kept on this computer.
    pub fn clear() -> Result<(), String> {
        with_kept(|kept| {
            *kept = Kept::default();
            save(kept)
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn watched_seconds_add_up_by_day_and_channel() {
        let mut kept = Kept::default();
        kept.days.insert("2026-12-14".into(), json!({ "UC1": 120 }));
        kept.names.insert("UC1".into(), json!("One"));
        *KEPT.lock().unwrap() = Some(kept);
        let stats = WatchTime::stats("2026-12-15".into(), 30.0);
        assert_eq!(stats.week, 120.0);
        assert_eq!(stats.days.len(), 30);
        assert_eq!(stats.top[0].name, "One");
    }
}
