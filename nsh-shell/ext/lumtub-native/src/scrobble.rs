//! 听歌记录, as the Flutter app's (lib/scrobble.dart): tells the user's
//! ListenBrainz account which songs were listened to. Off until a token is
//! given; the token is kept sealed in `scrobble-account.bin` like the
//! sign-ins, and it can be paused without forgetting it. Which video is a
//! song, and when a listen counts, are the core's (`lumtub_player::scrobble`);
//! listens that could not be sent wait in `scrobble-queue.json` and go with
//! the next one that can.

use std::path::{Path, PathBuf};
use std::sync::{LazyLock, Mutex, MutexGuard};
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

use lumtub_net::http;
use lumtub_player::scrobble::{Song, Video, song_of, threshold};
use nsh_core::prelude::*;
use serde_json::{Map, Value, json};

use crate::translate_store::{data_file, read_sealed, write_sealed};
use crate::updater::VERSION;

const HOST: &str = "https://api.listenbrainz.org";
/// The most listens waiting to be sent.
const QUEUE_LIMIT: usize = 1000;
/// The most listens sent at once.
const BATCH: usize = 100;
/// How long a song is listened to before "playing now" is told, in seconds.
const ANNOUNCE_AFTER: f64 = 5.0;
/// A longer gap between two positions is a sleep or a stall, not listening.
const LONGEST_GAP: f64 = 5.0;
/// The waits between tries when the queue file cannot be replaced or
/// deleted, in milliseconds: Windows' virus scanner or search indexer often
/// holds a file just written for a moment.
const SAVE_RETRIES: [u64; 4] = [50, 150, 400, 1000];
/// The song restarted from the beginning after nearly finishing: a new listen.
const RESTART_WITHIN: f64 = 3.0;
const FINISHED_WITHIN: f64 = 10.0;

/// What the settings row shows.
#[derive(Debug, Clone, Default, PartialEq, JsObject)]
pub struct ScrobbleStatus {
    pub connected: bool,
    /// Songs played now are counted and sent.
    pub active: bool,
    /// Turned off by the user while the token is kept.
    pub paused: bool,
    /// ListenBrainz refused the token after it was saved.
    pub token_refused: bool,
    pub user: String,
    /// Listens waiting to be sent.
    pub waiting: f64,
}

/// The listen being followed: how long the song was listened to, and what
/// of it was told.
#[derive(Debug, Default)]
struct Listening {
    video: String,
    /// What the song was worked out from, so it is worked out again only
    /// when that changes.
    seen: String,
    song: Option<Song>,
    threshold: f64,
    /// When the listen began, in seconds since 1970.
    started_at: Option<i64>,
    listened: f64,
    tick: Option<f64>,
    last_position: f64,
    announced: bool,
    scrobbled: bool,
}

/// What a position asks to be sent.
#[derive(Debug, Default, PartialEq)]
struct Due {
    announce: bool,
    scrobble: bool,
}

impl Listening {
    fn restart(&mut self) {
        *self = Self {
            video: std::mem::take(&mut self.video),
            seen: std::mem::take(&mut self.seen),
            song: self.song.take(),
            threshold: self.threshold,
            ..Self::default()
        };
    }

    /// Follows the song at [position] seconds of [length] seconds, [now]
    /// seconds on a steady clock and [wall] seconds since 1970.
    fn observe(&mut self, length: f64, position: f64, playing: bool, now: f64, wall: i64) -> Due {
        if self.song.is_none() {
            self.tick = None;
            return Due::default();
        }
        if position < RESTART_WITHIN && self.last_position > length - FINISHED_WITHIN {
            self.restart();
        }
        self.last_position = position;
        let last = self.tick;
        self.tick = playing.then_some(now);
        if !playing {
            return Due::default();
        }
        self.started_at.get_or_insert(wall);
        if let Some(last) = last {
            let gap = now - last;
            if gap > 0.0 && gap < LONGEST_GAP {
                self.listened += gap;
            }
        }
        let announce = !self.announced && self.listened >= ANNOUNCE_AFTER;
        self.announced |= announce;
        let scrobble = !self.scrobbled && self.listened >= self.threshold;
        self.scrobbled |= scrobble;
        Due { announce, scrobble }
    }
}

