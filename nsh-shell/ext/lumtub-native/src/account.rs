//! The YouTube account (lib/app/account_controller.dart): the browser
//! (cookie) sign-in, which the account acts with first, and the optional
//! Google sign-in; what a signed-in account does (likes, comments, saves to
//! playlists, subscriptions, the account's pages) and the copy of its
//! subscriptions and playlists that syncing hands to the page.
//!
//! Tokens and cookies never leave Rust: the page asks for an action and
//! gets the answer. The Google sign-in's refresh token is kept as the
//! Flutter app keeps it, sealed in `<data>/google-account.bin`, with the
//! user's own OAuth client in `<data>/google-client.json`; the cookies are
//! the core's (`<data>/youtube-cookies.bin`, see web_session.rs). Rust
//! cannot call the page, which polls [Account::state] while a sign-in or a
//! sync is going on.

use std::collections::{HashSet, VecDeque};
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::{Arc, LazyLock, Mutex, MutexGuard};
use std::time::{Duration, Instant};

use lumtub_extractor::failure::{FailureKind, classify};
use lumtub_extractor::live_chat;
use lumtub_net::http;
use lumtub_net::oauth::{Client, GOOGLE_TOKENS, Tokens};
use lumtub_player::format_policy::Settings;
use nsh_core::file_dialog::{FileDialog, FileFilter};
use nsh_core::prelude::*;
use serde_json::{Map, Value, json};

use crate::account_web as web;
use crate::channel::ChannelSummary;
use crate::google_api::{Api, ApiError, RemotePlaylist};
use crate::google_auth as auth;
use crate::search::VideoSummary;
use crate::translate_store::{data_file, read_sealed, write_sealed};
use crate::web_session::{self as session, Bell, Event, Status, Unsent};
use crate::youtube::{message, on_core, plain, short_tag};

/// At most this many requests an hour go out signed in past a bot check, so
/// an account is not used for every video of a long session.
const BLOCKED_PER_HOUR: usize = 20;
/// How long after a refusal a request goes signed in from the start.
const BLOCKED_REMEMBER: Duration = Duration::from_secs(30 * 60);

/// What the page shows of the account, taken again while something is going on.
#[derive(Debug, Clone, PartialEq, Default, JsObject)]
pub struct AccountState {
    /// The browser (cookie) sign-in is kept.
    pub web_signed_in: bool,
    /// What keeps its cookies shut: `presence`, `hardware`, `keyring`,
    /// `account` or `file`; empty when signed out.
    pub web_guard: String,
    /// The cookies were opened since the app started, so the system no
    /// longer asks: the bell's count may be asked.
    pub web_unlocked: bool,
    /// The browser window is open, or its cookies are being read.
    pub web_waiting: bool,
    pub web_reading: bool,
    /// The name of the window's browser, once it is up.
    pub web_browser: String,
    /// The cookies are being sealed again.
    pub web_resealing: bool,
    /// The brand channel requests act as; none for the account's own.
    pub web_page_id: Option<String>,
    /// Why the browser sign-in failed, as a message.
    pub web_error: Option<String>,
    /// Counts the browser sign-ins made in this run.
    pub web_sign_ins: f64,
    /// `signedOut`, `signingIn` or `signedIn`.
    pub google_state: String,
    pub google_name: Option<String>,
    pub google_avatar: Option<String>,
    /// The Google sign-in may like, comment, save and subscribe.
    pub can_write: bool,
    /// The client in use: `own`, `built-in`, or empty for none.
    pub client: String,
    /// This copy has a client built in to go back to.
    pub has_built_in: bool,
    pub custom_id: String,
    pub custom_secret: String,
    /// The account acted with: the browser sign-in's, else Google's.
    pub name: Option<String>,
    pub avatar: Option<String>,
    /// The account's "liked videos" playlist.
    pub likes: Option<String>,
    /// Either sign-in is there to act with.
    pub active: bool,
    /// Likes, comments, saves and subscriptions can be made.
    pub can_act: bool,
    /// When the last sync was, as ISO 8601.
    pub last_sync: Option<String>,
    pub syncing: bool,
    /// A sign-in or a sync is going on: the page reads the state again.
    pub busy: bool,
    /// A sign-in is new: the page syncs it.
    pub sync_wanted: bool,
    /// Why the Google sign-in or the sync failed, as a message.
    pub error: Option<String>,
}

/// A playlist of the account with its videos, for the page to keep a copy of.
#[derive(Debug, Clone, PartialEq, JsObject)]
pub struct RemoteList {
    pub id: String,
    pub title: String,
    pub items: Vec<VideoSummary>,
}

/// A page of the account's watch history on YouTube.
#[derive(Debug, Clone, PartialEq, JsObject)]
pub struct HistoryPage {
    pub videos: Vec<VideoSummary>,
    /// How many days ago each of them was watched; none where YouTube names
    /// no day.
    pub days: Vec<Option<f64>>,
    /// What asks for the next page; none on the last.
    pub continuation: Option<String>,
}

/// What a sync read.
#[derive(Debug, Clone, PartialEq, Default, JsObject)]
pub struct SyncResult {
    /// It ran; false when the account was not there to read or it failed
    /// (see [AccountState::error]).
    pub ran: bool,
    pub channels: Vec<ChannelSummary>,
    /// Liked videos and the account's playlists, with their videos.
    pub playlists: Vec<RemoteList>,
    /// The id of the Liked videos list among them.
    pub likes: Option<String>,
    /// The playlists could not be listed: the copies of earlier syncs stay.
    pub unlisted: bool,
    /// The channels of those to replace that the account no longer has.
    pub left: Vec<String>,
}

/// A channel the Google account can act as.
#[derive(Debug, Clone, PartialEq, JsObject)]
pub struct WebChannel {
    pub name: String,
    pub handle: Option<String>,
    pub photo: Option<String>,
    /// The brand channel's page id; none for the account's own.
    pub page_id: Option<String>,
}

/// Whether this account can write in a live chat, and why not.
#[derive(Debug, Clone, PartialEq, Default, JsObject)]
pub struct ChatBox {
    /// What a message is sent with; none when closed.
    pub params: Option<String>,
    /// Why it is closed, as a message.
    pub closed: Option<String>,
    /// The channel's own emoji in this chat.
    pub emojis: Vec<ChatEmoji>,
}

/// A channel emoji of a live chat (`ChannelEmoji`): typed as [shortcut]
/// (`:_wave:`), sent as its id; [locked] ones are for the channel's
/// members.
#[derive(Debug, Clone, PartialEq, JsObject)]
pub struct ChatEmoji {
    pub shortcut: String,
    pub url: String,
    pub locked: bool,
}

/// The emoji ids of the chat box opened last, by shortcut, that a message
/// sent through it may hold.
static CHAT_EMOJIS: Mutex<Vec<(String, String)>> = Mutex::new(Vec::new());

/// The video being watched and how far it got.
#[derive(Debug, Clone, PartialEq, JsObject)]
pub struct Watching {
    pub id: String,
    pub position: f64,
    pub duration: f64,
}

static WATCHING: Mutex<Option<Watching>> = Mutex::new(None);

/// The notifications YouTube was told were opened.
static OPENED: LazyLock<Mutex<HashSet<String>>> = LazyLock::new(Mutex::default);
/// A long session opens a few hundred at most.
const MAX_OPENED: usize = 500;

/// One of the account's YouTube notifications (`YoutubeNotice`).
#[derive(Debug, Clone, PartialEq, Default, JsObject)]
pub struct Notice {
    pub id: String,
    pub message: String,
    /// When it came, as YouTube words it ("2 hours ago").
    pub sent: String,
    pub avatar: Option<String>,
    pub picture: Option<String>,
    pub read: bool,
    /// The youtube.com address it opens.
    pub link: Option<String>,
    /// What tells YouTube it was opened.
    pub record: Option<String>,
}

/// One page of the bell's list.
#[derive(Debug, Clone, PartialEq, Default, JsObject)]
pub struct NoticePage {
    pub notices: Vec<Notice>,
    /// What asks for the page after this one.
    pub more: Option<String>,
}

#[derive(Default)]
struct Google {
    signing_in: bool,
    refresh: Option<String>,
    tokens: Option<Tokens>,
    name: Option<String>,
    avatar: Option<String>,
    scope: Option<String>,
    likes: Option<String>,
    last_sync: Option<String>,
    custom: Option<Client>,
}

#[derive(Default)]
struct State {
    web: Status,
    waiting: bool,
    reading: bool,
    browser: String,
    resealing: bool,
    web_error: Option<String>,
    sign_ins: u32,
    web_name: Option<String>,
    web_avatar: Option<String>,
    /// Reads of the name and picture still out.
    web_asking: u32,
    /// The kept Google sign-in is being opened.
    google_loading: bool,
    google: Google,
    syncing: bool,
    sync_wanted: bool,
    error: Option<String>,
    /// Stops the Google sign-in that waits for the browser.
    stop: Option<Arc<AtomicBool>>,
}

static STATE: LazyLock<Mutex<State>> = LazyLock::new(|| Mutex::new(State::default()));
static SIGN_IN_WHEN_BLOCKED: AtomicBool = AtomicBool::new(false);
static BLOCKED: LazyLock<Mutex<Blocked>> = LazyLock::new(|| Mutex::new(Blocked::default()));
static COOKIE_FILES: AtomicU64 = AtomicU64::new(0);

fn state() -> MutexGuard<'static, State> {
    STATE.lock().expect("lock poisoned by a panic")
}

impl State {
    fn via_web(&self) -> bool {
        self.web.signed_in
    }

    fn google_in(&self) -> bool {
        self.google.refresh.is_some()
    }

    fn client(&self) -> Option<Client> {
        self.google.custom.clone().or_else(auth::built_in)
    }

    fn can_write(&self) -> bool {
        self.google_in() && auth::can_write(self.google.scope.as_deref())
    }

