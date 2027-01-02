//! 按水平找视频 (lib/learning/level_videos.dart, lib/app/level_video_actions.dart):
//! videos for a learner of one language, of three kinds. Graded listening
//! is made for learners and spoken in the language, slowly: it helps from
//! the first day, so a low share of known words does not hide it. Native
//! videos are what the language's own speakers watch, kept when their
//! subtitles in it are mostly known. Lessons teach the language in one the
//! learner reads. The first two are kept only when the language check hears
//! them in the language and are measured by their own subtitles in it,
//! read once and kept; subtitles translated into it never count.
//!
//! One pass reads at most [BUDGET] new videos' subtitles a round,
//! [PARALLEL] at once, and stops when YouTube stops answering.

use std::sync::Mutex;
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::Duration;

use lumtub_learning::level;
use lumtub_subtitle::vtt;
use nsh_core::prelude::*;
use tokio::sync::Semaphore;
use tokio::task::JoinSet;

use crate::explore::{coded_language, language_codes, language_name, wander_language};
use crate::learning::{PackState, pack_at, state, today};
use crate::learning_level::{
    self as kept, NO_SUBTITLES_FOR, Reading, SUBTITLE_LIMIT, changed, features_of, measure, stamp,
    store,
};
use crate::learning_level_language::{self as languages, Checked};
use crate::learning_level_listing::{Ask, Listing, seed_channels};
use crate::learning_picks::{LevelPicks, level_tag, searches};
use crate::learning_video::remember;
use crate::search::VideoSummary;
use crate::subtitle_files::download;
use crate::subtitles::Track;
use crate::youtube::{App, Unanswered, message, on_core, player_for_list};

/// New videos one pass fetches subtitles of at most, per round, before it
/// waits for the learner to ask for more: a budget of requests, not a limit
/// YouTube is known to keep.
const BUDGET: i64 = 40;
/// Videos read at once. Each may cost a `/player` request and a subtitle
/// file; phones read fewer.
const PARALLEL: usize = if cfg!(any(target_os = "android", target_os = "ios")) {
    2
} else {
    4
};
/// Answers missed in a row before a pass stops: YouTube is refusing, and
/// asking on would only keep it refusing, playback included.
const REFUSALS_BEFORE_STOP: i64 = 5;
/// How long one video's subtitles may take, and one subtitle file.
const READ_TIMEOUT: Duration = Duration::from_secs(40);
const FETCH_TIMEOUT: Duration = Duration::from_secs(15);
/// How long graded listening waits for a video's subtitles before it shows
/// the video unmeasured.
const GRADED_WAIT: Duration = Duration::from_secs(4);
/// Fewer words than this say too little: a music video, a few lines.
const LEAST_SAID: u64 = 40;
/// Candidates the language check goes over before giving up when none
/// passed.
const GIVE_UP_AFTER: i64 = 240;

static READS: Semaphore = Semaphore::const_new(PARALLEL);
/// Counts the searches: one for a list since left or changed reads no more.
static SEARCH: AtomicU64 = AtomicU64::new(0);

/// The region picked in Explore, empty for none.
static REGION: Mutex<String> = Mutex::new(String::new());

/// The country to search from: the one picked, else the language's own.
fn region_for(picked: &str, language: &str) -> Option<String> {
    if picked.is_empty() {
        home_country(language).map(str::to_owned)
    } else {
        Some(picked.to_owned())
    }
}

/// The app that last gave subtitles that could be read: asked first.
static SUBTITLE_APP: Mutex<App> = Mutex::new(App::Quick);

/// `query` naming the language where YouTube has no interface in it and
/// would bring a neighbour's videos, as Explore's searches do.
fn anchored(query: String, anchor: Option<&str>) -> String {
    match anchor {
        Some(anchor) if !query.contains(anchor) => format!("{query} {anchor}"),
        _ => query,
    }
}

/// `searches`, with lessons put into the explanation language where they
/// are written in English; the level's own name stays as it is.
async fn translated_searches(
    queries: Vec<Vec<String>>,
    explained_in: &str,
    tag: Option<&str>,
) -> Vec<Vec<String>> {
    let Some(language) = coded_language(explained_in).filter(|_| explained_in != "en") else {
        return queries;
    };
    let anchor = lumtub_discover::search_words::anchor(language);
    let mut out = Vec::with_capacity(queries.len());
    for step in queries {
        let suffix = tag.map(|t| format!(" {t}")).unwrap_or_default();
        let (bare, tagged): (Vec<String>, Vec<bool>) = step
            .into_iter()
            .map(|q| match q.strip_suffix(&suffix) {
                Some(bare) if !suffix.is_empty() => (bare.to_owned(), true),
                _ => (q, false),
            })
            .unzip();
        let words = crate::explore_words::in_language(bare, language, false).await;
        out.push(
            words
                .into_iter()
                .zip(tagged)
                .map(|(w, t)| if t { format!("{w}{suffix}") } else { w })
                .map(|q| anchored(q, anchor))
                .collect(),
        );
    }
    out
}

