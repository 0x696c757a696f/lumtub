//! What Explore keeps of a zone's videos for each of its modes, how it
//! orders them and where it searches from (lib/app/explore_controller.dart
//! `_loadExplore`'s `where` and `rank`, lib/explore_filters.dart).

use std::collections::HashSet;

use lumtub_discover::search_words;
use lumtub_discover::taste::Taste;
use lumtub_extractor::filter::{self, Language};
use lumtub_settings::flutter_settings;
use nsh_core::prelude::*;
use serde_json::Value;

use crate::explore_listening::{Listening, Turn};
use crate::faith;
use crate::home::{self, ForYouAsk};
use crate::learning_level_language as languages;
use crate::search::{Mode, VideoSummary};

/// 冷门宝藏: videos of at least four minutes with at most this many views.
const GEM_MAX_VIEWS: f64 = 50_000.0;
/// 新人新作: videos of at least a minute with at most this many views.
const FRESH_MAX_VIEWS: f64 = 5_000.0;
/// The shortest a gem or a selected video is, in seconds.
const GEM_MIN_SECONDS: f64 = 240.0;
const FRESH_MIN_SECONDS: f64 = 60.0;
/// A channel the taste finds this much skipped is left out of For you.
const SKIPPED: f64 = -0.3;

/// The upload periods Latest asks for one after another (`period_code`:
/// today, this week, this month, this year). YouTube reads a search's
/// order by upload date no more, only its upload period, so the newest
/// are found by the period and each page is ordered here.
const LATEST_PERIODS: [u8; 4] = [2, 3, 4, 5];
/// Newest streams: the live ones that started in the last hour, then
/// today's. A stream has no start time in a result, so the period alone
/// says how new it is.
const LIVE_LATEST_PERIODS: [u8; 2] = [1, 2];
/// Replays: today's videos, this week's, this month's. They are a few
/// among a period's videos, the newest of each load first.
const REPLAY_PERIODS: [u8; 3] = [2, 3, 4];

/// YouTube's Live page. Its shelf of upcoming streams is the only list of
/// streams that have not started: no search finds one, in any period.
const LIVE_PAGE: &str = "UC4R8DWoMoI7CAwX8_LjQHig";
/// The page of that shelf alone: the tab "livetab" and the shelf's number.
const UPCOMING_SHELF: &str = "EgdsaXZldGFikgEDCKMK";

/// What asks YouTube for the upcoming streams of the country [gl], named
/// in [hl], or for the page after [continuation]. The list is the
/// country's, not a zone's ([Plan::lists_upcoming]).
pub(crate) fn upcoming_request(continuation: Option<&str>, hl: &str, gl: Option<&str>) -> Value {
    let mut body = crate::search::request_in("", continuation, None, hl, gl);
    if continuation.is_none()
        && let Some(fields) = body.as_object_mut()
    {
        fields.remove("query");
        fields.insert("browseId".to_owned(), LIVE_PAGE.into());
        fields.insert("params".to_owned(), UPCOMING_SHELF.into());
    }
    body
}

/// [videos] with the stream that starts first on top, those with no start
/// time last. n log n in the videos of one page.
pub(crate) fn soonest_first(videos: &mut [VideoSummary]) {
    videos.sort_by(|a, b| {
        let at = |v: &VideoSummary| v.starts.unwrap_or(f64::INFINITY);
        at(a).total_cmp(&at(b))
    });
}

/// How long the upload period of [code] is (`period_code`), in seconds.
fn period_seconds(code: u8) -> Option<f64> {
    const DAY: f64 = 86_400.0;
    match code {
        1 => Some(3_600.0),
        2 => Some(DAY),
        3 => Some(7.0 * DAY),
        4 => Some(30.0 * DAY),
        5 => Some(365.0 * DAY),
        _ => None,
    }
}

/// Whether a video published at [published] was in the period before the
/// one at [stage] of [periods], which showed it already. A video with no
/// date is kept.
pub(crate) fn in_earlier_period(
    periods: &[u8],
    stage: usize,
    published: Option<f64>,
    now: f64,
) -> bool {
    let earlier = stage
        .checked_sub(1)
        .and_then(|s| periods.get(s))
        .and_then(|code| period_seconds(*code));
    earlier.is_some_and(|span| published.is_some_and(|at| now - at < span))
}

/// Where a load that goes through several periods goes on: the period's
/// place and YouTube's continuation in it, none for the period's start.
/// A load of one period keeps YouTube's continuation as it is.
pub(crate) fn place(continuation: Option<String>, periods: usize) -> (usize, Option<String>) {
    if periods <= 1 {
        return (0, continuation);
    }
    let Some((stage, token)) = continuation.as_deref().and_then(|c| c.split_once(':')) else {
        return (0, None);
    };
    let stage = stage.parse().map_or(0, |s: usize| s.min(periods - 1));
    (stage, Some(token.to_owned()).filter(|t| !t.is_empty()))
}

/// Which search the stage [stage] of a load is of: 0 for the zone's own,
/// which goes through `periods` stages, then the wider ones, a stage each.
pub(crate) fn search_of(stage: usize, periods: usize) -> usize {
    (stage + 1).saturating_sub(periods)
}

/// The continuation [place] reads back.
pub(crate) fn bookmark(stage: usize, token: Option<String>, periods: usize) -> Option<String> {
    if periods <= 1 {
        return token;
    }
    Some(format!("{stage}:{}", token.unwrap_or_default()))
}

/// The day ChatGPT came out, 2022-11-30 (UTC), as seconds: the videos of
/// "before generative AI" are published before it.
const AI_CUTOFF: i64 = 1_669_766_400;

/// Whether a video published at the Unix time [published], as far as a
/// listing says (`timestamp`: "4 years ago" read as the latest it could
/// be), was surely published on or after [AI_CUTOFF] at [now]: the video
/// may be up to one such unit older, so it is left out only when even the
/// earliest it could be is not before the day (`publishedAfterAi`). Without
/// a date nothing is guessed: the search was bounded already.
fn published_after_ai(published: Option<i64>, now: i64) -> bool {
    const DAY: i64 = 86_400;
    let Some(published) = published else {
        return false;
    };
    // YouTube counts in the largest unit that fits.
    let unit = match now - published {
        ago if ago >= 365 * DAY => 365 * DAY,
        ago if ago >= 30 * DAY => 30 * DAY,
        ago if ago >= 7 * DAY => 7 * DAY,
        _ => DAY,
    };
    published - unit >= AI_CUTOFF
}

/// A page of an Explore load: the videos, the next page's token, and
/// whether the load ran out of time with more to read, so scrolling reads
/// no further and Keep looking does (`VideoListLoader.stopped`).
#[derive(Debug, Clone, PartialEq, JsObject)]
pub struct ExplorePage {
    pub videos: Vec<VideoSummary>,
    pub continuation: Option<String>,
    pub stopped: bool,
    /// How many videos the load looked at, shown or not; with a language
    /// picked, how many were asked what they are spoken in.
    pub read: f64,
    /// A language is picked and YouTube refuses to be asked for now, so
    /// the listings decide.
    pub refused: bool,
    /// What was found so far: the rest of what was asked for is still
    /// looked for, and the next page is asked for at once.
    pub partial: bool,
}

/// The filters of the Explore page besides the zone and the mode.
#[derive(Debug, Clone, PartialEq, Default, JsObject)]
pub struct ExploreOptions {
    /// How long the videos are: `short`, `medium`, `long`; else any.
    pub duration: String,
    /// The country YouTube ranks for (its `gl`, "JP"); empty for any.
    pub region: String,
    /// The language the videos are in, by its place in the languages list
    /// (0 for any).
    pub spoken: f64,
    /// How sharp the videos are: `hd`, `uhd`, `hdr`; else any.
    pub quality: String,
    /// Only videos published before generative AI, where the mode has
    /// them.
    pub before_ai: bool,
    /// What For you and New creators read the history from; none for the
    /// other modes.
    pub ask: Option<ForYouAsk>,
    /// The zone is one of Religion & faith, which keeps to its own
    /// searches: the country's upcoming streams are not its.
    pub faith: bool,
    /// What is searched once the zone runs out, the narrowest first
    /// (`Explore.wider`); none for the mixed "All" and the user's own zones.
    pub wider: Vec<String>,
    /// The zone is one of the user's own: once its translated search runs
    /// out, its words are searched as written.
    pub own: bool,
    /// The ids of videos left out: those marked "Not interested", and in
    /// the mixed "All" those watched or on the home page already.
    pub left_out: Vec<String>,
    /// The list is asked for by hand while it shows: not from memory.
    pub anew: bool,
    /// How much further than at first a language is looked for (Keep
    /// looking after none was found): 0, 1, ...
    pub depth: f64,
}

