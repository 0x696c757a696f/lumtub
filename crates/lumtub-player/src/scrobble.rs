//! Which song a video is, for ListenBrainz: from YouTube Music's song
//! tags, an auto-generated "Artist - Topic" upload, or a title in the Music
//! category that names the artist or calls itself an official video.
//! See lib/scrobble.dart, which gathers the video's facts and asks once a
//! play.

use regex::Regex;
use serde::Deserialize;
use serde_json::{Value, json};
use std::ffi::c_char;
use std::sync::LazyLock;

use lumtub_ffi::{give_json, outside};
use lumtub_subtitle::vtt::dart_trim;

/// The longest text of one request read, in bytes.
const MAX_TEXT: usize = 256 * 1024;

fn pattern(source: &str) -> Regex {
    Regex::new(source).expect("the scrobble patterns are valid")
}

static OFFICIAL: LazyLock<Regex> = LazyLock::new(|| {
    pattern(
        r"(?i)[(\[【「]\s*(official\s+(music\s+)?(video|audio|lyric video|visuali[sz]er|mv)|music video|lyric video|visuali[sz]er|m/?v)\s*[)\]】」]",
    )
});
static VEVO: LazyLock<Regex> = LazyLock::new(|| pattern(r"\s*VEVO$"));
static OFFICIAL_SUFFIX: LazyLock<Regex> =
    LazyLock::new(|| pattern(r"(?i)\s*(official|officiel|oficial)$"));