fn seconds() -> i64 {
    crate::learning_store::now_ms() / 1000
}

/// Explore's home country for the videos of `language`, for a search as
/// from there; none where no one country leads.
fn home_country(language: &str) -> Option<&'static str> {
    Some(match language {
        "ja" => "JP",
        "ko" => "KR",
        "fr" => "FR",
        "de" => "DE",
        "pt" => "BR",
        "ru" => "RU",
        "it" => "IT",
        "pl" => "PL",
        _ => return None,
    })
}

/// What keeps videos spoken in `language` from being measured now: the
/// learning features are off (`learningOff`), or its dictionary is not
/// ready (`dictionary`); empty when they can be.
pub(crate) fn block(language: &str, learning_on: bool) -> &'static str {
    if !learning_on {
        return "learningOff";
    }
    let s = state();
    let ready = pack_at(language).is_some_and(|at| s.packs[at].state == PackState::Ready);
    if ready { "" } else { "dictionary" }
}

/// A search whose first videos were handed over: what it needs to go on.
struct Run {
    search: u64,
    listing: Listing,
    pool: Vec<Found>,
    check: LevelCheck,
    fetched: i64,
    missed_in_row: i64,
    /// Candidates gone over, kept, heard and told by their channel.
    checked: [i64; 4],
}

/// The one search that may be gone on with.
static PAUSED: Mutex<Option<Run>> = Mutex::new(None);

fn paused() -> std::sync::MutexGuard<'static, Option<Run>> {
    PAUSED.lock().expect("lock poisoned by a panic")
}

/// What the learner asked for.
pub(crate) struct Request {
    pub language: String,
    /// `graded`, `native` or `lessons`.
    pub kind: String,
    /// The band wanted of native videos: 0 easy, 1 just right, 2
    /// challenging, 3 difficult, 4 too hard.
    pub band: u8,
    /// How many times the learner asked to keep looking past the budget.
    pub rounds: i64,
    /// How many videos to bring back at most.
    pub limit: usize,
    /// The language lessons are explained in.
    pub explained_in: String,
    pub learning_on: bool,
    /// The language counts are written in.
    pub counts: String,
    /// None for the whole page at once. Else the videos come in parts, as
    /// they are measured: `false` starts, `true` goes on.
    pub stream: Option<bool>,
}

/// What a measuring pass went over (`LevelCheck`).
#[derive(Debug, Clone, Default, PartialEq, JsObject)]
pub struct LevelCheck {
    pub asked: f64,
    pub measured: f64,
    pub no_subtitles: f64,
    pub failed: f64,
    pub skipped: f64,
    /// It stopped at its budget of new videos.
    pub budget_spent: bool,
    /// It stopped because YouTube stopped answering.
    pub refused: bool,
}

/// One video found, with what its subtitles said of it for the learner.
#[derive(Debug, Clone, PartialEq, JsObject)]
pub struct LevelVideo {
    pub video: VideoSummary,
    /// The share of what is said that the learner knows; none when the
    /// video was not measured.
    pub known: Option<f64>,
    /// 0 easy, 1 just right, 2 challenging, 3 difficult, 4 too hard.
    pub level: Option<f64>,
    pub new_per_minute: f64,
    /// 0 slow speech, 1 everyday, 2 fast.
    pub pace: f64,
    pub automatic: bool,
    /// The subtitles look doubtful.
    pub doubtful: bool,
    /// A lesson that names the learner's level.
    pub for_level: bool,
}

/// The videos found, best first.
#[derive(Debug, Clone, PartialEq, JsObject)]
pub struct LevelFound {
    pub videos: Vec<LevelVideo>,
    pub check: LevelCheck,
    /// The listing has more to read.
    pub more: bool,
    /// The search goes on: ask for the next part.
    pub partial: bool,
    /// Whether the videos were measured against what the learner knows.
    pub measured: bool,
    /// The level's name for lessons ("N5", "HSK 3"); none without a level.
    pub tag: Option<String>,
}

