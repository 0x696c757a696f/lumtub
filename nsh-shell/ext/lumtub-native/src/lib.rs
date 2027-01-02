//! Lumtub's Rust for the NSH shell, an nshm of the app's own (`nsh.json`
//! `"dependencies"`): YouTube search and stream resolving on the Rust core
//! (`lumtub_core`), the skins as themes, and the libmpv player as a native
//! component. `App.tsx` imports it as `lumtub-native`.
//!
//! The code follows Google's Rust style guide, with the lints the core has
//! (docs/RUST-STYLE.md).

#![warn(
    clippy::undocumented_unsafe_blocks,
    clippy::unwrap_used,
    clippy::needless_for_each,
    clippy::redundant_clone
)]

mod accent;
mod account;
mod account_web;
mod ahead;
mod ai_filter;
#[cfg(target_os = "android")]
mod android_java;
#[cfg(target_os = "android")]
mod android_media;
#[cfg(target_os = "android")]
mod android_output;
#[cfg(target_os = "android")]
mod android_phone;
#[cfg(target_os = "android")]
mod android_picture;
#[cfg(target_os = "android")]
mod android_python;
mod app_icon;
mod app_log;
mod appearance;
#[cfg(any(target_os = "ios", target_os = "macos"))]
mod apple_botguard;
#[cfg(any(target_os = "ios", target_os = "macos"))]
mod apple_media;
mod audio_output;
mod backup_zip;
mod bell;
mod bench;
mod block_lists;
mod cast;
mod cast_airplay;
mod cast_chromecast;
mod cast_dlna;
mod cast_mdns;
mod cast_media;
mod cast_net;
mod cast_speakers;
mod cast_subtitles;
mod channel;
mod channel_order;
mod chat;
mod church;
mod comments;
mod components;
mod cooldowns;
#[cfg(windows)]
mod crash_dump;
mod danmaku;
mod danmaku_pictures;
mod details;
mod diagnostics;
mod displays;
mod download_choice;
mod download_extras;
mod downloads;
mod emoji_pictures;
mod engine_options;
mod explore;
mod explore_kept;
mod explore_listening;
mod explore_words;
mod explore_zones;
mod extras;
mod failures;
mod faith;
mod filters;
mod flutter_import;
mod font_packs;
mod fonts;
mod formats;
mod glass;
mod google_api;
mod google_auth;
mod gpu;
mod groups;
mod held_key;
mod home;
mod home_feed;
// On Linux its tests alone use it.
#[cfg(any(target_os = "ios", all(test, target_os = "linux")))]
#[cfg_attr(target_os = "linux", allow(dead_code))]
mod ios_python;
#[cfg(target_os = "ios")]
mod ios_sign_in_sheet;
#[cfg(target_os = "ios")]
mod ios_web_sign_in;
mod ip_family;
mod kwin_keep_above;
mod languages;
mod learning;
mod learning_anki_card;
mod learning_buy;
mod learning_card;
mod learning_entries;
mod learning_export;
mod learning_home;
mod learning_import;
mod learning_japanese;
mod learning_level;
mod learning_level_language;
mod learning_level_listing;
mod learning_level_videos;
mod learning_license;
mod learning_media;
mod learning_picks;
mod learning_review;
mod learning_shadow;
mod learning_store;
mod learning_study;
mod learning_sync;
mod learning_test;
mod learning_text;
mod learning_video;
mod learning_voice;
#[cfg(windows)]
mod libmpv_copies;
mod licenses;
mod link;
mod linked_text;
#[cfg(target_os = "linux")]
mod linux_hdr;
mod list_lookups;
mod list_order;
mod local_files;
mod local_video;
mod looks;
#[cfg(any(windows, target_os = "linux"))]
mod media_art;
#[cfg(any(windows, target_os = "linux"))]
mod memory_pressure;
#[cfg(any(windows, target_os = "linux", target_os = "macos"))]
mod memory_trim;
mod mini_player;
#[cfg(target_os = "linux")]
mod mpris;
#[cfg(any(
    windows,
    target_os = "linux",
    target_os = "android",
    target_os = "ios",
    target_os = "macos"
))]
mod mpv;
mod network;
mod notes;
#[cfg(any(windows, target_os = "linux", target_os = "macos"))]
mod output_watch;
mod packs;
mod parking;
mod phone;
mod picture_health;
#[cfg(target_os = "ios")]
mod pip_compose;
mod playback;
mod playback_test;
#[cfg(any(
    windows,
    target_os = "linux",
    target_os = "android",
    target_os = "ios",
    target_os = "macos"
))]
mod player;
#[cfg(target_os = "android")]
mod player_android;
#[cfg(target_os = "ios")]
mod player_ios;
#[cfg(target_os = "linux")]
mod player_linux;
#[cfg(target_os = "macos")]
mod player_macos;
#[cfg(windows)]
mod player_windows;
mod playlists;
mod po_token;
mod portrait;
mod ports;
mod power;
mod preferences;
mod proxy;
mod published;
mod queue;
#[cfg(windows)]
mod quit_guard;
mod reconnect;
mod recording;
mod relay;
mod reminder;
#[cfg(any(
    windows,
    target_os = "linux",
    target_os = "android",
    target_os = "ios",
    target_os = "macos"
))]
mod rendering;
mod review_text;
mod schedule;
mod screen_awake;
mod screen_hdr;
mod screen_light;
mod screenshots;
mod scrobble;
mod search;
mod search_history;
mod settings_rules;
mod shortcuts;
mod silence;
mod skin_check;
mod skin_paint;
mod skin_parts;
mod skin_player;
mod skin_scene;
mod skin_theme;
mod skins;
#[cfg(windows)]
mod smtc;
mod sound_notice;
mod speech;
mod speech_service;
mod stats;
mod storyboard;
mod stream;
mod stream_relay;
mod sub_style;
#[cfg(any(target_os = "ios", target_os = "macos", test))]
mod subtitle_canvas;
#[cfg(any(
    windows,
    target_os = "linux",
    target_os = "android",
    target_os = "ios",
    target_os = "macos"
))]
mod subtitle_files;
mod subtitle_hold;
mod subtitle_list;
mod subtitles;
mod suggest;
mod summary;
mod sun;
mod sun_zones;
mod system_access;
mod system_fonts;
mod title_batches;
mod titles;
mod translate;
mod translate_ai;
mod translate_config;
mod translate_lang;
mod translate_others;
mod translate_services;
mod translate_store;
mod tuning;
mod tv;
mod updater;
mod upscale;
mod video_facts;
mod video_window;
mod visitor;
mod volume_balance;
mod wander;
mod wander_pages;
mod warm;
mod watch_progress;
mod watch_time;
#[cfg(target_os = "linux")]
mod wayland_screen;
mod web_session;
mod windows_video;
mod x11_mode;
mod youtube;
mod ytdlp;
mod zip;