    fn snapshot(&self) -> AccountState {
        let google = &self.google;
        let web_name = self.web_name.clone().filter(|_| self.via_web());
        AccountState {
            web_signed_in: self.web.signed_in,
            web_guard: self.web.guard.clone(),
            web_unlocked: self.web.unlocked,
            web_waiting: self.waiting,
            web_reading: self.reading,
            web_browser: self.browser.clone(),
            web_resealing: self.resealing,
            web_page_id: self.web.page_id.clone(),
            web_error: self.web_error.clone(),
            web_sign_ins: f64::from(self.sign_ins),
            google_state: if google.signing_in {
                "signingIn"
            } else if self.google_in() {
                "signedIn"
            } else {
                "signedOut"
            }
            .to_owned(),
            google_name: google.name.clone(),
            google_avatar: google.avatar.clone(),
            can_write: self.can_write(),
            client: match (&google.custom, self.client()) {
                (Some(_), _) => "own",
                (None, Some(_)) => "built-in",
                (None, None) => "",
            }
            .to_owned(),
            has_built_in: auth::built_in().is_some(),
            custom_id: google
                .custom
                .as_ref()
                .map(|c| c.id.clone())
                .unwrap_or_default(),
            custom_secret: google
                .custom
                .as_ref()
                .map(|c| c.secret.clone())
                .unwrap_or_default(),
            name: if self.via_web() {
                web_name.or_else(|| google.name.clone())
            } else {
                google.name.clone()
            },
            avatar: if self.via_web() {
                self.web_avatar.clone().or_else(|| google.avatar.clone())
            } else {
                google.avatar.clone()
            },
            likes: if self.via_web() {
                Some(web::LIKED.to_owned())
            } else {
                google.likes.clone()
            },
            active: self.via_web() || self.google_in(),
            can_act: self.via_web() || self.can_write(),
            last_sync: google.last_sync.clone(),
            syncing: self.syncing,
            busy: self.waiting
                || self.web_asking > 0
                || self.google_loading
                || self.resealing
                || google.signing_in
                || self.syncing
                || self.sync_wanted,
            sync_wanted: self.sync_wanted,
            error: self.error.clone(),
        }
    }
}

// ---------------------------------------------------------------------
// What is kept

fn client_file() -> Option<PathBuf> {
    data_file("google-client.json")
}

fn account_file() -> Option<PathBuf> {
    data_file("google-account.bin")
}

/// The sign-in as `google-account.bin` holds it.
fn credentials_json(google: &Google) -> Value {
    let mut map = Map::new();
    map.insert("refresh_token".into(), json!(google.refresh));
    map.insert("name".into(), json!(google.name));
    for (key, value) in [
        ("avatar", &google.avatar),
        ("last_sync", &google.last_sync),
        ("scope", &google.scope),
        ("likes", &google.likes),
    ] {
        if let Some(value) = value {
            map.insert(key.into(), json!(value));
        }
    }
    Value::Object(map)
}

/// The Google sign-in `google-account.bin` held; none without a refresh token.
fn read_credentials(map: &Map<String, Value>) -> Option<Google> {
    let text = |key: &str| map.get(key).and_then(Value::as_str).map(str::to_owned);
    Some(Google {
        refresh: text("refresh_token").filter(|token| !token.is_empty()),
        name: text("name"),
        avatar: text("avatar"),
        last_sync: text("last_sync"),
        scope: text("scope"),
        likes: text("likes"),
        ..Google::default()
    })
    .filter(|google| google.refresh.is_some())
}

/// Counts the writes and deletions of the sign-in's file: a retry of an
/// older one gives up.
static SEALS: AtomicU64 = AtomicU64::new(0);
/// Minutes before each further try to seal the sign-in (`SecureJsonFile`).
const SEAL_AGAIN: [u64; 4] = [1, 2, 4, 8];
const NOT_SAVED: &str = "Couldn't save sign-in credentials: {0}";

fn save_credentials() {
    let generation = SEALS.fetch_add(1, Ordering::Relaxed) + 1;
    let (Some(file), json) = (account_file(), credentials_json(&state().google)) else {
        return;
    };
    if let Err(e) = write_sealed(&file, json.to_string().as_bytes()) {
        crate::app_error!("Could not save the Google sign-in: {e}");
        let why = plain(&crate::failures::file(&e));
        state().error = Some(message(NOT_SAVED, &[&why]));
        // A locked keyring is asked again later, further apart each time.
        let waits = SEAL_AGAIN.map(|minutes| Duration::from_secs(minutes * 60));
        let seal = move || {
            if SEALS.load(Ordering::Relaxed) != generation {
                return None;
            }
            let json = credentials_json(&state().google).to_string();
            Some(write_sealed(&file, json.as_bytes()).is_ok())
        };
        http::runtime().spawn(async move {
            if seal_again(waits, seal).await {
                clear_not_saved(&mut state().error);
            }
        });
    } else {
        clear_not_saved(&mut state().error);
    }
}

/// Tries [seal] again after each of [waits] until it works, or says with
/// none that a newer save took over; whether it worked. A keyring can hold
/// the write on a prompt, so it runs where blocking is allowed.
async fn seal_again(
    waits: impl IntoIterator<Item = Duration>,
    seal: impl Fn() -> Option<bool> + Send + Sync + 'static,
) -> bool {
    let seal = Arc::new(seal);
    for wait in waits {
        tokio::time::sleep(wait).await;
        let seal = Arc::clone(&seal);
        match tokio::task::spawn_blocking(move || seal()).await {
            Ok(Some(false)) => {}
            Ok(Some(true)) => return true,
            Ok(None) | Err(_) => return false,
        }
    }
    false
}

/// Takes away the report of a sign-in that could not be saved, once it is;
/// any other error stays.
fn clear_not_saved(error: &mut Option<String>) {
    let report = message(NOT_SAVED, &[]);
    if error.as_ref().is_some_and(|e| e.starts_with(&report)) {
        *error = None;
    }
}

// ---------------------------------------------------------------------
// Using Google's tokens

/// A current access token, refreshed when it has expired.
async fn access_token() -> Result<String, String> {
    let (tokens, refresh, client) = {
        let s = state();
        (
            s.google.tokens.clone(),
            s.google.refresh.clone(),
            s.client(),
        )
    };
    if let Some(tokens) = tokens.filter(|t| !t.expired()) {
        return Ok(tokens.access);
    }
    let (Some(refresh), Some(client)) = (refresh, client) else {
        return Err(message("Sign in to your Google account first", &[]));
    };
    match auth::refresh(&client, &refresh).await {
        Ok(fresh) => {
            let access = fresh.access.clone();
            state().google.tokens = Some(fresh);
            Ok(access)
        }
        Err(refused) => {
            if refused.revoked() && state().google.refresh.as_deref() == Some(&refresh) {
                crate::app_warn!("Google sign-in expired or was revoked");
                let expired = message("Google sign-in has expired. Please sign in again", &[]);
                forget_google(Some(expired.clone()));
                return Err(expired);
            }
            Err(auth::explain(&refused))
        }
    }
}

/// Forgets the Google sign-in and deletes its file; [why] is shown as why.
/// The revoke token it had, for [google_sign_out] to give back to Google.
fn forget_google(why: Option<String>) -> Option<String> {
    let token = {
        let mut s = state();
        let token = s.google.refresh.take();
        s.google = Google {
            custom: s.google.custom.take(),
            ..Google::default()
        };
        s.error = why;
        token
    };
    SEALS.fetch_add(1, Ordering::Relaxed);
    if let Some(file) = account_file() {
        let _ = std::fs::remove_file(file);
    }
    token
}

/// Makes a private playlist named [title] (`createPlaylist`).
async fn create_playlist(actor: &Actor, title: &str) -> Result<RemotePlaylist, String> {
    let title = title.trim().to_owned();
    let id = match actor {
        Actor::Web => web::create_playlist(&title).await?,
        Actor::Google(token) => Api { token }
            .create_playlist(&title)
            .await
            .map_err(api_error)?,
    };
    Ok(RemotePlaylist {
        id,
        title,
        count: 0.0,
        thumbnail: String::new(),
    })
}

/// Adds [videos] to [playlist] in this order, the Google API one call each.
async fn add_to_playlist(actor: &Actor, playlist: &str, videos: &[String]) -> Result<(), String> {
    match actor {
        Actor::Web => web::add_all_to_playlist(playlist, videos).await,
        Actor::Google(token) => {
            let api = Api { token };
            for video in videos {
                api.add_to_playlist(playlist, video)
                    .await
                    .map_err(api_error)?;
            }
            Ok(())
        }
    }
}

/// Which of the sign-ins acts.
enum Actor {
    Web,
    Google(String),
}

/// Why nothing can be done as the account (`_writable`).
fn not_writable() -> String {
    let s = state();
    if s.google_in() {
        message(
            "Sign in to Google again to grant permissions for likes, comments and more",
            &[],
        )
    } else {
        message(
            "Sign in with a browser (cookies) in Settings › YouTube account first",
            &[],
        )
    }
}

/// The sign-in to act with: the browser's first. [writing] asks for the
/// permission to change the account.
async fn actor(writing: bool) -> Result<Actor, String> {
    let (via_web, can_act, read) = {
        let s = state();
        (s.via_web(), s.via_web() || s.can_write(), s.google_in())
    };
    if via_web {
        return Ok(Actor::Web);
    }
    if (writing && !can_act) || !read {
        return Err(not_writable());
    }
    access_token().await.map(Actor::Google)
}

fn api_error(e: ApiError) -> String {
    e.message()
}

impl Actor {
    async fn subscriptions(&self) -> Result<Vec<ChannelSummary>, String> {
        match self {
            Actor::Web => web::subscriptions().await,
            Actor::Google(token) => Api { token }.subscriptions().await.map_err(api_error),
        }
    }

    async fn playlists(&self) -> Result<Vec<RemotePlaylist>, String> {
        match self {
            Actor::Web => web::playlists().await,
            Actor::Google(token) => Api { token }.playlists().await.map_err(api_error),
        }
    }

    async fn playlist_items(&self, id: &str, language: &str) -> Result<Vec<VideoSummary>, String> {
        match self {
            Actor::Web => web::playlist_copy(id, language).await,
            Actor::Google(token) => Api { token }.playlist_items(id).await.map_err(api_error),
        }
    }
}

// ---------------------------------------------------------------------
// Rate-limiting the signed-in way past a bot check

/// Lumtub's use of the browser sign-in past YouTube's "confirm you're not a
/// bot" check (lib/blocked_sign_in.dart): when the network was last refused,
/// and the requests made signed in this hour.
#[derive(Default)]
struct Blocked {
    at: Option<Instant>,
    uses: Vec<Instant>,
    /// Whether the pause kept across starts was read (`BlockedSignIn._blockedAt`).
    loaded: bool,
    /// Whether the user was told that the account got a video through since
    /// the network was refused.
    told: bool,
}

/// The name the pause is kept under, as the Flutter app's.
const BLOCKED_PAUSE: &str = "signedInFirst";

impl Blocked {
    /// YouTube took this network for a bot.
    fn note_blocked(&mut self, now: Instant) {
        if !self.recently_blocked(now) {
            crate::app_info!(
                "YouTube takes this network for a bot; signed-in requests go first when allowed"
            );
            self.told = false;
        }
        self.at = Some(now);
    }