/// Whether a video read at `level` may stand in for `band`: the band
/// itself, or the one next to it, never one far too hard.
fn level_near(band: u8, level: Option<u8>) -> bool {
    level.is_some_and(|l| l.abs_diff(band) <= 1 && (l != 4 || band == 4))
}

/// `id`'s own subtitles in `language` as (start ms, end ms, text) cues, and
/// whether YouTube made them from the audio: the uploader's when there are
/// some, else the automatic captions. No cues when it has neither in
/// `language`; none when YouTube did not answer. `known` are tracks the
/// language check's answer listed.
async fn subtitles(
    id: &str,
    language: &str,
    known: Option<Vec<Track>>,
) -> Option<(Vec<(i64, i64, String)>, bool)> {
    // The language check's tracks first; when there are none, or their
    // address no longer answers, the video is asked about again.
    if let Some(tracks) = known.filter(|t| !t.is_empty()) {
        match track_in(&tracks, language) {
            None => return Some((Vec::new(), false)),
            Some(track) => {
                if let Some(found) = cues_of(id, track).await {
                    return Some(found);
                }
            }
        }
    }
    // Each of YouTube's apps in turn, as one may give subtitles another
    // holds back (`_subtitles`).
    let mut answered = false;
    let first = *SUBTITLE_APP.lock().expect("lock poisoned by a panic");
    for app in App::from_first(first) {
        let player = match player_for_list(id, app).await {
            Ok(player) => player,
            Err(Unanswered::Failed) => continue,
            Err(Unanswered::Refused) => break,
        };
        answered = true;
        let tracks = languages::own_tracks(&player);
        match track_in(&tracks, language) {
            // The same in every app's answer where it gives any.
            None if !tracks.is_empty() => return Some((Vec::new(), false)),
            None => {}
            Some(track) => {
                if let Some(found) = cues_of(id, track).await {
                    *SUBTITLE_APP.lock().expect("lock poisoned by a panic") = app;
                    return Some(found);
                }
            }
        }
    }
    answered.then(|| (Vec::new(), false))
}

/// The track in `language`: the uploader's, else the automatic captions.
fn track_in<'a>(tracks: &'a [Track], language: &str) -> Option<&'a Track> {
    let ours = |t: &&Track, automatic: bool| {
        (t.language == language || t.language.starts_with(&format!("{language}-")))
            && (t.kind == crate::subtitles::Kind::Automatic) == automatic
    };
    tracks
        .iter()
        .find(|t| ours(t, false))
        .or_else(|| tracks.iter().find(|t| ours(t, true)))
}

async fn cues_of(id: &str, track: &Track) -> Option<(Vec<(i64, i64, String)>, bool)> {
    let automatic = track.kind == crate::subtitles::Kind::Automatic;
    let text = match tokio::time::timeout(FETCH_TIMEOUT, download(&track.url)).await {
        Ok(Ok(text)) if (text.len() as u64) <= SUBTITLE_LIMIT => text,
        other => {
            crate::app_debug!("Level videos: no subtitles of {id}: {:?}", other.err());
            return None;
        }
    };
    let cues = tokio::task::spawn_blocking(move || {
        vtt::cues(&text)
            .into_iter()
            .filter(|c| c.timing.contains("-->"))
            .map(|c| {
                (
                    vtt::start_of(&c.timing) / 1000,
                    vtt::end_of(&c.timing) / 1000,
                    c.text,
                )
            })
            .collect::<Vec<_>>()
    })
    .await
    .ok()?;
    (!cues.is_empty()).then_some((cues, automatic))
}

