//! Chinese translations of Catholic videos, channels, playlists and posts
//! in the Catholic Church's own wording (lib/church_wording.dart
//! `ChurchWording`): the names and terms translation services write the
//! Protestant way (上帝, 圣灵, 彼得, 摩西) as the Church writes them (天主,
//! 圣神, 伯多禄, 梅瑟), from whatever language they were translated, in
//! simplified Chinese or as Taiwan or Hong Kong write it. The words
//! themselves are swapped by lumtub_core (`church_words`). This decides
//! what is Catholic, by the words [crate::faith] knows (Eastern Catholic
//! included, Orthodox not), and remembers Catholic channels in the cache
//! folder, in the file the Flutter app keeps them in, so a Catholic
//! creator's video that names nothing Catholic is still theirs.

use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{LazyLock, Mutex, MutexGuard};
use std::time::Duration;

use lumtub_subtitle::church_words::{Variant, church_words};
use nsh_core::prelude::*;
use serde_json::{Map, Value, json};

use crate::faith;

/// The most channels and videos remembered, the oldest dropped first.
const CHANNELS_KEPT: usize = 5000;
const VIDEOS_KEPT: usize = 20_000;
/// Longest channel name that can be a cleric's.
const MAX_NAME: usize = 200;
/// How long after a change the channels are written.
const SAVE_AFTER: Duration = Duration::from_secs(5);
/// The most of the file read.
const MAX_FILE: u64 = 4 << 20;

/// The rite of something Catholic, whose Chinese words differ in places: the
/// Byzantine (Eastern Catholic) rite keeps 神圣礼仪, 傅油 and 大斋期 where the
/// Latin rite says 弥撒, 坚振 and 四旬期.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Rite {
    Latin,
    Byzantine,
}

impl Rite {
    fn name(self) -> &'static str {
        match self {
            Rite::Latin => "latin",
            Rite::Byzantine => "byzantine",
        }
    }

    fn named(name: &str) -> Option<Rite> {
        match name {
            "latin" => Some(Rite::Latin),
            "byzantine" => Some(Rite::Byzantine),
            _ => None,
        }
    }
}

fn name_of(rite: Option<Rite>) -> String {
    rite.map_or("", Rite::name).to_owned()
}

/// The traditions that tell the rites apart.
static CATHOLIC: LazyLock<(usize, usize)> = LazyLock::new(|| {
    (
        faith::find("catholic").expect("faith_words.txt names catholic"),
        faith::find("easternCatholic").expect("faith_words.txt names easternCatholic"),
    )
});

/// The rite `about` (a title, channel name, description, post) speaks of,
/// when it speaks of the Catholic Church at least as much as of any other
/// tradition; none otherwise.
fn rite_of(about: &str) -> Option<Rite> {
    if about.trim().is_empty() {
        return None;
    }
    let text = faith::normalize(about);
    let (catholic, eastern) = *CATHOLIC;
    if faith::admits_text(eastern, &text, true) {
        Some(Rite::Byzantine)
    } else if faith::admits_text(catholic, &text, true) {
        Some(Rite::Latin)
    } else {
        None
    }
}

/// Listed videos whose description alone may tell their rite, by id.
static DESCRIBED: LazyLock<Mutex<Recent<Rite>>> =
    LazyLock::new(|| Mutex::new(Recent::new(DESCRIBED_KEPT)));
const DESCRIBED_KEPT: usize = 2000;

fn described() -> MutexGuard<'static, Recent<Rite>> {
    DESCRIBED.lock().expect("lock poisoned by a panic")
}

/// Keeps what the description of the listed video `id` says, as cards do
/// not carry it (`aboutOf`).
pub(crate) fn note_description(id: &str, description: &str) {
    if let Some(rite) = rite_of(description) {
        described().put(id.to_owned(), rite);
    }
}