#[derive(Default)]
struct State {
    loaded: bool,
    token: Option<String>,
    user: String,
    paused: bool,
    refused: bool,
    queue: Vec<Value>,
    sending: bool,
    /// The queue file is behind the queue: its last save failed.
    unsaved: bool,
    retrying: bool,
    listening: Listening,
}

impl State {
    fn active(&self) -> bool {
        self.token.is_some() && !self.paused && !self.refused
    }

    fn status(&self) -> ScrobbleStatus {
        ScrobbleStatus {
            connected: self.token.is_some(),
            active: self.active(),
            paused: self.paused,
            token_refused: self.refused,
            user: self.user.clone(),
            waiting: self.queue.len() as f64,
        }
    }
}

static STATE: LazyLock<Mutex<State>> = LazyLock::new(Mutex::default);

fn state() -> MutexGuard<'static, State> {
    STATE.lock().expect("lock poisoned by a panic")
}

/// A video is opened, the same one again too: what was heard of it before
/// belongs to another listen.
pub(crate) fn begin() {
    state().listening.restart();
}

/// [state] with the saved account and queue read, the first time.
fn loaded() -> MutexGuard<'static, State> {
    let mut now = state();
    if !now.loaded {
        now.loaded = true;
        if let Some(saved) = data_file("scrobble-account.bin").and_then(|f| read_sealed(&f))
            && let Some(token) = saved.get("listenBrainzToken").and_then(Value::as_str)
            && !token.is_empty()
        {
            now.token = Some(token.to_owned());
            now.user = text(saved.get("listenBrainzUser"));
            now.paused = saved.get("listenBrainzPaused") == Some(&Value::Bool(true));
        }
        if let Some(file) = data_file("scrobble-queue.json")
            && let Ok(bytes) = std::fs::read(file)
            && let Ok(Value::Array(listens)) = serde_json::from_slice(&bytes)
        {
            now.queue = listens.into_iter().filter(Value::is_object).collect();
        }
        if now.active() && !now.queue.is_empty() {
            http::runtime().spawn(send_waiting());
        }
    }
    now
}

fn text(value: Option<&Value>) -> String {
    value.and_then(Value::as_str).unwrap_or_default().to_owned()
}

fn save_account(now: &State) {
    let Some(file) = data_file("scrobble-account.bin") else {
        return;
    };
    let mut saved = Map::new();
    saved.insert("listenBrainzToken".into(), json!(now.token));
    saved.insert("listenBrainzUser".into(), json!(now.user));
    if now.paused {
        saved.insert("listenBrainzPaused".into(), json!(true));
    }
    if let Err(e) = write_sealed(&file, Value::Object(saved).to_string().as_bytes()) {
        crate::app_warn!("Could not save the ListenBrainz token: {e}");
    }
}

/// Puts [queue] in [file], which goes when nothing waits.
fn write_queue(queue: &[Value], file: &Path) -> std::io::Result<()> {
    if queue.is_empty() {
        // Writing into the file needs less than deleting it.
        std::fs::remove_file(file).or_else(|e| match e.kind() {
            std::io::ErrorKind::NotFound => Ok(()),
            _ => std::fs::write(file, "[]"),
        })
    } else {
        let temporary = file.with_extension("json.tmp");
        std::fs::write(&temporary, Value::Array(queue.to_vec()).to_string())
            .and_then(|()| std::fs::rename(&temporary, file))
    }
}

/// Saves the queue; a failed save is tried again shortly, as a file left
/// with listens already sent would send them again at the next start.
fn save_queue(now: &mut State) {
    let Some(file) = data_file("scrobble-queue.json") else {
        return;
    };
    let written = write_queue(&now.queue, &file);
    now.unsaved = written.is_err();
    if let Err(e) = written {
        crate::app_warn!("Could not save the listens waiting for ListenBrainz: {e}");
        if !now.retrying {
            now.retrying = true;
            http::runtime().spawn(retry_save(file));
        }
    }
}

