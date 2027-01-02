# Replacing Flutter: what "done" means

One ordered specification for the NSH version. It replaces the scattered
gap lists; when an item here is finished, change its status here in the
same change. Rules for *how* to write the code stay in
[AGENTS.md](../AGENTS.md), the docs it lists and [DESIGN.md](DESIGN.md).

Status words: **done** (in code and checked), **partial** (in code, a named
part open or unchecked), **missing**. "Unverified" means it was never seen
working on the real device it is for.

## 1. Goal

- Android, Android TV, iOS, Windows, macOS and Linux are all built from
  TSX on NSH (UI), Rust (all logic) and libmpv (playback).
- The NSH version is the released app from 0.3.0 on; 0.2.96 is the last
  Flutter one, on the branch `legacy`. Flutter stays the reference until every row of section 3 is
  **done** and every item of section 2.3 has been seen on a real device.
- The NSH version looks and behaves 1:1 like Flutter: every page, every
  skin, every pressable's states, every gesture, every animation.
- TypeScript holds UI only. A rule, a threshold, a filter, a sort, a
  parser or a stored format is Rust.
- The least code that meets the rule documents.

Not goals:

- Rewriting Rust that works. It moves between crates; it is not rewritten.
- New features Flutter does not have, and "improvements" on its look. A
  deliberate deviation is listed in DESIGN.md "Kept deviations" with its
  reason, or it is a bug.
- A pure-Rust UI. TSX on QuickJS stays.

## 2. What 1:1 means and how it is checked

### 2.1 Look: pictures side by side

A page is 1:1 when its Flutter and NSH pictures, same data, same size,
same settings, differ only by listed deviations.

- Grid: 4 forms (phone 430 wide, tablet, desktop, TV) x pages (home,
  explore, search, subscriptions, history, playlists, downloads, learning,
  channel, watch loading, watch playing, each settings section, dialogs
  and menus) x light and dark.
- Skins: every bundled skin (`skins/`, 48) on home, watch and settings in
  each form; the default skin on every page.
- Both apps signed out, warm light off, low-resource mode off, the same
  fixture videos. (Round 3 compared a signed-in Flutter with warm light
  against a signed-out NSH; that comparison is void.)
- Pictures live in `/mnt/project-files/nsh-compare/<form>/<page>[-skin]-{flutter,nsh}.png`,
  differences in `differences-N.md`. Today Flutter pictures exist for the
  default skin only (60 files): the skin grid has never been run.

### 2.2 Behaviour: a checklist per control

For every pressable, per form:

- States: rest, hover (pointer only), pressed, focused (keyboard, remote),
  selected, disabled, busy. Flutter's press effect is the skin's
  (`lib/ui/theme.dart`: `InkRipple` when the skin's `press` is `ripple`,
  else `FlatPress`); NSH draws a colour wash for all. Timing from
  `lib/ui/motion.dart` (press 120 ms, fade 200, move 320).
- Target size 48 points on touch, 56 on TV, hit slop on desktop.
- Gestures: tap, double tap, long press, drag, pinch, edge swipe, tab swipe.
- Motion: page moves, dialogs, menus, sheets, tabs, lists; none with
  reduced motion.
- Keyboard and remote: every action reachable, focus order, shortcuts.

### 2.3 Only a real device can confirm (CI cannot)

Each needs one look on the device; until then the row stays **partial**.

1. iPhone: subtitles inside picture in picture; subtitle size after
   leaving picture in picture; default subtitle size and font.
2. iPhone: edge swipe back, tab swipe, page transitions, haptics.
3. iPhone and Android: full screen in and out, rotate to full screen,
   status bar hidden, safe areas, system fonts' weights for Chinese.
4. iPhone: skin textures drawn (noise, scan lines) with low-resource mode
   and Reduce Transparency off.
5. Android: 48-point targets, Back at the root, microphone request,
   battery prompt, frame-rate switch, public Download folder.
6. Android TV: remote reaches every control; 56-point stops.
7. Windows: D3D11 output, HDR, heap trim, below-normal yt-dlp, installer,
   self-update. macOS: DMG start, media keys. Linux: Wayland, AppImage update.
8. Every phone: gestures on the player (seek, brightness, volume, pinch).

## 3. Parity matrix