/// Whether a channel name starts with a Catholic cleric's or religious'
/// title: fra, frate, fray, frei (friars), Padre, Pe., Fr., Pater, Père,
/// Abbé, Otec, Romo, Linh mục / Lm., Kun., suor, sor, sœur, Mons., Mgr.,
/// Ks., or ends with one (Hungarian "Pál atya", Korean "… 신부"). Italian
/// and Croatian priests write a lower-case don ("don Fabio Rosini") and
/// Polish friars a lower-case o. ("o. Adam Szustak"); a capital Don is an
/// English first name (Don Moen) and does not count. Only the channel name
/// is looked at, so "fra" (Italian for "between") in a title does not
/// count either.
fn clergy_title(channel: &str) -> bool {
    const TITLES: [&str; 18] = [
        "fra",
        "frate",
        "fray",
        "frei",
        "padre",
        "pater",
        "père",
        "abbé",
        "otec",
        "romo",
        "suor",
        "suora",
        "sor",
        "sœur",
        "soeur",
        "monsignor",
        "monseñor",
        "monsenhor",
    ];
    const ABBREVIATIONS: [&str; 7] = ["fr.", "pe.", "mons.", "mgr.", "ks.", "kun.", "lm."];
    // A word in lower case, or with a capital first letter.
    let cased = |word: &str, lower: &str| {
        let mut letters = word.chars();
        letters.next().is_some_and(|first| {
            first.to_lowercase().eq(lower.chars().take(1))
                && lower.get(first.len_utf8()..) == Some(letters.as_str())
        })
    };
    let words: Vec<&str> = channel.split_whitespace().collect();
    let (Some(first), true) = (words.first(), words.len() > 1) else {
        return false;
    };
    if matches!(*first, "don" | "o.")
        || TITLES.iter().any(|t| cased(first, t))
        || ABBREVIATIONS.iter().any(|a| cased(first, a))
        || (cased(first, "linh") && cased(words[1], "mục") && words.len() > 2)
    {
        return true;
    }
    matches!(words[words.len() - 1], "atya" | "신부" | "신부님")
}

/// The rite of what `text` (a title, a description) and its `channel` say:
/// [rite_of] both, else the Latin rite when the channel's name starts with a
/// Catholic cleric's title and nothing names another tradition. A priest who
/// titles his homilies with a Gospel line alone is still Catholic.
fn rite_of_about(text: &str, channel: &str) -> Option<Rite> {
    let about = if channel.is_empty() || text.is_empty() {
        format!("{text}{channel}")
    } else {
        format!("{text}\n{channel}")
    };
    let named = rite_of(&about);
    if named.is_some() || channel.chars().count() > MAX_NAME || !clergy_title(channel) {
        return named;
    }
    // Nothing Catholic was found; a word of another tradition keeps the
    // cleric's title from counting (a Fr. of an Orthodox parish).
    faith::admits_text(CATHOLIC.0, &faith::normalize(&about), false).then_some(Rite::Latin)
}

/// Entries by key; past `cap` the least recently put go.
struct Recent<V> {
    cap: usize,
    tick: u64,
    map: HashMap<String, (u64, V)>,
}

impl<V> Recent<V> {
    fn new(cap: usize) -> Recent<V> {
        Recent {
            cap,
            tick: 0,
            map: HashMap::new(),
        }
    }

    fn get(&self, key: &str) -> Option<&V> {
        self.map.get(key).map(|(_, v)| v)
    }

    fn put(&mut self, key: String, value: V) {
        self.tick += 1;
        self.map.insert(key, (self.tick, value));
        if self.map.len() > self.cap {
            // A tenth goes at once, so the oldest are not looked for again
            // at every put.
            let mut ticks: Vec<u64> = self.map.values().map(|(t, _)| *t).collect();
            ticks.sort_unstable();
            let from = ticks[ticks.len() - self.cap * 9 / 10];
            self.map.retain(|_, (t, _)| *t >= from);
        }
    }
}

/// What is known of channels.
struct Channels {
    /// Channels whose page or name said they are Catholic, by id: the rite.
    sure: Recent<Rite>,
    /// Other channels' videos seen: [seen, Latin, Byzantine].
    tallies: Recent<[u32; 3]>,
    /// The videos counted, so one shown again is not counted again; what
    /// they counted as.
    counted: Recent<Option<Rite>>,
}

impl Default for Channels {
    fn default() -> Channels {
        Channels {
            sure: Recent::new(CHANNELS_KEPT),
            tallies: Recent::new(CHANNELS_KEPT),
            counted: Recent::new(VIDEOS_KEPT),
        }
    }
}