impl ExploreOptions {
    /// What tells one list from another in these options.
    pub(crate) fn key(&self) -> String {
        format!(
            "{} {} {} {} {}",
            self.duration, self.region, self.spoken, self.quality, self.before_ai
        )
    }
}

/// Videos the language check goes over before a load that kept none
/// gives up (`VideoLanguages.giveUpAfterDefault`).
const GIVE_UP_AFTER: usize = 240;

/// The deepest a language is looked for.
const MAX_DEPTH: usize = 20;

/// What a load's language check went over (`LanguageCheck`).
#[derive(Debug, Default, Clone, Copy, PartialEq)]
pub(crate) struct Heard {
    pub asked: usize,
    pub kept: usize,
    /// Told by their audio or automatic captions.
    pub heard: usize,
    /// Left out unasked, their channel being plainly in another language.
    pub by_channel: usize,
    /// Not asked, as YouTube refuses: their listings decided.
    pub unanswered: usize,
}

impl Heard {
    /// Whether to stop looking: nothing kept in the first few hundred, or
    /// in a quarter of that with nearly all told as another language (the
    /// search brings another language's videos, and reading on costs
    /// seconds for nothing).
    pub(crate) fn gives_up(&self, depth: usize) -> bool {
        let after = GIVE_UP_AFTER * (depth.min(MAX_DEPTH) + 1);
        self.kept == 0
            && (self.asked >= after
                || (self.asked >= after / 4
                    && (self.heard + self.by_channel) * 4 >= self.asked * 3))
    }
}

/// One Explore load's choices.
pub(crate) struct Plan {
    mode: Mode,
    before_ai: bool,
    spoken: Language,
    region: String,
    duration: u8,
    taste: Option<Taste>,
    shorts: String,
    /// The channels watched or followed, which New creators leaves out.
    known: HashSet<String>,
    faith: bool,
    left_out: HashSet<String>,
}

impl Plan {
    pub(crate) fn new(mode: Mode, options: &ExploreOptions) -> Plan {
        let spoken = filter::language_at(options.spoken.max(0.0) as u32).unwrap_or(Language::Any);
        // A country code is two capital ASCII letters.
        let region = Some(options.region.as_str())
            .filter(|r| r.len() == 2 && r.bytes().all(|b| b.is_ascii_uppercase()))
            .unwrap_or_default()
            .to_owned();
        let ask = options.ask.as_ref();
        Plan {
            mode,
            before_ai: options.before_ai && !mode.is_live() && mode != Mode::Fresh,
            spoken,
            region,
            duration: match options.duration.as_str() {
                "short" => 1,
                "medium" => 3,
                "long" => 2,
                _ => 0,
            },
            taste: ask
                .filter(|_| mode == Mode::ForYou)
                .and_then(home::tastes)
                .map(|(long, _)| long),
            shorts: ask.map(|a| a.shorts.clone()).unwrap_or_default(),
            known: ask
                .filter(|_| mode == Mode::Fresh)
                .map(|a| {
                    a.history
                        .iter()
                        .map(|w| home::channel_key(&w.video))
                        .chain(a.followed.iter().cloned())
                        .collect()
                })
                .unwrap_or_default(),
            faith: options.faith,
            left_out: options.left_out.iter().cloned().collect(),
        }
    }

    /// Whether a video that names no tradition can be told from one that
    /// names one Lumtub has no words for, so that a strict zone may leave it
    /// out. Streams are seldom titled by their church.
    pub(crate) fn tells_traditions(&self) -> bool {
        !self.mode.is_live() && faith::has_words(self.spoken)
    }

    /// Whether only videos from before generative AI are searched for.
    pub(crate) fn before_ai(&self) -> bool {
        self.before_ai
    }

    /// The length filter's code (`SearchDuration`), 0 for any.
    pub(crate) fn duration(&self) -> u8 {
        self.duration
    }

    /// Whether the load lists the country's upcoming streams
    /// ([upcoming_request]) instead of searching the zone.
    pub(crate) fn lists_upcoming(&self) -> bool {
        self.mode == Mode::LiveUpcoming && !self.faith
    }

    /// The country to search from: the one picked, else the home country
    /// of the language picked.
    pub(crate) fn region(&self) -> Option<String> {
        if !self.region.is_empty() {
            return Some(self.region.clone());
        }
        home_country(self.spoken).map(str::to_owned)
    }

    /// The language YouTube is asked in: the one picked, else English.
    pub(crate) fn hl(&self) -> String {
        hl(self.spoken).to_owned()
    }

    /// The language the zones' words are searched in, and whether in
    /// traditional characters: the language picked, else the region's,
    /// else that of an interface (`ui`, its tag) other than Chinese. None
    /// when they are searched as written: the zones' words are Chinese,
    /// which finds Chinese videos.
    pub(crate) fn words_in(&self, ui: &str) -> Option<(Language, bool)> {
        let regional = search_words::language_of_region(&self.region);
        let language = [self.spoken, regional]
            .into_iter()
            .find(|l| *l != Language::Any)
            .unwrap_or_else(|| interface_language(ui));
        // Taiwan and Hong Kong write traditional characters.
        let traditional =
            language == Language::Zh && matches!(self.region().as_deref(), Some("TW" | "HK"));
        (language != Language::Any && (language != Language::Zh || traditional))
            .then_some((language, traditional))
    }

    /// `queries` naming the language picked, where YouTube has no
    /// interface in it and a search would bring its neighbour's videos.
    pub(crate) fn anchored(&self, queries: Vec<String>) -> Vec<String> {
        let Some(anchor) = search_words::anchor(self.spoken) else {
            return queries;
        };
        queries
            .into_iter()
            .map(|q| {
                if q.contains(anchor) {
                    q
                } else {
                    format!("{q} {anchor}")
                }
            })
            .collect()
    }

    /// The language picked as the log names it; none for any.
    pub(crate) fn spoken_name(&self) -> Option<String> {
        (self.spoken != Language::Any).then(|| format!("{:?}", self.spoken).to_ascii_lowercase())
    }

    /// Writes what a load's language check went over to the log, as the
    /// Flutter app does: an Explore page that stays empty shows why.
    pub(crate) fn log_heard(&self, list: &Listening) {
        let heard = &list.heard;
        let Some(spoken) = self.spoken_name() else {
            return;
        };
        crate::app_info!(
            "Language {spoken}: kept {} of {} videos in {:.1} s, {} told by audio or captions, {} left out by their channel, {} read by their listing while YouTube refuses; {}",
            heard.kept,
            heard.asked,
            list.took.as_secs_f64(),
            heard.heard,
            heard.by_channel,
            heard.unanswered,
            list.told
                .iter()
                .map(|(by, count)| format!("{by} {count}"))
                .collect::<Vec<_>>()
                .join(", ")
        );
    }

    /// The next videos of `list` spoken in the language picked, the first
    /// told first ([Listening::hear]); all of them when none is. A
    /// listing's titles are machine translations, so each video is asked
    /// (`VideoLanguages.only`): its audio or automatic captions tell, else
    /// its own texts. While YouTube refuses and none is asked, its listing
    /// does ([search_words::listed_in]), so that the page is not left empty.
    pub(crate) async fn spoken_only(&self, list: &mut Listening, turn: Turn) -> Vec<VideoSummary> {
        if !self.listens() {
            return list.all();
        }
        let target = self.spoken as i64;
        let ask = |video: VideoSummary| async move {
            // A channel or a playlist among the results is in no language.
            if video.kind != "video" {
                return languages::Checked {
                    kept: true,
                    ..Default::default()
                };
            }
            languages::check(&video, target).await
        };
        let listed = |v: &VideoSummary| search_words::listed_in(&v.title, &v.channel, self.spoken);
        list.hear(turn, ask, listed).await
    }

    /// Puts the `videos` likely to be spoken in the language picked first,
    /// to be asked about while the load has time: those of channels heard in
    /// it, then by their listing ([search_words::doubt]), last those of
    /// channels heard in others. Within each, the order of the mode, or
    /// where it goes by views that of the searches, taken in turn: over all
    /// searches, the most watched videos are mostly in other languages.
    /// n log n in the videos of one load.
    pub(crate) fn likely_first(&self, videos: &mut [VideoSummary]) {
        if !matches!(self.mode, Mode::Popular | Mode::Long | Mode::LiveViewers) {
            self.rank(videos);
        }
        let target = self.spoken as i64;
        videos.sort_by_cached_key(
            |v| match languages::channel_heard_in(&v.channel_id, target) {
                Some(true) => 0,
                Some(false) => 5,
                None => 1 + search_words::doubt(&v.title, &v.channel, self.spoken),
            },
        );
    }