/// Tries the save again after each of [SAVE_RETRIES], with the queue as it
/// is then; the next change of the queue saves once more if all fail.
async fn retry_save(file: PathBuf) {
    for wait in SAVE_RETRIES {
        tokio::time::sleep(Duration::from_millis(wait)).await;
        let mut now = state();
        // A save made meanwhile may have succeeded.
        if now.unsaved {
            now.unsaved = write_queue(&now.queue, &file).is_err();
        }
        if !now.unsaved {
            break;
        }
    }
    state().retrying = false;
}

/// How a request to ListenBrainz failed.
#[derive(Debug, PartialEq)]
enum Refused {
    /// The token was not accepted: nothing more is sent until it is replaced.
    Token,
    /// Worth sending again later: no network, a busy server.
    Later(String),
    /// Refused for what is in it.
    Listen(String),
}

async fn call(
    request: reqwest::RequestBuilder,
    token: &str,
    timeout: Duration,
) -> Result<Value, Refused> {
    let response = request
        .header("Authorization", format!("Token {}", token.trim()))
        .header("User-Agent", format!("Lumtub/{VERSION}"))
        .timeout(timeout)
        .send()
        .await
        .map_err(|e| Refused::Later(e.to_string()))?;
    let status = response.status().as_u16();
    let body = http::read_capped(response).await.unwrap_or_default();
    let data: Value = serde_json::from_slice(&body).unwrap_or(Value::Null);
    match status {
        200 => Ok(data),
        401 => Err(Refused::Token),
        _ => {
            let reason = data.get("error").and_then(Value::as_str);
            let message = format!(
                "ListenBrainz HTTP {status}{}",
                reason.map_or_else(String::new, |r| format!(": {r}"))
            );
            Err(if status == 429 || status >= 500 {
                Refused::Later(message)
            } else {
                Refused::Listen(message)
            })
        }
    }
}

/// The user name [token] belongs to.
async fn validate(token: &str) -> Result<String, Refused> {
    let url = format!("{HOST}/1/validate-token");
    let data = call(http::client().get(url), token, Duration::from_secs(15)).await;
    match data {
        Ok(data) if data.get("valid") == Some(&Value::Bool(true)) => data
            .get("user_name")
            .and_then(Value::as_str)
            .map(str::to_owned)
            .ok_or(Refused::Token),
        Ok(_) => Err(Refused::Token),
        Err(other) => Err(other),
    }
}

enum Sent {
    Yes,
    Later,
    No,
}

/// Sends [listens] as [kind]: `playing_now`, `single` or `import`. A
/// refused token stops sending and keeps what waits, for when the token is
/// replaced.
async fn send(kind: &str, listens: &[Value]) -> Sent {
    let token = {
        let now = state();
        match &now.token {
            Some(token) if !now.refused && !now.paused => token.clone(),
            _ => return Sent::Later,
        }
    };
    let body = json!({ "listen_type": kind, "payload": listens }).to_string();
    let request = http::client()
        .post(format!("{HOST}/1/submit-listens"))
        .header("Content-Type", "application/json")
        .body(body);
    match call(request, &token, Duration::from_secs(20)).await {
        Ok(_) => Sent::Yes,
        Err(Refused::Token) => {
            state().refused = true;
            crate::app_warn!("ListenBrainz did not take the {kind} listen: the token was refused");
            Sent::Later
        }
        Err(Refused::Later(message)) => {
            crate::app_warn!("ListenBrainz did not take the {kind} listen: {message}");
            Sent::Later
        }
        Err(Refused::Listen(message)) => {
            crate::app_warn!("ListenBrainz did not take the {kind} listen: {message}");
            Sent::No
        }
    }
}