/// What video `id` of `channel` is for the learner: kept when read lately,
/// worked out again from the kept words when what the learner knows
/// changed, else read from its subtitles. None when YouTube did not
/// answer.
async fn read(id: String, channel: String, language: String, search: u64) -> Option<Reading> {
    let now = seconds();
    let stamp = stamp(&state());
    let before = store().reading(&id).cloned();
    if let Some(reading) = before.filter(|r| r.fresh(&language, now)) {
        if reading.stamp == stamp {
            return Some(reading);
        }
        let (kept_id, kept_language) = (id.clone(), language.clone());
        let again = tokio::task::spawn_blocking(move || {
            let features = kept::load_features(&kept_id).filter(|f| f.language == kept_language)?;
            Some(Reading::of(
                &features,
                &measure(&features)?,
                reading.at,
                &stamp,
            ))
        })
        .await
        .ok()
        .flatten();
        if let Some(again) = again {
            keep(&id, again.clone());
            return Some(again);
        }
    }
    let _turn = READS.acquire().await.ok()?;
    if SEARCH.load(Ordering::Relaxed) != search {
        return None;
    }
    let stamp = kept::stamp(&state());
    let subtitles = tokio::time::timeout(
        READ_TIMEOUT,
        subtitles(&id, &language, languages::tracks(&id)),
    )
    .await;
    let Ok(subtitles) = subtitles else {
        crate::app_info!(
            "Level videos: the subtitles of {id} took over {} s; left out",
            READ_TIMEOUT.as_secs()
        );
        return None;
    };
    let (cues, automatic) = subtitles?;
    let (work_id, work_language) = (id.clone(), language.clone());
    let reading = tokio::task::spawn_blocking(move || {
        let none = || Reading::none(&work_language, now);
        let Some(features) = (!cues.is_empty())
            .then(|| features_of(&work_language, &cues, automatic))
            .flatten()
        else {
            return none();
        };
        let Some(measured) = measure(&features).filter(|m| m.said >= LEAST_SAID) else {
            return none();
        };
        kept::save_features(&work_id, &features);
        Reading::of(&features, &measured, now, &stamp)
    })
    .await
    .ok()?;
    if let Some(known) = reading.known {
        store().count_channel(&language, &channel, known);
        // Every list's card then says how hard it is too.
        remember(&id, known);
    }
    keep(&id, reading.clone());
    Some(reading)
}

fn keep(id: &str, reading: Reading) {
    let dropped = store().keep(id, reading);
    for old in dropped {
        kept::forget_features(&old);
    }
    changed();
}

/// A video accepted, with what was read of it.
#[derive(Clone)]
struct Found {
    video: VideoSummary,
    reading: Option<Reading>,
}