    /// Whether each video is asked what it is spoken in.
    pub(crate) fn listens(&self) -> bool {
        self.spoken != Language::Any
    }

    /// Whether the language check goes by the listings for now.
    pub(crate) fn refused(&self) -> bool {
        self.listens() && languages::rests()
    }

    /// How many videos a load looks for before it shows a page.
    pub(crate) fn fill(&self, mixed: bool) -> usize {
        match self.mode {
            Mode::Gems | Mode::Fresh | Mode::LiveReplay => 8,
            Mode::LiveUpcoming => 4,
            _ if mixed || self.faith || self.spoken != Language::Any => 8,
            _ => 1,
        }
    }

    /// The most result pages a load reads: upcoming streams and replays
    /// are few among a date-sorted search's videos.
    pub(crate) fn pages(&self) -> usize {
        match self.mode {
            Mode::LiveUpcoming | Mode::LiveReplay => 8,
            _ => 25,
        }
    }

    /// The upload-date filters a load asks for in turn (`period_code`):
    /// the periods of Latest, of the newest streams and of replays, else
    /// only [date]. Videos from before generative AI are in none of the
    /// periods.
    pub(crate) fn periods(&self, date: u8) -> Vec<u8> {
        if self.before_ai {
            return vec![0];
        }
        match self.mode {
            Mode::Latest => LATEST_PERIODS.to_vec(),
            Mode::LiveLatest => LIVE_LATEST_PERIODS.to_vec(),
            Mode::LiveReplay => REPLAY_PERIODS.to_vec(),
            _ => vec![date],
        }
    }

    /// [videos] the newest first in Latest and among replays, those with
    /// no date last; else as they are. n log n in the videos of one load.
    pub(crate) fn newest_first(&self, videos: &mut [VideoSummary]) {
        if matches!(self.mode, Mode::Latest | Mode::LiveReplay) {
            videos.sort_by_cached_key(|v| order_key(v.published.unwrap_or(f64::NEG_INFINITY)));
        }
    }

    /// Whether the entry of a result, and its row, belong in the mode.
    pub(crate) fn admits(&self, entry: &Value, video: &VideoSummary) -> bool {
        let status = entry.get("live_status").and_then(Value::as_str);
        let seconds = video.seconds;
        let kept = match self.mode {
            Mode::LiveUpcoming => status == Some("is_upcoming"),
            Mode::LiveReplay => status == Some("was_live"),
            Mode::Gems => {
                video.views.is_some_and(|v| v <= GEM_MAX_VIEWS)
                    && seconds.is_some_and(|s| s >= GEM_MIN_SECONDS)
            }
            Mode::Fresh => {
                video.views.is_some_and(|v| v <= FRESH_MAX_VIEWS)
                    && seconds.is_some_and(|s| s >= FRESH_MIN_SECONDS)
                    && !self.known.contains(&home::channel_key(video))
            }
            Mode::Curated => seconds.is_none_or(|s| s >= GEM_MIN_SECONDS),
            Mode::ForYou => {
                home::shorts_penalty(&self.shorts, video).is_some()
                    && self
                        .taste
                        .as_ref()
                        .is_none_or(|t| t.affinity(&home::channel_key(video)) >= SKIPPED)
            }
            _ => true,
        };
        let published = entry.get("timestamp").and_then(Value::as_i64);
        let now = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map_or(0, |d| d.as_secs() as i64);
        kept && !self.left_out.contains(&video.id)
            && !(self.faith && filter::looks_like_bait(&video.title))
            && !(self.before_ai && published_after_ai(published, now))
    }

    /// [videos] with what the history likes first in For you
    /// (`AppController.exploreScore`), the newest first in Latest, the most
    /// watched first where the mode goes by views, as YouTube orders each
    /// search but not several together, and the stream that starts first
    /// on top of the upcoming ones; else as they are.
    pub(crate) fn rank(&self, videos: &mut [VideoSummary]) {
        self.newest_first(videos);
        match self.mode {
            Mode::Popular | Mode::Long | Mode::LiveViewers => {
                videos.sort_by_cached_key(|v| order_key(v.views.unwrap_or(-1.0)));
            }
            Mode::LiveUpcoming => soonest_first(videos),
            _ => {}
        }
        let Some(taste) = &self.taste else {
            return;
        };
        let score = |v: &VideoSummary| {
            let views = v.views.unwrap_or(0.0);
            0.55 * taste.title_match(&v.title)
                + 0.35 * taste.affinity(&home::channel_key(v)).max(0.0)
                + 0.1 * ((views + 1.0).log10() / 7.0).min(1.0)
                - home::shorts_penalty(&self.shorts, v).unwrap_or(0.0)
        };
        videos.sort_by_cached_key(|v| order_key(score(v)));
    }
}

/// A key that sorts the higher [score] first, as `f64::total_cmp` does.
fn order_key(score: f64) -> std::cmp::Reverse<i64> {
    let bits = score.to_bits() as i64;
    std::cmp::Reverse(bits ^ (((bits >> 63) as u64) >> 1) as i64)
}

/// Explore's language for one of Wander's ISO 639 codes, and the code
/// YouTube is asked in: the interface it offers for the language, else
/// the code itself (`_wanderLanguage`).
pub(crate) fn wander_language(code: &str) -> (Language, String) {
    let named = match code {
        "nb" => "no",
        "fil" => "tl",
        other => other,
    };
    match LANGUAGES
        .iter()
        .find(|(l, _)| format!("{l:?}").eq_ignore_ascii_case(named))
    {
        Some((l, _)) if *l != Language::Any => (*l, hl(*l).to_owned()),
        _ => (Language::Any, code.to_owned()),
    }
}

/// Explore's language for a code ("tl", "fil", "nb"), none for one it does
/// not offer.
pub(crate) fn coded_language(code: &str) -> Option<Language> {
    let (language, _) = wander_language(code);
    (language != Language::Any).then_some(language)
}

/// The codes of the languages videos can be asked for in, in Explore's order.
pub(crate) fn language_codes() -> Vec<String> {
    LANGUAGES
        .iter()
        .skip(1)
        .map(|(l, _)| format!("{l:?}").to_ascii_lowercase())
        .collect()
}

/// The English name of the language coded `code`, empty for none.
pub(crate) fn language_name(code: &str) -> &'static str {
    let found = coded_language(code);
    LANGUAGES
        .iter()
        .find(|(l, _)| Some(*l) == found)
        .map_or("", |(_, name)| name)
}

/// The language of the interface tagged `ui` ("it", "pt-BR"), as far as
/// Explore offers it; none for Chinese, whose words the zones are in.
fn interface_language(ui: &str) -> Language {
    let code = ui.split('-').next().unwrap_or_default();
    if code.eq_ignore_ascii_case("zh") {
        return Language::Any;
    }
    let named = |(l, _): &&(Language, &str)| format!("{l:?}").eq_ignore_ascii_case(code);
    LANGUAGES
        .iter()
        .find(named)
        .or_else(|| LANGUAGES.iter().find(|(l, _)| hl(*l) == code))
        .map_or(Language::Any, |(l, _)| *l)
}

/// The language YouTube is asked in for a search in [language], as it
/// spells its interface languages (`ExploreLanguage.youtubeHl`).
fn hl(language: Language) -> &'static str {
    use Language::*;
    match language {
        Any | En | Eo | La => "en",
        Zh => "zh",
        Ja => "ja",
        Ko => "ko",
        Es => "es",
        Fr => "fr",
        De => "de",
        Pt => "pt",
        Ru | Tk => "ru",
        Ar => "ar",
        Hi => "hi",
        Th => "th",
        Vi => "vi",
        It => "it",
        Nl => "nl",
        Tr => "tr",
        Id | Jv | Su => "id",
        Ms => "ms",
        Tl => "fil",
        Pl => "pl",
        Uk => "uk",
        Cs => "cs",
        Ro => "ro",
        Hu => "hu",
        El => "el",
        Sv => "sv",
        No => "no",
        Da => "da",
        Fi => "fi",
        He => "iw",
        Fa => "fa",
        Ur => "ur",
        Bn => "bn",
        Ta => "ta",
        Te => "te",
        Af => "af",
        Am | Ti => "am",
        Az => "az",
        Be => "be",
        Bg => "bg",
        Et => "et",
        Eu => "eu",
        Gl => "gl",
        Gu => "gu",
        Hy => "hy",
        Is => "is",
        Ka => "ka",
        Km => "km",
        Kn => "kn",
        Lo => "lo",
        Lt => "lt",
        Lv => "lv",
        Mk => "mk",
        Ml => "ml",
        Mn => "mn",
        Mr => "mr",
        My => "my",
        Ne => "ne",
        Pa => "pa",
        Si => "si",
        Sk => "sk",
        Sq => "sq",
        Sw => "sw",
        Uz => "uz",
    }
}