    /// Takes up the pause a restart or a crash cut off, once: a start
    /// within [BLOCKED_REMEMBER] of a refusal still asks signed in first.
    fn load(&mut self) {
        if std::mem::replace(&mut self.loaded, true) {
            return;
        }
        let left = crate::cooldowns::until(BLOCKED_PAUSE).map(|end| end - wall_ms());
        if let Some(left) = left.filter(|_| self.at.is_none()) {
            let age = Duration::from_millis((remember_ms() - left).max(0) as u64);
            self.at = Instant::now().checked_sub(age);
        }
    }

    /// A request without the account got through: this network is not
    /// refused any more; whether it was.
    fn note_answered(&mut self) -> bool {
        let was = self.at.take().is_some();
        if was {
            crate::app_info!("YouTube answers this network again without the account");
        }
        was
    }

    /// Whether this network was refused within the last 30 minutes.
    fn recently_blocked(&self, now: Instant) -> bool {
        self.at
            .is_some_and(|at| now.duration_since(at) < BLOCKED_REMEMBER)
    }

    /// Whether one more signed-in request fits this hour; counts it if so.
    fn take(&mut self, now: Instant) -> bool {
        self.uses
            .retain(|at| now.duration_since(*at) <= Duration::from_secs(3600));
        if self.uses.len() >= BLOCKED_PER_HOUR {
            crate::app_warn!("Signed-in requests past the bot check are used up for this hour");
            return false;
        }
        self.uses.push(now);
        true
    }
}

fn blocks() -> MutexGuard<'static, Blocked> {
    let mut blocked = BLOCKED.lock().expect("lock poisoned by a panic");
    blocked.load();
    blocked
}

/// Whether YouTube took this network for a bot a short while ago.
pub(crate) fn recently_blocked() -> bool {
    blocks().recently_blocked(Instant::now())
}

/// YouTube took this network for a bot just now. The pause is kept across
/// starts after the lock on [BLOCKED] is let go, so its file write never
/// holds it.
fn blocked_now() {
    blocks().note_blocked(Instant::now());
    crate::cooldowns::set(BLOCKED_PAUSE, Some(wall_ms() + remember_ms()));
}

/// A request without the account got through.
fn answered() {
    let was = blocks().note_answered();
    if was {
        crate::cooldowns::set(BLOCKED_PAUSE, None);
    }
}

fn remember_ms() -> i64 {
    BLOCKED_REMEMBER.as_millis() as i64
}

/// Now in ms since 1970, the clock a pause kept across starts is told in.
fn wall_ms() -> i64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |d| d.as_millis() as i64)
}

/// Where the cookies are written for one yt-dlp run.
fn cookie_dir() -> Option<PathBuf> {
    Some(crate::ytdlp::app_root()?.join("cache").join("temp"))
}

/// yt-dlp for [id] with the cookie sign-in's cookies, in a file of their
/// own that is wiped as soon as yt-dlp is done; none when they cannot be had.
async fn signed_info(
    id: &str,
    settings: &Settings,
    proxy: Option<&str>,
) -> Option<Result<Value, String>> {
    let dir = cookie_dir()?;
    let _ = std::fs::create_dir_all(&dir);
    let file = dir.join(format!(
        "{id}-{}.cookies.txt",
        COOKIE_FILES.fetch_add(1, Ordering::Relaxed)
    ));
    if !session::write_cookies(&file).await {
        crate::app_warn!("The cookie sign-in could not be opened for {id}");
        return None;
    }
    let answer = crate::ytdlp::info_with_cookies(id, settings, proxy, &file).await;
    session::wipe_cookies(&file);
    Some(answer)
}

/// What the user is told when a video plays only because it was asked for
/// signed in, once each time this network is refused (`onSignedInPlay`).
fn by_account() -> Option<String> {
    let told = std::mem::replace(&mut blocks().told, true);
    (!told).then(|| {
        message(
            "YouTube took this network for a bot, so this video was asked for with your account",
            &[],
        )
    })
}

/// The videos lists marked members-only, the oldest out first.
static MEMBERS: Mutex<VecDeque<String>> = Mutex::new(VecDeque::new());
const MEMBERS_KEPT: usize = 500;

/// Keeps that a list marked [id] members-only.
pub(crate) fn note_members(id: &str) {
    let mut ids = MEMBERS.lock().expect("lock poisoned by a panic");
    if ids.iter().any(|kept| kept == id) {
        return;
    }
    if ids.len() >= MEMBERS_KEPT {
        ids.pop_front();
    }
    ids.push_back(id.to_owned());
}

fn members_only(id: &str) -> bool {
    let ids = MEMBERS.lock().expect("lock poisoned by a panic");
    ids.iter().any(|kept| kept == id)
}

/// The most answers of yt-dlp kept, and their size together.
const ANSWERS_KEPT: usize = 3;
const ANSWERS_MOST: usize = 8 << 20;
/// An answer this close to its addresses' expiry is not used any more.
const EXPIRY_MARGIN: u64 = 300;
/// How long an answer that names no expiry is used.
const UNDATED: u64 = 3600;

/// One of yt-dlp's answers, in memory only: its addresses are never stored.
struct Answer {
    id: String,
    proxy: Option<String>,
    info: Value,
    /// Seconds since 1970.
    until: u64,
    bytes: usize,
}

/// yt-dlp's last answers, newest last.
#[derive(Default)]
struct Answers(VecDeque<Answer>);

impl Answers {
    fn keep(&mut self, id: &str, proxy: Option<&str>, info: &Value, now: u64) {
        self.0.retain(|a| a.id != id && a.until > now);
        let bytes = weight(info);
        if bytes > ANSWERS_MOST {
            return;
        }
        self.0.push_back(Answer {
            id: id.to_owned(),
            proxy: proxy.map(str::to_owned),
            info: info.clone(),
            until: usable_until(info, now),
            bytes,
        });
        while self.0.len() > ANSWERS_KEPT
            || self.0.iter().map(|a| a.bytes).sum::<usize>() > ANSWERS_MOST
        {
            self.0.pop_front();
        }
    }

    fn get(&mut self, id: &str, proxy: Option<&str>, now: u64) -> Option<Value> {
        self.0.retain(|a| a.until > now);
        self.0
            .iter()
            .find(|a| a.id == id && a.proxy.as_deref() == proxy)
            .map(|a| a.info.clone())
    }
}

/// About the bytes [value] holds.
fn weight(value: &Value) -> usize {
    size_of::<Value>()
        + match value {
            Value::String(s) => s.len(),
            Value::Array(list) => list.iter().map(weight).sum(),
            Value::Object(map) => map.iter().map(|(k, v)| k.len() + weight(v)).sum(),
            _ => 0,
        }
}

/// Until when the addresses of [info], had at [now], are used.
fn usable_until(info: &Value, now: u64) -> u64 {
    ["requested_formats", "formats"]
        .iter()
        .filter_map(|key| info.get(*key)?.as_array()?.first()?.get("url")?.as_str())
        .find_map(|url| {
            let (_, query) = url.split_once('?')?;
            query
                .split('&')
                .find_map(|pair| pair.strip_prefix("expire="))?
                .parse::<u64>()
                .ok()
        })
        .map_or(now + UNDATED, |at| at.saturating_sub(EXPIRY_MARGIN))
}

static ANSWERS: LazyLock<Mutex<Answers>> = LazyLock::new(Mutex::default);

fn unix_now() -> u64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap_or_default()
        .as_secs()
}

/// Video [id] as [info] answered it a while ago, else asked now: for the
/// download dialog and casting, which need not ask what playing just did.
pub(crate) async fn recent_info(
    id: &str,
    settings: &Settings,
    proxy: Option<&str>,
) -> Result<(Value, Option<String>), String> {
    let kept = ANSWERS
        .lock()
        .expect("lock poisoned by a panic")
        .get(id, proxy, unix_now());
    match kept {
        Some(answer) => Ok((answer, None)),
        None => info(id, settings, proxy).await,
    }
}

/// Video [id] as yt-dlp's JSON answer, asked now, and what to tell the user
/// about it.
pub(crate) async fn info(
    id: &str,
    settings: &Settings,
    proxy: Option<&str>,
) -> Result<(Value, Option<String>), String> {
    let answer = ask_info(id, settings, proxy).await?;
    ANSWERS
        .lock()
        .expect("lock poisoned by a panic")
        .keep(id, proxy, &answer.0, unix_now());
    Ok(answer)
}

/// Video [id] as yt-dlp's JSON answer, and what to tell the user about it.
/// A members-only video, and a video taken for a bot while "Ask again with
/// my account when blocked" is on, is asked again with the browser
/// sign-in's cookies, and for 30 minutes after a refusal such videos are
/// asked that way from the start.
async fn ask_info(
    id: &str,
    settings: &Settings,
    proxy: Option<&str>,
) -> Result<(Value, Option<String>), String> {
    let ready = || session::status().signed_in;
    let on = SIGN_IN_WHEN_BLOCKED.load(Ordering::Relaxed);
    // A video a list marked members-only needs the account from the start.
    let members = members_only(id) && ready();
    let first = !members && on && ready() && {
        let mut blocked = blocks();
        blocked.recently_blocked(Instant::now()) && blocked.take(Instant::now())
    };
    // Failed signed in (stale cookies, say): asked again without the account.
    if (members || first)
        && let Some(Ok(answer)) = signed_info(id, settings, proxy).await
    {
        return Ok((answer, first.then(by_account).flatten()));
    }
    if let Some(answer) = token_info(id, settings, proxy, true, "").await {
        answered();
        return Ok((answer, None));
    }
    let error = match crate::ytdlp::info(id, settings, proxy).await {
        Ok(answer) => {
            answered();
            return Ok((answer, None));
        }
        Err(error) => error,
    };
    let kind = classify(&[plain(&error)]).kind;
    let asks = match kind {
        FailureKind::MembersOnly => ready(),
        FailureKind::BotCheck => {
            blocked_now();
            on && ready() && !first && blocks().take(Instant::now())
        }
        _ => false,
    };
    let note = || (kind == FailureKind::BotCheck).then(by_account).flatten();
    if !asks {
        return match token_info(id, settings, proxy, false, &error).await {
            Some(answer) => Ok((answer, None)),
            None => Err(error),
        };
    }
    crate::app_info!("{id} is refused, asking again signed in");
    // The account and the other ways side by side, the first that gets the
    // video through winning. The signed-in run is a task of its own, so it
    // wipes its cookies even when it loses.
    let mut account = tokio::spawn({
        let (id, settings) = (id.to_owned(), settings.clone());
        let proxy = proxy.map(str::to_owned);
        async move { signed_info(&id, &settings, proxy.as_deref()).await }
    });
    {
        let others = token_info(id, settings, proxy, false, &error);
        tokio::pin!(others);
        tokio::select! {
            signed = &mut account => {
                if let Ok(Some(Ok(answer))) = signed {
                    return Ok((answer, note()));
                }
                if let Some(answer) = others.await {
                    return Ok((answer, None));
                }
            }
            answer = &mut others => {
                if let Some(answer) = answer {
                    return Ok((answer, None));
                }
                if let Ok(Some(Ok(answer))) = account.await {
                    return Ok((answer, note()));
                }
            }
        }
    }
    Err(error)
}

