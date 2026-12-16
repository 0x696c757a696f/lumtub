//! The emoji pictures drawn in 弹幕 bullets (lib/ui/danmaku_picture.dart):
//! fetched once, decoded to a small square of premultiplied BGRA, and kept
//! for libmpv's `overlay-add` to draw beside the bullet's text, made the
//! size it is drawn at.
//!
//! The text is libass's, so a picture is not part of it: each frame the
//! player puts one small overlay on the place the bullet's gap for it is
//! (docs/PERFORMANCE.md: at most [KEPT] pictures kept, [AT_ONCE] downloads
//! at once, one picture at most 4 MiB).

use std::collections::HashMap;
use std::io::Cursor;
use std::sync::{Arc, LazyLock, Mutex, PoisonError};
use std::time::{Duration, Instant};

use lumtub_core::http;

/// The side of a kept picture, in pixels.
pub(crate) const SIDE: u32 = 64;
/// The largest side a picture is drawn at.
const MOST_SIDE: u32 = 256;
/// The most pictures kept (`DanmakuPainter._keptPictures`).
const KEPT: usize = 200;
/// The most pictures fetched at once (the thumbnail downloads' limit).
const AT_ONCE: usize = 6;
/// The most bytes of one picture's file.
const MOST_BYTES: usize = 4 << 20;
/// The widest or tallest picture decoded.
const MOST_PIXELS: u32 = 2048;
/// A picture that could not be fetched is asked for again after this.
const RETRY_AFTER: Duration = Duration::from_secs(60);

/// Where an emoji picture may come from: YouTube's own image hosts.
pub(crate) fn allowed(url: &str) -> bool {
    let Ok(url) = reqwest::Url::parse(url) else {
        return false;
    };
    url.scheme() == "https"
        && url.port().is_none()
        && url.username().is_empty()
        && url.host_str().is_some_and(|host| {
            host.ends_with(".ytimg.com")
                || host.ends_with(".ggpht.com")
                || host == "yt3.googleusercontent.com"
                || host == "www.gstatic.com"
        })
}

enum Slot {
    Loading,
    Failed(Instant),
    Ready {
        /// SIDE × SIDE, BGRA, premultiplied, the opacity applied.
        source: Arc<Vec<u8>>,
        /// The last size asked for, drawn from [Slot::Ready::source].
        scaled: Option<(u32, Arc<Vec<u8>>)>,
    },
}

#[derive(Default)]
struct Cache {
    slots: HashMap<String, (u64, Slot)>,
    clock: u64,
    opacity: f64,
}

static CACHE: LazyLock<Mutex<Cache>> = LazyLock::new(Mutex::default);
static LIMIT: tokio::sync::Semaphore = tokio::sync::Semaphore::const_new(AT_ONCE);

fn cache() -> std::sync::MutexGuard<'static, Cache> {
    CACHE.lock().unwrap_or_else(PoisonError::into_inner)
}

/// Sets how opaque pictures are drawn; the kept ones are drawn again when
/// it changes.
pub(crate) fn set_opacity(opacity: f64) {
    let mut cache = cache();
    if (cache.opacity - opacity).abs() > f64::EPSILON {
        cache.opacity = opacity;
        cache.slots.clear();
    }
}

/// The picture at [url] [side] pixels wide and tall, when it is ready.
/// libmpv's overlays are drawn as they are, so the size is made here.
pub(crate) fn ready(url: &str, side: u32) -> Option<Arc<Vec<u8>>> {
    let side = side.clamp(1, MOST_SIDE);
    let mut cache = cache();
    cache.clock += 1;
    let clock = cache.clock;
    let Some((used, Slot::Ready { source, scaled })) = cache.slots.get_mut(url) else {
        return None;
    };
    *used = clock;
    if side == SIDE {
        return Some(Arc::clone(source));
    }
    if let Some((was, bitmap)) = scaled
        && *was == side
    {
        return Some(Arc::clone(bitmap));
    }
    let picture = image::RgbaImage::from_raw(SIDE, SIDE, source.to_vec())?;
    let bitmap = Arc::new(
        image::imageops::resize(&picture, side, side, image::imageops::FilterType::Triangle)
            .into_raw(),
    );
    *scaled = Some((side, Arc::clone(&bitmap)));
    Some(bitmap)
}

/// Lets go of the least recently used pictures until one more fits.
fn make_room(cache: &mut Cache) {
    while cache.slots.len() >= KEPT {
        let Some(oldest) = cache
            .slots
            .iter()
            .min_by_key(|(_, (used, _))| *used)
            .map(|(url, _)| url.clone())
        else {
            break;
        };
        cache.slots.remove(&oldest);
    }
}