/// The country most of [language]'s videos come from, searched as from
/// when no region is picked (`ExploreLanguage.homeCountry`).
fn home_country(language: Language) -> Option<&'static str> {
    use Language::*;
    Some(match language {
        Ja => "JP",
        Ko => "KR",
        Fr => "FR",
        De => "DE",
        Pt => "BR",
        Ru => "RU",
        Hi | Ta | Te | Gu | Kn | Ml | Mr | Pa => "IN",
        Th => "TH",
        Vi => "VN",
        It => "IT",
        Nl => "NL",
        Tr => "TR",
        Id | Jv | Su => "ID",
        Ms => "MY",
        Tl => "PH",
        Pl => "PL",
        Uk => "UA",
        Cs => "CZ",
        Ro => "RO",
        Hu => "HU",
        El => "GR",
        Sv => "SE",
        No => "NO",
        Da => "DK",
        Fi => "FI",
        He => "IL",
        Ur => "PK",
        Bn => "BD",
        Af => "ZA",
        Az => "AZ",
        Be => "BY",
        Bg => "BG",
        Et => "EE",
        Eu | Gl => "ES",
        Is => "IS",
        Ka => "GE",
        Km => "KH",
        Lo => "LA",
        Lt => "LT",
        Lv => "LV",
        Mk => "MK",
        Ne => "NP",
        Si => "LK",
        Sk => "SK",
        Sw => "TZ",
        _ => return None,
    })
}

/// A country the Explore page ranks for, "All regions" first.
const REGIONS: [(&str, &str); 111] = [
    ("All regions", ""),
    ("Mainland China", "CN"),
    ("Taiwan", "TW"),
    ("Hong Kong", "HK"),
    ("Japan", "JP"),
    ("South Korea", "KR"),
    ("Singapore", "SG"),
    ("Malaysia", "MY"),
    ("Thailand", "TH"),
    ("Vietnam", "VN"),
    ("Indonesia", "ID"),
    ("Philippines", "PH"),
    ("Cambodia", "KH"),
    ("Laos", "LA"),
    ("India", "IN"),
    ("Pakistan", "PK"),
    ("Bangladesh", "BD"),
    ("Sri Lanka", "LK"),
    ("Nepal", "NP"),
    ("Kazakhstan", "KZ"),
    ("Türkiye", "TR"),
    ("Israel", "IL"),
    ("Saudi Arabia", "SA"),
    ("United Arab Emirates", "AE"),
    ("Qatar", "QA"),
    ("Kuwait", "KW"),
    ("Bahrain", "BH"),
    ("Oman", "OM"),
    ("Jordan", "JO"),
    ("Lebanon", "LB"),
    ("Iraq", "IQ"),
    ("Yemen", "YE"),
    ("United Kingdom", "GB"),
    ("Ireland", "IE"),
    ("France", "FR"),
    ("Germany", "DE"),
    ("Austria", "AT"),
    ("Switzerland", "CH"),
    ("Netherlands", "NL"),
    ("Belgium", "BE"),
    ("Luxembourg", "LU"),
    ("Spain", "ES"),
    ("Portugal", "PT"),
    ("Italy", "IT"),
    ("Malta", "MT"),
    ("Greece", "GR"),
    ("Cyprus", "CY"),
    ("Sweden", "SE"),
    ("Norway", "NO"),
    ("Denmark", "DK"),
    ("Finland", "FI"),
    ("Iceland", "IS"),
    ("Poland", "PL"),
    ("Czechia", "CZ"),
    ("Slovakia", "SK"),
    ("Hungary", "HU"),
    ("Romania", "RO"),
    ("Bulgaria", "BG"),
    ("Croatia", "HR"),
    ("Slovenia", "SI"),
    ("Serbia", "RS"),
    ("Bosnia and Herzegovina", "BA"),
    ("Montenegro", "ME"),
    ("North Macedonia", "MK"),
    ("Estonia", "EE"),
    ("Latvia", "LV"),
    ("Lithuania", "LT"),
    ("Ukraine", "UA"),
    ("Belarus", "BY"),
    ("Moldova", "MD"),
    ("Georgia", "GE"),
    ("Azerbaijan", "AZ"),
    ("Russia", "RU"),
    ("United States", "US"),
    ("Canada", "CA"),
    ("Mexico", "MX"),
    ("Brazil", "BR"),
    ("Argentina", "AR"),
    ("Chile", "CL"),
    ("Colombia", "CO"),
    ("Peru", "PE"),
    ("Venezuela", "VE"),
    ("Ecuador", "EC"),
    ("Bolivia", "BO"),
    ("Paraguay", "PY"),
    ("Uruguay", "UY"),
    ("Costa Rica", "CR"),
    ("Panama", "PA"),
    ("Guatemala", "GT"),
    ("Honduras", "HN"),
    ("El Salvador", "SV"),
    ("Nicaragua", "NI"),
    ("Dominican Republic", "DO"),
    ("Puerto Rico", "PR"),
    ("Jamaica", "JM"),
    ("Egypt", "EG"),
    ("Morocco", "MA"),
    ("Algeria", "DZ"),
    ("Tunisia", "TN"),
    ("Libya", "LY"),
    ("Nigeria", "NG"),
    ("Ghana", "GH"),
    ("Senegal", "SN"),
    ("Kenya", "KE"),
    ("Tanzania", "TZ"),
    ("Uganda", "UG"),
    ("South Africa", "ZA"),
    ("Zimbabwe", "ZW"),
    ("Australia", "AU"),
    ("New Zealand", "NZ"),
    ("Papua New Guinea", "PG"),
];

/// The regions whose name in the Flutter app's `ExploreRegion` is a word
/// rather than the `gl` in small letters.
const REGION_WORDS: [(&str, &str); 4] = [
    ("india", "IN"),
    ("turkey", "TR"),
    ("iceland", "IS"),
    ("dominican", "DO"),
];
/// The same of `ExploreLanguage` and the core's names.
const LANGUAGE_WORDS: [(&str, &str); 2] = [("turkish", "tr"), ("icelandic", "is")];

/// The `gl` of the region the Flutter app saved as [name].
fn flutter_region(name: &str) -> Option<&'static str> {
    let word = REGION_WORDS.iter().find(|(word, _)| *word == name);
    let gl = word.map_or_else(|| name.to_ascii_uppercase(), |(_, gl)| (*gl).to_owned());
    let mut offered = REGIONS.iter().map(|(_, gl)| *gl);
    offered.find(|known| !known.is_empty() && *known == gl)
}

/// The place of the language the Flutter app saved as [name].
fn flutter_language(name: &str) -> Option<usize> {
    let word = LANGUAGE_WORDS.iter().find(|(word, _)| *word == name);
    let name = word.map_or(name, |(_, known)| known);
    LANGUAGES
        .iter()
        .position(|(language, _)| format!("{language:?}").eq_ignore_ascii_case(name))
}

/// What the Flutter app calls the regions and languages here, both ways.
pub(crate) const FLUTTER_NAMES: flutter_settings::Explore = flutter_settings::Explore {
    region: &flutter_region,
    language: &flutter_language,
    region_name: &|gl| {
        let word = REGION_WORDS.iter().find(|(_, known)| *known == gl);
        match word {
            Some((word, _)) => (*word).to_owned(),
            None if gl.is_empty() => "any".to_owned(),
            None => gl.to_ascii_lowercase(),
        }
    },
    language_name: &|at| {
        let name = format!("{:?}", LANGUAGES.get(at)?.0).to_ascii_lowercase();
        let word = LANGUAGE_WORDS.iter().find(|(_, known)| *known == name);
        Some(word.map_or(name, |(word, _)| (*word).to_owned()))
    },
};