impl Channels {
    /// The rite of the channel `id` when it is known to be Catholic: its
    /// page or name said so ([Channels::note]), or at least three of its
    /// videos seen said so and they make up a quarter of those seen.
    fn rite_of(&self, id: &str) -> Option<Rite> {
        if id.is_empty() {
            return None;
        }
        if let Some(rite) = self.sure.get(id) {
            return Some(*rite);
        }
        let [seen, latin, byzantine] = *self.tallies.get(id)?;
        let catholic = latin + byzantine;
        if catholic < 3 || catholic * 4 < seen {
            return None;
        }
        Some(if byzantine > latin {
            Rite::Byzantine
        } else {
            Rite::Latin
        })
    }

    /// Remembers that the channel `id` is Catholic, of `rite`: its name or
    /// its page said so. Whether anything changed.
    fn note(&mut self, id: &str, rite: Rite) -> bool {
        if id.is_empty() || self.sure.get(id) == Some(&rite) {
            return false;
        }
        self.sure.put(id.to_owned(), rite);
        true
    }

    /// Counts video `video` of `channel` as `rite`. Whether anything changed.
    fn count(&mut self, channel: &str, video: &str, rite: Option<Rite>) -> bool {
        if channel.is_empty() || video.is_empty() {
            return false;
        }
        let key = format!("{channel}\0{video}");
        let before = self.counted.get(&key).copied();
        if before.is_some_and(|before| before.is_some() || rite.is_none()) {
            return false;
        }
        let known = before.is_some();
        self.counted.put(key, rite);
        let mut tally = self.tallies.get(channel).copied().unwrap_or([0; 3]);
        if !known {
            tally[0] += 1;
        }
        match rite {
            Some(Rite::Latin) => tally[1] += 1,
            Some(Rite::Byzantine) => tally[2] += 1,
            None => {}
        }
        self.tallies.put(channel.to_owned(), tally);
        true
    }

    /// The rite of a video (or playlist, or episode) from its title,
    /// channel and `description`, else from its channel when that is known
    /// to be Catholic and `by_channel`; what its own words say counts
    /// towards its channel. Whether anything changed comes second.
    fn video(
        &mut self,
        (id, title, channel, channel_id): (&str, &str, &str, &str),
        description: &str,
        by_channel: bool,
    ) -> (Option<Rite>, bool) {
        let own = rite_of_about(&format!("{title}\n{description}"), channel);
        let changed = self.count(channel_id, id, own);
        (
            own.or_else(|| by_channel.then(|| self.rite_of(channel_id)).flatten()),
            changed,
        )
    }

    fn json(&self) -> String {
        let sure: Map<String, Value> = self
            .sure
            .map
            .iter()
            .map(|(id, (_, rite))| (id.clone(), json!(u8::from(*rite == Rite::Byzantine))))
            .collect();
        let seen: Map<String, Value> = self
            .tallies
            .map
            .iter()
            .map(|(id, (_, tally))| (id.clone(), json!(tally)))
            .collect();
        json!({"sure": sure, "seen": seen}).to_string()
    }

    fn read(&mut self, bytes: &[u8]) {
        let Ok(Value::Object(saved)) = serde_json::from_slice(bytes) else {
            return;
        };
        for (id, rite) in saved
            .get("sure")
            .and_then(Value::as_object)
            .into_iter()
            .flatten()
        {
            match rite.as_u64() {
                Some(0) => self.sure.put(id.clone(), Rite::Latin),
                Some(1) => self.sure.put(id.clone(), Rite::Byzantine),
                _ => {}
            }
        }
        for (id, tally) in saved
            .get("seen")
            .and_then(Value::as_object)
            .into_iter()
            .flatten()
        {
            let numbers: Vec<u32> = tally
                .as_array()
                .into_iter()
                .flatten()
                .filter_map(|n| n.as_u64().and_then(|n| u32::try_from(n).ok()))
                .collect();
            if let Ok(tally) = <[u32; 3]>::try_from(numbers) {
                self.tallies.put(id.clone(), tally);
            }
        }
    }
}

struct Shared {
    channels: Channels,
    loaded: bool,
    /// A save is waiting to run.
    saving: bool,
    /// The rite of the video playing.
    playing: Option<Rite>,
}