/// Sends the listens that could not be sent before, oldest first.
async fn send_waiting() {
    {
        let mut now = state();
        if now.unsaved {
            save_queue(&mut now);
        }
        if now.queue.is_empty() || now.sending || !now.active() {
            return;
        }
        now.sending = true;
    }
    loop {
        let batch: Vec<Value> = state().queue.iter().take(BATCH).cloned().collect();
        if batch.is_empty() {
            break;
        }
        let sent = send("import", &batch).await;
        let mut now = state();
        match sent {
            Sent::Later => break,
            // Refused for what is in it, not for the network: sending it
            // again would be refused again, and hold back the rest.
            Sent::No => crate::app_warn!("Dropped {} listens ListenBrainz refused", batch.len()),
            Sent::Yes => {}
        }
        // Disconnecting while the batch was out empties the queue.
        if now.queue.len() < batch.len() {
            break;
        }
        now.queue.drain(..batch.len());
        save_queue(&mut now);
    }
    state().sending = false;
}

/// One listen of [song] of [video], begun at [at] seconds since 1970;
/// without it, what is playing now.
fn listen(song: &Song, video: &str, length: f64, at: Option<i64>) -> Value {
    let mut info = json!({
        "media_player": "Lumtub",
        "media_player_version": VERSION,
        "submission_client": "Lumtub",
        "submission_client_version": VERSION,
        "music_service": "youtube.com",
        "music_service_name": "YouTube",
        "origin_url": format!("https://www.youtube.com/watch?v={video}"),
        "duration_ms": (length * 1000.0) as i64,
    });
    if length <= 0.0 {
        info.as_object_mut().map(|o| o.remove("duration_ms"));
    }
    let mut metadata = json!({
        "artist_name": song.artist,
        "track_name": song.title,
        "additional_info": info,
    });
    if let Some(album) = &song.album {
        metadata["release_name"] = json!(album);
    }
    let mut listen = json!({ "track_metadata": metadata });
    if let Some(at) = at {
        listen["listened_at"] = json!(at);
    }
    listen
}

fn clock() -> f64 {
    static START: std::sync::OnceLock<Instant> = std::sync::OnceLock::new();
    START.get_or_init(Instant::now).elapsed().as_secs_f64()
}

fn epoch() -> i64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |d| d.as_secs() as i64)
}

/// 听歌记录: ListenBrainz scrobbling of the songs played.
#[module]
pub struct Scrobble;

#[module]
impl Scrobble {
    /// How scrobbling stands; reads what was kept the first time, and sends
    /// the listens that were waiting.
    pub fn status() -> ScrobbleStatus {
        loaded().status()
    }

    /// Checks [token] with ListenBrainz and keeps it; the user name it
    /// belongs to. The error is `token` when it was refused, `network` when
    /// ListenBrainz could not be reached.
    pub async fn connect(token: String) -> Result<String, String> {
        drop(loaded());
        let token = token.trim().to_owned();
        let work = async move {
            let name = validate(&token).await.map_err(|refused| match refused {
                Refused::Token => "token".to_owned(),
                _ => "network".to_owned(),
            })?;
            {
                let mut now = state();
                now.token = Some(token);
                now.user = name.clone();
                now.refused = false;
                now.paused = false;
                save_account(&now);
            }
            http::runtime().spawn(send_waiting());
            Ok(name)
        };
        crate::youtube::on_core(work).await
    }

    /// Pauses or resumes scrobbling and keeps the choice. Listens already
    /// waiting stay in their file and go once it is on again.
    pub fn set_paused(paused: bool) -> ScrobbleStatus {
        let mut now = loaded();
        if now.token.is_some() && now.paused != paused {
            now.paused = paused;
            if paused {
                now.listening.restart();
            }
            save_account(&now);
            if !paused {
                http::runtime().spawn(send_waiting());
            }
        }
        now.status()
    }

    /// Forgets the token and the listens waiting.
    pub fn disconnect() -> ScrobbleStatus {
        let mut now = loaded();
        now.token = None;
        now.user.clear();
        now.refused = false;
        now.paused = false;
        now.queue.clear();
        if let Some(file) = data_file("scrobble-account.bin") {
            let _ = std::fs::remove_file(file);
        }
        save_queue(&mut now);
        now.status()
    }