/// DLLs load only from Lumtub's own folder, System32 and folders added with
/// AddDllDirectory, never from the current folder or PATH, where a planted
/// DLL of the same name would run inside Lumtub; images from network shares
/// or with a low integrity label are refused. Run before `main`.
#[cfg(windows)]
mod harden {
    #[link(name = "kernel32")]
    unsafe extern "system" {
        fn SetDefaultDllDirectories(flags: u32) -> i32;
        fn SetDllDirectoryW(path: *const u16) -> i32;
        fn SetProcessMitigationPolicy(policy: i32, buffer: *const u32, length: usize) -> i32;
    }

    /// The application folder, user folders and System32.
    const SEARCH: u32 = 0x200 | 0x400 | 0x800;
    /// `ProcessImageLoadPolicy`, with NoRemoteImages and
    /// NoLowMandatoryLabelImages.
    const IMAGE_LOAD: i32 = 10;
    const NO_REMOTE_NO_LOW: u32 = 0b11;

    extern "C" fn process() {
        let empty = [0u16];
        // SAFETY: kernel32 calls with constants and pointers to locals that
        // outlive them; a failure leaves the default in place.
        unsafe {
            SetDefaultDllDirectories(SEARCH);
            SetDllDirectoryW(empty.as_ptr());
            SetProcessMitigationPolicy(IMAGE_LOAD, &NO_REMOTE_NO_LOW, size_of::<u32>());
        }
    }

