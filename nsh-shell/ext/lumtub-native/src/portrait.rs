//! Vertical videos told by their thumbnails (lib/portrait_thumbnails.dart):
//! a 9:16 frame in a 16:9 thumbnail has flat bars at its sides. With
//! "Vertical videos in For You" on Don't recommend, Explore leaves such
//! videos out. Verdicts are kept in the cache folder, in the same file
//! the Flutter app keeps them.

use std::collections::{HashMap, VecDeque};
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{LazyLock, Mutex};
use std::time::Duration;

use lumtub_net::http;
use lumtub_platform::atomic::write_atomic;
use serde_json::{Map, Value};

use crate::search::VideoSummary;

/// The most verdicts kept, the oldest dropped first.
const KEEP: usize = 20_000;
/// The size a thumbnail is judged at.
const WIDTH: u32 = 160;
const HEIGHT: u32 = 120;
/// Sides with less than this share of the middle's detail are bars.
const FLAT_SIDES: f64 = 0.35;
/// A middle with less detail than this (a dark or plain frame) is not
/// judged.
const MIN_DETAIL: f64 = 12.0;
/// How many thumbnails are fetched at once.
const AT_ONCE: usize = 6;

/// How long new verdicts wait to be saved together.
const SAVE_WAIT: Duration = Duration::from_secs(5);
static SAVING: AtomicBool = AtomicBool::new(false);

/// Whether Explore leaves vertical videos out.
pub(crate) static DROP: AtomicBool = AtomicBool::new(false);

#[derive(Default)]
struct Known {
    loaded: bool,
    verdicts: HashMap<String, bool>,
    order: VecDeque<String>,
}

static KNOWN: LazyLock<Mutex<Known>> = LazyLock::new(Mutex::default);

fn file() -> Option<PathBuf> {
    Some(
        crate::ytdlp::app_root()?
            .join("cache")
            .join("portrait_thumbnails.json"),
    )
}

fn with<T>(f: impl FnOnce(&mut Known) -> T) -> T {
    let mut known = KNOWN.lock().expect("lock poisoned by a panic");
    if !known.loaded {
        known.loaded = true;
        let saved = file()
            .and_then(|f| std::fs::read(f).ok())
            .and_then(|b| serde_json::from_slice::<Map<String, Value>>(&b).ok());
        for (id, verdict) in saved.into_iter().flatten() {
            if let Some(verdict) = verdict.as_bool() {
                known.order.push_back(id.clone());
                known.verdicts.insert(id, verdict);
            }
        }
    }
    f(&mut known)
}

fn remember(id: &str, verdict: bool) {
    with(|k| {
        if k.verdicts.insert(id.to_owned(), verdict).is_none() {
            k.order.push_back(id.to_owned());
        }
        while k.order.len() > KEEP {
            if let Some(old) = k.order.pop_front() {
                k.verdicts.remove(&old);
            }
        }
    });
    crate::ai_filter::save_after(&SAVING, SAVE_WAIT, save);
}

fn save() {
    let Some(file) = file() else { return };
    let data: Map<String, Value> = with(|k| {
        k.order
            .iter()
            .filter_map(|id| Some((id.clone(), Value::Bool(*k.verdicts.get(id)?))))
            .collect()
    });
    let text = Value::Object(data).to_string();
    if let Err(e) = write_atomic(&file, text.as_bytes(), None) {
        crate::app_warn!("could not save the thumbnail verdicts: {}", e.kind());
    }
}

/// Whether a [w]×[h] picture's light values show a busy middle between
/// flat sides.
fn judge(luma: &[f32], w: usize, h: usize) -> bool {
    let (top, bottom) = (h / 8, h - h / 8);
    let detail = |from: usize, to: usize| {
        let mut sum = 0.0f64;
        for y in top..bottom {
            for x in from..to {
                let i = y * w + x;
                if x + 1 < w {
                    sum += f64::from((luma[i + 1] - luma[i]).abs());
                }
                if y + 1 < bottom {
                    sum += f64::from((luma[i + w] - luma[i]).abs());
                }
            }
        }
        sum / ((bottom - top) * (to - from)) as f64
    };
    // A 9:16 frame in 16:9 spans the middle 32%; the sides are measured
    // clear of its edges.
    let middle = detail(w * 36 / 100, w * 64 / 100);
    if middle < MIN_DETAIL {
        return false;
    }
    let sides = (detail(w * 3 / 100, w * 29 / 100) + detail(w * 71 / 100, w * 97 / 100)) / 2.0;
    sides < middle * FLAT_SIDES
}