/// The videos for `request`.
pub(crate) async fn find(request: Request) -> Result<LevelFound, String> {
    let Request {
        language,
        kind,
        band,
        rounds,
        limit,
        explained_in,
        learning_on,
        counts,
        stream,
    } = request;
    let earlier = paused()
        .take()
        .filter(|r| stream == Some(true) && r.search == SEARCH.load(Ordering::Relaxed));
    let search = match &earlier {
        Some(run) => run.search,
        None => SEARCH.fetch_add(1, Ordering::Relaxed) + 1,
    };
    let lessons = kind == "lessons";
    let graded = kind == "graded";
    let spoken = if lessons { &explained_in } else { &language };
    let level = state().level_in(&language);
    let tier = LevelPicks::tier_of(language.clone(), level.map_or(-1.0, |l| l as f64));
    let measured = !lessons && block(&language, learning_on).is_empty();
    if kind == "native" && !measured {
        return Err(message("Not available in this build", &[]));
    }
    let free = measured && kind == "native" && !state().unlocked();
    let tag = lessons.then(|| level_tag(&language, level)).flatten();
    let queries = searches(&language, tier, &kind, explained_in == "zh", tag.as_deref());
    let seeds = if graded {
        seed_channels(&language, tier)
    } else {
        Vec::new()
    };
    let ask = Ask {
        // Lessons may be in a language YouTube spells another way.
        hl: match lessons {
            true => wander_language(spoken).1,
            false => spoken.clone(),
        },
        gl: region_for(&REGION.lock().expect("lock poisoned by a panic"), spoken),
        counts,
    };
    let target = coded_language(spoken).map(|l| l as i64);
    crate::app_info!(
        "Level videos ({kind}) in {spoken}: searching {} (hl {}, gl {})",
        queries
            .iter()
            .flatten()
            .map(|q| format!("\"{q}\""))
            .collect::<Vec<_>>()
            .join(", "),
        ask.hl,
        ask.gl.as_deref().unwrap_or("-")
    );
    let tier_i = i64::from(tier);
    let chinese = explained_in == "zh";
    on_core(async move {
        let run = match earlier {
            Some(run) => run,
            None => {
                let queries = if lessons && !chinese {
                    translated_searches(queries, &explained_in, tag.as_deref()).await
                } else {
                    queries
                };
                Run {
                    search,
                    listing: Listing::new(queries, &seeds, ask),
                    pool: Vec::new(),
                    check: LevelCheck::default(),
                    fetched: 0,
                    missed_in_row: 0,
                    checked: [0; 4],
                }
            }
        };
        let Run {
            mut listing,
            mut pool,
            mut check,
            mut fetched,
            mut missed_in_row,
            checked: [mut asked, mut kept_count, mut heard, mut by_channel],
            ..
        } = run;
        let had = pool.len();
        let started = std::time::Instant::now();
        let mut stop = false;
        while !stop
            && pool.len() < limit
            && !(stream.is_some() && pool.len() > had)
            && SEARCH.load(Ordering::Relaxed) == search
        {
            let batch: Vec<VideoSummary> = match listing.next().await {
                Ok(batch) if !batch.is_empty() => batch,
                Ok(_) => break,
                Err(e) if pool.is_empty() => return Err(e),
                Err(_) => break,
            };
            let batch: Vec<VideoSummary> = batch
                .into_iter()
                .filter(|v| v.kind == "video" && !v.live && !v.members && v.starts.is_none())
                .collect();
            let batch = crate::portrait::without_portraits(batch).await;
            // Only videos heard in the language.
            let mut checks: JoinSet<(usize, Checked)> = JoinSet::new();
            for (at, video) in batch.iter().enumerate() {
                let video = video.clone();
                match target {
                    Some(target) => {
                        checks.spawn(async move { (at, languages::check(&video, target).await) });
                    }
                    None => {
                        checks.spawn(async move {
                            (at, Checked { kept: true, ..Checked::default() })
                        });
                    }
                }
            }
            let mut passed = vec![false; batch.len()];
            while let Some(Ok((at, checked))) = checks.join_next().await {
                asked += 1;
                heard += i64::from(checked.heard);
                by_channel += i64::from(checked.by_channel);
                kept_count += i64::from(checked.kept);
                passed[at] = checked.kept;
            }
            if target.is_some() && kept_count == 0 {
                let answered = asked;
                if asked >= GIVE_UP_AFTER
                    || (answered >= GIVE_UP_AFTER / 4 && (heard + by_channel) * 4 >= answered * 3)
                {
                    break;
                }
            }
            let mut reads: Vec<(usize, tokio::task::JoinHandle<Option<Reading>>)> = Vec::new();
            let mut accepted: Vec<(usize, Option<Reading>)> = Vec::new();
            for (at, video) in batch.iter().enumerate().filter(|(at, _)| passed[*at]) {
                if !measured {
                    accepted.push((at, None));
                    continue;
                }
                check.asked += 1.0;
                let now = seconds();
                let before = store().reading(&video.id).cloned();
                if let Some(r) = &before
                    && r.language == language
                    && r.known.is_none()
                    && now - r.at < NO_SUBTITLES_FOR
                {
                    check.no_subtitles += 1.0;
                    if graded {
                        accepted.push((at, None));
                    }
                    continue;
                }
                let cached = before.as_ref().is_some_and(|r| r.fresh(&language, now));
                if !cached {
                    if free && store().free_left(&today()) <= 0 {
                        stop = true;
                        break;
                    }
                    if store().channel_given_up(&language, &video.channel_id) {
                        check.skipped += 1.0;
                        if graded {
                            accepted.push((at, None));
                        }
                        continue;
                    }
                    let full = fetched >= BUDGET * rounds;
                    let refusing = missed_in_row >= REFUSALS_BEFORE_STOP;
                    if full || refusing {
                        check.budget_spent |= full;
                        check.refused |= refusing;
                        if !graded {
                            stop = true;
                            break;
                        }
                        accepted.push((at, None));
                        continue;
                    }
                    fetched += 1;
                }
                reads.push((
                    at,
                    tokio::spawn(read(
                        video.id.clone(),
                        video.channel_id.clone(),
                        language.clone(),
                        search,
                    )),
                ));
            }
            // One wait for the whole batch, not one after another.
            let until = tokio::time::Instant::now() + GRADED_WAIT;
            for (at, mut handle) in reads {
                // Graded listening is all shown: one whose subtitles are slow
                // to come is not held back for long, only left unsorted.
                let done = if graded {
                    match tokio::time::timeout_at(until, &mut handle).await {
                        Ok(done) => done.ok().flatten(),
                        Err(_) => {
                            accepted.push((at, None));
                            continue;
                        }
                    }
                } else {
                    handle.await.ok().flatten()
                };
                let Some(reading) = done else {
                    check.failed += 1.0;
                    missed_in_row += 1;
                    if graded {
                        accepted.push((at, None));
                    }
                    continue;
                };
                missed_in_row = 0;
                if reading.known.is_none() {
                    check.no_subtitles += 1.0;
                    if graded {
                        accepted.push((at, None));
                    }
                } else {
                    check.measured += 1.0;
                    accepted.push((at, Some(reading)));
                }
            }
            accepted.sort_by_key(|(at, _)| *at);
            for (at, reading) in accepted {
                let video = &batch[at];
                if !crate::filters::keep(video) || video.seconds.is_some_and(|s| s < 60.0) {
                    continue;
                }
                if store().felt_of(&language, &video.id).is_some() {
                    continue;
                }
                if measured && !graded {
                    let near = reading.as_ref().is_some_and(|r| {
                        r.language == language && level_near(band, r.derived().level)
                    });
                    if !near || (free && !store().show_free(&video.id, &today())) {
                        continue;
                    }
                }
                pool.push(Found {
                    video: video.clone(),
                    reading: reading.filter(|r| r.language == language && r.known.is_some()),
                });
            }
        }
        if check.asked > 0.0 {
            crate::app_info!(
                "Level videos {language}: measured {} of {} in {:.1} s, {fetched} fetched, {} without subtitles in {language}, {} not answered, {} skipped for their channel{}{}",
                check.measured,
                check.asked,
                started.elapsed().as_secs_f64(),
                check.no_subtitles,
                check.failed,
                check.skipped,
                if check.budget_spent { "; stopped at the budget" } else { "" },
                if check.refused { "; stopped as YouTube stopped answering" } else { "" },
            );
        }
        let partial = stream.is_some()
            && !stop
            && pool.len() > had
            && pool.len() < limit
            && !listing.ended()
            && SEARCH.load(Ordering::Relaxed) == search;
        let more = !listing.ended();
        let found = rank(
            pool.clone(),
            &kind,
            &language,
            band,
            tier_i,
            tag.as_deref(),
            limit,
        );
        if partial {
            *paused() = Some(Run {
                search,
                listing,
                pool,
                check: check.clone(),
                fetched,
                missed_in_row,
                checked: [asked, kept_count, heard, by_channel],
            });
        }
        Ok(LevelFound {
            videos: found,
            check,
            more,
            partial,
            measured,
            tag,
        })
    })
    .await
}