/// Video [id] asked with a PO token (`PoTokens`), when one can be had: from
/// the start while the last runs only played with one ([first]), else after
/// YouTube refused every client asked without one ([error]). A token that
/// does not get through is dropped.
async fn token_info(
    id: &str,
    settings: &Settings,
    proxy: Option<&str>,
    first: bool,
    error: &str,
) -> Option<Value> {
    let folder = crate::ytdlp::app_root()?;
    let route = proxy.unwrap_or_default();
    let token = if first {
        crate::po_token::first(&folder, route)?
    } else if crate::po_token::wanted(error) {
        crate::po_token::get(folder.clone(), route.to_owned()).await?
    } else {
        return None;
    };
    crate::app_warn!("Asking for {id} with a PO token");
    match crate::ytdlp::info_with_token(id, settings, proxy, &token.extractor_args()).await {
        Ok(answer) => {
            crate::po_token::played();
            Some(answer)
        }
        Err(error) => {
            crate::app_warn!("The PO token did not help {id} ({})", plain(&error));
            if crate::po_token::wanted(&error) {
                crate::po_token::forget(&folder);
            }
            None
        }
    }
}

/// Whether yt-dlp's [error] is YouTube taking this network for a bot.
fn refused(error: &str) -> bool {
    classify(&[plain(error)]).kind == FailureKind::BotCheck
}

/// Runs [attempt] (a download) with the cookie sign-in's cookies in a file
/// of their own, wiped as soon as it is done; without them when they
/// cannot be had (`BlockedSignIn.withCookies`).
async fn with_cookies<F, Fut>(id: &str, attempt: &F) -> Result<String, String>
where
    F: Fn(Option<PathBuf>) -> Fut,
    Fut: std::future::Future<Output = Result<String, String>>,
{
    let Some(dir) = cookie_dir() else {
        return attempt(None).await;
    };
    let _ = std::fs::create_dir_all(&dir);
    let file = dir.join(format!(
        "{id}-{}.cookies.txt",
        COOKIE_FILES.fetch_add(1, Ordering::Relaxed)
    ));
    if !session::write_cookies(&file).await {
        crate::app_warn!("The cookie sign-in could not be opened for {id}");
        return attempt(None).await;
    }
    let result = attempt(Some(file.clone())).await;
    session::wipe_cookies(&file);
    result
}

/// Downloads video [id] with [attempt], which is given the cookies' file
/// to ask signed in, or none (`DownloadManager`'s signed-in tries). With
/// "Ask again with my account when blocked" on and the browser sign-in
/// there, a download starts signed in for 30 minutes after this network
/// was taken for a bot, and one that is refused is tried once more signed
/// in; both count against the hour's 20 and fall back to asking without
/// the account when they fail some other way. An empty error is a stop.
pub(crate) async fn download<F, Fut>(id: &str, attempt: F) -> Result<String, String>
where
    F: Fn(Option<PathBuf>) -> Fut,
    Fut: std::future::Future<Output = Result<String, String>>,
{
    let usable = || SIGN_IN_WHEN_BLOCKED.load(Ordering::Relaxed) && session::status().signed_in;
    let (mut signed, mut tried) = (false, false);
    let first = usable() && {
        let now = Instant::now();
        let mut blocked = blocks();
        blocked.recently_blocked(now) && blocked.take(now)
    };
    let mut result = if first {
        crate::app_info!(
            "Download {id} starts signed in: this network was taken for a bot a moment ago"
        );
        signed = true;
        tried = true;
        let result = with_cookies(id, &attempt).await;
        match &result {
            Err(e) if !e.is_empty() && !refused(e) => {
                crate::app_info!("Download {id} failed signed in; trying without the account");
                signed = false;
                attempt(None).await
            }
            _ => result,
        }
    } else {
        attempt(None).await
    };
    match &result {
        Err(e) if !signed && !e.is_empty() && refused(e) => {
            blocked_now();
            if !tried && usable() && blocks().take(Instant::now()) {
                crate::app_info!("Download {id} was taken for a bot; trying again signed in");
                result = with_cookies(id, &attempt).await;
            }
        }
        Ok(_) if !signed => answered(),
        _ => {}
    }
    result
}

// ---------------------------------------------------------------------
// The bell and the watch history

/// The most notifications kept from one page, as the core reads at most.
const MAX_NOTICES: usize = lumtub_extractor::notifications::MAX_NOTICES;

/// The page in [json], which the core made of YouTube's answer
/// (`NotificationBell._page`); a notification with no message is left out.
fn read_page(json: &str) -> NoticePage {
    let page: Value = serde_json::from_str(json).unwrap_or_default();
    let text = |item: &Value, key: &str| item[key].as_str().map(str::to_owned);
    let notices = page["notices"]
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(|item| {
            let message = text(item, "message").filter(|m| !m.is_empty())?;
            Some(Notice {
                id: text(item, "id").unwrap_or_default(),
                message,
                sent: text(item, "sent").unwrap_or_default(),
                avatar: text(item, "avatar"),
                picture: text(item, "picture"),
                read: item["read"].as_bool() == Some(true),
                link: text(item, "link"),
                record: text(item, "record"),
            })
        })
        .take(MAX_NOTICES)
        .collect();
    NoticePage {
        notices,
        more: text(&page, "more"),
    }
}

/// [page] without the notifications in [shown] or twice in it; a page
/// after the first with nothing new is the last.
fn unshown(mut page: NoticePage, shown: &[String], first: bool) -> NoticePage {
    let mut seen: HashSet<String> = if first {
        HashSet::new()
    } else {
        shown.iter().cloned().collect()
    };
    page.notices
        .retain(|n| n.id.is_empty() || seen.insert(n.id.clone()));
    if !first && page.notices.is_empty() {
        page.more = None;
    }
    page
}

/// The count of new notifications in [json].
fn read_unseen(json: &str) -> Option<u32> {
    let count = serde_json::from_str::<Value>(json).ok()?["unseen"].as_u64()?;
    Some(u32::try_from(count).unwrap_or(u32::MAX))
}

/// The sentence for a bell answer that was not a success.
fn bell_failure(answer: &Bell) -> String {
    if answer.status == 429 {
        message(
            "Too many requests; YouTube is limiting access for now, try again later",
            &[],
        )
    } else {
        message("Couldn't load your notifications. Try again.", &[])
    }
}

/// Asks the bell [ask] in [language], with the browser sign-in; the answer
/// when YouTube gave a 2xx one. After it the sign-in's state is read again,
/// as it may have been opened by it.
async fn ask_bell(ask: Value, language: &str, user_asked: bool) -> Result<Bell, String> {
    if !state().via_web() {
        return Err(message("Sign in to YouTube to see your notifications", &[]));
    }
    let failed = match ask["action"].as_str() {
        Some("unseen") => "Could not count the YouTube notifications",
        Some("read") => "Could not mark a YouTube notification read",
        _ => "Could not read the YouTube notifications",
    };
    let request = session::bell_request(ask, language, user_asked);
    let answer = session::bell(&request).await;
    if !state().web.unlocked {
        let mut s = state();
        s.web = session::status();
    }
    match answer {
        Ok(answer) if (200..300).contains(&answer.status) => Ok(answer),
        Ok(answer) => {
            crate::app_warn!("{failed}: {}", answer.status);
            Err(bell_failure(&answer))
        }
        Err(Unsent::SignedOut | Unsent::Declined) => {
            Err(message("Sign in to YouTube to see your notifications", &[]))
        }
        Err(Unsent::Broken(why)) => {
            crate::app_warn!("{failed}: {}", plain(&why));
            Err(why)
        }
    }
}

// ---------------------------------------------------------------------
// The module

/// The id of a chat message, as the website makes it.
fn client_message_id() -> String {
    lumtub_platform::vault::random(16)
        .map(|bytes| {
            bytes
                .iter()
                .map(|b| char::from_digit(u32::from(*b) % 36, 36).unwrap_or('0'))
                .collect()
        })
        .unwrap_or_default()
}

/// What the cookie sign-in's `why` says (`YoutubeWebSignIn._why`).
fn web_failure(why: &str) -> String {
    match why {
        "no browser" => message(
            "No Edge, Chrome, Firefox or other Chromium-based browser was found. Import a cookies.txt instead.",
            &[],
        ),
        "not signed in" => message("These cookies are not signed in to YouTube", &[]),
        "closed before signing in" => message(
            "The browser window was closed before you signed in to YouTube. Sign in first, then close it.",
            &[],
        ),
        "no youtube.com cookies" => message("The file has no youtube.com cookies", &[]),
        "did not start" => message("The cookie sign-in did not start", &[]),
        _ => message("Cookie sign-in failed ({0})", &[why]),
    }
}

/// Reads the signed-in account's name and picture; [fresh] asks the page to sync it.
async fn read_web(fresh: bool) {
    if !state().via_web() {
        return;
    }
    let (name, avatar) = web::me().await;
    let mut s = state();
    // Reading may have opened the cookies: the bell may count from now on.
    s.web = session::status();
    s.web_name = name;
    s.web_avatar = avatar;
    s.sync_wanted |= fresh && s.via_web();
}

/// A step of a cookie sign-in.
fn web_step(event: Event) {
    let mut s = state();
    match event {
        Event::Browser(name) => s.browser = name,
        Event::Reading => s.reading = true,
        Event::Done => {
            s.web = session::status();
            s.sign_ins += 1;
            s.web_name = None;
            s.web_avatar = None;
            s.web_asking += 1;
            http::runtime().spawn(async {
                read_web(true).await;
                state().web_asking -= 1;
            });
        }
        Event::Closed => {}
        Event::Failed(why) => {
            crate::app_warn!("Cookie sign-in failed: {why}");
            s.web_error = Some(web_failure(&why));
        }
    }
}

/// The YouTube account: signing in, and what it does.
#[module]
pub struct Account;