static CAMEL: LazyLock<Regex> = LazyLock::new(|| pattern(r"(\p{Ll})(\p{Lu})"));
static ARTIST_TITLE: LazyLock<Regex> = LazyLock::new(|| {
    pattern(r"^([^\n\r\u{2028}\u{2029}]+?)\s+[-–—]{1,2}\s+([^\n\r\u{2028}\u{2029}]+)$")
});
static UPLOAD_NOTE: LazyLock<Regex> = LazyLock::new(|| {
    pattern(
        r"(?i)\s*[(\[【「][^)\]】」]*(official|video|audio|lyric|visuali[sz]er|(?-u:\b)m/?v(?-u:\b)|(?-u:\b)hd(?-u:\b)|(?-u:\b)hq(?-u:\b)|(?-u:\b)4k(?-u:\b)|1080p|remaster|color coded)[^)\]】」]*[)\]】」]",
    )
});
static AFTER_BAR: LazyLock<Regex> = LazyLock::new(|| pattern(r"\s+[|｜][^\n\r\u{2028}\u{2029}]*$"));
static SPACES: LazyLock<Regex> = LazyLock::new(|| pattern(r"\s+"));
static QUOTED: LazyLock<Regex> =
    LazyLock::new(|| pattern(r#"^["“‘]([^\n\r\u{2028}\u{2029}]+)["”’]$"#));

/// [title] without the "(Official Video)", "[Lyrics]", "| 4K" and the like
/// that say what the upload is rather than what the song is called. A
/// "(Live)" or "(feat. …)" is part of the song and stays.
pub fn clean_song_title(title: &str) -> String {
    let name = UPLOAD_NOTE.replace_all(title, "");
    let name = AFTER_BAR.replace(&name, "");
    let name = SPACES.replace_all(&name, " ");
    let name = dart_trim(&name);
    match QUOTED.captures(name).and_then(|c| c.get(1)) {
        Some(inner) => dart_trim(inner.as_str()).to_owned(),
        None => name.to_owned(),
    }
}

/// "Artist - Title (Official Video)" as artist and title, or None when the
/// title names no artist that way.
pub fn split_artist_title(title: &str) -> Option<(String, String)> {
    let found = ARTIST_TITLE.captures(title)?;
    let artist = dart_trim(found.get(1)?.as_str()).to_owned();
    let name = clean_song_title(found.get(2)?.as_str());
    if artist.is_empty() || name.is_empty() || artist.encode_utf16().count() > 80 {
        return None;
    }
    Some((artist, name))
}

/// What the app knows of a video when it asks.
#[derive(Deserialize, Default)]
#[serde(rename_all = "camelCase", default)]
pub struct Video {
    pub live: bool,
    pub seconds: Option<i64>,
    pub title: String,
    pub channel: String,
    pub description: String,
    pub track: Option<String>,
    pub artists: Vec<String>,
    pub album: Option<String>,
    pub in_music_category: bool,
}

/// A song as ListenBrainz is told about it.
#[derive(Debug, PartialEq)]
pub struct Song {
    pub artist: String,
    pub title: String,
    pub album: Option<String>,
}

fn song(artist: &str, title: &str, album: Option<&str>) -> Song {
    Song {
        artist: dart_trim(artist).to_owned(),
        title: dart_trim(title).to_owned(),
        album: album.map(|a| dart_trim(a).to_owned()),
    }
}

/// The song [video] is, or None when it is not clearly one. Talks, covers
/// explained, mixes and anything live are left out, and so is anything
/// shorter than 30 seconds (the rule of ListenBrainz and Last.fm) or longer
/// than 15 minutes (a mix or a whole album).
pub fn song_of(video: &Video) -> Option<Song> {
    let seconds = video.seconds?;
    if video.live || !(30..=15 * 60).contains(&seconds) {
        return None;
    }
    let title = dart_trim(&video.title);
    let channel = dart_trim(&video.channel);
    if let Some(track) = &video.track
        && !video.artists.is_empty()
    {
        return Some(song(
            &video.artists.join(", "),
            track,
            video.album.as_deref(),
        ));
    }
    if video.description.starts_with("Provided to YouTube by") {
        // Auto-generated: "Track · Artist · Artist" on its own line, then
        // the album.
        let lines: Vec<&str> = video
            .description
            .split("\r\n")
            .flat_map(|l| l.split(['\n', '\r']))
            .map(dart_trim)
            .filter(|l| !l.is_empty())
            .collect();
        for (i, line) in lines.iter().enumerate().skip(1) {
            let parts: Vec<&str> = line.split(" · ").collect();
            if parts.len() < 2 {
                continue;
            }
            let album = lines
                .get(i + 1)
                .filter(|next| !next.starts_with('℗'))
                .copied();
            return Some(song(&parts[1..].join(", "), parts[0], album));
        }
    }
    if let Some(artist) = channel.strip_suffix(" - Topic")
        && channel.encode_utf16().count() > 8
    {
        return Some(song(artist, &clean_song_title(title), None));
    }
    let official = OFFICIAL.is_match(title);
    if !video.in_music_category && !official {
        return None;
    }
    if let Some((artist, name)) = split_artist_title(title) {
        return Some(song(&artist, &name, None));
    }
    if !official && !VEVO.is_match(channel) {
        return None;
    }
    let name = clean_song_title(title);
    let mut artist = dart_trim(&OFFICIAL_SUFFIX.replace(channel, "")).to_owned();
    // "TaylorSwiftVEVO" names the artist without spaces.
    if VEVO.is_match(&artist) {
        let bare = VEVO.replace(&artist, "");
        artist = CAMEL.replace_all(&bare, "$1 $2").into_owned();
    }
    if name.is_empty() || artist.is_empty() {
        return None;
    }
    Some(song(&artist, &name, None))
}

/// When a song has been listened to long enough to count, in
/// milliseconds: half its length or four minutes, whichever comes first,
/// as ListenBrainz and Last.fm ask.
pub fn threshold(length_ms: i64) -> i64 {
    (length_ms / 2).min(240_000)
}

#[derive(Deserialize)]
#[serde(tag = "ask", rename_all = "camelCase")]
enum Ask {
    Song { video: Video },
    Clean { title: String },
    Threshold { length: i64 },
}

/// The answer to one JSON [request] from Dart: `{"ask": "song", "video"}`
/// gives `{"song": {artist, title, album} or null}`; `{"ask": "clean",
/// "title"}` gives `{"title"}`; `{"ask": "threshold", "length"}` (ms) gives
/// `{"threshold"}`. `{}` for anything else, or text past [MAX_TEXT].
pub fn answer(request: &str) -> Value {
    if request.len() > MAX_TEXT {
        return json!({});
    }
    let Ok(ask) = serde_json::from_str::<Ask>(request) else {
        return json!({});
    };
    match ask {
        Ask::Song { video } => {
            let found = song_of(&video)
                .map(|s| json!({ "artist": s.artist, "title": s.title, "album": s.album }));
            json!({ "song": found })
        }
        Ask::Clean { title } => json!({ "title": clean_song_title(&title) }),
        Ask::Threshold { length } => json!({ "threshold": threshold(length) }),
    }
}

/// [answer] for Dart. It keeps no state: any thread may call it, and the
/// answer is the caller's.
///
/// # Safety
/// [request] must point to [length] bytes of UTF-8.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn lumtub_scrobble(request: *const u8, length: usize) -> *mut c_char {
    // SAFETY: The caller passes `request` pointing at `length` readable bytes, per this
    // function's `# Safety`.
    give_json(&answer(unsafe { outside(request, length) }))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn video(title: &str, channel: &str) -> Video {
        Video {
            seconds: Some(200),
            title: title.to_owned(),
            channel: channel.to_owned(),
            ..Video::default()
        }
    }

    #[test]
    fn titles_lose_what_the_upload_is() {
        assert_eq!(
            clean_song_title("\"Yellow\" (Live) [HD] | Glastonbury"),
            "\"Yellow\" (Live)"
        );
        assert_eq!(
            clean_song_title("“Yellow” [Official Lyric Video]"),
            "Yellow"
        );
        assert_eq!(clean_song_title("Yellow (Live)"), "Yellow (Live)");
    }

    #[test]
    fn songs_from_topic_channels_titles_and_vevo() {
        let topic = song_of(&video("Song Name", "Artist Name - Topic"));
        assert_eq!(topic.map(|s| s.artist), Some("Artist Name".to_owned()));
        let mut music = video("Coldplay - Clocks (Official Video)", "Coldplay");
        music.in_music_category = true;
        let found = song_of(&music).expect("a song");
        assert_eq!(
            (found.artist.as_str(), found.title.as_str()),
            ("Coldplay", "Clocks")
        );
        let vevo =
            song_of(&video("Shake It Off (Official Video)", "TaylorSwiftVEVO")).expect("a song");
        assert_eq!(vevo.artist, "Taylor Swift");
        assert_eq!(song_of(&video("Coldplay - Clocks", "Coldplay")), None);
    }

    #[test]
    fn auto_generated_descriptions_name_track_artists_and_album() {
        let mut v = video("x", "y");
        v.description =
            "Provided to YouTube by Label\n\nClocks · Coldplay\n\nA Rush of Blood\n\n℗ 2002"
                .to_owned();
        let found = song_of(&v).expect("a song");
        assert_eq!(found.title, "Clocks");
        assert_eq!(found.album.as_deref(), Some("A Rush of Blood"));
    }

    #[test]
    fn live_short_and_long_are_left_out() {
        let mut v = video("Artist - Song (Official Video)", "Artist");
        v.live = true;
        assert_eq!(song_of(&v), None);
        v.live = false;
        v.seconds = Some(20);
        assert_eq!(song_of(&v), None);
        v.seconds = Some(3600);
        assert_eq!(song_of(&v), None);
        assert_eq!(threshold(200_000), 100_000);
        assert_eq!(threshold(720_000), 240_000);
    }
}