/// `pool` best first: measured videos by how well they fit the band (graded
/// listening by nearness to 96 % known whatever its band; lessons by how
/// well their title names the level), the rest in the order found.
fn rank(
    pool: Vec<Found>,
    kind: &str,
    language: &str,
    band: u8,
    tier: i64,
    tag: Option<&str>,
    limit: usize,
) -> Vec<LevelVideo> {
    let scored: Vec<(Reading, Option<i64>, Option<f64>)> = {
        let store = store();
        pool.iter()
            .filter_map(|f| {
                f.reading.clone().map(|r| {
                    let fit = store.channel_fit(language, &f.video.channel_id);
                    (r, f.video.seconds.map(|s| s as i64), fit)
                })
            })
            .collect()
    };
    let shift = store().felt_shift(language);
    let mut scores = kept::scores(
        (kind != "graded").then_some(band),
        &scored,
        tier,
        shift,
        kind == "native",
    )
    .into_iter();
    let mut ranked: Vec<(f64, LevelVideo)> = pool
        .into_iter()
        .map(|f| {
            let rank = if kind == "lessons" {
                f64::from(level::lesson_fit(&f.video.title, tag))
            } else if f.reading.is_some() {
                scores.next().unwrap_or(-1.0)
            } else {
                -1.0
            };
            let derived = f.reading.as_ref().map(Reading::derived);
            let found = LevelVideo {
                known: f.reading.as_ref().and_then(|r| r.known),
                level: derived.as_ref().and_then(|d| d.level).map(f64::from),
                new_per_minute: f.reading.as_ref().map_or(0.0, |r| r.new_per_minute),
                pace: derived.as_ref().map_or(1.0, |d| f64::from(d.pace)),
                automatic: f.reading.as_ref().is_some_and(|r| r.automatic),
                doubtful: derived.as_ref().is_some_and(|d| d.doubtful),
                for_level: kind == "lessons"
                    && tag.is_some()
                    && level::lesson_fit(&f.video.title, tag) == 2,
                video: f.video,
            };
            (rank, found)
        })
        .collect();
    ranked.sort_by(|a, b| b.0.total_cmp(&a.0));
    ranked.into_iter().take(limit).map(|(_, v)| v).collect()
}