#[module]
impl Account {
    /// Loads what was kept: the Google sign-in and the user's own client,
    /// the browser sign-in (which asks nothing yet; [reason] is what the
    /// system's prompt says when it does). Stale cookie files a crash left
    /// are wiped.
    pub fn open(reason: String) -> AccountState {
        let custom = client_file()
            .and_then(|file| std::fs::read_to_string(file).ok())
            .and_then(|text| serde_json::from_str::<Value>(&text).ok())
            .and_then(|raw| auth::from_json(&raw));
        let folder = data_file("").and_then(|file| file.parent().map(std::path::Path::to_path_buf));
        let status = folder.map(|folder| session::open(&folder, &reason));
        if let Some(dir) = cookie_dir()
            && let Ok(files) = std::fs::read_dir(dir)
        {
            for file in files
                .flatten()
                .filter(|f| f.file_name().to_string_lossy().ends_with(".cookies.txt"))
            {
                session::wipe_cookies(&file.path());
            }
        }
        let mut s = state();
        s.google = Google {
            custom,
            ..Google::default()
        };
        s.web = status.unwrap_or_default();
        if s.via_web() {
            s.web_asking += 1;
            http::runtime().spawn(async {
                read_web(false).await;
                state().web_asking -= 1;
            });
        }
        // Off this thread: a locked keyring holds the read until the user
        // answers its prompt.
        if let Some(file) = account_file().filter(|file| file.exists()) {
            s.google_loading = true;
            http::runtime().spawn_blocking(move || {
                let google = read_sealed(&file).and_then(|map| read_credentials(&map));
                let mut s = state();
                s.google_loading = false;
                if let Some(google) = google.filter(|_| !s.google_in() && !s.google.signing_in) {
                    let custom = s.google.custom.take();
                    s.google = Google { custom, ..google };
                }
            });
        }
        drop(s);
        // The start check of the packages opens the sign-in once.
        #[cfg(target_os = "ios")]
        if crate::ios_web_sign_in::checking() {
            Account::web_sign_in(false);
        }
        state().snapshot()
    }

    /// What the page shows of the account now.
    pub fn state() -> AccountState {
        state().snapshot()
    }

    // The browser sign-in.

    /// Opens a browser window of its own at Google's sign-in and keeps the
    /// cookies once the user has signed in and closed it. [presence] asks
    /// for Windows Hello to open them later. On Android and iOS no other
    /// app's cookies can be read, so the sign-in opens in a page of
    /// Lumtub's own (WebSignInActivity.kt, ios_web_sign_in.rs), whose
    /// cookies are kept and the file they came in wiped.
    pub fn web_sign_in(presence: bool) {
        if cfg!(not(any(target_os = "android", target_os = "ios"))) {
            web_start(|on| Box::pin(session::browser_sign_in(presence, on)));
            return;
        }
        web_start(|mut on| {
            Box::pin(async move {
                match crate::phone::sign_in_page().await {
                    Some(path) => session::import(&path, presence, true, on).await,
                    None => on(Event::Failed("closed before signing in".to_owned())),
                }
            })
        });
    }

    /// Shows the system's open dialog for a cookies.txt, its file type shown
    /// as [name]; the path picked, none when cancelled. On phones the path
    /// is the app's own copy.
    pub async fn pick_cookie_file(name: String) -> Result<Option<String>, String> {
        let picked = FileDialog::new()
            .filter(FileFilter::new(name, ["txt"]))
            .open_file()
            .await?;
        Ok(picked.map(|path| path.to_string_lossy().into_owned()))
    }

    /// Keeps the cookies of the cookies.txt at [path]; when [wipe], the
    /// file is wiped and deleted after the import (the Flutter app's "Wipe
    /// and delete the file after importing").
    pub fn web_import_file(path: String, presence: bool, wipe: bool) {
        web_start(|on| {
            Box::pin(async move {
                session::import(&path, presence, wipe, on).await;
            })
        });
    }

    /// Closes the browser window of a sign-in that is waiting.
    pub fn web_cancel() {
        if state().waiting {
            session::cancel();
        }
    }

    /// Forgets the cookies and deletes their file.
    pub fn web_sign_out() {
        session::sign_out();
        let mut s = state();
        s.web = session::status();
        s.web_name = None;
        s.web_avatar = None;
        s.web_error = None;
        s.waiting = false;
        s.reading = false;
    }

    /// Seals the kept sign-in again behind Windows Hello when [presence],
    /// or with the system key alone.
    pub fn web_reseal(presence: bool) {
        {
            let mut s = state();
            if !s.via_web() || s.resealing || s.waiting {
                return;
            }
            s.resealing = true;
            s.web_error = None;
        }
        http::runtime().spawn(async move {
            session::reseal(presence, |event| {
                if let Event::Failed(why) = event
                    && why != "not signed in"
                {
                    crate::app_warn!("Could not seal the sign-in again: {why}");
                    state().web_error = Some(web_failure(&why));
                }
            })
            .await;
            let mut s = state();
            s.web = session::status();
            s.resealing = false;
        });
    }

    /// The channels of the signed-in Google account, as YouTube's channel
    /// switcher lists them; it may bring up the system's prompt to open the cookies.
    pub async fn web_channels() -> Result<Vec<WebChannel>, String> {
        on_core(async {
            let body = json!({
                "requestType": "ACCOUNTS_LIST_REQUEST_TYPE_CHANNEL_SWITCHER",
                "callCircumstance": "SWITCHING_USERS_FULL",
            });
            match session::post("account/accounts_list", body, "en", true).await {
                Ok(answer) if answer.status == 200 => Ok(session::channels(&answer.json())
                    .into_iter()
                    .map(|c| WebChannel {
                        name: c.name,
                        handle: c.handle,
                        photo: c.photo,
                        page_id: c.page_id,
                    })
                    .collect()),
                Ok(_) | Err(Unsent::Broken(_)) => Err(message("Could not read the channels", &[])),
                Err(_) => Err(message(
                    "Sign in with a browser (cookies) in Settings › YouTube account first",
                    &[],
                )),
            }
        })
        .await
    }

    /// Acts as the brand channel [page_id] from now on, or as the Google
    /// account's own channel when none; the choice is kept until the next
    /// sign-in. The page syncs it after.
    pub async fn web_set_channel(page_id: Option<String>) -> Result<(), String> {
        if !state().via_web() {
            return Err(not_writable());
        }
        let status = session::set_channel(page_id.as_deref());
        if status.page_id != page_id {
            return Err(message("Could not read the channels", &[]));
        }
        {
            let mut s = state();
            s.web = status;
            s.web_name = None;
            s.web_avatar = None;
        }
        crate::app_info!(
            "Browser sign-in now acts as {}",
            if page_id.is_some() {
                "a brand channel"
            } else {
                "the account's own channel"
            }
        );
        on_core(async {
            read_web(false).await;
            Ok(())
        })
        .await
    }

    // The Google sign-in.

    /// Starts the Google sign-in: listens on 127.0.0.1, and gives the
    /// address of Google's page for the page to open in the browser. The
    /// state says how it goes. [pages] are what the browser is told when
    /// it comes back: the title and line of success, then of failure.
    pub fn google_start(pages: Vec<String>) -> Result<String, String> {
        let (client, stop) = {
            let mut s = state();
            let Some(client) = s.client() else {
                return Err(message(
                    "This build has no built-in Google client. Enter your own client below first.",
                    &[],
                ));
            };
            if s.google.signing_in {
                return Err(message("Finish signing in in your browser", &[]));
            }
            if let Some(stop) = s.stop.take() {
                stop.store(true, Ordering::Relaxed);
            }
            let stop = Arc::new(AtomicBool::new(false));
            s.stop = Some(stop.clone());
            (client, stop)
        };
        let sign_in = auth::listen().ok_or_else(|| message("Couldn't open the browser", &[]))?;
        let url = auth::page(&sign_in, &client);
        {
            let mut s = state();
            s.google.signing_in = true;
            s.error = None;
        }
        let hold = crate::phone::SignInHold::new();
        http::runtime().spawn(async move {
            let signed = async move {
                let _hold = hold;
                let got = sign_in.finish(GOOGLE_TOKENS, &client, pages, stop).await;
                finish_google(got.map_err(|why| auth::explain(&why))?).await
            }
            .await;
            let mut s = state();
            s.google.signing_in = false;
            if let Err(why) = signed {
                crate::app_error!("Google sign-in failed: {}", plain(&why));
                s.google.refresh = None;
                s.google.tokens = None;
                s.error = Some(why);
            }
        });
        Ok(url)
    }

    /// Stops waiting for the browser.
    pub fn google_cancel() {
        if let Some(stop) = &state().stop {
            stop.store(true, Ordering::Relaxed);
        }
    }

    /// Revokes the grant at Google when reachable and deletes the local
    /// credentials. Imported channels and playlists stay.
    pub async fn google_sign_out() {
        if let Some(token) = forget_google(None) {
            on_core(async move {
                auth::revoke(&token).await;
                Ok(())
            })
            .await
            .ok();
        }
    }

    /// Uses the user's own Google Cloud client; a different client cannot
    /// use the current sign-in, so it signs out first. [secret] may be empty.
    pub async fn save_client(id: String, secret: String) -> Result<(), String> {
        let client = auth::valid(&id, &secret).ok_or_else(|| message("Client ID", &[]))?;
        Account::google_sign_out().await;
        let file = client_file()
            .ok_or_else(|| message("Couldn't save sign-in credentials: {0}", &[""]))?;
        let text = json!({"id": client.id, "secret": client.secret}).to_string();
        std::fs::write(&file, text).map_err(|e| {
            let why = plain(&crate::failures::file(&e.to_string()));
            message("Couldn't save sign-in credentials: {0}", &[&why])
        })?;
        state().google.custom = Some(client);
        Ok(())
    }

    /// Goes back to the client built into this copy.
    pub async fn clear_client() {
        Account::google_sign_out().await;
        if let Some(file) = client_file() {
            let _ = std::fs::remove_file(file);
        }
        state().google.custom = None;
    }

    // What the account does.

    /// Copies the account's subscriptions and playlists, Liked videos
    /// among them, for the page to keep, counts written for [language];
    /// [now] is the time, as ISO 8601.
    pub async fn sync(
        now: String,
        replacing: Vec<String>,
        language: String,
    ) -> Result<SyncResult, String> {
        let language = short_tag(language);
        {
            let mut s = state();
            if !(s.via_web() || s.google_in()) || s.syncing {
                return Ok(SyncResult::default());
            }
            s.syncing = true;
            s.error = None;
            s.sync_wanted = false;
        }
        let result = on_core(async move { Ok(sync_account(now, &language).await) }).await?;
        let mut s = state();
        s.syncing = false;
        match result {
            Ok(mut done) => {
                done.left = left(replacing, &done.channels);
                Ok(done)
            }
            Err(why) => {
                crate::app_error!("YouTube sync failed: {}", plain(&why));
                s.error = Some(why);
                Ok(SyncResult::default())
            }
        }
    }