static SHARED: LazyLock<Mutex<Shared>> = LazyLock::new(|| {
    Mutex::new(Shared {
        channels: Channels::default(),
        loaded: false,
        saving: false,
        playing: None,
    })
});

/// Whether Traditional Chinese is written the Hong Kong way: the interface
/// or the system is in Hong Kong or Macau Chinese.
static HONG_KONG: AtomicBool = AtomicBool::new(false);

fn state() -> MutexGuard<'static, Shared> {
    SHARED.lock().expect("lock poisoned by a panic")
}

/// The file the Catholic channels are kept in, the one the Flutter app
/// keeps them in.
fn file() -> Option<PathBuf> {
    Some(
        crate::ytdlp::app_root()?
            .join("cache")
            .join("catholic_channels.json"),
    )
}

/// Runs `f` on what is known of channels, read from the file the first
/// time; what it reports changed is written soon.
fn with_channels<T>(f: impl FnOnce(&mut Channels) -> (T, bool)) -> T {
    let mut shared = state();
    if !shared.loaded {
        shared.loaded = true;
        let bytes = file().and_then(|file| {
            use std::io::Read;
            let mut bytes = Vec::new();
            std::fs::File::open(file)
                .ok()?
                .take(MAX_FILE)
                .read_to_end(&mut bytes)
                .ok()?;
            Some(bytes)
        });
        shared.channels.read(&bytes.unwrap_or_default());
    }
    let (out, changed) = f(&mut shared.channels);
    if changed && !shared.saving {
        shared.saving = true;
        lumtub_net::http::runtime().spawn(async {
            tokio::time::sleep(SAVE_AFTER).await;
            let mut shared = state();
            shared.saving = false;
            let text = shared.channels.json();
            drop(shared);
            save(&text);
        });
    }
    out
}

/// Writes `text` to [file], through a temporary file.
fn save(text: &str) {
    let Some(file) = file() else { return };
    if let Some(dir) = file.parent() {
        let _ = std::fs::create_dir_all(dir);
    }
    let temporary = file.with_extension("json.tmp");
    if std::fs::write(&temporary, text).is_ok() && std::fs::rename(&temporary, &file).is_err() {
        let _ = std::fs::remove_file(&temporary);
    }
}

/// The rite of the video playing, as [Church::watching] last set it.
pub(crate) fn playing() -> Option<Rite> {
    state().playing
}

/// lumtub_core's number for the Chinese `target` names and `rite`: none
/// when `target` is not Chinese.
fn variant_of(target: &str, rite: Rite, hong_kong: bool) -> Option<u32> {
    let region = match target.to_lowercase().replace('_', "-").as_str() {
        "zh-cn" | "zh-hans" | "zh-sg" | "zh" => 0,
        "zh-hk" | "zh-mo" => 2,
        "zh-tw" | "zh-hant" => 1 + u32::from(hong_kong),
        _ => return None,
    };
    Some(region + if rite == Rite::Byzantine { 4 } else { 0 })
}

fn apply_in(
    translated: &str,
    target: &str,
    rite: Option<Rite>,
    original: &str,
    hk: bool,
) -> String {
    let variant = rite
        .filter(|_| !translated.is_empty())
        .and_then(|rite| variant_of(target, rite, hk));
    variant
        .and_then(|v| church_words(translated, original, Variant::of(v)))
        .unwrap_or_else(|| translated.to_owned())
}

/// `translated` (of `original`, when known) in Catholic wording when `rite`
/// is set and `target` is Chinese; else as it is.
pub(crate) fn apply(translated: &str, target: &str, rite: Option<Rite>, original: &str) -> String {
    apply_in(
        translated,
        target,
        rite,
        original,
        HONG_KONG.load(Ordering::Relaxed),
    )
}

/// `rite` as the page passes it: `latin`, `byzantine` or empty for none.
pub(crate) fn parse(rite: &str) -> Option<Rite> {
    Rite::named(rite)
}

/// The Catholic Church's wording in Chinese translations.
#[module]
pub struct Church;