/// What the learning page keeps of the videos it found.
#[derive(Debug, Clone, PartialEq, JsObject)]
pub struct LevelView {
    /// The language looked for last; none until picked.
    pub language: Option<String>,
    /// The lessons' language; none until picked.
    pub explained_in: Option<String>,
    /// Languages whose learners were asked their level already.
    pub asked: Vec<String>,
    /// New native videos a learner without the pack may still be shown today.
    pub free_left: f64,
    /// New videos a round reads at most.
    pub budget: f64,
}

/// The language lessons are explained in: the one `picked`, else the
/// interface language's, else English (`interfaceExploreLanguage`).
fn explained(picked: Option<String>, interface: &str) -> String {
    picked.unwrap_or_else(|| {
        let base = interface.split('-').next().unwrap_or_default();
        match coded_language(base) {
            // Explore's own spelling of it ("fil" is "tl").
            Some(language) => format!("{language:?}").to_ascii_lowercase(),
            None => "en".to_owned(),
        }
    })
}

/// 按水平找视频.
#[module]
pub struct LevelVideos;

#[module]
impl LevelVideos {
    /// What is kept of the page: the languages picked, those asked their
    /// level, and the free allowance.
    pub fn view() -> LevelView {
        let s = store();
        LevelView {
            language: s.language.clone(),
            explained_in: s.explained_in.clone(),
            asked: s.levels_asked(),
            free_left: s.free_left(&today()) as f64,
            budget: BUDGET as f64,
        }
    }

    /// The languages lessons can be explained in.
    pub fn explained_languages() -> Vec<String> {
        language_codes()
    }

    /// The English name of one of [LevelVideos::explained_languages].
    pub fn explained_name(code: String) -> String {
        language_name(&code).to_owned()
    }

    /// The language lessons are explained in, `picked` or else after the
    /// interface language.
    pub fn explained_in(picked: Option<String>, interface_language: String) -> String {
        explained(picked, &interface_language)
    }

    /// Ends the search that is running: its page was left.
    pub fn stop() {
        SEARCH.fetch_add(1, Ordering::Relaxed);
        paused().take();
    }

    /// Searches from the region picked in Explore, `gl` empty for none.
    pub fn from_region(gl: String) {
        if gl.len() <= 2 {
            *REGION.lock().expect("lock poisoned by a panic") = gl;
        }
    }

    /// Remembers the language picked and the lessons' language.
    pub fn choose(language: Option<String>, explained_in: Option<String>) {
        {
            let mut s = store();
            if let Some(language) = language.filter(|l| l.len() <= 8) {
                s.language = Some(language);
            }
            if let Some(explained) = explained_in.filter(|l| l.len() <= 12) {
                s.explained_in = Some(explained);
            }
        }
        changed();
    }

    /// Notes that the learner of `language` was asked their level, whatever
    /// they answered.
    pub fn mark_level_asked(language: String) {
        store().mark_level_asked(&language);
        changed();
    }

    /// Why videos spoken in `language` cannot be measured now: `learningOff`
    /// or `dictionary`; empty when they can.
    pub fn block(language: String, learning_on: bool) -> String {
        block(&language, learning_on).to_owned()
    }

    /// The learner found video `id` of `channel` too hard or too easy: it is
    /// not recommended again, and later picks in `language` lean the other
    /// way.
    pub fn feel(language: String, id: String, channel: String, too_hard: bool) {
        if !kept::is_id(&id) || language.len() > 8 {
            return;
        }
        store().feel(&language, &id, &channel, too_hard);
        changed();
    }