    /// The channels the account is subscribed to.
    pub async fn subscriptions() -> Result<Vec<ChannelSummary>, String> {
        on_core(async { actor(false).await?.subscriptions().await }).await
    }

    /// How the account rated [video]: `like`, `dislike` or `none`.
    pub async fn rating(video: String) -> Result<String, String> {
        on_core(async move {
            Ok(match actor(true).await? {
                Actor::Web => web::rating(&video).await.to_owned(),
                Actor::Google(token) => Api { token: &token }
                    .rating(&video)
                    .await
                    .map_err(api_error)?
                    .to_owned(),
            })
        })
        .await
    }

    /// Puts [rating] (`like`, `dislike` or `none`) on [video].
    pub async fn rate(video: String, rating: String) -> Result<(), String> {
        on_core(async move {
            match actor(true).await? {
                Actor::Web => web::rate(&video, &rating).await,
                Actor::Google(token) => Api { token: &token }
                    .rate(
                        &video,
                        if crate::google_api::RATINGS.contains(&rating.as_str()) {
                            &rating
                        } else {
                            "none"
                        },
                    )
                    .await
                    .map_err(api_error),
            }
        })
        .await
    }

    /// Posts [text] under [video], or as a reply to comment [parent]. The
    /// browser sign-in writes in the comment box the comments page named:
    /// [params] is its video box's or the comment's reply box's.
    pub async fn comment(
        video: String,
        text: String,
        parent: Option<String>,
        params: Option<String>,
    ) -> Result<(), String> {
        let text = text.trim().to_owned();
        if text.is_empty() {
            return Ok(());
        }
        on_core(async move {
            let (via_web, can_write) = {
                let s = state();
                (s.via_web(), s.can_write())
            };
            if via_web && (params.is_some() || !can_write) {
                let Some(params) = params else {
                    return Err(message("YouTube did not offer a comment box here", &[]));
                };
                return web::comment(&params, &text, parent.is_some()).await;
            }
            let Actor::Google(token) = actor(true).await? else {
                return Err(not_writable());
            };
            let api = Api { token: &token };
            match parent {
                None => api.comment(&video, &text).await,
                Some(parent) => api.reply(&parent, &text).await,
            }
            .map_err(api_error)
        })
        .await
    }

    /// Likes, dislikes or takes back either, or votes in a poll, by the
    /// [action] its button brought: for the browser sign-in.
    pub async fn rate_comment(action: String) -> Result<(), String> {
        if action.is_empty() || action.len() > crate::comments::MAX_TOKEN {
            return Err(message("No answer", &[]));
        }
        on_core(async move { web::comment_action(&action).await }).await
    }

    /// The account's own playlists, for saving to one.
    pub async fn playlists() -> Result<Vec<RemotePlaylist>, String> {
        on_core(async { actor(true).await?.playlists().await }).await
    }

    /// The videos of the account's playlist [id] (`WL` Watch later, `LL`
    /// Liked videos, or a saved one), as the website lists them, for the
    /// browser sign-in.
    pub async fn playlist_items(id: String, language: String) -> Result<Vec<VideoSummary>, String> {
        if !state().via_web() {
            return Err(not_writable());
        }
        if !(2..=64).contains(&id.len())
            || !id
                .bytes()
                .all(|b| b.is_ascii_alphanumeric() || b == b'-' || b == b'_')
        {
            return Err(message("No playlist open", &[]));
        }
        let language = short_tag(language);
        on_core(async move { web::playlist_items(&id, &language).await }).await
    }

    /// Adds [video] to the account's playlist [playlist], creating the
    /// playlist first when only [title] is given; the playlist it went to.
    pub async fn save_to_playlist(
        video: String,
        playlist: Option<String>,
        title: Option<String>,
    ) -> Result<RemotePlaylist, String> {
        on_core(async move {
            let actor = actor(true).await?;
            let target = match (playlist, title) {
                (Some(id), title) => RemotePlaylist {
                    id,
                    title: title.unwrap_or_default(),
                    count: 0.0,
                    thumbnail: String::new(),
                },
                (None, Some(title)) => create_playlist(&actor, &title).await?,
                (None, None) => return Err(message("Playlist name", &[])),
            };
            add_to_playlist(&actor, &target.id, &[video]).await?;
            Ok(target)
        })
        .await
    }

    /// Copies [videos] to a new private playlist named [title], in this
    /// order (`uploadPlaylist`); the playlist made.
    pub async fn upload_playlist(
        title: String,
        videos: Vec<String>,
    ) -> Result<RemotePlaylist, String> {
        on_core(async move {
            let actor = actor(true).await?;
            let target = create_playlist(&actor, &title).await?;
            add_to_playlist(&actor, &target.id, &videos).await?;
            Ok(target)
        })
        .await
    }

    /// Puts the account's playlist [playlist] on YouTube in the order of
    /// [videos], moving only the ones out of place; how many moved. Needs
    /// the browser sign-in.
    pub async fn push_playlist_order(playlist: String, videos: Vec<String>) -> Result<f64, String> {
        if !state().via_web() {
            return Err(message(
                "Changing the order on YouTube needs the browser (cookies) sign-in",
                &[],
            ));
        }
        on_core(async move {
            web::reorder_playlist(&playlist, &videos)
                .await
                .map(|moved| moved as f64)
        })
        .await
    }

    /// Subscribes to [channel] on YouTube, or unsubscribes when not [on].
    pub async fn subscribe(channel: String, on: bool) -> Result<(), String> {
        on_core(async move {
            match actor(true).await? {
                Actor::Web => web::subscribe(&channel, on).await,
                Actor::Google(token) => {
                    let api = Api { token: &token };
                    if on {
                        api.subscribe(&channel).await
                    } else {
                        api.unsubscribe(&channel).await
                    }
                    .map_err(api_error)
                }
            }
        })
        .await
    }

    /// A page of the account's watch history on YouTube, the first or the one
    /// [more] names, for the browser sign-in.
    pub async fn watch_history(
        more: Option<String>,
        language: String,
    ) -> Result<HistoryPage, String> {
        if !state().via_web() {
            return Err(not_writable());
        }
        let language = short_tag(language);
        let today = crate::learning::local_day();
        on_core(async move { web::history(more, today, &language).await }).await
    }

    // The bell.

    /// How many of the account's YouTube notifications are new. Never
    /// brings up the system's prompt to open the cookies: the page asks only
    /// once [AccountState::web_unlocked].
    pub async fn web_unseen(language: String) -> Result<f64, String> {
        let language = short_tag(language);
        on_core(async move {
            let answer = ask_bell(json!({"action": "unseen"}), &language, false).await?;
            answer
                .json
                .as_deref()
                .and_then(read_unseen)
                .map(f64::from)
                .ok_or_else(|| message("Couldn't load your notifications. Try again.", &[]))
        })
        .await
    }

    /// The first page of the bell's list, or the page [more] names. YouTube
    /// counts the notifications as seen once the first page is read.
    /// Notifications of a page whose ids are in [shown], or twice in it,
    /// are left out, and a later page with nothing new ends the list, so
    /// scrolling to its end never asks for the same page over and over.
    pub async fn web_notices(
        more: Option<String>,
        language: String,
        shown: Vec<String>,
    ) -> Result<NoticePage, String> {
        let language = short_tag(language);
        on_core(async move {
            let first = more.is_none();
            let ask = match more {
                Some(token) => json!({"action": "inbox", "more": token}),
                None => json!({"action": "inbox"}),
            };
            let answer = ask_bell(ask, &language, first).await?;
            match answer.json.as_deref() {
                Some(json) => Ok(unshown(read_page(json), &shown, first)),
                None => Err(message("Couldn't load your notifications. Try again.", &[])),
            }
        })
        .await
    }

    /// Tells YouTube the notification [record] names was opened, once.
    pub async fn notice_opened(record: String, language: String) -> Result<(), String> {
        {
            let mut opened = OPENED.lock().expect("lock poisoned by a panic");
            if opened.len() >= MAX_OPENED {
                opened.clear();
            }
            if !opened.insert(record.clone()) {
                return Ok(());
            }
        }
        let language = short_tag(language);
        on_core(async move {
            ask_bell(
                json!({"action": "read", "record": record}),
                &language,
                false,
            )
            .await
            .map(drop)
        })
        .await
    }

    /// Video [id] is at [position] of [duration] seconds; the video watched
    /// before it, when that is another one, which this ends.
    pub fn note_watching(id: String, position: f64, duration: f64) -> Option<Watching> {
        let mut watching = WATCHING.lock().expect("lock poisoned by a panic");
        let left = watching.take().filter(|w| w.id != id);
        *watching = Some(Watching {
            id,
            position,
            duration,
        });
        left
    }

    /// The video watched is left: what [Account::web_watched] reports.
    pub fn leave_watching() -> Option<Watching> {
        WATCHING.lock().expect("lock poisoned by a panic").take()
    }

    /// The rating after [pressed] on a video rated [previous]: taken back
    /// when it was rated so.
    pub fn next_rating(previous: String, pressed: String) -> String {
        if previous == pressed {
            "none".into()
        } else {
            pressed
        }
    }

    /// [count] of a video's [rating]s in short ("1.2K", "1.2万"), with the
    /// one given here since it was read: the account's was [loaded] then and
    /// is [now] (`ratingChange`).
    pub fn rated_count(
        count: f64,
        rating: String,
        loaded: String,
        now: String,
        language: String,
    ) -> String {
        let change = f64::from(now == rating) - f64::from(loaded == rating);
        crate::search::format_count(
            (count + change).max(0.0),
            &crate::youtube::short_tag(language),
        )
    }

    /// Whether the account's playlist [id] can be put in order from here:
    /// with the browser sign-in, and not Liked videos, whose order is the
    /// order of the likes (`canReorder`).
    pub fn can_reorder(id: String, web_signed_in: bool, likes: Option<String>) -> bool {
        web_signed_in && id != web::LIKED && Some(id) != likes
    }

    /// Whether [id] is the account's own playlist, read signed in, [own]
    /// being those listed.
    pub fn is_account_playlist(id: String, web_signed_in: bool, own: Vec<String>) -> bool {
        web_signed_in && (id == "WL" || id == web::LIKED || own.contains(&id))
    }