#[module]
impl Church {
    /// The interface language and the system's locale (BCP 47 tags), which
    /// say whether Traditional Chinese is written the Hong Kong way.
    pub fn locale(language: String, system: String) {
        let region = |tag: &str| {
            tag.split(['-', '_'])
                .skip(1)
                .any(|part| matches!(part.split(['.', '@']).next(), Some("HK" | "MO")))
        };
        HONG_KONG.store(
            language == "zh-HK" || system.starts_with("zh") && region(&system),
            Ordering::Relaxed,
        );
    }

    /// The rite `text` speaks of: `latin`, `byzantine`, or empty when it is
    /// not Catholic.
    pub fn rite(text: String) -> String {
        name_of(rite_of(&text))
    }

    /// The rite of a channel, comment author or playlist owner by `name`
    /// alone.
    pub fn name(name: String) -> String {
        name_of(rite_of_about("", &name))
    }

    /// Video `id` is the one playing: its rite ([Church::playing]) from its
    /// title, channel and description, else from its channel.
    pub fn watching(
        id: String,
        title: String,
        channel: String,
        channel_id: String,
        description: String,
    ) -> String {
        let rite = with_channels(|channels| {
            channels.video((&id, &title, &channel, &channel_id), &description, true)
        });
        state().playing = rite;
        name_of(rite)
    }

    /// The rite of the video playing; empty when it is not Catholic.
    pub fn playing() -> String {
        name_of(playing())
    }

    /// The rite of the open channel `id` named `name` when it is a Catholic
    /// one: its name says so, or at least two of the videos loaded from it
    /// (their `ids` and `titles`) are Catholic and they make up a quarter of
    /// them, Byzantine when most of those are, or it was found Catholic
    /// before. A channel found Catholic is remembered, so its videos are
    /// Catholic wherever they show.
    pub fn channel(id: String, name: String, ids: Vec<String>, titles: Vec<String>) -> String {
        let rite = with_channels(|channels| {
            if let Some(rite) = rite_of_about("", &name) {
                return (Some(rite), channels.note(&id, rite));
            }
            let (mut latin, mut byzantine, mut changed) = (0, 0, false);
            for (video, title) in ids.iter().zip(&titles) {
                let (rite, counted) = channels.video((video, title, &name, &id), "", false);
                changed |= counted;
                match rite {
                    Some(Rite::Latin) => latin += 1,
                    Some(Rite::Byzantine) => byzantine += 1,
                    None => {}
                }
            }
            let catholic = latin + byzantine;
            if catholic < 2 || catholic * 4 < titles.len() {
                return (channels.rite_of(&id), changed);
            }
            let rite = if byzantine > latin {
                Rite::Byzantine
            } else {
                Rite::Latin
            };
            (Some(rite), channels.note(&id, rite) | changed)
        });
        name_of(rite)
    }