/// The languages of the Explore page, in the core's order
/// ([filter::language_at]): a language's place here is what the core is asked.
const LANGUAGES: [(Language, &str); 71] = [
    (Language::Any, "All languages"),
    (Language::Zh, "Chinese"),
    (Language::Ja, "Japanese"),
    (Language::Ko, "Korean"),
    (Language::En, "English"),
    (Language::Es, "Spanish"),
    (Language::Fr, "French"),
    (Language::De, "German"),
    (Language::Pt, "Portuguese"),
    (Language::Ru, "Russian"),
    (Language::Ar, "Arabic"),
    (Language::Hi, "Hindi"),
    (Language::Th, "Thai"),
    (Language::Vi, "Vietnamese"),
    (Language::It, "Italian"),
    (Language::Nl, "Dutch"),
    (Language::Tr, "Turkish"),
    (Language::Id, "Indonesian"),
    (Language::Ms, "Malay"),
    (Language::Tl, "Filipino"),
    (Language::Pl, "Polish"),
    (Language::Uk, "Ukrainian"),
    (Language::Cs, "Czech"),
    (Language::Ro, "Romanian"),
    (Language::Hu, "Hungarian"),
    (Language::El, "Greek"),
    (Language::Sv, "Swedish"),
    (Language::No, "Norwegian"),
    (Language::Da, "Danish"),
    (Language::Fi, "Finnish"),
    (Language::He, "Hebrew"),
    (Language::Fa, "Persian"),
    (Language::Ur, "Urdu"),
    (Language::Bn, "Bengali"),
    (Language::Ta, "Tamil"),
    (Language::Te, "Telugu"),
    (Language::Af, "Afrikaans"),
    (Language::Am, "Amharic"),
    (Language::Az, "Azerbaijani"),
    (Language::Be, "Belarusian"),
    (Language::Bg, "Bulgarian"),
    (Language::Eo, "Esperanto"),
    (Language::Et, "Estonian"),
    (Language::Eu, "Basque"),
    (Language::Gl, "Galician"),
    (Language::Gu, "Gujarati"),
    (Language::Hy, "Armenian"),
    (Language::Is, "Icelandic"),
    (Language::Jv, "Javanese"),
    (Language::Ka, "Georgian"),
    (Language::Km, "Khmer"),
    (Language::Kn, "Kannada"),
    (Language::La, "Latin"),
    (Language::Lo, "Lao"),
    (Language::Lt, "Lithuanian"),
    (Language::Lv, "Latvian"),
    (Language::Mk, "Macedonian"),
    (Language::Ml, "Malayalam"),
    (Language::Mn, "Mongolian"),
    (Language::Mr, "Marathi"),
    (Language::My, "Burmese"),
    (Language::Ne, "Nepali"),
    (Language::Pa, "Punjabi"),
    (Language::Si, "Sinhala"),
    (Language::Sk, "Slovak"),
    (Language::Sq, "Albanian"),
    (Language::Su, "Sundanese"),
    (Language::Sw, "Swahili"),
    (Language::Ti, "Tigrinya"),
    (Language::Tk, "Turkmen"),
    (Language::Uz, "Uzbek"),
];

/// Type for every zone but Religion & faith (`ContentFormat`); the first
/// choice is "any".
const FORMATS: &[(&str, &str)] = &[
    ("Any", ""),
    ("Tutorials", "tutorial 教程"),
    ("Lectures and courses", "lecture course 课程"),
    ("Documentary", "documentary 纪录片"),
    ("Interviews and podcasts", "interview podcast 访谈"),
    ("Reviews", "review 评测"),
    ("Explainers", "explained analysis 解析"),
    ("News", "news 新闻"),
    ("Vlog", "vlog"),
    ("Compilations", "compilation 合集"),
];

/// Viewpoint for every zone but Religion & faith (`ContentView`).
const VIEWS: &[(&str, &str)] = &[
    ("Any", ""),
    ("Beginner-friendly", "beginner explained 入门"),
    ("In depth", "in-depth expert 深度"),
    ("Critical", "critique criticism 批评"),
    ("Comparisons and debates", "debate versus 对比"),
    ("First-hand", "my experience 亲身经历"),
];

/// Type for Religion & faith (`FaithFormat`).
const FAITH_FORMATS: &[(&str, &str)] = &[
    ("Any", ""),
    ("Lecture", "lecture 讲座"),
    ("Documentary", "documentary 纪录片"),
    ("Liturgy", "liturgy 礼仪"),
    ("Interview", "interview 访谈"),
    ("Debate", "debate 辩论"),
    ("Music", "music 音乐"),
    ("News", "news 新闻"),
];

/// Viewpoint for Religion & faith (`FaithView`).
const FAITH_VIEWS: &[(&str, &str)] = &[
    ("Any", ""),
    ("From within a faith", "sermon testimony 信仰分享"),
    ("Neutral scholarship", "academic lecture university"),
    ("Critical discussion", "critique criticism"),
    ("Interfaith dialogue", "interfaith dialogue"),
];

/// How sharp the videos are, by the value [ExploreOptions] takes
/// (`SearchQuality`).
const QUALITIES: [(&str, &str); 4] = [
    ("any", "Any quality"),
    ("hd", "HD 1080p"),
    ("uhd", "4K"),
    ("hdr", "HDR"),
];

fn formats_of(faith: bool) -> &'static [(&'static str, &'static str)] {
    if faith { FAITH_FORMATS } else { FORMATS }
}

fn views_of(faith: bool) -> &'static [(&'static str, &'static str)] {
    if faith { FAITH_VIEWS } else { VIEWS }
}