    /// Adds video [video], watched until second [position] of [length], to
    /// the account's YouTube history with the core's own request
    /// (`reportWatched`): from the start for the first three minutes, else
    /// from where it was left; a stay under five seconds is not reported.
    /// Needs the browser sign-in and never brings up the system's prompt;
    /// rejects with why it could not.
    pub async fn web_watched(
        video: String,
        position: f64,
        length: f64,
        language: String,
    ) -> Result<(), String> {
        if !state().via_web() {
            return Err("signed out".to_owned());
        }
        if !crate::search::is_video_id(&video) {
            return Err("not a video".to_owned());
        }
        let Some((from, to)) = session::watched_span(position) else {
            return Ok(());
        };
        let length = if length.is_finite() {
            length.max(0.0)
        } else {
            0.0
        };
        let request = session::watched_request(&video, from, to, length, &short_tag(language));
        on_core(async move { session::watched(&request).await }).await
    }

    // The live chat's box.

    /// Whether the account can write in the live chat of [video], and why not.
    pub async fn chat_box(video: String, language: String) -> ChatBox {
        // Why it is closed comes in the interface's language.
        let hl = session::youtube_hl(&language);
        let closed = |text: &str| ChatBox {
            params: None,
            closed: Some(message(text, &[])),
            emojis: Vec::new(),
        };
        if !state().via_web() {
            return closed("Sign in with your browser (cookies) to write in the chat");
        }
        let opened = on_core(async move {
            let Ok(watch) = session::post("next", json!({"videoId": video}), &hl, false).await
            else {
                return Ok(closed(
                    "Sign in with your browser (cookies) to write in the chat",
                ));
            };
            let Some(continuation) = Some(watch)
                .filter(|w| w.status == 200)
                .and_then(|w| live_chat::composer(&w.json()).continuation)
            else {
                return Ok(closed("This live chat can't be written in"));
            };
            let chat = match session::post(
                "live_chat/get_live_chat",
                json!({"continuation": continuation}),
                &hl,
                false,
            )
            .await
            {
                Ok(chat) if chat.status == 200 => chat,
                _ => return Ok(closed("Couldn't open the chat box")),
            };
            let composer = live_chat::composer(&chat.json());
            Ok(match composer.params {
                Some(params) => {
                    *CHAT_EMOJIS.lock().expect("lock poisoned by a panic") = composer
                        .emojis
                        .iter()
                        .filter(|e| !e.locked)
                        .map(|e| (e.shortcut.clone(), e.id.clone()))
                        .collect();
                    ChatBox {
                        params: Some(params),
                        closed: None,
                        emojis: composer
                            .emojis
                            .into_iter()
                            .map(|e| ChatEmoji {
                                shortcut: e.shortcut,
                                url: e.url,
                                locked: e.locked,
                            })
                            .collect(),
                    }
                }
                None => composer.restricted.map_or_else(
                    || closed("This account can't write in this live chat"),
                    |why| ChatBox {
                        params: None,
                        closed: Some(why),
                        emojis: Vec::new(),
                    },
                ),
            })
        })
        .await;
        opened.unwrap_or_else(|_| closed("Couldn't open the chat box"))
    }

    /// Sends [text] through a chat box's [params]; rejects with a sentence
    /// when YouTube does not take it.
    pub async fn chat_send(params: String, text: String) -> Result<(), String> {
        let emojis: Map<String, Value> = CHAT_EMOJIS
            .lock()
            .expect("lock poisoned by a panic")
            .iter()
            .map(|(shortcut, id)| (shortcut.clone(), Value::String(id.clone())))
            .collect();
        let request = json!({
            "params": params,
            "text": text,
            "clientMessageId": client_message_id(),
            "emojis": emojis,
        })
        .to_string();
        // SAFETY: the pointer and length are those of `request`.
        let body = session::taken(unsafe {
            live_chat::lumtub_live_chat_send_body(request.as_ptr(), request.len())
        });
        if body.is_null() {
            return Ok(());
        }
        on_core(async move {
            match session::post("live_chat/send_message", body, "en", true).await {
                Ok(answer) if answer.status == 200 => Ok(()),
                Ok(answer) => {
                    crate::app_warn!("YouTube answered {} to a live chat message", answer.status);
                    Err(message(
                        "YouTube didn't accept the message ({0})",
                        &[&answer.status.to_string()],
                    ))
                }
                Err(_) => Err(message(
                    "Sign in with your browser (cookies) to write in the chat",
                    &[],
                )),
            }
        })
        .await
    }

    /// Whether a video taken for a bot is asked once more with the browser
    /// sign-in ("Ask again with my account when blocked").
    pub fn set_sign_in_when_blocked(on: bool) {
        SIGN_IN_WHEN_BLOCKED.store(on, Ordering::Relaxed);
    }
}

/// Runs a cookie sign-in [make]s, telling the state each step.
fn web_start(
    make: impl FnOnce(
        Box<dyn FnMut(Event) + Send>,
    ) -> std::pin::Pin<Box<dyn std::future::Future<Output = ()> + Send>>,
) {
    {
        let mut s = state();
        if s.waiting {
            return;
        }
        s.waiting = true;
        s.reading = false;
        s.browser.clear();
        s.web_error = None;
    }
    let run = make(Box::new(web_step));
    http::runtime().spawn(async move {
        // A task of its own, so that one that breaks does not leave the page
        // waiting for a sign-in nobody can finish or close.
        if let Err(broke) = http::runtime().spawn(run).await {
            crate::app_warn!("The cookie sign-in broke: {broke}");
            web_step(Event::Failed("did not start".to_owned()));
        }
        let mut s = state();
        s.waiting = false;
        s.reading = false;
        s.browser.clear();
        s.web = session::status();
    });
}

/// Keeps [tokens] with the account's name; the page syncs it.
async fn finish_google(tokens: Tokens) -> Result<(), String> {
    let Some(refresh) = tokens.refresh.clone() else {
        return Err(message(
            "Google didn't return long-term credentials. Please try again.",
            &[],
        ));
    };
    let access = tokens.access.clone();
    let scope = tokens
        .scope
        .clone()
        .unwrap_or_else(|| auth::SCOPE.to_owned());
    let me = Api { token: &access }.me().await.map_err(api_error)?;
    {
        let mut s = state();
        s.google.tokens = Some(tokens);
        s.google.refresh = Some(refresh);
        s.google.scope = Some(scope);
        s.google.name = Some(if me.name.is_empty() {
            message("YouTube account", &[])
        } else {
            me.name
        });
        s.google.avatar = me.avatar;
        s.google.likes = me.likes;
        s.sync_wanted = true;
    }
    save_credentials();
    Ok(())
}

/// Reads the account for [Account::sync].
async fn sync_account(now: String, language: &str) -> Result<SyncResult, String> {
    let actor = actor(false).await?;
    let channels = actor.subscriptions().await?;
    let mut likes = state().google.likes.clone();
    match &actor {
        Actor::Web => likes = Some(web::LIKED.to_owned()),
        Actor::Google(token) => {
            // Sign-ins from before the picture was kept learn it at their next sync.
            if likes.is_none() || state().google.avatar.is_none() {
                let me = Api { token }.me().await.map_err(api_error)?;
                let mut s = state();
                likes = likes.or(me.likes);
                s.google.name = Some(me.name);
                s.google.avatar = me.avatar;
            }
        }
    }
    // A playlist page YouTube refuses leaves the subscriptions and Liked
    // videos synced all the same.
    let remote = match actor.playlists().await {
        Ok(list) => Some(list),
        Err(e) => {
            crate::app_warn!("YouTube sync: could not read the playlists: {}", plain(&e));
            None
        }
    };
    let mut playlists = Vec::new();
    if let Some(id) = &likes {
        playlists.push(RemoteList {
            id: id.clone(),
            title: String::new(),
            items: actor.playlist_items(id, language).await?,
        });
    }
    for list in remote.iter().flatten() {
        let items = if list.count == 0.0 {
            Vec::new()
        } else {
            actor.playlist_items(&list.id, language).await?
        };
        playlists.push(RemoteList {
            id: list.id.clone(),
            title: list.title.clone(),
            items,
        });
    }
    {
        let mut s = state();
        s.google.likes = likes.clone();
        s.google.last_sync = Some(now);
    }
    if matches!(actor, Actor::Google(_)) {
        save_credentials();
    }
    crate::app_info!(
        "YouTube sync done: {} subscriptions, {} playlists",
        channels.len(),
        playlists.len()
    );
    Ok(SyncResult {
        ran: true,
        channels,
        playlists,
        likes,
        unlisted: remote.is_none(),
        left: Vec::new(),
    })
}

/// Those of `replacing` not among `channels`.
fn left(mut replacing: Vec<String>, channels: &[ChannelSummary]) -> Vec<String> {
    let kept: HashSet<&str> = channels.iter().map(|c| c.id.as_str()).collect();
    replacing.retain(|id| !kept.contains(id.as_str()));
    replacing
}

#[cfg(test)]
mod tests {
    use super::*;

    #[tokio::test]
    async fn a_sign_in_is_sealed_again_off_the_runtime_and_its_report_goes() {
        let here = std::thread::current().id();
        let tries = Arc::new(AtomicU64::new(0));
        let counted = Arc::clone(&tries);
        let seal = move || {
            assert_ne!(std::thread::current().id(), here);
            Some(counted.fetch_add(1, Ordering::Relaxed) == 1)
        };
        assert!(seal_again([Duration::ZERO; 4], seal).await);
        assert_eq!(tries.load(Ordering::Relaxed), 2);

        let mut error = Some(message(NOT_SAVED, &["locked"]));
        clear_not_saved(&mut error);
        assert_eq!(error, None);
        let mut other = Some("another".to_owned());
        clear_not_saved(&mut other);
        assert_eq!(other.as_deref(), Some("another"));
    }

    #[test]
    fn answers_are_reused_until_they_expire_and_three_at_most() {
        let dated = json!({"formats": [{"url": "https://x.example/v?a=1&expire=2000"}]});
        assert_eq!(usable_until(&dated, 100), 2000 - EXPIRY_MARGIN);
        assert_eq!(usable_until(&json!({}), 100), 100 + UNDATED);
        let mut kept = Answers::default();
        kept.keep("a", None, &dated, 100);
        assert!(kept.get("a", None, 100).is_some());
        assert!(kept.get("a", Some("socks5://p"), 100).is_none());
        assert!(kept.get("a", None, 1900).is_none());
        for id in ["a", "b", "c", "d"] {
            kept.keep(id, None, &json!({}), 100);
        }
        assert!(kept.get("a", None, 100).is_none());
        assert!(kept.get("d", None, 100).is_some());
        let huge = Value::String("x".repeat(ANSWERS_MOST));
        kept.keep("e", None, &huge, 100);
        assert!(kept.get("e", None, 100).is_none());
    }