    /// The videos for a learner of `language`: `kind` is `graded`, `native`
    /// or `lessons` (explained in `explained_in`); native ones in `band`
    /// (0 easy to 4 too hard), nearest its middle first. At most `limit`,
    /// reading at most `rounds` times the budget of new videos. Rejects with
    /// a sentence to show when YouTube cannot be reached or the videos
    /// cannot be measured.
    #[allow(clippy::too_many_arguments)]
    pub async fn find(
        language: String,
        kind: String,
        band: f64,
        rounds: f64,
        limit: f64,
        explained_in: String,
        learning_on: bool,
        counts: String,
        stream: Option<bool>,
    ) -> Result<LevelFound, String> {
        if !matches!(kind.as_str(), "graded" | "native" | "lessons")
            || languages::index_of(&language).is_none()
        {
            return Err(message("Nothing found", &[]));
        }
        find(Request {
            language,
            kind,
            band: band.clamp(0.0, 4.0) as u8,
            rounds: rounds.clamp(1.0, 50.0) as i64,
            limit: limit.clamp(1.0, 200.0) as usize,
            explained_in,
            learning_on,
            counts: crate::youtube::short_tag(counts),
            stream,
        })
        .await
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn lesson_searches_name_a_language_youtube_has_no_interface_in() {
        let jv = lumtub_discover::search_words::anchor(coded_language("jv").expect("offered"));
        assert_eq!(anchored("grammar".into(), jv), "grammar basa Jawa");
        assert_eq!(anchored("basa Jawa".into(), jv), "basa Jawa");
        assert_eq!(anchored("grammar".into(), None), "grammar");
    }

    #[test]
    fn lessons_are_explained_in_the_interface_language_when_offered() {
        assert_eq!(explained(None, "zh-Hant"), "zh");
        assert_eq!(explained(None, "nl"), "nl");
        assert_eq!(explained(None, "fil-PH"), "tl");
        assert_eq!(explained(None, "xx"), "en");
        assert_eq!(explained(Some("de".into()), "zh"), "de");
    }

    #[test]
    fn a_video_may_stand_in_for_the_band_next_to_it() {
        assert!(level_near(1, Some(1)));
        assert!(level_near(1, Some(0)));
        assert!(level_near(1, Some(2)));
        assert!(!level_near(1, Some(3)));
        assert!(!level_near(3, Some(4)));
        assert!(level_near(4, Some(4)));
        assert!(!level_near(1, None));
    }

    #[test]
    fn nothing_is_measured_while_learning_is_off() {
        assert_eq!(block("en", false), "learningOff");
    }

    #[test]
    fn languages_with_a_home_country() {
        assert_eq!(home_country("ja"), Some("JP"));
        assert_eq!(home_country("en"), None);
        assert_eq!(languages::index_of("zh"), Some(1));
    }

    #[test]
    fn the_free_allowance_starts_at_eight_then_three_a_day() {
        let mut store = kept::Store::default();
        assert_eq!(store.free_left("2026-12-16"), 8);
        for i in 0..8 {
            assert!(store.show_free(&format!("id{i:09}"), "2026-12-16"));
        }
        assert_eq!(store.free_left("2026-12-16"), 3);
        assert!(store.show_free("id000000000", "2026-12-16"));
        for i in 0..3 {
            assert!(store.show_free(&format!("new{i:08}"), "2026-12-16"));
        }
        assert_eq!(store.free_left("2026-12-16"), 0);
        assert!(!store.show_free("another0000", "2026-12-16"));
        assert!(store.show_free("new00000000", "2026-12-16"));
        assert_eq!(store.free_left("2026-12-17"), 3);
    }

    /// Searches YouTube for slow English, asks which results are heard in
    /// English and reads the subtitles of the first.
    #[test]
    #[ignore = "asks www.youtube.com"]
    fn live_a_graded_search_finds_english_videos_with_subtitles() {
        lumtub_net::http::runtime().block_on(async {
            let ask = Ask {
                hl: "en".into(),
                gl: None,
                counts: "en".into(),
            };
            let steps = searches("en", 0, "graded", false, None);
            let mut listing = Listing::new(steps, &seed_channels("en", 0), ask);
            let mut batch = listing.next().await.expect("a search answers");
            assert!(!batch.is_empty());
            for _ in 0..4 {
                match listing.next().await {
                    Ok(more) if !more.is_empty() => batch.extend(more),
                    _ => break,
                }
            }
            let target = languages::index_of("en").expect("English is a learning language");
            let mut cues = Vec::new();
            for video in batch.iter().filter(|v| v.kind == "video") {
                if !languages::check(video, target).await.kept {
                    continue;
                }
                if let Some((found, _)) =
                    subtitles(&video.id, "en", languages::tracks(&video.id)).await
                    && !found.is_empty()
                {
                    cues = found;
                    break;
                }
            }
            if cues.is_empty() {
                // Search results answered from a data center are often
                // unplayable, so a known playable video stands in.
                cues = subtitles("dQw4w9WgXcQ", "en", None)
                    .await
                    .expect("YouTube answers")
                    .0;
            }
            assert!(!cues.is_empty(), "a video has English subtitles");
            assert!(cues.iter().all(|(start, end, _)| start <= end));
        });
    }
}

#[cfg(test)]
mod region_tests {
    use super::region_for;

    #[test]
    fn the_region_picked_comes_before_the_languages_own() {
        assert_eq!(region_for("US", "ja").as_deref(), Some("US"));
        assert_eq!(region_for("", "ja").as_deref(), Some("JP"));
        assert_eq!(region_for("", "en"), None);
    }
}