/// The words of the choice called `label`, none when it is not offered
/// there (a zone of another kind kept the choice).
fn words(choices: &[(&str, &'static str)], label: &str) -> &'static str {
    let found = choices.iter().find(|(name, _)| *name == label);
    found.map_or("", |(_, words)| words)
}

fn choices(list: &[(&str, &str)]) -> Vec<WordChoice> {
    list.iter()
        .map(|(label, words)| WordChoice {
            label: (*label).to_owned(),
            words: (*words).to_owned(),
        })
        .collect()
}

/// A Type or Viewpoint choice: words added to the zone's search, so it
/// leans the results rather than sorting them (`WordFilter`).
#[derive(Debug, Clone, PartialEq, JsObject)]
pub struct WordChoice {
    /// Its name in English.
    pub label: String,
    /// The words it adds; empty for any.
    pub words: String,
}

/// A Quality choice.
#[derive(Debug, Clone, PartialEq, JsObject)]
pub struct QualityChoice {
    /// What the load is asked for.
    pub value: String,
    /// Its name in English.
    pub label: String,
}

/// The Region and Language filters kept across runs.
#[derive(Debug, Clone, PartialEq, Default, JsObject)]
pub struct ExploreKept {
    /// The region's `gl`; empty for any.
    pub region: String,
    /// The language's place in the languages list; 0 for any.
    pub language: f64,
}

/// A country Explore ranks for.
#[derive(Debug, Clone, PartialEq, JsObject)]
pub struct ExploreRegion {
    /// Its name in English.
    pub label: String,
    /// YouTube's `gl` for it; empty for any.
    pub gl: String,
}

/// The tables of the Explore page's filters, and what they make of a search.
#[module]
pub struct Explore;

#[module]
impl Explore {
    /// The regions, "All regions" first.
    pub fn regions() -> Vec<ExploreRegion> {
        REGIONS
            .iter()
            .map(|(label, gl)| ExploreRegion {
                label: (*label).to_owned(),
                gl: (*gl).to_owned(),
            })
            .collect()
    }

    /// The languages' names in English, in the core's order, "All
    /// languages" first.
    pub fn languages() -> Vec<String> {
        LANGUAGES
            .iter()
            .map(|(_, name)| (*name).to_owned())
            .collect()
    }

    /// The types a zone offers: its own list in Religion & faith.
    pub fn formats(faith: bool) -> Vec<WordChoice> {
        choices(formats_of(faith))
    }

    /// The viewpoints a zone offers: its own list in Religion & faith.
    pub fn views(faith: bool) -> Vec<WordChoice> {
        choices(views_of(faith))
    }

    /// The qualities offered, "any" first.
    pub fn qualities() -> Vec<QualityChoice> {
        QUALITIES
            .iter()
            .map(|(value, label)| QualityChoice {
                value: (*value).to_owned(),
                label: (*label).to_owned(),
            })
            .collect()
    }

    /// The words the type called `label` adds; empty for any.
    pub fn format_words(faith: bool, label: String) -> String {
        words(formats_of(faith), &label).to_owned()
    }

    /// The words the viewpoint called `label` adds; empty for any.
    pub fn view_words(faith: bool, label: String) -> String {
        words(views_of(faith), &label).to_owned()
    }

    /// The period a search for news keeps to where none is picked ("week",
    /// "year"); "any" for other searches.
    pub fn news_period(query: String) -> String {
        search_words::news_period(&query)
            .unwrap_or("any")
            .to_owned()
    }

    /// `queries` with the words of the type and viewpoint picked.
    pub fn queries(queries: Vec<String>, faith: bool, format: String, view: String) -> Vec<String> {
        let added = [
            words(formats_of(faith), &format),
            words(views_of(faith), &view),
        ];
        queries
            .into_iter()
            .map(|mut query| {
                for words in added.iter().filter(|w| !w.is_empty()) {
                    query.push(' ');
                    query.push_str(words);
                }
                query
            })
            .collect()
    }

    /// The wider searches a zone goes on with once `query` runs out: those
    /// of the sub-category `sub` around the one shown (empty for none), the
    /// zone's (`topic`), and with a language picked (`spoken`) those of
    /// its sub-categories (`subs`), shown with the type and viewpoint
    /// picked.
    #[allow(
        clippy::too_many_arguments,
        reason = "one call from the page, named there"
    )]
    pub fn wider(
        query: String,
        topic: String,
        sub: String,
        subs: Vec<String>,
        faith: bool,
        format: String,
        view: String,
        spoken: f64,
    ) -> Vec<String> {
        let filters = [
            words(formats_of(faith), &format),
            words(views_of(faith), &view),
        ];
        search_words::wider(&search_words::Zone {
            query,
            topic,
            sub: Some(sub).filter(|s| !s.is_empty()),
            subs,
            filters: filters.join(" ").trim().to_owned(),
            language: spoken > 0.0,
        })
    }

    /// What a sub-category searches for: its own words, or for a `local`
    /// one the news of the reader's country (`exploreSubQuery`,
    /// `localNewsQuery`): the region `gl` picked, else the home country of
    /// the language picked (`spoken`), else of `ui_language`'s; its own
    /// words when none of those names a country.
    pub fn sub_query(
        query: String,
        local: bool,
        gl: String,
        spoken: f64,
        ui_language: String,
    ) -> String {
        if !local {
            return query;
        }
        let country = Explore::country(gl, spoken, ui_language);
        REGIONS
            .iter()
            .find(|(_, gl)| !gl.is_empty() && *gl == country)
            .map_or(query, |(name, _)| format!("{name} news"))
    }

    /// The country local news is about, which it is searched from as well
    /// (`exploreLocalCountry`): the region `gl` picked, else the home
    /// country of the language picked (`spoken`), else of `ui_language`'s;
    /// empty when none of them names one.
    pub fn country(gl: String, spoken: f64, ui_language: String) -> String {
        if !gl.is_empty() {
            return gl;
        }
        let code = ui_language.split('-').next().unwrap_or_default();
        filter::language_at(spoken.max(0.0) as u32)
            .and_then(home_country)
            .or_else(|| {
                let mut same = LANGUAGES.iter().filter(|(l, _)| hl(*l) == code);
                same.find_map(|(l, _)| home_country(*l))
            })
            .unwrap_or_default()
            .to_owned()
    }

    /// The stored Region and Language; what is not offered is left off.
    pub fn kept(raw: String) -> ExploreKept {
        let value: Value = serde_json::from_str(&raw).unwrap_or(Value::Null);
        let region = value["region"].as_str().unwrap_or_default();
        let language = value["language"].as_f64().unwrap_or(0.0);
        let listed = language.fract() == 0.0 && (0.0..LANGUAGES.len() as f64).contains(&language);
        ExploreKept {
            region: REGIONS
                .iter()
                .find(|(_, gl)| *gl == region)
                .map_or_else(String::new, |(_, gl)| (*gl).to_owned()),
            language: if listed { language } else { 0.0 },
        }
    }

    /// The text that keeps the Region and Language.
    pub fn stored(region: String, language: f64) -> String {
        serde_json::json!({"region": region, "language": language as u32}).to_string()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn the_zones_words_are_searched_in_the_language_picked_the_regions_or_the_interfaces() {
        let plan = |spoken: Language, region: &str| {
            let options = ExploreOptions {
                spoken: f64::from(spoken as u32),
                region: region.to_owned(),
                ..ExploreOptions::default()
            };
            Plan::new(Mode::Popular, &options)
        };
        let none = plan(Language::Any, "");
        // Chinese words find Chinese videos: a Chinese interface's.
        assert_eq!(none.words_in("zh-Hans"), None);
        assert_eq!(none.words_in("it"), Some((Language::It, false)));
        assert_eq!(none.words_in("pt-BR"), Some((Language::Pt, false)));
        assert_eq!(none.words_in("fil"), Some((Language::Tl, false)));
        assert_eq!(
            plan(Language::En, "").words_in("zh-Hans"),
            Some((Language::En, false))
        );
        assert_eq!(
            plan(Language::Any, "JP").words_in("zh-Hans"),
            Some((Language::Ja, false))
        );
        assert_eq!(
            plan(Language::It, "JP").words_in("zh-Hans"),
            Some((Language::It, false))
        );
        assert_eq!(plan(Language::Zh, "").words_in("en"), None);
        assert_eq!(
            plan(Language::Zh, "TW").words_in("en"),
            Some((Language::Zh, true))
        );
        assert_eq!(
            plan(Language::Any, "HK").words_in("zh-Hans"),
            Some((Language::Zh, true))
        );
    }

    #[test]
    fn a_language_youtube_has_no_interface_in_is_named_in_its_searches() {
        let plan = |spoken: Language| {
            let options = ExploreOptions {
                spoken: f64::from(spoken as u32),
                ..ExploreOptions::default()
            };
            Plan::new(Mode::Popular, &options)
        };
        let queries = || vec!["missa".to_owned(), "cantus Latine".to_owned()];
        assert_eq!(
            plan(Language::La).anchored(queries()),
            ["missa Latine", "cantus Latine"]
        );
        assert_eq!(plan(Language::It).anchored(queries()), queries());
        assert_eq!(plan(Language::It).spoken_name().as_deref(), Some("it"));
        assert_eq!(plan(Language::Any).spoken_name(), None);
    }

    #[test]
    fn a_load_that_finds_none_in_the_language_stops_looking() {
        let went = |asked, kept, heard, by_channel| Heard {
            asked,
            kept,
            heard,
            by_channel,
            unanswered: 0,
        };
        assert!(!went(59, 0, 59, 0).gives_up(0));
        // Nearly all told as another language.
        assert!(went(60, 0, 40, 5).gives_up(0));
        assert!(!went(60, 0, 20, 5).gives_up(0));
        assert!(!went(239, 0, 0, 0).gives_up(0));
        assert!(went(240, 0, 0, 0).gives_up(0));
        assert!(!went(400, 1, 300, 0).gives_up(0));
        // Keep looking goes further.
        assert!(!went(479, 0, 0, 0).gives_up(1));
        assert!(went(480, 0, 0, 0).gives_up(1));
    }

    #[test]
    fn a_title_no_longer_decides_what_a_video_is_spoken_in() {
        let options = ExploreOptions {
            spoken: f64::from(Language::En as u32),
            ..ExploreOptions::default()
        };
        let plan = Plan::new(Mode::Popular, &options);
        let mut chinese = video(10.0, 100.0);
        chinese.title = "什么是基督教".into();
        // Its `/player` answer tells (`spoken_only`), not its listed title.
        assert!(plan.admits(&json!({}), &chinese));
        let all = Plan::new(Mode::Popular, &ExploreOptions::default());
        let videos = vec![chinese];
        let mut list = Listening::new(None);
        list.add(videos.clone(), 0);
        let kept =
            lumtub_net::http::runtime().block_on(all.spoken_only(&mut list, Turn::of(false)));
        assert_eq!(kept, videos);
        assert_eq!(list.heard, Heard::default());
    }

    #[test]
    fn the_flutter_names_of_regions_and_languages_are_found() {
        assert_eq!(flutter_region("jp"), Some("JP"));
        assert_eq!(flutter_region("india"), Some("IN"));
        assert_eq!(flutter_region("dominican"), Some("DO"));
        assert_eq!(flutter_region("any"), None);
        assert_eq!(flutter_region(""), None);
        assert_eq!(flutter_language("any"), Some(0));
        assert_eq!(flutter_language("zh"), Some(1));
        assert_eq!(flutter_language("turkish"), Some(16));
        assert_eq!(flutter_language("icelandic"), Some(47));
        assert_eq!(flutter_language("klingon"), None);
    }

    fn video(views: f64, seconds: f64) -> VideoSummary {
        VideoSummary {
            age: None,
            members: false,
            starts: None,
            published: None,
            id: "aaaaaaaaaaa".into(),
            kind: "video".into(),
            title: "A title".into(),
            channel: "Channel".into(),
            channel_id: "UCaaaaaaaaaaaaaaaaaaaaaa".into(),
            seconds: Some(seconds),
            views: Some(views),
            live: false,
            length: String::new(),
            count: String::new(),
            thumbnail: String::new(),
        }
    }

    fn plan(mode: Mode) -> Plan {
        Plan::new(mode, &ExploreOptions::default())
    }

    #[test]
    fn gems_and_new_creators_keep_few_views() {
        let none = json!({});
        assert!(plan(Mode::Gems).admits(&none, &video(900.0, 300.0)));
        assert!(!plan(Mode::Gems).admits(&none, &video(60_000.0, 300.0)));
        assert!(!plan(Mode::Gems).admits(&none, &video(900.0, 100.0)));
        assert!(plan(Mode::Fresh).admits(&none, &video(900.0, 100.0)));
        assert!(!plan(Mode::Fresh).admits(&none, &video(9_000.0, 100.0)));
    }

    #[test]
    fn a_language_is_looked_for_where_it_is_likely_before_what_is_most_watched() {
        let french = |mode| {
            let options = ExploreOptions {
                spoken: f64::from(Language::Fr as u32),
                ..ExploreOptions::default()
            };
            Plan::new(mode, &options)
        };
        let video = |title: &str, views: f64, published: f64| VideoSummary {
            title: title.into(),
            views: Some(views),
            published: Some(published),
            ..VideoSummary::default()
        };
        let found = || {
            vec![
                video("The history of the world and its people", 9e9, 9.0),
                video("Les plus beaux villages de la France", 10.0, 1.0),
                video("Comment faire du pain à la maison", 20.0, 5.0),
            ]
        };
        let order = |mode| {
            let mut videos = found();
            french(mode).likely_first(&mut videos);
            videos.iter().map(|v| v.views).collect::<Vec<_>>()
        };
        // By views, the searches' order stands; by date, the newest first.
        assert_eq!(order(Mode::Popular), [Some(10.0), Some(20.0), Some(9e9)]);
        assert_eq!(order(Mode::Latest), [Some(20.0), Some(10.0), Some(9e9)]);
    }

    #[test]
    fn latest_asks_for_today_then_longer_periods_and_orders_by_date() {
        assert_eq!(plan(Mode::Latest).periods(0), vec![2, 3, 4, 5]);
        assert_eq!(plan(Mode::Popular).periods(3), vec![3]);
        let old = ExploreOptions {
            before_ai: true,
            ..ExploreOptions::default()
        };
        assert_eq!(Plan::new(Mode::Latest, &old).periods(0), vec![0]);

        let at = |published: Option<f64>| VideoSummary {
            published,
            ..video(1.0, 60.0)
        };
        let mut videos = vec![at(Some(10.0)), at(None), at(Some(30.0)), at(Some(20.0))];
        plan(Mode::Latest).rank(&mut videos);
        let order: Vec<_> = videos.iter().map(|v| v.published).collect();
        assert_eq!(order, [Some(30.0), Some(20.0), Some(10.0), None]);
        let mut videos = vec![at(Some(10.0)), at(Some(30.0))];
        plan(Mode::Popular).rank(&mut videos);
        assert_eq!(videos[0].published, Some(10.0));
    }

    #[test]
    fn a_later_period_leaves_out_what_the_one_before_showed() {
        const DAY: f64 = 86_400.0;
        let now = 2_000_000_000.0;
        let latest = plan(Mode::Latest).periods(0);
        assert!(!in_earlier_period(&latest, 0, Some(now - 3_600.0), now));
        assert!(in_earlier_period(&latest, 1, Some(now - 3_600.0), now));
        assert!(!in_earlier_period(&latest, 1, Some(now - 2.0 * DAY), now));
        assert!(in_earlier_period(&latest, 2, Some(now - 2.0 * DAY), now));
        assert!(!in_earlier_period(&latest, 3, Some(now - 40.0 * DAY), now));
        assert!(!in_earlier_period(&latest, 2, None, now));
        // A replay of two days ago was among this week's, not today's.
        let replays = plan(Mode::LiveReplay).periods(0);
        assert!(!in_earlier_period(&replays, 1, Some(now - 2.0 * DAY), now));
        assert!(in_earlier_period(&replays, 2, Some(now - 2.0 * DAY), now));
        // One period has none before it.
        assert!(!in_earlier_period(&[3], 0, Some(now - 60.0), now));
    }

    #[test]
    fn streams_are_found_by_when_they_started_not_by_a_date_order() {
        // YouTube reads a search's order by upload date no more.
        assert_eq!(plan(Mode::LiveLatest).periods(4), vec![1, 2]);
        assert_eq!(plan(Mode::LiveReplay).periods(4), vec![2, 3, 4]);
        assert_eq!(plan(Mode::LiveViewers).periods(0), vec![0]);
        let at = |published: Option<f64>| VideoSummary {
            published,
            ..video(1.0, 60.0)
        };
        let mut replays = vec![at(Some(10.0)), at(None), at(Some(30.0))];
        plan(Mode::LiveReplay).rank(&mut replays);
        let order: Vec<_> = replays.iter().map(|v| v.published).collect();
        assert_eq!(order, [Some(30.0), Some(10.0), None]);
    }

    #[test]
    fn a_load_through_periods_goes_on_where_it_was() {
        assert_eq!(place(None, 4), (0, None));
        let next = bookmark(0, Some("token".into()), 4);
        assert_eq!(place(next, 4), (0, Some("token".into())));
        let next = bookmark(2, None, 4);
        assert_eq!(place(next, 4), (2, None));
        assert_eq!(place(Some("9:x".into()), 4), (3, Some("x".into())));
        assert_eq!(place(Some("not ours".into()), 4), (0, None));
        // One period keeps YouTube's continuation untouched.
        assert_eq!(bookmark(0, Some("a:b".into()), 1), Some("a:b".into()));
        assert_eq!(place(Some("a:b".into()), 1), (0, Some("a:b".into())));
    }

    #[test]
    fn a_load_goes_through_its_periods_then_its_wider_searches() {
        let of = |periods| (0..5).map(|s| search_of(s, periods)).collect::<Vec<_>>();
        assert_eq!(of(1), [0, 1, 2, 3, 4]);
        assert_eq!(of(4), [0, 0, 0, 0, 1]);
    }

    #[test]
    fn a_zone_goes_on_with_wider_searches_of_its_own() {
        let wider = |spoken| {
            Explore::wider(
                "知识 科普".into(),
                "知识 科普".into(),
                String::new(),
                vec!["科普".into(), "历史 纪录片".into()],
                false,
                String::new(),
                String::new(),
                spoken,
            )
        };
        assert!(wider(0.0).is_empty());
        assert_eq!(wider(9.0), ["科普", "历史 纪录片"]);
    }

    #[test]
    fn before_ai_leaves_out_what_is_surely_newer() {
        const DAY: i64 = 86_400;
        let now = AI_CUTOFF + 1500 * DAY;
        // "2 years ago" could be up to a year older, still after the day.
        assert!(published_after_ai(Some(now - 2 * 365 * DAY), now));
        // "4 years ago" may have been published before it.
        assert!(!published_after_ai(Some(now - 4 * 365 * DAY), now));
        assert!(!published_after_ai(None, now));
    }

    #[test]
    fn new_creators_leave_out_known_channels() {
        let options = ExploreOptions {
            ask: Some(ForYouAsk {
                followed: vec!["UCaaaaaaaaaaaaaaaaaaaaaa".into()],
                ..ForYouAsk::default()
            }),
            ..ExploreOptions::default()
        };
        let plan = Plan::new(Mode::Fresh, &options);
        assert!(!plan.admits(&json!({}), &video(10.0, 100.0)));
    }

    #[test]
    fn upcoming_and_replays_go_by_the_live_status() {
        let upcoming = json!({"live_status": "is_upcoming"});
        let replay = json!({"live_status": "was_live"});
        assert!(plan(Mode::LiveUpcoming).admits(&upcoming, &video(0.0, 0.0)));
        assert!(!plan(Mode::LiveUpcoming).admits(&replay, &video(0.0, 0.0)));
        assert!(plan(Mode::LiveReplay).admits(&replay, &video(0.0, 0.0)));
    }

    #[test]
    fn upcoming_streams_are_asked_of_the_live_page_s_shelf_then_by_its_token() {
        let first = upcoming_request(None, "it", Some("IT"));
        assert_eq!(first["browseId"], LIVE_PAGE);
        assert_eq!(first["params"], UPCOMING_SHELF);
        assert!(first.get("query").is_none());
        assert_eq!(first["context"]["client"]["hl"], "it");
        assert_eq!(first["context"]["client"]["gl"], "IT");
        assert!(plan(Mode::LiveUpcoming).lists_upcoming());
        assert!(!plan(Mode::LiveReplay).lists_upcoming());
        let faith = ExploreOptions {
            faith: true,
            ..ExploreOptions::default()
        };
        assert!(!Plan::new(Mode::LiveUpcoming, &faith).lists_upcoming());
        let next = upcoming_request(Some("token"), "en", None);
        assert_eq!(next["continuation"], "token");
        assert!(next.get("browseId").is_none());
        assert!(next["context"]["client"].get("gl").is_none());
    }

    #[test]
    fn the_live_page_s_shelf_reads_as_upcoming_streams_the_soonest_first() {
        let item = |id: &str, starts: &str| {
            json!({"richItemRenderer": {"content": {"videoRenderer": {
                "videoId": id,
                "title": {"runs": [{"text": "A stream"}]},
                "ownerText": {"runs": [{"text": "Channel"}]},
                "upcomingEventData": {"startTime": starts},
            }}}})
        };
        let answer = json!({"contents": {"twoColumnBrowseResultsRenderer": {"tabs": [
            {"tabRenderer": {"content": {"richGridRenderer": {"contents": [
                item("bbbbbbbbbbb", "1798455600"),
                item("aaaaaaaaaaa", "1798387200"),
            ]}}}},
        ]}}});
        let plan = plan(Mode::LiveUpcoming);
        let mut page = crate::search::page_where(&answer, "en", |e, v| plan.admits(e, v));
        soonest_first(&mut page.videos);
        let read: Vec<_> = page
            .videos
            .iter()
            .map(|v| (v.id.as_str(), v.starts))
            .collect();
        assert_eq!(
            read,
            [
                ("aaaaaaaaaaa", Some(1_798_387_200.0)),
                ("bbbbbbbbbbb", Some(1_798_455_600.0)),
            ]
        );
    }

    #[test]
    fn a_zone_leaves_out_what_was_seen_and_a_faith_zone_what_is_bait() {
        let video = |id: &str, title: &str| VideoSummary {
            id: id.into(),
            title: title.into(),
            ..VideoSummary::default()
        };
        let options = |faith| ExploreOptions {
            faith,
            left_out: vec!["seen".into()],
            ..ExploreOptions::default()
        };
        let entry = json!({});
        let admits =
            |faith, v: &VideoSummary| Plan::new(Mode::Popular, &options(faith)).admits(&entry, v);
        assert!(!admits(false, &video("seen", "A talk")));
        assert!(admits(
            false,
            &video("new", "Atheist DESTROYS pastor in debate")
        ));
        assert!(!admits(
            true,
            &video("new", "Atheist DESTROYS pastor in debate")
        ));
        assert!(admits(
            true,
            &video("new", "Holy Mass from St Peter's Basilica")
        ));
        assert_eq!(Plan::new(Mode::Popular, &options(true)).fill(false), 8);
    }

    #[test]
    fn a_strict_zone_needs_words_in_the_language_picked() {
        let tells = |mode, spoken: Language| {
            let options = ExploreOptions {
                spoken: f64::from(spoken as u32),
                ..ExploreOptions::default()
            };
            Plan::new(mode, &options).tells_traditions()
        };
        assert!(tells(Mode::Popular, Language::Any));
        assert!(tells(Mode::Popular, Language::It));
        assert!(!tells(Mode::Popular, Language::Nl));
        assert!(!tells(Mode::LiveViewers, Language::It));
    }

    #[test]
    fn the_most_watched_come_first_whichever_search_brought_them() {
        let seen = |views| VideoSummary {
            views,
            ..VideoSummary::default()
        };
        let mut videos = [seen(Some(5.0)), seen(None), seen(Some(90.0))];
        plan(Mode::Curated).rank(&mut videos);
        assert_eq!(videos[0].views, Some(5.0));
        plan(Mode::Popular).rank(&mut videos);
        assert_eq!(videos.map(|v| v.views), [Some(90.0), Some(5.0), None]);
    }

    #[test]
    fn a_language_picked_searches_from_its_country() {
        let mut options = ExploreOptions {
            spoken: f64::from(Language::Ja as u32),
            ..ExploreOptions::default()
        };
        let plan = Plan::new(Mode::Popular, &options);
        assert_eq!(plan.region().as_deref(), Some("JP"));
        assert_eq!(plan.hl(), "ja");
        options.region = "TW".into();
        assert_eq!(
            Plan::new(Mode::Popular, &options).region().as_deref(),
            Some("TW")
        );
        assert_eq!(hl(Language::Tl), "fil");
        options.region = "tw".into();
        assert_eq!(
            Plan::new(Mode::Popular, &options).region(),
            Some("JP".into())
        );
    }

    #[test]
    fn every_language_has_a_youtube_code() {
        let mut index = 0;
        while let Some(language) = filter::language_at(index) {
            let code = hl(language);
            assert!((2..=3).contains(&code.len()), "{language:?}");
            assert!(code.bytes().all(|b| b.is_ascii_lowercase()), "{language:?}");
            index += 1;
        }
        assert_eq!(hl(Language::Zh), "zh");
        assert_eq!(hl(Language::He), "iw");
        assert_eq!(hl(Language::Any), "en");
    }

    #[test]
    fn filter_words_follow_the_search() {
        let queries = Explore::queries(
            vec!["chant".into()],
            true,
            "Music".into(),
            "Critical".into(),
        );
        // "Critical" is not a viewpoint of Religion & faith.
        assert_eq!(queries, ["chant music 音乐"]);
        assert_eq!(Explore::format_words(false, "Liturgy".into()), "");
    }

    #[test]
    fn local_news_names_the_readers_country() {
        let ask = |gl: &str, spoken: Language, ui: &str| {
            Explore::sub_query(
                "news".into(),
                true,
                gl.into(),
                f64::from(spoken as u32),
                ui.into(),
            )
        };
        assert_eq!(ask("FR", Language::Ja, "de"), "France news");
        assert_eq!(ask("", Language::Ja, "de"), "Japan news");
        assert_eq!(ask("", Language::Any, "de-AT"), "Germany news");
        assert_eq!(ask("", Language::Any, "en"), "news");
        let other = Explore::sub_query("科普".into(), false, "FR".into(), 0.0, "en".into());
        assert_eq!(other, "科普");
    }

    #[test]
    fn kept_filters_leave_out_what_is_not_offered() {
        let kept = Explore::kept(Explore::stored("JP".into(), 2.0));
        assert_eq!((kept.region.as_str(), kept.language), ("JP", 2.0));
        let kept = Explore::kept(r#"{"region":"XX","language":900}"#.into());
        assert_eq!(kept, ExploreKept::default());
        assert_eq!(Explore::kept("[".into()), ExploreKept::default());
    }

    #[test]
    fn a_higher_score_sorts_first() {
        let mut scores = [0.2, -0.5, 0.9, 0.0, 0.2];
        scores.sort_by_key(|s| order_key(*s));
        assert_eq!(scores, [0.9, 0.2, 0.2, 0.0, -0.5]);
    }

    #[test]
    fn the_language_list_follows_the_cores_order() {
        for (index, (language, _)) in LANGUAGES.iter().enumerate() {
            assert_eq!(filter::language_at(index as u32), Some(*language));
        }
        assert_eq!(filter::language_at(LANGUAGES.len() as u32), None);
        assert_eq!(Explore::languages().len(), LANGUAGES.len());
    }

    #[test]
    fn the_regions_are_any_then_distinct_country_codes() {
        let regions = Explore::regions();
        assert_eq!(regions[0].gl, "");
        let codes: HashSet<_> = regions.iter().map(|r| r.gl.as_str()).collect();
        assert_eq!(codes.len(), regions.len());
        assert!(
            regions[1..]
                .iter()
                .all(|r| r.gl.len() == 2 && r.gl.bytes().all(|b| b.is_ascii_uppercase()))
        );
    }
}