    // SAFETY: the section holds pointers the C runtime calls before `main`;
    // `process` needs nothing of Rust's runtime.
    #[used]
    #[unsafe(link_section = ".CRT$XCU")]
    static BEFORE_MAIN: extern "C" fn() = process;
}

use nsh_core::prelude::*;

/// The Python that runs yt-dlp on a phone, where no other program may be
/// started (Android) or none at all (iOS).
#[cfg(target_os = "android")]
use android_python as phone_python;
#[cfg(target_os = "ios")]
use ios_python as phone_python;

pub use crate::accent::Accent;
pub use crate::account::{
    Account, AccountState, ChatBox, HistoryPage, RemoteList, SyncResult, Watching, WebChannel,
};
pub use crate::ahead::Prefetch;
pub use crate::ai_filter::AiFilter;
pub use crate::app_icon::AppIcon;
pub use crate::app_log::Logs;
pub use crate::appearance::Appearance;
pub use crate::audio_output::AudioOutput;
pub use crate::backup_zip::{BackupImported, BackupWrite, BackupZip};
pub use crate::bell::{BellCount, BellStep, NoticeBell};
pub use crate::bench::Bench;
pub use crate::block_lists::{BlockEntry, BlockGroup, BlockListVersion, BlockLists};
pub use crate::cast::{
    Cast, CastDevice, CastFound, CastSession, CastSpeaker, CastStarted, CastVolumes,
};
pub use crate::channel::{ChannelPage, ChannelSummary};
pub use crate::chat::{Chat, ChatLine, ChatUpdate, Pinned};
pub use crate::church::Church;
pub use crate::comments::{
    CommentPage, CommentRating, CommentRatings, CommentRow, CommentSearch, PollChoice,
    RatedComment, VotedPoll,
};
pub use crate::components::{ComponentStatus, Components};
pub use crate::details::WatchDetails;
pub use crate::diagnostics::{Diagnostics, NetworkCheck};
pub use crate::download_choice::{
    ContainerChoice, DownloadChoices, DownloadDefaults, DownloadFormats, HeightChoice,
};
pub use crate::downloads::{DownloadItem, DownloadList, Downloads, FinishedDownload};
pub use crate::emoji_pictures::ChatPart;
pub use crate::explore::{
    Explore, ExploreKept, ExplorePage, ExploreRegion, QualityChoice, WordChoice,
};
pub use crate::explore_zones::{ExploreSub, ExploreZone, ExploreZones, ZoneLimits};
pub use crate::extras::{Extras, SkipSegment};
pub use crate::failures::{Failures, PlaybackFailure};
pub use crate::filters::{BlockedChannel, FilterPrefs, Filters, TypedBlock};
pub use crate::flutter_import::FlutterImport;
pub use crate::font_packs::FontPacks;
pub use crate::formats::Formats;
pub use crate::glass::{Glass, GlassState};
pub use crate::google_api::RemotePlaylist;
pub use crate::gpu::GraphicsCard;
pub use crate::groups::{Group, Groups};
pub use crate::held_key::RightArrow;
pub use crate::home_feed::{FeedStep, HomeFeed, SavedFeed};
pub use crate::kwin_keep_above::KeepAbove;
pub use crate::languages::{LanguageName, Languages};
pub use crate::learning::{DeviceRow, Learning, LearningState, LevelChoice, PackRow};
pub use crate::learning_buy::{Claimed, LearningBuy, Offer};
pub use crate::learning_card::{CardEntry, WordCard, WordCards, WordView};
pub use crate::learning_export::LearningExport;
pub use crate::learning_home::{Interval, LearningHome};
pub use crate::learning_import::{Imported, KnownImport};
pub use crate::learning_level_videos::{
    LevelCheck, LevelFound, LevelVideo, LevelVideos, LevelView,
};
pub use crate::learning_media::WordMedia;
pub use crate::learning_picks::LevelPicks;
pub use crate::learning_review::{
    BookCard, BookOverview, DeckRow, ReviewToday, Reviews, SourceRow,
};
pub use crate::learning_shadow::{Exported, Shadow, ShadowShape};
pub use crate::learning_study::{LineSpan, Study, StudyIdle, StudyMove, StudyView};
pub use crate::learning_sync::{LearningSync, SyncView};
pub use crate::learning_test::{LevelTest, TestView};
pub use crate::learning_video::{
    LearningLog, LogEntry, OftenWord, StudyResume, VideoDetail, VideoWords, VideoWordsView,
};
pub use crate::learning_voice::Said;
pub use crate::licenses::Licenses;
pub use crate::linked_text::{LinkedSpans, TextSpan};
pub use crate::list_order::{ListOrder, PlaylistLength};
pub use crate::local_files::{CacheCleared, LocalFiles};
pub use crate::looks::Looks;
pub use crate::mini_player::{MiniBox, MiniPlayer};
pub use crate::network::Network;
pub use crate::notes::{Notes, VideoNote};
pub use crate::packs::{PackInfo, PackList, Packs};
pub use crate::phone::{Phone, SharedText};
pub use crate::picture_health::PictureHealth;
pub use crate::playback::Playback;
pub use crate::playback_test::{PlaybackSample, PlaybackStart, PlaybackStep};
pub use crate::playlists::{NewList, Playlist, Playlists};
pub use crate::power::Power;
pub use crate::preferences::Preferences;
pub use crate::published::Published;
pub use crate::queue::{Enqueued, Queue};
pub use crate::relay::{RelayList, RelayServer, Relays};
pub use crate::reminder::Reminder;
pub use crate::review_text::{Lit, ReviewText, WordClass};
pub use crate::schedule::{Countdown, Schedule};
pub use crate::screenshots::Screenshots;
pub use crate::scrobble::{Scrobble, ScrobbleStatus};
pub use crate::search::{SearchPage, VideoSummary};
pub use crate::search_history::{SearchOption, Searches};
pub use crate::shortcuts::Shortcuts;
pub use crate::skin_parts::{SkinLogo, SkinPicture, SurfaceEdges};
pub use crate::skins::{SkinName, SkinProblem, Skins};
pub use crate::speech::Speech;
pub use crate::storyboard::{Sheet, Storyboard, Storyboards, Tile};
pub use crate::stream::{Playable, Quality, Subtitle};
pub use crate::sub_style::SubtitleStyle;
pub use crate::subtitle_list::SubtitleList;
pub use crate::subtitles::{SubtitleChoice, Subtitles};
pub use crate::summary::{Overview, OverviewChapter, OverviewQuote, Summary};
pub use crate::sun::{Sun, SunToday};
pub use crate::system_access::{SystemAccess, SystemSettings};
pub use crate::system_fonts::SystemFonts;
pub use crate::titles::Titles;
pub use crate::translate::{
    PresetRow, ServiceRow, SpeechPresetRow, Translate, TranslationLanguageRow,
};
pub use crate::tuning::PlayerTuning;
pub use crate::tv::{Tv, TvBox, TvStop};
pub use crate::updater::{UpdateStatus, Updater};
pub use crate::upscale::Upscale;
pub use crate::video_facts::VideoFacts;
pub use crate::video_window::{ScreenBox, VideoWindow};
pub use crate::wander::{
    Wander, WanderPick, WanderReference, WanderSource, WanderStart, WanderView,
};
pub use crate::wander_pages::{
    WanderAdded, WanderBuiltIn, WanderCard, WanderCollections, WanderGroup, WanderPool,
    WanderPreview, WanderRefreshed, WanderRelated, WanderRule, WanderShare,
};
pub use crate::warm::WarmLight;
pub use crate::watch_progress::{Position, Stopped, WatchProgress};
pub use crate::watch_time::{ChannelWatched, DayWatched, WatchStats, WatchTime};
pub use crate::x11_mode::X11Mode;
pub use crate::youtube::YouTube;