/// Whether [jpeg] is a pillarboxed portrait frame; none when it cannot be
/// read.
fn pillarboxed(jpeg: &[u8]) -> Option<bool> {
    let picture = image::load_from_memory_with_format(jpeg, image::ImageFormat::Jpeg).ok()?;
    let small = picture
        .resize_exact(WIDTH, HEIGHT, image::imageops::FilterType::Triangle)
        .to_rgb8();
    let luma: Vec<f32> = small
        .pixels()
        .map(|p| 0.299 * f32::from(p[0]) + 0.587 * f32::from(p[1]) + 0.114 * f32::from(p[2]))
        .collect();
    Some(judge(&luma, WIDTH as usize, HEIGHT as usize))
}

/// Whether video [id]'s thumbnail shows a vertical video; false when it
/// cannot be fetched.
async fn is_portrait(id: String) -> bool {
    if let Some(verdict) = with(|k| k.verdicts.get(&id).copied()) {
        return verdict;
    }
    let fetched = tokio::time::timeout(Duration::from_secs(10), async {
        let response = http::client()
            .get(format!("https://i.ytimg.com/vi/{id}/hqdefault.jpg"))
            .send()
            .await
            .ok()?;
        if !response.status().is_success() {
            return None;
        }
        http::read_capped(response).await
    })
    .await
    .ok()
    .flatten();
    let Some(bytes) = fetched else { return false };
    let Some(verdict) = tokio::task::spawn_blocking(move || pillarboxed(&bytes))
        .await
        .ok()
        .flatten()
    else {
        return false;
    };
    remember(&id, verdict);
    verdict
}

/// [videos] without the vertical ones when Settings leave them out, in
/// their order.
pub(crate) async fn without_portraits(videos: Vec<VideoSummary>) -> Vec<VideoSummary> {
    if !DROP.load(Ordering::Relaxed) {
        return videos;
    }
    let mut verdicts = vec![false; videos.len()];
    let mut running = tokio::task::JoinSet::new();
    let mut waiting = videos
        .iter()
        .enumerate()
        .filter(|(_, v)| v.kind == "video")
        .map(|(at, v)| (at, v.id.clone()));
    loop {
        while running.len() < AT_ONCE {
            let Some((at, id)) = waiting.next() else {
                break;
            };
            running.spawn(async move { (at, is_portrait(id).await) });
        }
        let Some(Ok((at, portrait))) = running.join_next().await else {
            break;
        };
        verdicts[at] = portrait;
    }
    let dropped = verdicts.iter().filter(|v| **v).count();
    if dropped > 0 {
        crate::app_info!(
            "portrait thumbnails: left out {dropped} of {} videos",
            videos.len()
        );
    }
    videos
        .into_iter()
        .zip(verdicts)
        .filter_map(|(video, portrait)| (!portrait).then_some(video))
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn frame(portrait: bool) -> Vec<f32> {
        let (w, h) = (WIDTH as usize, HEIGHT as usize);
        (0..w * h)
            .map(|i| {
                let (x, y) = (i % w, i / w);
                let inside = !portrait || (w * 34 / 100..w * 66 / 100).contains(&x);
                if inside {
                    ((x * 37 + y * 91) % 255) as f32
                } else {
                    16.0
                }
            })
            .collect()
    }

    #[test]
    fn flat_sides_around_a_busy_middle_are_a_portrait() {
        let (w, h) = (WIDTH as usize, HEIGHT as usize);
        assert!(judge(&frame(true), w, h));
        assert!(!judge(&frame(false), w, h));
        assert!(!judge(&vec![0.0; w * h], w, h));
    }
}