    /// Follows playback of [video] as its [position] moves in a video
    /// [length] seconds long: tells ListenBrainz what is playing now after
    /// five seconds of listening, and scrobbles the song once half of it or
    /// four minutes were listened to. Nothing is sent for what is not
    /// clearly a song.
    #[allow(clippy::too_many_arguments)]
    pub fn observe(
        video: String,
        title: String,
        channel: String,
        description: String,
        live: bool,
        length: f64,
        position: f64,
        playing: bool,
    ) {
        let mut now = loaded();
        if !now.active() {
            return;
        }
        let seen = format!(
            "{title}\u{1f}{channel}\u{1f}{}\u{1f}{live}\u{1f}{}",
            description.len(),
            length as i64
        );
        let listening = &mut now.listening;
        if listening.video != video || listening.seen != seen {
            let music = tags(&video);
            if listening.video != video {
                *listening = Listening::default();
            }
            listening.video = video.clone();
            listening.seen = seen;
            let seconds = (length > 0.0).then_some(length as i64);
            listening.song = song_of(&Video {
                live,
                seconds,
                title,
                channel,
                description,
                track: music.track,
                artists: music.artists,
                album: music.album,
                in_music_category: music.music,
            });
            listening.threshold = threshold((length * 1000.0) as i64) as f64 / 1000.0;
        }
        let due = listening.observe(length, position, playing, clock(), epoch());
        let (Some(song), true) = (listening.song.as_ref(), due.announce || due.scrobble) else {
            return;
        };
        let announce = due.announce.then(|| listen(song, &video, length, None));
        let scrobble = due
            .scrobble
            .then(|| listen(song, &video, length, listening.started_at));
        drop(now);
        if let Some(playing_now) = announce {
            http::runtime().spawn(async move {
                send("playing_now", &[playing_now]).await;
            });
        }
        if let Some(listen) = scrobble {
            crate::app_info!("Scrobbling a song to ListenBrainz");
            http::runtime().spawn(async move {
                match send("single", std::slice::from_ref(&listen)).await {
                    Sent::Later => {
                        let mut now = state();
                        now.queue.push(listen);
                        let extra = now.queue.len().saturating_sub(QUEUE_LIMIT);
                        now.queue.drain(..extra);
                        save_queue(&mut now);
                    }
                    Sent::Yes => send_waiting().await,
                    Sent::No => {}
                }
            });
        }
    }
}

/// What YouTube says of a video as music.
#[derive(Clone, Default, PartialEq)]
struct Tags {
    track: Option<String>,
    artists: Vec<String>,
    album: Option<String>,
    music: bool,
}

/// The videos whose music tags are kept, oldest out first.
const MAX_TAGGED: usize = 20;
static TAGGED: std::sync::Mutex<Vec<(String, Tags)>> = std::sync::Mutex::new(Vec::new());

/// Keeps what yt-dlp's answer `info` says of the video as music: its
/// category and song tags (`MusicTags.fromJson`).
pub(crate) fn note_music(info: &serde_json::Value) {
    let text = |v: &serde_json::Value| {
        v.as_str()
            .map(str::trim)
            .filter(|t| !t.is_empty())
            .map(str::to_owned)
    };
    let list = |key: &str| info[key].as_array().into_iter().flatten();
    let artists: Vec<String> = if info["artists"].is_array() {
        list("artists").filter_map(text).collect()
    } else {
        text(&info["artist"])
            .map(|a| a.split(',').map(|n| n.trim().to_owned()).collect())
            .unwrap_or_default()
    };
    let found = Tags {
        track: text(&info["track"]),
        artists,
        album: text(&info["album"]),
        music: list("categories").any(|c| c == "Music"),
    };
    let Some(id) = text(&info["id"]) else {
        return;
    };
    if found == Tags::default() {
        return;
    }
    let mut tagged = TAGGED.lock().expect("lock poisoned by a panic");
    tagged.retain(|(known, _)| *known != id);
    if tagged.len() >= MAX_TAGGED {
        tagged.remove(0);
    }
    tagged.push((id, found));
}