Open items only; what is not named is done by the last audits
(`/mnt/project-files/nsh-gaps/nsh-gaps-2026-12-21.md`, compare rounds 1–3).

| Area | Status | Open |
| --- | --- | --- |
| Shell, navigation | partial | Swipe back and page transitions draw both pages (headless tests); unverified on an iPhone, default transition vs Flutter's unchecked. Dialogs closed by Save or a chosen row do not draw back. Bottom sheets keep NSH's timing and drag thresholds (not settable); panels are dialogs where Flutter has a phone's bottom sheet or a wide window's side sheet. Content reveal fades (lists, images), the video description's expand and most learning switchers are not ported. Card-to-player and mini player morphs, the travelling mark (Material's bar and rail), tab label blending and reflow are in, unverified on a device. Pull-to-refresh keeps the platform's indicator motion; Logo wordmark has no stroke, and only its widest shadow. Page keys (top, bottom, page up/down) only on video grids. |
| Pressables (all pages) | partial | Menu and select-list items draw no ripple (nsh reports no press on them); ripple, press, hover and focus timing and shape never compared with Flutter frame by frame. Card and primary-button "thickness" shadow lighter than Flutter. The main pages and the settings' groups are swept on a phone, a tablet, a desktop and a TV for controls without a role or a name, under a finger's 48 points or with their words cut (App tests, `faults`, with `ci/nsh-test-sweep.patch`); pushed pages, dialogs and the watch page are not swept yet, and the stand-in fonts of a headless run cannot show a cut of a few points or of CJK words. |
| Home | partial | Old installs keep Continue/Recent on from an earlier default. Possible first fetch before settings are read (seen in the shot script only). |
| Explore | partial | The mark of a chip strip passes behind the other chips, whose colours do not blend as it travels. YouTube's search reads an order by upload date no more and shows no upcoming streams (checked 2026-12-25): Newest streams and Replays go by its upload periods, and Upcoming lists the shelf of upcoming streams of YouTube's Live page: the country's, the same in every zone, the soonest first. Religion & faith goes on searching its zones for them, and finds next to none. With a language picked the zones' words are searched in it and each video is asked what it is spoken in, and a zone that runs out goes on with wider searches, as in Flutter, by the same Rust rules (`search_words.rs`, `list_lookups.rs`). The most watched are ranked within each load, not gathered three pages ahead as in Flutter, which costs more requests. |
| Search | done | — |
| Watch, player | partial | Android decodes straight into the screen's surface and shows HDR as HDR (`android_output.rs`), under the warm light too where Android 16's display hardware applies it (`WarmLayer.java`), and a window filled by its video takes the video's shape and moves with it (`video_window.rs`): neither seen on a device. HDR on Linux Wayland goes to the compositor as HDR (`linux_hdr.rs`), seen on a simulated HDR desktop only. Reconnect after a drop, stall, early end or long pause is built (`reconnect.rs`), not yet tried against a real outage; a lost curl transfer and repeated decoder errors trigger it too. YouTube streams and live HLS play through the loopback relay (tested against a stand-in upstream only; live playback never seen). Lock while loading. A key, the wheel or a gesture says over the picture what it did (`player-feedback.tsx`). On Windows a removed graphics device gets a new video output in place of Flutter's restart (type-checked only). The status and navigation bars leave a video in full screen, and iOS turns the screen with the video (`HeldScreen.tsx`): neither seen on a device. A latent read-before-declare of `seek` in `watch.tsx`. Beyond the Flutter app (taken from PiliNara, 2026-12-26): SponsorBlock segments that overlap or follow one another are one jump that never passes the video's end (`extras::skip_from`); Settings' "No autoplay on mobile data" (`Prefetch.autoplays`, off by default); the bullet chat's "Merge repeated messages" (`lumtub-player` `danmaku`, off by default); the edge of the column beside the video is dragged from 320 to 640 points on a mouse device (`side-edge.tsx`, `Preferences.sideWidth`), none seen on a device. Added 2027-01-02: calls, other apps' sound and headphones pulled out pause (`sound_held.rs`, `SoundFocus.java`, `output_watch/`), links shared from other apps open (Android, `OpenActivity.java`), a quality of its own on mobile data (`Prefetch.openingHeight`), picture in picture's place kept after a restart, "From the start" on the notice that a video resumes, keys for picture in picture and audio only; none seen on a device. |
| Player gestures (touch) | partial | Tap, double tap (sides step, middle plays or pauses), hold for 2x, seek swipe, the screen's brightness, volume, pinch, mini-player swipes are in `features/player-touch.tsx`; none seen on a device. |
| Picture in picture | partial | iOS subtitles and warm light composed into frames (`pip_compose.rs`): type-checked for iOS only, unverified on a device. Turned, mirrored and zoomed frames too (`subtitle_canvas.rs` `picture_transform`, tested; unverified on a device). |
| Subtitles | partial | Both subtitles are loaded as copies with lines broken for libass (Thai, Lao, Khmer and Burmese between letters, not words) and in a font for the track's language; stretches of another script in a line name the font that draws them, downloaded ones included (unverified on a device). While learning the app draws both lines itself. A video started by itself waits at its beginning until its translated subtitles are there, at most a minute (`subtitle_hold.rs`). Lines go to the player's bottom, under the bar below a wide picture, and their size follows the picture alone (measured with libmpv: unchanged in a player 16:10, 4:3 or upright). The second one sits just above the first by a count of the first one's lines (drawn with libmpv 0.41: one and two lines, bars up, a 2:1 picture, enlarged letters); the Flutter app has libass stack them instead, the first one's lines invisible in the second one's copy (`secondAss`), which holds whatever the fonts really measure: not ported. Uploaded-only tracks: first one taken as original (Flutter: unknown). The black box behind lines seen on iPhone was not reproduced; fix is a guess. "Explain / save the selection" sits in the system's selection menu, not yet seen on a device. |
| Comments, posts | partial | Likes, dislikes and poll votes with the browser sign-in are built and tested against stand-ins, not yet against YouTube. Verified on Linux at phone width only. |
| Live chat | done | — |
| Learning | partial | Reading aloud turns to Lumtub's server and then the computer's voice when Edge's voices are out of reach (tried against no real outage). The home page, the review, the word book, the word card (alone, beside a video and as a sheet), the subtitle list, the level test and the level videos are compared on every form (default skin). Polish is learnt here only: the Flutter app has no Polish (dictionary, levels, level test, level videos, voices). |
| Library, playlists, history | done | — |
| Downloads | done | The subtitles are read together with the formats, so they need no waiting state of their own. |
| Account, sync | partial | Library and learning sync over a folder, WebDAV, Google Drive, OneDrive and Dropbox, with the Flutter app's file (tested between two copies over WebDAV; the three services not yet signed in to). A change made in the last 30 s before a computer's app closes goes out at the next start. iOS signs in in the system's window (`ios_sign_in_sheet.rs`), unverified on a device. A video that only plays signed in says so once. |
| Settings | partial | Categories, row order and pushed pages as Flutter's. Every category and sub page is compared on every form (default skin). Runtime icon change is built (`app_icon.rs`), unverified on a device. Never seen on the iPhone. |
| Skins, appearance | partial | All 48 skins compared on home, watch and settings on every form; other pages not. CJK weight 600 is not bold on the Linux host. Wordmark stroke. Textures missing on the user's iPhone (cause inferred). Window transparency on Windows: with the system's blur (Windows 11 22H2) it shows at once; without it, and on Windows 10, the window is to be see-through from the next start, with no system frame then (square corners, no shadow), where Flutter keeps the frame. Seen working in the Windows job from v0.3.0-33075d3-nsh (side bar #dbd8ea over a magenta sheet, the runner's log says it opens see-through); v0.3.0-2b46093-nsh did not open the window see-through and drew its frame thin over white from the second start. The frame stays solid unless the runner says the window was made see-through, and the Windows job fails on a paler side bar. The system frame of a see-through window (shadow, round corners) cannot be checked on CI, whose Windows draws neither. The decorations of Lacquer, Scholar, Holo and dark Dunes were over NSH's SVG layer budget in a large Windows window (from about 2.7, 5.4, 7.5 and 3.7 million pixels) and were not drawn there; they take at most 4.5 windows of layers now (2.3 for a turned pattern), which fits a window of up to 15 million pixels. |
| TV | partial | The remote reaches every kind of button, chip and menu, never loses its place when a page draws anew, and comes back to the row it left (App tests with the arrow keys over every section, the settings' pages and the player); not yet tried with a real remote. Filter chips drawn 56 high (kept deviation). |
| Casting | done (unverified on a real TV) | — |
| Updates, packages | partial | The zips are portable (`userdata`, `ci/nsh-portable.patch`); not yet seen running on Windows. A zip copy on Windows never installed an update up to v0.3.0-2b46093-nsh (the install script was started without a console, and Windows PowerShell then runs nothing): such a copy is updated by hand once, by unpacking a newer zip (from v0.3.0-33075d3-nsh) over it. The Windows job now runs the script on a real zip. One running instance per data folder, so a portable copy opens beside the installed app (the same patch; type-checked only). Inno Setup and LLVM from choco unpinned; Flatpak runtime unpinned. |
| Logging, diagnostics | done | — |
| CI | partial | The Windows job starts the package and the Flutter app one after the other and keeps a picture of each (`ci/windows-look.ps1`, artifact `nsh-shell-windows-look`; the frame's colours are in its log). The App tests run on Windows only: GitHub's Intel Mac could not finish them (a step ends when the interface is idle, before work off its thread answers; a slow machine then presses what is not drawn yet), and they are not run on Linux. iOS "Start on a simulator" builds a second release and hits the job time limit. Wander "met every video" test flakes. |

### 3.1 Read line by line (2026-12-29)

All 412 Dart files of 0.2.96 were read to the last line and each branch,
constant and timing looked up here. That found about 500 differences;
they are fixed in 0.3.1 except these:

| Open | Why |
| --- | --- |
| A theme change cross-fades whole | NSH gives an app no picture of the current frame; the page's background fades, words and bars switch |
| Skin patterns leave when frames run late | NSH reports no frame times; asking for frames would wake an idle app |
| The picture cache moves with "Cache location" | NSH fixes its folder before the app starts |
| The picture cache may grow to 512 MiB | NSH keeps at most 256 MiB and has no setting for it |
| `af=` and `vf=` lines of an own mpv.conf | refused on purpose: a filter graph can read and write files |
| Blur behind the window on Linux | needs the compositors' own protocols in NSH |
| Android phones and tablets cannot show the wallpaper behind the window (Window transparency) | NSH gives an app no see-through activity window |
| Licence texts of the Rust and npm packages | no package carries them; LICENSE, NOTICE and libmpv's are shown |

A second reading, function by function, for the release after 0.3.6 found
about 125 more, fixed there. They had been missed because the first one
asked whether a feature exists, not whether it does the same.

What this taught: a list of functions says what exists, not what is
called; constants, time limits and state kept per video only show when
the old file is read line by line.

## 4. Work order

Finish a level before starting the next, except where a device check is
pending.

### P0: broken for the user on a phone

1. Push the crate split and see every platform build; fix what the split
   broke on Windows, macOS, Android, iOS.
2. Tab swipe on the watch page; confirm edge swipe back and page
   transitions run on iOS (find why the existing code shows nothing).
3. Full screen: leave works, status bar hidden, rotate.
4. Picture in picture subtitles and subtitle size, confirmed on the iPhone.
5. The pushed settings pages checked on the iPhone.
6. macOS test race and the iOS simulator step, so every run publishes all
   packages.

### P1: look and feel 1:1

1. Pressables: one pass over `src/ui` (`Pressable`, `Tap`, `Button`,
   `Chips`, `Choice`, `Menu` rows, cards) against Flutter's states and
   timing; ripple for skins that ask for it. One place, every page gains.
2. Skin grid: Flutter pictures for all 48 skins x 4 forms (home, watch,
   settings), then fix skin by skin; wordmark effects.
3. Motion: sheets, the watch page's entrance, reveals and tab label blending as Flutter's.
4. Second subtitle colour; subtitle panel memory.
5. Compare round 4 on equal terms (section 2.1) for every page in the
   grid, learning pages included.

### P2: remaining features

1. Pinned choco and Flatpak.

### P3: clean-up

1. TS logic to Rust (section 5.1). 2. Split oversized files (5.2).
3. Merge duplicate controls (5.3). 4. 'Position' in 82 language files.
5. Effects that write signals (debug warnings) to `computed`/`linkedSignal`.

## 5. Code structure

Sizes from the tree at 92c380ba: TSX/TS 59.5k lines (features 42.0k,
app 7.9k, ui 6.9k, shell 2.1k), `ext/lumtub-native` 86.5k lines in 172
modules, `crates/` 86.0k lines in 12 crates.

### 5.1 Logic still in TypeScript

`src/app` should hold only signals fed by Rust and calls into it.

| File | Lines | What is logic |
| --- | --- | --- |
| `app/preferences.ts` | 1471 | defaults, clamps and migrations beside the signals |
| `app/account.ts` | 623 | sign-in and sync flow |
| `app/appearance.ts`, `app/looks.ts` | 383, 298 | derivations left after 69f25da9 |
| `app/filters.ts`, `app/queue.ts`, `app/playlists.ts` | 241, 240, 143 | wrappers that still shape lists |
| `app/backup.ts` | 163 | check that no parsing is left after 91af45ed |
| `app/explore-zones.ts`, `app/level-videos.ts`, `features/study.ts` | 153, 126, 355 | rules and ordering |
| `features/subtitle-list.tsx`, `history.tsx`, `watch-details.tsx` | — | list filters (cached, O(n), bounded) |
| `ui/FittingTabs.tsx` | — | width estimate by character count |

### 5.2 Oversized files

- `features/settings.tsx`, 7098 lines: one file per section, the shape of
  Flutter's `settings_sections.dart` and `settings_subpages.dart`.
- `features/watch.tsx`, 2896 lines: loading, playing, layout per form and
  shortcuts apart.
- Over 1000 lines: `channel.tsx`, `explore.tsx`,
  `watch-details.tsx`, `translation-settings.tsx`, `learning-buy.tsx`.
- Rust ext over 1700 lines: `account.rs` 2179, `learning_card.rs` 2075,
  `learning.rs` 1789, `updater.rs` 1746.

### 5.3 Duplicated controls in `src/ui`

The same job is done by several components; each pair differs in look for
no stated reason, which is where "every pressable feels different" comes
from.

- Press: `Pressable`, `Tap`, `Button`, `StackedAction`.
- Choosing one of several: `Picker`, `Choice`, `VideoSelect`, `SortMenu`,
  `TextMenu`, `Menu`, `VideoMenu`.
- Text entry: `TextInput`, `TextField`, `SearchField`.
- Seeking: `SeekBar`, `VideoSeekBar`. Cards: `VideoCard`, `TvVideoCard`,
  `VideoRow`.

Rule: one component per job with `variant` and `size`; press, hover, focus
and disabled drawn in one place (`Pressable`) that every other control
uses.

### 5.4 Crates

Order, lowest first; a crate uses only those before it:
`lumtub-ffi`, `lumtub-net`, `lumtub-platform`, `lumtub-database`,
`lumtub-subtitle`, `lumtub-player`, `lumtub-extractor`, `lumtub-cast`,
`lumtub-downloads`, `lumtub-learning`, `lumtub-settings`,
`lumtub-discover`. `native/lumtub_core` is the facade (re-exports, the C
interface, command-line tools) and the workspace root.

- `ext/lumtub-native` is as large as all crates together. Whatever in it
  does not touch NSH (feeds, explore, queue, list order, settings rules,
  learning cards, summaries, failures, the updater's rules) belongs in the
  crate of its function, tested without NSH; the ext keeps module glue,
  native views and platform calls.
- `lumtub-player` holds format policy, relays and stream picking; the
  libmpv view and the platform video output are still in the ext
  (`player*.rs`, `mpv.rs`, `apple_media.rs`). Moving the mpv wrapper down
  is what makes AGENTS.md's "player" crate true.
- `lumtub-database` is 1.4k lines; stores also live in `lumtub-learning`,
  `lumtub-discover` and the ext (`learning_store.rs`). One owner per table.
- `lumtub-extractor` (21k) mixes extraction with account, comments, chat
  and notifications; split when a second boundary is needed, not before.

## 6. Method rules that came out of this review

- Compare on equal terms or not at all (2.1).
- A fix for a device-only bug is **partial** until seen on the device; say
  so in the report instead of "fixed".
- One push per finished batch, after the running CI run has ended.
- A report of "missing" is checked against the code first: three of the
  user's reports (swipe back, animations, gestures) already had code that
  apparently does not run on the device. Find why before writing more.