    #[test]
    fn the_page_waits_for_the_name_and_the_kept_sign_in() {
        let mut s = State::default();
        assert!(!s.snapshot().busy);
        s.web_asking = 1;
        assert!(s.snapshot().busy);
        s.web_asking = 0;
        s.google_loading = true;
        assert!(s.snapshot().busy);
    }

    #[test]
    fn a_count_moves_with_the_rating_given_here() {
        let count = |likes: f64, loaded: &str, now: &str| {
            Account::rated_count(likes, "like".into(), loaded.into(), now.into(), "en".into())
        };
        assert_eq!(count(3.0, "none", "none"), "3");
        assert_eq!(count(3.0, "none", "like"), "4");
        assert_eq!(count(3.0, "like", "dislike"), "2");
        assert_eq!(count(3.0, "like", "like"), "3");
        assert_eq!(count(0.0, "like", "none"), "0");
        assert_eq!(count(1234.0, "none", "like"), "1.2K");
    }

    #[test]
    fn pages_add_only_what_is_new() {
        let notice = |id: &str| Notice {
            id: id.into(),
            ..Notice::default()
        };
        let page = |ids: &[&str]| NoticePage {
            notices: ids.iter().map(|id| notice(id)).collect(),
            more: Some("m".into()),
        };
        let first = unshown(page(&["a", "a", "", ""]), &["a".into()], true);
        assert_eq!(first.notices.len(), 3);
        let next = unshown(page(&["a", "b"]), &["a".into()], false);
        assert_eq!((next.notices.len(), next.more.is_some()), (1, true));
        assert_eq!(unshown(page(&["a"]), &["a".into()], false).more, None);
    }

    #[test]
    fn a_replaced_channel_loses_what_the_new_one_lacks() {
        let new = [ChannelSummary {
            id: "a".into(),
            ..ChannelSummary::default()
        }];
        assert_eq!(left(vec!["a".into(), "b".into()], &new), ["b"]);
    }

    #[test]
    fn watching_ends_when_another_video_starts() {
        assert_eq!(Account::note_watching("a".into(), 1.0, 9.0), None);
        assert_eq!(Account::note_watching("a".into(), 2.0, 9.0), None);
        let left = Account::note_watching("b".into(), 0.0, 9.0).unwrap();
        assert_eq!((left.id.as_str(), left.position), ("a", 2.0));
        assert_eq!(Account::leave_watching().unwrap().id, "b");
        assert_eq!(Account::leave_watching(), None);
        assert_eq!(Account::next_rating("like".into(), "like".into()), "none");
        assert!(!Account::can_reorder("LL".into(), true, None));
        assert!(Account::can_reorder("x".into(), true, Some("y".into())));
    }

    #[test]
    fn the_google_sign_in_is_kept_as_the_flutter_app_keeps_it() {
        let google = Google {
            refresh: Some("r".into()),
            name: Some("Ann".into()),
            avatar: Some("https://a".into()),
            scope: Some("s".into()),
            likes: Some("LL1".into()),
            last_sync: Some("2026-12-16T10:00:00.000Z".into()),
            ..Google::default()
        };
        let json = credentials_json(&google);
        assert_eq!(json["refresh_token"], "r");
        assert_eq!(json["last_sync"], "2026-12-16T10:00:00.000Z");
        let back = read_credentials(json.as_object().expect("an object")).expect("signed in");
        assert_eq!(
            (
                back.refresh.as_deref(),
                back.name.as_deref(),
                back.likes.as_deref()
            ),
            (Some("r"), Some("Ann"), Some("LL1"))
        );
        let bare = credentials_json(&Google {
            refresh: Some("r".into()),
            ..Google::default()
        });
        assert!(bare.get("avatar").is_none() && bare["name"].is_null());
        assert!(read_credentials(&Map::new()).is_none());
        assert!(
            read_credentials(json!({"refresh_token": ""}).as_object().expect("an object"))
                .is_none()
        );
    }

    #[test]
    fn the_browser_sign_in_acts_first_and_gives_its_name() {
        let mut s = State {
            google: Google {
                refresh: Some("r".into()),
                name: Some("Google".into()),
                scope: Some(auth::SCOPE.into()),
                ..Google::default()
            },
            ..State::default()
        };
        assert_eq!(s.snapshot().name.as_deref(), Some("Google"));
        assert!(s.snapshot().can_act && s.snapshot().google_state == "signedIn");
        s.web.signed_in = true;
        s.web_name = Some("Web".into());
        assert_eq!(s.snapshot().name.as_deref(), Some("Web"));
        s.google.scope = Some("readonly".into());
        assert!(s.snapshot().can_act && !s.snapshot().can_write);
        s.web.signed_in = false;
        assert!(!s.snapshot().can_act && s.snapshot().active);
        s.google.signing_in = true;
        assert_eq!(s.snapshot().google_state, "signingIn");
    }

    #[test]
    fn the_client_in_use_is_the_users_own_before_the_built_in_one() {
        let mut s = State::default();
        assert_eq!(
            s.snapshot().client,
            if auth::built_in().is_some() {
                "built-in"
            } else {
                ""
            }
        );
        s.google.custom = Some(Client {
            id: "1.apps.googleusercontent.com".into(),
            secret: "x".into(),
        });
        let shown = s.snapshot();
        assert_eq!(
            (shown.client.as_str(), shown.custom_secret.as_str()),
            ("own", "x")
        );
    }

    #[test]
    fn signed_in_requests_past_a_bot_check_are_twenty_an_hour() {
        let start = Instant::now();
        let mut blocked = Blocked::default();
        assert!(!blocked.recently_blocked(start));
        blocked.note_blocked(start);
        assert!(blocked.recently_blocked(start + Duration::from_secs(29 * 60)));
        assert!(!blocked.recently_blocked(start + Duration::from_secs(31 * 60)));
        blocked.note_answered();
        assert!(!blocked.recently_blocked(start));
        assert!((0..BLOCKED_PER_HOUR).all(|_| blocked.take(start)));
        assert!(!blocked.take(start));
        assert!(blocked.take(start + Duration::from_secs(3601)));
    }

    #[test]
    fn a_cookie_sign_in_failure_is_a_sentence() {
        assert!(web_failure("no browser").starts_with("No Edge, Chrome"));
        assert!(web_failure("closed before signing in").starts_with("The browser window was"));
        assert_eq!(web_failure("odd"), "Cookie sign-in failed ({0})\u{1f}odd");
    }

    #[test]
    fn a_message_id_is_sixteen_base_36_characters() {
        let id = client_message_id();
        assert_eq!(id.len(), 16);
        assert!(
            id.bytes()
                .all(|b| b.is_ascii_digit() || b.is_ascii_lowercase())
        );
    }

    #[test]
    fn a_page_of_the_bell_keeps_the_notices_with_a_message() {
        let page = read_page(
            r#"{"notices": [
                {"id": "1", "message": "A uploaded: T", "sent": "2 hours ago",
                 "avatar": "https://a", "picture": "https://p", "read": true,
                 "link": "https://www.youtube.com/watch?v=dQw4w9WgXcQ", "record": "CAEQ"},
                {"id": "2", "message": ""},
                {"id": "3"},
                {"message": "No id"}
            ], "more": "next%3D"}"#,
        );
        assert_eq!(page.notices.len(), 2);
        assert_eq!(page.notices[0].id, "1");
        assert!(page.notices[0].read);
        assert_eq!(page.notices[0].record.as_deref(), Some("CAEQ"));
        assert_eq!(page.notices[1].id, "");
        assert!(!page.notices[1].read);
        assert_eq!(page.more.as_deref(), Some("next%3D"));
        assert_eq!(read_page("not json"), NoticePage::default());
    }

    #[test]
    fn the_count_of_new_notifications_is_read() {
        assert_eq!(read_unseen(r#"{"unseen": 3}"#), Some(3));
        assert_eq!(read_unseen(r#"{"unseen": "3"}"#), None);
        assert_eq!(read_unseen("{}"), None);
    }

    #[test]
    fn a_limited_bell_says_so() {
        let limited = Bell {
            status: 429,
            json: None,
        };
        assert!(bell_failure(&limited).starts_with("Too many requests"));
        let other = Bell {
            status: 500,
            json: None,
        };
        assert!(bell_failure(&other).starts_with("Couldn't load your notifications"));
    }

    #[test]
    fn a_bot_check_is_told_from_other_failures() {
        assert!(refused(
            "ERROR: [youtube] x: Sign in to confirm you\u{2019}re not a bot"
        ));
        assert!(!refused("ERROR: Video unavailable"));
    }

    #[test]
    fn a_members_mark_is_kept_and_capped() {
        note_members("member00001");
        assert!(members_only("member00001"));
        for i in 0..MEMBERS_KEPT {
            note_members(&format!("m{i:010}"));
        }
        assert!(!members_only("member00001"));
    }

    #[test]
    fn a_download_without_the_sign_in_asks_once_and_remembers_a_refusal() {
        use std::sync::atomic::AtomicUsize;
        SIGN_IN_WHEN_BLOCKED.store(false, Ordering::Relaxed);
        let calls = AtomicUsize::new(0);
        let refusal = "Sign in to confirm you're not a bot";
        let result = http::runtime().block_on(download("dQw4w9WgXcQ", |cookies| {
            assert!(cookies.is_none());
            calls.fetch_add(1, Ordering::Relaxed);
            async { Err::<String, String>(refusal.to_owned()) }
        }));
        assert_eq!(result, Err(refusal.to_owned()));
        assert_eq!(calls.load(Ordering::Relaxed), 1);
        assert!(blocks().recently_blocked(Instant::now()));
        let done =
            http::runtime().block_on(download("dQw4w9WgXcQ", |_| async { Ok("file".to_owned()) }));
        assert_eq!(done, Ok("file".to_owned()));
        assert!(!blocks().recently_blocked(Instant::now()));
    }

    #[test]
    fn a_stopped_download_is_not_taken_for_a_refusal() {
        SIGN_IN_WHEN_BLOCKED.store(false, Ordering::Relaxed);
        let result = http::runtime().block_on(download("dQw4w9WgXcQ", |_| async {
            Err::<String, String>(String::new())
        }));
        assert_eq!(result, Err(String::new()));
        assert!(!blocks().recently_blocked(Instant::now()));
    }
}