/// The music tags kept for video `id`; empty ones when none were.
fn tags(id: &str) -> Tags {
    let tagged = TAGGED.lock().expect("lock poisoned by a panic");
    let found = tagged.iter().find(|(known, _)| known == id);
    found.map(|(_, tags)| tags.clone()).unwrap_or_default()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn song() -> Song {
        Song {
            artist: "Artist".into(),
            title: "Title".into(),
            album: Some("Album".into()),
        }
    }

    fn following(length: f64) -> Listening {
        Listening {
            song: Some(song()),
            threshold: threshold((length * 1000.0) as i64) as f64 / 1000.0,
            ..Listening::default()
        }
    }

    #[test]
    fn a_song_is_told_after_five_seconds_and_counted_at_half() {
        let mut listening = following(200.0);
        let mut told = 0;
        let mut counted = 0;
        for second in 0..=100 {
            let due = listening.observe(200.0, f64::from(second), true, f64::from(second), 1000);
            told += i32::from(due.announce);
            counted += i32::from(due.scrobble);
            if second < 5 {
                assert!(!due.announce, "second {second}");
            }
        }
        assert_eq!((told, counted), (1, 1));
        assert_eq!(listening.started_at, Some(1000));
    }

    #[test]
    fn a_long_song_counts_at_four_minutes() {
        assert_eq!(following(800.0).threshold, 240.0);
    }

    #[test]
    fn a_pause_or_a_stall_is_not_listening() {
        let mut listening = following(200.0);
        listening.observe(200.0, 0.0, true, 0.0, 5);
        listening.observe(200.0, 1.0, true, 1.0, 5);
        // Paused for a minute, then playing again, then a sleep.
        listening.observe(200.0, 1.0, false, 2.0, 5);
        listening.observe(200.0, 1.0, true, 62.0, 5);
        listening.observe(200.0, 2.0, true, 600.0, 5);
        assert_eq!(listening.listened, 1.0);
    }

    #[test]
    fn a_song_played_again_from_the_start_is_a_new_listen() {
        let mut listening = following(100.0);
        listening.observe(100.0, 95.0, true, 0.0, 5);
        listening.listened = 60.0;
        listening.scrobbled = true;
        listening.observe(100.0, 1.0, true, 1.0, 9);
        assert_eq!(listening.listened, 0.0);
        assert!(!listening.scrobbled);
        assert!(listening.song.is_some());
    }

    #[test]
    fn what_is_not_a_song_is_never_followed() {
        let mut listening = Listening::default();
        assert_eq!(listening.observe(200.0, 50.0, true, 1.0, 5), Due::default());
    }

    #[test]
    fn a_listen_names_the_song_and_where_it_played() {
        let now = listen(&song(), "dQw4w9WgXcQ", 200.0, None);
        assert!(now.get("listened_at").is_none());
        assert_eq!(now["track_metadata"]["release_name"], "Album");
        assert_eq!(
            now["track_metadata"]["additional_info"]["duration_ms"],
            200_000
        );
        let done = listen(&song(), "dQw4w9WgXcQ", 200.0, Some(7));
        assert_eq!(done["listened_at"], 7);
        assert_eq!(
            done["track_metadata"]["additional_info"]["origin_url"],
            "https://www.youtube.com/watch?v=dQw4w9WgXcQ"
        );
    }

    #[test]
    fn the_queue_file_goes_when_nothing_waits() {
        let file =
            std::env::temp_dir().join(format!("lumtub-scrobble-{}.json", std::process::id()));
        write_queue(&[json!({"listened_at": 7})], &file).unwrap();
        assert_eq!(
            std::fs::read_to_string(&file).unwrap(),
            r#"[{"listened_at":7}]"#
        );
        write_queue(&[], &file).unwrap();
        assert!(!file.exists());
        write_queue(&[], &file).unwrap();
    }

    #[test]
    fn yt_dlps_music_tags_are_kept_for_the_video() {
        note_music(&json!({"id": "v", "artist": "A, B", "track": " T ", "categories": ["Music"]}));
        let kept = tags("v");
        assert_eq!(kept.artists, ["A", "B"]);
        assert_eq!(kept.track.as_deref(), Some("T"));
        assert!(kept.music);
        assert!(tags("w").artists.is_empty());
    }
}