/// What the nshm exports to TSX, imported from `lumtub-native`.
#[native_module("lumtub-native")]
fn native(registry: &mut Registry) {
    registry
        .module::<YouTube>()
        .module::<HomeFeed>()
        .module::<Explore>()
        .module::<ExploreZones>()
        .module::<Searches>()
        .module::<Skins>()
        .module::<Glass>()
        .module::<Languages>()
        .module::<Network>()
        .module::<Relays>()
        .module::<Reminder>()
        .module::<Diagnostics>()
        .module::<Logs>()
        .module::<Downloads>()
        .module::<DownloadFormats>()
        .module::<Playback>()
        .module::<Filters>()
        .module::<BlockLists>()
        .module::<AiFilter>()
        .module::<LocalFiles>()
        .module::<Power>()
        .module::<Prefetch>()
        .module::<Preferences>()
        .module::<Looks>()
        .module::<AppIcon>()
        .module::<Appearance>()
        .module::<Components>()
        .module::<Published>()
        .module::<Packs>()
        .module::<FontPacks>()
        .module::<Updater>()
        .module::<Chat>()
        .module::<Account>()
        .module::<Cast>()
        .module::<Translate>()
        .module::<Titles>()
        .module::<Church>()
        .module::<Formats>()
        .module::<GraphicsCard>()
        .module::<Extras>()
        .module::<Failures>()
        .module::<Wander>()
        .module::<Subtitles>()
        .module::<Storyboards>()
        .module::<SubtitleStyle>()
        .module::<SystemFonts>()
        .module::<PlayerTuning>()
        .module::<AudioOutput>()
        .module::<BackupZip>()
        .module::<WarmLight>()
        .module::<Schedule>()
        .module::<Sun>()
        .module::<WatchTime>()
        .module::<Accent>()
        .module::<Screenshots>()
        .module::<Scrobble>()
        .module::<SubtitleList>()
        .module::<Speech>()
        .module::<Summary>()
        .module::<Notes>()
        .module::<Shortcuts>()
        .module::<MiniPlayer>()
        .module::<Phone>()
        .module::<RightArrow>()
        .module::<PictureHealth>()
        .module::<SystemSettings>()
        .module::<Tv>()
        .module::<VideoFacts>()
        .module::<VideoWindow>()
        .module::<Upscale>()
        .module::<X11Mode>()
        .module::<KeepAbove>()
        .module::<Learning>()
        .module::<LearningBuy>()
        .module::<LearningExport>()
        .module::<KnownImport>()
        .module::<LearningSync>()
        .module::<Reviews>()
        .module::<CommentRatings>()
        .module::<CommentSearch>()
        .module::<ListOrder>()
        .module::<Queue>()
        .module::<Playlists>()
        .module::<Groups>()
        .module::<WatchProgress>()
        .module::<NoticeBell>()
        .module::<LearningHome>()
        .module::<ReviewText>()
        .module::<LevelPicks>()
        .module::<LevelVideos>()
        .module::<LevelTest>()
        .module::<VideoWords>()
        .module::<LearningLog>()
        .module::<Shadow>()
        .module::<WordMedia>()
        .module::<Study>()
        .module::<WordCards>()
        .module::<Bench>()
        .module::<FlutterImport>()
        .module::<LinkedSpans>()
        .module::<Licenses>();
}

/// The player on Windows.
#[native_components(windows)]
fn components(components: &nsh_platform_windows::Components) {
    player_windows::register(components);
}

/// The player on Linux.
#[native_components(linux)]
fn components(components: &nsh_platform_linux::Components) {
    player_linux::register(components);
}

/// The player on Android.
#[native_components(android)]
fn components(components: &nsh_android::Components) {
    player_android::register(components);
}

/// The player on iPhone and iPad.
#[native_components(ios)]
fn components(components: &nsh_platform_ios::Components) {
    player_ios::register(components);
}

/// The player on the Mac.
#[native_components(macos)]
fn components(components: &nsh_platform_macos::Components) {
    player_macos::register(components);
}