    /// The translation of a list's video title `title` into `target`, in
    /// Catholic wording when the title, its channel or the channel's
    /// videos are Catholic.
    pub fn title(
        translation: String,
        target: String,
        title: String,
        channel: String,
        channel_id: String,
        id: String,
    ) -> String {
        let rite = rite_of(&format!("{title}\n{channel}"));
        let rite = rite.or_else(|| described().get(&id).copied());
        let rite = rite.or_else(|| {
            with_channels(|channels| channels.video((&id, &title, &channel, &channel_id), "", true))
        });
        apply(&translation, &target, rite, &title)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn video(channels: &mut Channels, id: &str, title: &str, channel: &str) -> Option<Rite> {
        channels.video((id, title, channel, channel), "", true).0
    }

    #[test]
    fn eastern_catholic_videos_are_of_the_byzantine_rite_others_of_the_latin() {
        let rite = |text| rite_of(text);
        assert_eq!(
            rite("Divine Liturgy | Ukrainian Greek Catholic Church"),
            Some(Rite::Byzantine)
        );
        assert_eq!(rite("Byzantine Catholic Vespers"), Some(Rite::Byzantine));
        assert_eq!(
            rite("Santa Messa presieduta da Papa Leone XIV"),
            Some(Rite::Latin)
        );
        assert_eq!(rite("Greek Orthodox Vespers"), None);
    }

    #[test]
    fn catholic_text_in_any_language_is_catholic() {
        for text in [
            "Santa Messa presieduta da Papa Leone XIV",
            "Catholic Answers: Why do Catholics pray the Rosary?",
            "天主教主日弥撒",
            "Msza Święta na żywo z parafii katolickiej",
            "Le pape Léon XIV en Turquie",
            "Papież Leon XIV w Turcji",
            "O Papa Leão XIV na Turquia",
            "Il Papa in Turchia",
            "Leo XIV: first year",
            "La Santa Sede risponde",
            "I Domenica di Avvento - omelia 2026",
            "Homilía del domingo",
            "Via Crucis al Colosseo",
            "Heilige Mis vanuit de parochie",
            "Svätá omša - nedeľa",
            "Thánh lễ Chúa Nhật",
            "주일 미사 강론",
            "ロザリオの祈り",
        ] {
            assert!(rite_of(text).is_some(), "{text}");
        }
    }

    #[test]
    fn orthodox_protestant_and_other_text_is_not() {
        for text in [
            "Divine Liturgy at the Russian Orthodox Cathedral",
            "Greek Orthodox Vespers",
            "东正教圣事",
            "Sunday sermon with Pastor John | Baptist church",
            "基督教主日崇拜",
            "How to cook pasta",
            "La papa es una verdura",
            "Chiesa avventista: culto del sabato",
            "Predica evangelica della domenica",
            "",
        ] {
            assert_eq!(rite_of(text), None, "{text}");
        }
    }

    #[test]
    fn a_catholic_channels_videos_are_catholic_though_their_titles_say_nothing() {
        let mut channels = Channels::default();
        assert_eq!(
            video(&mut channels, "a", "My morning routine", "UCnoted"),
            None
        );
        assert!(channels.note("UCnoted", Rite::Latin));
        assert!(!channels.note("UCnoted", Rite::Latin));
        assert_eq!(
            video(&mut channels, "a", "My morning routine", "UCnoted"),
            Some(Rite::Latin)
        );
        // Three Catholic videos of eight seen make a channel Catholic.
        for (i, title) in [
            "Praying the rosary",
            "Why I go to Holy Mass",
            "Day 1",
            "Day 2",
            "Day 3",
            "Day 4",
            "Day 5",
            "Day 6",
        ]
        .iter()
        .enumerate()
        {
            video(&mut channels, &format!("t{i}"), title, "UCseen");
        }
        assert_eq!(channels.rite_of("UCseen"), None);
        video(&mut channels, "t8", "Our Lady of Fatima", "UCseen");
        // Shown again, a video is not counted again.
        video(&mut channels, "t8", "Our Lady of Fatima", "UCseen");
        assert_eq!(channels.rite_of("UCseen"), Some(Rite::Latin));
        assert_eq!(
            video(&mut channels, "t9", "Day 7", "UCseen"),
            Some(Rite::Latin)
        );
        assert_eq!(channels.rite_of("UCother"), None);
    }

    #[test]
    fn a_video_counts_its_channel_and_description() {
        let rite = |channel: &str, description: &str| {
            Channels::default()
                .video(("x", "Sunday reflection", channel, ""), description, true)
                .0
        };
        assert!(rite("Vatican News", "").is_some());
        assert!(rite("Daily Talks", "").is_none());
        assert!(rite("Daily Talks", "From the Archdiocese of Milan").is_some());
    }

    #[test]
    fn a_clerics_channel_is_catholic_though_its_titles_say_nothing() {
        let serva = "\"Ecco la serva del Signore: avvenga per me secondo la tua parola\"";
        for channel in [
            "fra Alberto Grandi",
            "Frate Indovino",
            "Fray Nelson Medina",
            "Frei Gilson",
            "Padre Paulo Ricardo",
            "Pe. Fábio de Melo",
            "Fr. Mike Schmitz",
            "don Fabio Rosini",
            "suor Angela",
            "Ks. Jan Kowalski",
            "o. Adam Szustak",
            "Pater Anselm",
            "Père Pierre-Hervé Grosjean",
            "Abbé Pierre",
            "Otec Pavol",
            "Romo Agus",
            "Lm. Giuse Nguyễn",
            "Linh mục Peter Nguyễn",
            "Pál atya",
            "황창연 신부",
            "don Ivan Grubišić",
        ] {
            assert_eq!(
                rite_of_about(serva, channel),
                Some(Rite::Latin),
                "{channel}"
            );
            assert_eq!(rite_of_about("", channel), Some(Rite::Latin), "{channel}");
        }
        for channel in [
            "Don Moen",
            "Frank Sinatra",
            "Francesco Rossi",
            "Padres e figli",
            "Pe.Ter Games",
            "Easy Italian",
            "Pastor John",
            "Otto Wolf",
            "Patermann",
            "",
        ] {
            assert_eq!(rite_of_about("", channel), None, "{channel}");
        }
        // "fra" inside a title is Italian for "between", not a friar.
        assert_eq!(rite_of_about("fra due giorni", "Easy Italian"), None);
        // A title naming another church keeps a priest's title from counting.
        assert_eq!(rite_of_about("Orthodox Vespers", "Fr. Seraphim"), None);
    }

    #[test]
    fn only_chinese_translations_of_catholic_text_change() {
        let latin = Some(Rite::Latin);
        assert_eq!(apply_in("God bless", "en", latin, "", false), "God bless");
        assert_eq!(apply_in("上帝保佑", "zh-CN", None, "", false), "上帝保佑");
        assert_eq!(
            apply_in("上帝的弥赛亚", "ja", latin, "", false),
            "上帝的弥赛亚"
        );
    }

    #[test]
    fn catholic_chinese_translations_take_the_churchs_words() {
        let latin = Some(Rite::Latin);
        let apply = apply_in;
        assert_eq!(
            apply(
                "西门彼得对约翰说：上帝的弥赛亚来了",
                "zh-CN",
                latin,
                "",
                false
            ),
            "西满伯多禄对若望说：天主的默西亚来了"
        );
        assert_eq!(
            apply(
                "“看哪，耶和华的仆人，要照你的话来到我身上。”",
                "zh-CN",
                latin,
                "\"Ecco la serva del Signore: avvenga per me secondo la tua parola\"",
                false
            ),
            "“看哪，上主的婢女，要照你的话来到我身上。”"
        );
        assert_eq!(
            apply(
                "圣父抵达罗马",
                "zh-CN",
                latin,
                "Il Santo Padre arriva a Roma",
                false
            ),
            "教宗抵达罗马"
        );
        assert_eq!(
            apply(
                "我们向圣父祈祷",
                "zh-CN",
                latin,
                "Preghiamo il Padre",
                false
            ),
            "我们向圣父祈祷"
        );
        assert_eq!(
            apply(
                "四旬期",
                "zh-CN",
                Some(Rite::Byzantine),
                "Great Lent",
                false
            ),
            "大斋期"
        );
        assert_eq!(
            apply("那位牧師在主持彌撒。阿門", "zh-TW", latin, "", false),
            "那位神父在主持彌撒。阿們"
        );
        assert_eq!(
            apply("那位牧師在主持彌撒。阿門", "zh-TW", latin, "", true),
            "那位神父在主持彌撒。亞孟"
        );
        assert_eq!(apply("和好聖事", "zh-HK", latin, "", false), "修和聖事");
    }

    #[test]
    fn channels_are_kept_in_the_flutter_apps_file() {
        let mut channels = Channels::default();
        channels.note("UCa", Rite::Byzantine);
        channels.count("UCb", "v1", Some(Rite::Latin));
        let mut read = Channels::default();
        read.read(channels.json().as_bytes());
        assert_eq!(read.rite_of("UCa"), Some(Rite::Byzantine));
        assert_eq!(read.tallies.get("UCb"), Some(&[1, 1, 0]));
        let mut flutter = Channels::default();
        flutter.read(br#"{"sure": {"UCc": 0}, "seen": {"UCd": [8, 3, 0], "UCe": [1, 2]}}"#);
        assert_eq!(flutter.rite_of("UCc"), Some(Rite::Latin));
        assert_eq!(flutter.rite_of("UCd"), Some(Rite::Latin));
        assert_eq!(flutter.tallies.get("UCe"), None);
    }

    #[test]
    fn a_listed_description_tells_the_rite() {
        note_description("described00", "A homily from the Catholic Church");
        assert_eq!(described().get("described00"), Some(&Rite::Latin));
        assert_eq!(described().get("another0000"), None);
    }
}