/// Starts fetching the picture at [url] unless it is kept or on its way.
pub(crate) fn fetch(url: &str) {
    if !allowed(url) {
        return;
    }
    let opacity = {
        let mut cache = cache();
        cache.clock += 1;
        let clock = cache.clock;
        match cache.slots.get(url) {
            Some((_, Slot::Ready { .. } | Slot::Loading)) => return,
            Some((_, Slot::Failed(at))) if at.elapsed() < RETRY_AFTER => return,
            _ => {}
        }
        make_room(&mut cache);
        cache.slots.insert(url.to_owned(), (clock, Slot::Loading));
        cache.opacity
    };
    let url = url.to_owned();
    http::runtime().spawn(async move {
        let bitmap = load(&url, opacity).await;
        let mut cache = cache();
        // Not kept any more, or drawn for another opacity meanwhile.
        if cache
            .slots
            .get(&url)
            .is_some_and(|(_, s)| matches!(s, Slot::Loading))
            && (cache.opacity - opacity).abs() <= f64::EPSILON
        {
            let slot = bitmap.map_or(Slot::Failed(Instant::now()), |b| Slot::Ready {
                source: Arc::new(b),
                scaled: None,
            });
            if let Some(entry) = cache.slots.get_mut(&url) {
                entry.1 = slot;
            }
        }
    });
}

async fn load(url: &str, opacity: f64) -> Option<Vec<u8>> {
    let _turn = LIMIT.acquire().await.ok()?;
    let response = http::client()
        .get(url)
        .timeout(Duration::from_secs(10))
        .send()
        .await
        .ok()?;
    if !response.status().is_success() {
        return None;
    }
    let bytes = http::read_capped(response).await?;
    if bytes.len() > MOST_BYTES {
        return None;
    }
    http::runtime()
        .spawn_blocking(move || decode(&bytes, opacity))
        .await
        .ok()
        .flatten()
}

/// [bytes] (a PNG, WebP or JPEG) as a [SIDE] × [SIDE] square of
/// premultiplied BGRA, drawn at [opacity].
fn decode(bytes: &[u8], opacity: f64) -> Option<Vec<u8>> {
    let reader = image::ImageReader::new(Cursor::new(bytes))
        .with_guessed_format()
        .ok()?;
    let (width, height) = reader.into_dimensions().ok()?;
    if width == 0 || height == 0 || width > MOST_PIXELS || height > MOST_PIXELS {
        return None;
    }
    let picture = image::load_from_memory(bytes).ok()?;
    let square = picture
        .resize_exact(SIDE, SIDE, image::imageops::FilterType::Triangle)
        .to_rgba8();
    let opacity = opacity.clamp(0.0, 1.0);
    let mut out = Vec::with_capacity(square.as_raw().len());
    for pixel in square.pixels() {
        let [r, g, b, a] = pixel.0;
        let alpha = f64::from(a) / 255.0 * opacity;
        let premultiplied = |c: u8| (f64::from(c) * alpha).round() as u8;
        out.extend([
            premultiplied(b),
            premultiplied(g),
            premultiplied(r),
            (alpha * 255.0).round() as u8,
        ]);
    }
    Some(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_youtubes_image_hosts_are_fetched() {
        assert!(allowed("https://yt3.ggpht.com/abc=w48-h48-c-k-nd"));
        assert!(allowed("https://www.gstatic.com/youtube/img/emojis/x.png"));
        assert!(allowed("https://i.ytimg.com/x.png"));
        assert!(!allowed("http://yt3.ggpht.com/x"));
        assert!(!allowed("https://example.com/x.png"));
        assert!(!allowed("https://yt3.ggpht.com.example.com/x"));
        assert!(!allowed("https://user@yt3.ggpht.com/x"));
        assert!(!allowed("https://yt3.ggpht.com:8443/x"));
    }

    #[test]
    fn a_picture_becomes_a_premultiplied_bgra_square() {
        let mut source = image::RgbaImage::new(2, 2);
        for pixel in source.pixels_mut() {
            *pixel = image::Rgba([200, 100, 50, 128]);
        }
        let mut png = Vec::new();
        image::DynamicImage::ImageRgba8(source)
            .write_to(&mut Cursor::new(&mut png), image::ImageFormat::Png)
            .unwrap();
        let bitmap = decode(&png, 0.5).expect("a PNG decodes");
        assert_eq!(bitmap.len(), (SIDE * SIDE * 4) as usize);
        // Alpha 128/255 at half opacity is 64; each colour is scaled by it.
        assert_eq!(bitmap[3], 64);
        assert_eq!(bitmap[2], 50);
        assert_eq!(bitmap[1], 25);
        assert_eq!(bitmap[0], 13);
        // The same picture at another size keeps its colour.
        let url = "https://yt3.ggpht.com/test-scaled";
        cache().slots.insert(
            url.into(),
            (
                1,
                Slot::Ready {
                    source: Arc::new(bitmap),
                    scaled: None,
                },
            ),
        );
        let bigger = ready(url, 100).unwrap();
        assert_eq!(bigger.len(), 100 * 100 * 4);
        assert_eq!(bigger[3], 64);
        assert_eq!(ready(url, SIDE).unwrap().len(), (SIDE * SIDE * 4) as usize);
        assert!(ready("https://yt3.ggpht.com/test-missing", 40).is_none());
        assert!(decode(b"not a picture", 1.0).is_none());
    }

    #[test]
    fn the_least_recently_used_picture_goes_first() {
        let mut kept = Cache::default();
        for n in 0..KEPT as u64 {
            kept.slots
                .insert(format!("https://x/{n}"), (n + 1, Slot::Loading));
        }
        make_room(&mut kept);
        assert_eq!(kept.slots.len(), KEPT - 1);
        assert!(!kept.slots.contains_key("https://x/0"));
        assert!(kept.slots.contains_key("https://x/1"));
    }
}
