# Lumtub on NSH: design

The app draws every control through its own `ui` layer (`src/ui`),
as NSH's design guide asks; pages compose it and never import or style
`nsh/base` elements themselves (see "NSH rules" at the end). It looks like
the Flutter app's default skin, Mint, and takes any other skin while it
runs.

## Tokens and where they come from

| Token                                                                                                                       | Source                                                                                                                                                                                                                                                |
| --------------------------------------------------------------------------------------------------------------------------- | ----------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| Colour roles (`background`, `foreground`, `card`, `primary`, `muted`, `accent`, `selected`, `border`, `input`, `ring`, ...) | The skin's `colors` (`page`, `text`, `accent`, `card`, `selected`, `muted`, `border`), with the Flutter app's derivations (`lib/ui/palettes.dart`: text over page, black or white on the accent by contrast) in `ext/lumtub-native/src/skin_theme.rs` |
| `radius`, `radius-lg`, `radius-thumbnail`                                                                                   | The skin's `shape.controlRadius`, `cardRadius`, `thumbnailRadius` (6, 8, 8 when left out)                                                                                                                                                             |
| `space`                                                                                                                     | The Flutter app's 4-point grid                                                                                                                                                                                                                        |
| `type`                                                                                                                      | The Flutter app's desktop text sizes (`heading` 24 for page titles, 20 on a TV; `titleLarge` 20 for a page's bar)                                                                                                                                     |
| `control`                                                                                                                   | Button and field heights, 28 and 36 points                                                                                                                                                                                                            |
| `motion`                                                                                                                    | The Flutter app's motion durations: 120, 200, 320 ms                                                                                                                                                                                                  |

`themes/mint.json` is generated from `skins/mint/skin.jsonc` and checked by a
test (`LUMTUB_WRITE_THEMES=1 cargo test` writes it again). Other skins are
embedded at build time and converted on request (`Skins.theme`).

## Rules taken from ELY's component library

- **Themes are data.** A skin change calls `setTheme`; colours are named
  through classes (`bg-card`, `rounded-(--radius)`), so views recolour in
  place and nothing is rebuilt (tested: typed text survives a skin change).
- **A missing role is a test failure**, never a fallback colour: every skin's
  theme must hold every role in both appearances, with text at 4.5:1 or more.
- **Small component interfaces.** At most eight props; appearance only
  through `variant` and `size`; booleans only for states (`disabled`, `busy`).
- **Flat controls**, as the Flutter app's theme (lib/ui/theme.dart): no
  button, chip or menu casts a shadow, but for the menus of a glass skin
  (see "Liquid Glass"). A button keeps the skin's fill and
  border; a skin that draws no `primaryButton` gets the text colour filled.
  Chips are a hairline on `card`, the chosen one on the skin's
  `navSelected` colour (the text colour filled without one). `Chips
segmented` joins them into one control, the chosen part on `selected`.
- **Navigation.** The rail draws the page shown as a solid block (the
  skin's `navSelected` fill and border, else `selected`). The bottom bar is
  the skin's `window.tabs` when it has bottom tabs (its bar, `selected`
  surface, colours, height and `indicator` line, as `SkinTabBar`), else
  Material's: a `selected` pill behind the icon (`NavigationBar`). A skin
  whose tabs stand at the top gets them under the top bar.
- **Press targets.** On desktops, controls smaller than 40 points widen their
  target with `hitSlop` and keep their drawn size. On phones and tablets every
  control takes a 48-point place (Material's, as the Flutter app): icon buttons
  are 48 with a 24-point icon (a player's keep the size they give), and worded
  buttons and chips keep their drawn height with a margin over and under.
  A control that is off gives its `hitSlop` up: NSH's hit test does not look
  at `disabled`, so it would take the presses meant for the one beside it.
  A round picture beside a name (`look="round"`) keeps its drawn size
  everywhere and takes the 48 points with `hitSlop`: a wider box would part
  the two.
- **The screen's bottom edge.** Nothing to press or read stands under a phone's
  home indicator or gesture bar. The bottom tabs keep clear of it themselves;
  where there are none, `PageStack` ends a page over the whole window above it
  and the watch page's lists end with `watchFoot()`. A text box at the
  bottom outside a scroll view also rises over the keyboard
  (`env(keyboard-inset-height)`): only those in one do so by themselves.
- **Hover only with a pointer**, through `hover:` classes; keyboard focus
  shows as a ring (`focus-visible:`).
- **Reduced motion.** `duration()` gives 0 and transitions turn off
  (`motion-reduce:`) while the system asks for less motion.
- **A gallery** (ctrl+shift+g) shows every component in each state, and
  `review/shots.test.tsx` takes its pictures in light and dark, Mint and
  another skin.

## Liquid Glass

`src/ui/liquid.ts` is the only place that asks for `glassEffect`.

- **Where**: under a glass skin's (`window.glass`) small floating parts,
  the menus and a phone's bottom bar. Never under a page, a pane, a card or
  a bar of the window: a glass that size costs frames while it scrolls.
- **When**: iOS and macOS 26, Android 13 and later. Elsewhere, in Low
  resource mode and with Reduce Transparency the part keeps its plain look,
  which is designed first and never depends on the glass.
- **Colour** goes in `glassTintColor`, over a transparent background. In a
  popup on macOS it is painted as `backgroundColor`: the system drops the
  tint and the rim in a window without the keyboard's focus.
- **Edge**: Apple's glass brings its own. A popup on macOS and all glass on
  Android get one hairline and one soft shadow, and in the dark a light
  line inside. Never a border as well.
- Words on it keep 4.5:1 over what may lie behind (`TINT`).

It is not Window transparency
([docs/specs/window-glass.md](../docs/specs/window-glass.md)), which shows
the desktop through the whole window.

## Edges, shadows and what lies behind

- **A bar's surface goes from edge to edge.** `WindowBars.tsx` paints it
  round NSH's `WindowTitleBar`, not inside: on macOS that keeps the left
  end free for the system's buttons, and a surface inside it leaves an
  unpainted block there.
- **A text with a glow or a soft shadow takes `shadowRoom(reach)`**
  (`src/ui/shadow-room.ts`): macOS cuts a text at its box, and the glow
  would end in a square. The room is padding taken back by the margin, so
  nothing moves; where it lies over a neighbour that is pressed, the text
  has `pointerEvents: 'none'`.
- **A pixel face has one weight** (`displayWeight`): made bolder, its pixels
  run together.
- **A change of this kind is looked at in every skin it reaches, on the
  system it is for**: glows, title bars and popups come out differently on
  each, and a headless run or a picture from Linux does not show the
  Mac's fault.

## Motion inventory

Durations come from `motion` in `src/ui/tokens.ts` (120, 200, 320 ms, the
Flutter app's), the curves and other times from `src/app/motion.ts`, or the
`duration-200` step; every transition is written
through `moving()` and every timed value through `duration()`, which give
none while the system or Settings asks for less motion.

**No transition is written `transition-all`**: NSH moves colours, opacity,
transforms, shadows and corners in a transition, never a width, a height or a
padding, so a size under `transition-all` jumps and nothing says so. Name
what moves (`transition-colors`, `transition-[opacity,transform]`), and call
`expanding()` (`src/ui/Reveal.tsx`) right before a change of size.

| Where                                                                                | What changes                                                                                      | Motion                                                                                                                                                                                                                                                                                                                                                                                                    | Reduced motion                               |
| ------------------------------------------------------------------------------------ | ------------------------------------------------------------------------------------------------- | --------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- | -------------------------------------------- |
| Buttons, rows, chips, tabs (`Button`, `Tap`, `Pressable`, `OnOff`, `Swatch`)         | Hover, press, selected                                                                            | Colour wash, `transition-colors`                                                                                                                                                                                                                                                                                                                                                                          | Instant                                      |
| Switch (`OnOff`)                                                                     | On and off                                                                                        | Thumb slides, `transition-transform`                                                                                                                                                                                                                                                                                                                                                                      | Instant                                      |
| Pages                                                                                | A shell page changes                                                                              | Both drawn: cross-fade 200 ms; between a phone's bottom tabs each also slides 8 % of the width, 320 ms `Ease.curve` (`PageSwitcher`; `app/page-motion.ts`, `shell/PageStack.tsx`)                                                                                                                                                                                                                         | 150 ms cross-fade; none in low resource mode |
| Pushed pages                                                                         | Opened or gone back from                                                                          | Both drawn, the chosen page transition: `FadeForwards` 450 ms (the page going fades out in its first quarter), zoom 300 ms (the other scales to 1.05 or 0.9), `FadeUpwards` 300 ms (the page under stays still), Cupertino 500 ms (the page under moves a third of the width; always on iOS). The page below is then kept, hidden, until gone back to; never more than that one                           | None                                         |
| Card to watch page (`app/stage.ts`, `features/watch.tsx`; Flutter `GrowFrom`)        | A card, row or TV card is pressed                                                                 | The player's box starts over the card's picture and grows into its place, 450 ms touch or 320 ms desktop `Ease.curve`; the card is measured before its page goes. The player itself is transformed (the still picture while it opens)                                                                                                                                                                     | None; also none in low resource mode         |
| Watch page and mini player (`VideoStage`)                                            | Left, or opened again                                                                             | Desktop and tablet: the mini player shrinks out of the player's place, 450 or 320 ms; a phone's bar fades in from 0.96 over 320 ms. Opened again, the player grows out of the mini player. Closed: gone at once, as Flutter's                                                                                                                                                                             | Bar: 150 ms fade; else none                  |
| Material's bottom bar and rail (`ui/Glide.tsx`; Flutter `SelectionGlide`)            | Another page chosen                                                                               | One pill travels, its leading edge first, a little thinner while stretched, 420 ms touch or 300 ms desktop. Skins that draw their own rail or tabs have none, as Flutter's                                                                                                                                                                                                                                | Moves at once                                |
| Watch page tab labels                                                                | Swiped or tapped                                                                                  | Colours blend with the underline's place                                                                                                                                                                                                                                                                                                                                                                  | Instant                                      |
| Video grid, play queue (`app/reflow.ts`; Flutter `ReflowArea`)                       | A video removed or dismissed                                                                      | Cards slide to their new places, across rows too, 320 ms `easeInOutCubic`; new ones fade in                                                                                                                                                                                                                                                                                                               | Instant                                      |
| Back swipe (iOS)                                                                     | A drag from the start edge                                                                        | Over a pushed page only it follows the finger, the page before moving from a third behind; let go past a third of the width or 700 pt/s it goes the rest as fast as the finger did, in 100 to 350 ms; flicked back (200 pt/s) it stays. Over a shell page the whole window follows, or an arrow does while a video shows (`shell/EdgeSwipe.tsx`). Else it returns in 220 ms                               | Returns at once                              |
| Dialogs (`ui/Modal.tsx`)                                                             | Opened and closed                                                                                 | Grows from 0.8 about the press just made (`app/tap-origin.ts`), else from 0.94 in place, 340 ms touch or 230 ms desktop `Ease.curve`; draws back and fades in 150 ms ease-in on Escape, back, a press beside it and its Cancel, Close, Done and OK buttons (`dismiss`), and when its caller turns `open` off. A dialog taken away by any other action (Save, a chosen row) only takes the platform's fade | Fade only                                    |
| Watch page tabs (touch)                                                              | Swiped or tapped                                                                                  | The pages and the underline follow the finger and settle on the `PageScrollPhysics` spring; a tapped tab 300 ms `Curves.ease` (`ui/SwipePager.tsx`)                                                                                                                                                                                                                                                       | Instant settle                               |
| Video cards                                                                          | Hover                                                                                             | Thumbnail grows, `transition-transform duration-200`                                                                                                                                                                                                                                                                                                                                                      | Instant                                      |
| Seek bar                                                                             | Hover, drag                                                                                       | Track thickens at once, as the Flutter app's; the thumb grows (`transition-transform`)                                                                                                                                                                                                                                                                                                                    | Instant                                      |
| Player bars, picture in picture, TV bars                                             | Shown and hidden                                                                                  | Fade, 200 ms; a touch player's bars and drawer handle also slide a little on `easeOutCubic` (Flutter: their whole height)                                                                                                                                                                                                                                                                                 | Instant                                      |
| TV side menu, TV cards                                                               | Focus moves                                                                                       | Fill and scale, `duration-200`; the menu widens and folds over 120 ms `easeOutCubic`                                                                                                                                                                                                                                                                                                                      | Instant                                      |
| Volume slider, update notice, a line's translation, a kind of level video picked     | Shown and hidden                                                                                  | Sizes move (`expanding()`), 200 ms, a level video's kind 220 ms                                                                                                                                                                                                                                                                                                                                           |
| Spinner                                                                              | Work running, where the Flutter app has one; over the picture only while it buffers, after 400 ms | `animate-spin`                                                                                                                                                                                                                                                                                                                                                                                            | Still                                        |
| Menus, popovers, selects (`ui/VideoMenu.tsx`, `ui/Menu.tsx`)                         | Opened and closed                                                                                 | As popups: grow from 0.75 at the anchor's corner while fading in, 300 ms ease-out; fade out 200 ms (`PopupMenuButton`'s, approximated: it grows width and height apart)                                                                                                                                                                                                                                   | Instant                                      |
| Bottom sheets (a phone's stacked-action menus and selects)                           | Opened, closed, dragged                                                                           | NSH's own slide and scrim; its timing and thresholds are not settable (Flutter: 250 ms in, 200 ms out, closes past half its height or 700 pt/s; NSH: past 30 % or 800 pt/s)                                                                                                                                                                                                                               | Instant                                      |
| Comment replies, settings groups that fold, a review card's answer (`ui/Reveal.tsx`) | Opened and closed                                                                                 | Sizes move: replies 320 ms `Ease.curve` and their box fades in from 0.98 over 200 ms, settings groups 200 ms ease-in (`ExpansionTile`), the answer 220 ms `easeOutCubic`                                                                                                                                                                                                                                  | Instant                                      |
| Lists                                                                                | The first page or the next is loading                                                             | Placeholder cards with a highlight sweeping them every 1200 ms, or rows with it for comments, chat, notifications, lines and settings lists (`SkeletonRows`), shown after 400 ms and coming in over 300 ms (`ui/Skeleton.tsx`); what arrives fades in over 200 ms                                                                                                                                         | The highlight stands still; 150 ms fade      |
| Pictures                                                                             | Loaded                                                                                            | Fade in over 200 ms                                                                                                                                                                                                                                                                                                                                                                                       | Instant                                      |
| Touch player feedback (seek, volume, speed)                                          | Shown and gone                                                                                    | Fade 200 ms, shown 700 ms                                                                                                                                                                                                                                                                                                                                                                                 | Instant                                      |
| Play and pause, other glyphs                                                         | Glyph changes                                                                                     | none: swapped in place, as the Flutter app's                                                                                                                                                                                                                                                                                                                                                              | —                                            |

## Legacy look and accent: nsh-m3

[nsh-m3](https://github.com/H2Sxxa/nsh-m3) (MIT, crate 0.1.0, an nshm in
`nsh.json` and pinned with its checksum in `nsh.lock`; one copy of
`nsh-core` and `nsh-base`, the checkout's, as the generated workspace
patches them) makes the Material 3 scheme (`M3.theme`, `src/app/m3.ts`) in
two cases: the Legacy look (skin id `''`, the Skins page's first card, as
the Flutter app's no-skin look with `ColorScheme.fromSeed`) and while an
accent is chosen, over any skin. The scheme's `m3-*` roles go to the Rust
side (`Accent.choose`, `accent.rs`), which lays them over the skin's page,
text, accent, card, selected, muted and border colours and puts them in
the theme as they are, so nsh-m3's controls read them. In the Legacy look
only, the `ui` wrappers draw nsh-m3's controls (`m3Look`): `OnOff`,
`Tick`, `ValueSlider`, `ProgressBar` and the `primary`, `secondary` and
`ghost` `Button`s; everything else, and every other look, keeps its own.
Pages never know which.

nsh-m3 0.1.0 has five palette styles (tonal spot, neutral, vibrant,
expressive, fidelity). The Flutter app's other four map to the nearest:
content to fidelity, rainbow and fruit salad to expressive, monochrome to
neutral with the colour taken out (`m3.ts`). A snack bar's swipe away
(`Snack`) is the status line's message.

nsh-m3 0.1.0 came in on the day it was published (2026-12-20), skipping
the 7-day dependency cooldown (docs/REQUIREMENTS.md) by the owner's
choice; its version and checksum are pinned in `nsh.lock`. NSH 0.12.0 and
the nsh-m3 made for it (0.4.3) came in the same way on 2026-12-30, the day
both were published.

## Icons

The Flutter app's Phosphor icon fonts (MIT, assets/fonts/phosphor), the
same glyphs by the same names: `tools/icons.py` writes `src/ui/icons.ts`
from lib/ui/app_icons.dart, and `Icon` draws a glyph tinted with a theme
role. No emoji as icons.

## Type

The Flutter app's fonts and their order, worked out on the Rust side
(`ext/lumtub-native/src/fonts.rs`) and put in the theme as `font-sans`,
`font-display` (headings, the logo) and `font-mono` (lengths, times):
Inter for Latin, Cyrillic and Greek, Noto Sans SC for Chinese where the
system has it (the app does not carry it, which saves 10 MiB), the blank
face for invisible characters, then the system's. In Japanese, Korean and
traditional Chinese that face is left out, so the system
picks a face with that language's character forms: the app sets its
locale to the interface language (`setLocale`), which the platform's text
engine shapes with. A skin's own faces (skin.jsonc `text`) go first.
Numbers that change in place use tabular figures.

On Windows NSH draws text with DirectWrite, grayscale antialiased with the
monitor's ClearType gamma and contrast raised to Chromium's, so text looks
like other Windows programs' rather than Skia's.

## Words

Every string is the Flutter app's English, wrapped in `tr` (src/app/l10n.ts),
so the 82 translations in assets/l10n apply unchanged; only the file of the
language shown is read. A message from the Rust side is its English text
and its arguments (`trMessage`).

## Numbers and charts

How a page of numbers is laid out (watch statistics, the vocabulary book),
after the method of [unslop-dashboard](https://github.com/yasirnoori/unslop-dashboard);
its colours and fonts are not used, the skin gives those.

- One number to a card: what it counts small over it, the number large and
  in tabular figures, and at most one more fact (a change) beside the label.
- A number is said once. A heading, a legend and a row under it do not repeat
  each other, and a detail does not begin with its title.
- A chart has a round top and its half written at the side, and dates under
  it. What matters now (today) is in full colour, the rest in a tint of it.
- Steps of one thing (new, being learnt, learnt) are one colour, stronger with
  each step, and each is also named: two accents can be the same in a skin.
- A bar is drawn only from a known value: an unknown one shows no empty bar.
- Cards side by side are equally high, with one gap between all of them.

## Cargo

Every Cargo build of the shell, in CI and in local checks, runs the Cargo
fork [huacnlee/cargo](https://github.com/huacnlee/cargo). The shell builds
the same NSH crates in three workspaces (the `nsh` CLI in `.nsh-src`, the
app's generated workspace in `.nsh/rust`, `ext/lumtub-native` for its
tests) and for several targets; the fork keeps intermediate files in one
directory, `~/.cargo/targets`, builds registry and git dependencies once
for all of them (`~/.cargo/targets/shared-deps`, also used by `cargo
check` and clippy), keys the workspace's own crates by their content, and
removes what goes unused, within set sizes.

**Installed as its author ships it.** `ci/cargo-fork.sh` runs the fork's
own installer (`install.sh`, on Windows `install.ps1`) for its newest
release, found from the repository's tags (the newest tag whose packages
are published: a tag comes before its packages): it replaces
`$CARGO_HOME/bin/cargo`, keeps rustup's cargo beside it as
`cargo.rustup`, and checks the archive against the release's own
`SHA256SUMS`. No version is pinned here, and the fork's daily self-update
stays on (it skips itself where `CI` is set, so every CI run installs the
newest release anyway). `rust-toolchain.toml` still decides the compiler:
the fork asks rustup for the directory's toolchain as rustup's proxy does.

**What the script sets** (in GitHub Actions through `GITHUB_ENV`;
elsewhere it prints the exports):

| Variable                           | Value           | Why                                                                                      |
| ---------------------------------- | --------------- | ---------------------------------------------------------------------------------------- |
| `CARGO_DEV_CRANELIFT`              | `0`             | LLVM on every toolchain; Cranelift only ever applied to nightly dev builds               |
| `CARGO_BUILD_GC_FREQUENCY`         | `always`        | `~/.cargo/targets` is collected after each build, before a cache saves it                |
| `CARGO_BUILD_GC_MAX_SIZE`          | `auto`          | a project's own builds: twice its largest build of the day, so one run's builds all stay |
| `CARGO_BUILD_GC_SHARED_MAX_SIZE`   | `10 GiB`        | the shared dependencies, within a runner's disk and the repository's cache               |
| `CARGO_BUILD_GC_PROJECTS_MAX_SIZE` | `10 GiB`        | other projects together                                                                  |
| `CARGO_INCREMENTAL`                | `0`, in CI only | no edit follows a CI build; incremental caches would double what is cached               |

**What CI keeps between runs.** A repository has 10 GiB of Actions
caches, and what is used least goes first. One job's `~/.cargo/targets`
is about 4 GiB, so only one is kept: the Rust tests' (rust-cache). A copy
for every job and every commit filled the 10 GiB on each push and pushed
out the small caches every job needs: the `nsh` CLI then took 15 to 40
minutes to build again in every job, the patched libmpv for iOS and
MPVKit likewise. The Linux packages' CLI and GTK, built in Ubuntu 22.04,
have caches of their own (GTK's is about 30 MB). The package jobs build their crates anew; their caches
seldom survived to be restored, and saved about ten minutes when they
did. The Windows package job kept its crates for a while, under one key
for a set of dependencies: the first run that restored them filled the
runner's disk (the 4 GiB unpack to several times that, beside the CLI and
the check built just before), and those 4 GiB still pushed the CLI out
within hours.

A value already set wins. Units no build used for a day go (the fork's
`max-unused`), so a restored cache sheds what older commits built; the
fork also frees the least recently built projects while the disk has less
than 5% free.

**Target directories.** The fork ignores `--target-dir`,
`CARGO_TARGET_DIR`, `build.target-dir` and `build.build-dir` (with a
warning): what a build makes (executables, `cdylib`s, `staticlib`s) is in
the workspace's own `target`, its intermediate files in
`~/.cargo/targets/<name>-<hash>`. So:

- The `nsh` CLI is still `.nsh-src/target/release/nsh`, and the hosts and
  runners it builds from its checkout are in `.nsh-src/target`, as before.
- nsh builds the app's workspace with `CARGO_TARGET_DIR=<app>/target` and
  took the binary from there; with the fork it is in `.nsh/rust/target`,
  and a binary an earlier Cargo left in `target/` would have been taken
  for the new one. Since 0.12 nsh asks `cargo metadata`, given the same
  `CARGO_TARGET_DIR`, where the build went when both hold one. `nsh-shell/target` is
  no longer written to.
- CI caches `~/.cargo/targets` (the Rust tests' job through rust-cache,
  the Android build) in place of the target directories.

**Release builds** compile with LLVM, as before, for every target the
jobs build (Windows msvc, Linux, Android through the NDK, iOS, macOS). The
fork's defaults that remain: line tables only for the workspace's crates
and no debug info for dependencies in dev builds, dependencies shared
across workspaces, and workspace crates built with
`-Zremap-cwd-prefix=.` (through `RUSTC_BOOTSTRAP=1`, with no
`#![feature]` allowed), so paths in panics and debug info are relative to
the workspace.

**Local checks** run with the fork too:

```sh
cd nsh-shell
eval "$(ci/cargo-fork.sh)"   # installs or updates the fork as ~/.cargo/bin/cargo
export PATH="$PWD/.nsh-src/target/release:$PATH"
nsh check
nsh test App.test.tsx
(cd ext/lumtub-native && cargo fmt --check && cargo clippy --locked --all-targets && cargo test --locked)
(cd ../native/lumtub_core && cargo fmt --all --check && cargo clippy --locked --all-targets && cargo test --locked)
```

The app's debug test build takes about 6 GB in its project's directory
of `~/.cargo/targets` without incremental caches (13 GB with them), and
the shared dependencies of the CLI, the app and `ext/lumtub-native`
another 6 GB: on a small disk,
`export CARGO_INCREMENTAL=0` first, and delete the target directories an
earlier Cargo filled (`nsh-shell/target`, `ext/lumtub-native/target`):
the fork does not use them.

## Code style

TypeScript and TSX follow the Google TypeScript Style Guide
(https://google.github.io/styleguide/tsguide.html). Formatting is Google's
own `gts` Prettier settings (`.prettierrc.json`): single quotes, no spaces
inside braces, trailing commas, 80 columns. `gts`'s ESLint rules pass, with
`== null` allowed as the guide allows it.

## Version and updating from the Flutter app

The version is this app's own, in `nsh.json`: 0.3.0 follows the Flutter
app's last 0.2.x. The packages, the updater and the tags take it from
there. Android tells the newer package by its version code: `build` in
`nsh.json` plus the processor's thousands, above every code of a Flutter
release, so `build` never goes down.

Someone who updates finds everything they had:

- Both apps have one data folder (`app_root` in `ytdlp.rs`). Downloads,
  learning, accounts and keys, notes and summaries are the same files.
- The library (history, positions, channels, groups, playlists, searches,
  "Not interested", each channel's speed and volume) comes into this app's
  storage at the first start, and again whenever the Flutter app added to it
  (`flutter_library.rs`); its files are only read. What was deleted here
  does not come back.
- The settings come once (`flutter_settings.rs`); what was chosen here stays.

Every run proves it (`ci/upgrade.sh`, `linux-upgrade.sh`,
`windows-upgrade.ps1`, `macos-upgrade.sh`, `android-upgrade.sh`): the
released app starts on a machine without Lumtub, gets
`review/upgrade-data.json`, starts again, and is updated to this one as it
does that itself. This app then has the library and the settings, and the
released app's own files are as they were. On Windows that is done to an
installed and to a portable copy, and none of the Flutter app's files may be
left. On Windows and Linux the latest release is then updated to this one on
the same data. The prerelease compares its APK with the released one: the same
package and key, a higher version code. A new file of the Flutter app's joins
`upgrade-data.json`; one of its Windows package joins
`ext/lumtub-native/flutter-files.txt`.

**Test builds and formal releases.** Test builds have tags ending in `-nsh`
and packages beginning with `nsh-`, which no Flutter app looks for, and on
Windows an identity of their own beside it. A formal release has the names
the Flutter app updates to, and its installer is that app's: the same AppId
and folder. `updater.rs` knows both, so a test build goes on to a newer
formal release.

**Older systems.** This app needs macOS 14 (NSH draws on `NSView`'s display
link), Android 8 and Windows 10 1809; the Flutter app runs on macOS 12 and
Android 7. The core refuses a release from 0.3.0 on where the system is older
(`runs_on` in `update.rs`), so those keep the last Flutter version. A Flutter
app from before that rule cannot tell: the Mac packages are therefore named
`macos14-arm64` and `macos14-x64`, which it does not look for. What it looks
for, `macos-arm64` and `macos-x64`, is 0.2.96 in every formal release: that
one knows the rule and goes on to this app where the system runs it. Android
refuses the package itself. Linux needs no newer system: the packages are
built in Ubuntu 22.04 (glibc 2.35, `ci/linux-jammy.sh`), and the AppImage
carries GTK 4.14 with its libraries (`ci/linux-gtk.sh`, 26 MB, about 10 MB in
the package) for systems whose own is older or missing, Ubuntu 22.04 and
Debian 12 among them. AppRun takes it only there.

**Making the formal release**, from `main`:

1. `release-notes/<version>.md` is written (its README has the shape), and
   `_which-file.md` names every file.
2. Run `build.yml` on `main` with `formal`. Everything is built
   under the formal names and updated to from the released app; nothing is
   published. Jobs that failed for want of a machine are run again.
3. Once every job of that run passed, run `build.yml` on `main` with
   `packages_run` set to its id. It tags the commit the run built
   `v<version>-<tree>`, and on that tag checks the run and that no package is
   missing, signs, adds the bill of materials (`sbom.py`) and
   `altstore-source.json`, publishes the latest release and starts
   `packages.yml` (WinGet, the AUR).

The Flatpak of a formal release has the Flutter app's id,
`io.github.lumtub.lumtub`: installed over that one, it finds its data. The
window keeps the name `io.github.lumtub.nsh`.

## Patches to NSH

`fetch-nsh.sh` applies them to the checkout; each is as small as it can be
and goes when NSH has what it adds.

- `ci/nsh-picture-in-picture.patch`, `ci/nsh-tv.patch`: Android manifest
  settings NSH has no option for.
- `ci/nsh-launcher-entries.patch`: the Android launcher lists the entries of
  `nsh.json` (one for each app icon, `HomeIcon.java`) and not the activity
  beside them.
- `ci/nsh-activity-result.patch`: a lifetime no caller could keep.
- `ci/nsh-heap-release.patch`: hidden, a Windows app gives freed memory
  back by compacting its own heap and leaving the others to Windows. NSH
  walked every heap of the process and died when a graphics driver
  destroyed one of its own meanwhile.
- `ci/nsh-portable.patch`: a Windows copy with a `portable.txt` beside it
  keeps the interface's data in `userdata\nsh`. The zips carry the marker,
  the installers do not. An update unpacked over a copy that had none
  leaves that copy's data where it is.
- `ci/nsh-icon-baseline.patch`: on Linux a line of a fixed height stands on
  the metrics of its own font. NSH took the tallest of all the fonts Pango
  falls back to for the desktop's language, so icons sat 2 to 3 pixels high.
- `ci/nsh-test-sweep.patch`: `app.layoutTree()` of the test runner also
  tells, in a headless run, which views take presses, how far a touch
  reaches them (`hitSlop` included), their role and label, whether they are
  hidden from assistive technologies, and how wide a text's words are
  against the room they got. The app tests sweep every page with it for
  controls without a role or a name, under a finger's 48 points, or with
  their words cut.
- `ci/nsh-window-kept-transparent.patch`: on Windows the main window opens
  see-through when the app's storage holds `"1"` under
  `nsh.window:main:transparent`. NSH takes `transparent` only as a window
  is made (nsh.json), before the app has read its settings, so window
  transparency without the system's blur never showed; the app now keeps
  its wish there, the runner puts it on the bundle's `window` before it
  makes the window (so the engine takes it too), and the window follows at
  the next start. `nsh_platform_windows::main_window_transparent()` says
  whether the window was made so: `Glass.apply` asks it, never the storage,
  because a frame drawn thin over a window that is not see-through shows
  the window's white (the paler bars of 2026-12-25).
- `ci/nsh-text-width-grid.patch`: the Windows text engine takes widths on
  a grid of 1/1024 point, as Pango's units put them on Linux. Where a
  border or a padding is no whole point (a border is one pixel: 0.571
  point at 175 %), the layout's sums in `f32` hand a text the width it
  measured less its last bits (47.999996 for 48), and DirectWrite then
  breaks the line or cuts it to an ellipsis. Latin text measures a
  fraction and is rounded up, so it has room to spare; four ideographs of
  12 points are 48 wide to the bit, so Chinese tooltips put their last
  character on a second line and a chip read "播放列…" (2026-12-26). Its
  test asks DirectWrite itself and runs in the Windows x64-v3 job.
- `ci/nsh-picture-transport.patch`: pictures download with the app's
  transport (`ext/lumtub-native/src/proxy.rs`), so they keep its proxy,
  encrypted DNS and certificate rules: macOS's `NSURLSession` transport
  only stands in while the app set none, and iOS's and Android's own
  loaders hand the download to it.
- `ci/nsh-android-covered-images.patch`: on Android a picture on a page
  that another page has covered for 3 seconds is let go and loaded again,
  from the decoded pictures or the disk, when the page shows, as iOS and
  the computers already do; before, each page below kept its pictures for
  as long as it stayed built.
- `ci/nsh-android-channel-keys.patch`: a TV remote's channel keys reach the
  app as `PageUp` and `PageDown`, so they page lists through the same
  shortcuts.
- `ci/nsh-macos-bring-to-front.patch`: the menu role `bringAllToFront`.
  NSH puts the Services menu into an app menu by itself.
- `ci/nsh-paced-views.patch`: views not made yet are still made after the
  part of the page around them moved. NSH makes some 64 views a turn and
  lets the others wait for the next frames, and a scroll view neither makes
  nor keeps what is far from what it shows. Both only look at a view as its
  parent is made, so one whose parent was made already stayed missing for
  good once that parent was put elsewhere. Subscriptions puts its list
  elsewhere once it knows its width: its first row could be blank
  (2026-12-30). The watch page hands the video's details from a scroll view
  of their own to the head of the Up next list and back as the window
  changes its width: texts, pictures and buttons were gone after restoring
  and maximizing the window (2026-12-31). What is taken from such a place is
  now marked, and looked through where it is put next. `nsh test` makes
  every view at once, so no app test can show this; the patch brings tests
  of the core, which run in the Windows x64-v3 job.

## NSH rules

The rules of NSH's Coding Guides and Design Guides
(`.nsh-src/skills/nsh/references/coding-guides.md`,
`.nsh-src/skills/nsh-design-guides/references/design-guides.md`) that this
app keeps; the audit is in the project files
(`nsh-shell-audit/nsh-spec-audit.md`).

- **Features compose `ui`.** Pages and the shell import controls from
  `src/ui` (`Button`, `Pressable`, `Tap`, `TextInput`, `TextField`,
  `VideoSelect`, `VideoSlider`, `Picker`, `Choice`, `MenuItem`,
  `MenuSeparator`, `ChipMenu`, `Popover`, `ProgressBar`, `Modal`,
  `confirm`, `AlertDialog`), never from `nsh/base`, and give them a
  `look`, `variant` or `size`, never classes with colours or radii. Their
  `style` only places them (flex, width, margins).
- **Every `ui` control wraps its `nsh/base` element** (Button, Input,
  Select, Slider, Progress, Menu, ContextMenu, Popover, Dialog), so focus,
  keys, dismissal and screen readers come from NSH.
- **No colour literals outside the theme.** Every colour is a theme role:
  through a class (`bg-card`, `text-on-video`, `bg-learn/10`) or
  `tint(role, alpha)` (`src/ui/colors.ts`) in a computed style. Colours
  that stay the same under every skin (over the video, the learning pack's
  glass, the difficulty badges, Windows' close button) are fixed roles of
  every skin's theme (`skin_theme.rs` `FIXED_ROLES`, checked by
  `every_skin_has_every_role`). Colours that are data stay data: the
  subtitle and accent colours the user picks, a Super Chat's tier.
- **Scales, not numbers.** Spacing from `space`, text sizes from `type` and
  `display`, control heights from `control`, radii from the theme
  (`rounded-(--radius)`, `--radius-lg`, `--radius-thumbnail`); classes are
  Tailwind steps (`px-1.75`, `min-w-55`), not arbitrary `[..px]` values.
- **Focus ring on everything pressable** (`focus-visible:ring-2`), hover
  only as a wash, no leading-edge bar to mark a selection (the selected
  fill does), the default cursor on controls.
- **A tooltip is an element**: `tooltip={tip(text)}` (`src/ui/Tip.tsx`).
  Plain text there type-checks and shows nothing. A control takes its text
  as `tip="…"` (`RippleButton`, `Pressable`), made as the pointer rests on
  it.
- **A drawing goes to an `Image` as `drawing(svg)`** (`src/ui/drawing.ts`),
  never as a `data:` address: without its size beside it, NSH reads the
  whole SVG again on the UI thread for every view that shows it.
- **What a view needs only once opened is made then**: the menus of a video
  card, a page's rows below the window (`src/app/first-frame.ts`).
- **A spread or a list made in JSX is a `computed`** (`{...look()}`,
  `items={items()}`): the expression runs again on every read of a prop.
- **An HDR picture on Wayland has square corners** (`square` in
  `src/features/watch.tsx`): GTK hands a picture to the compositor only
  where no rounded clip cuts it, and draws it in standard range otherwise.
- **Components run once**: props and signals are read in bindings;
  timers and listeners a component starts stop in `cleanup`; lists of
  growing data are `List`, rows keyed by id.
- **A list says how tall its rows are** (`estimatedItemSize`): NSH takes
  an unmeasured row for 50 points and builds as many as fill the view at
  that height, which for video cards is every loaded one.
- **What is out of sight does no work.** A page under another or at rest
  (`src/shell/PageStack.tsx`, the budget in `docs/PERFORMANCE.md`) keeps
  its views and stops its timers (`page().name`, `lifecycle()`); it reads
  the scroll keys and its refresh through `OwnPage`
  (`src/app/page-scroll.ts`), never through module state, so that it takes
  nothing from the page shown. The player's bars take the progress only
  while they show (`drawn` in `src/features/watch.tsx`).
- **Decisions the system needs at once are props** (`closeOnEscape`,
  `disabled`), confirmations of consequential acts are `AlertDialog`
  (`confirm`), forms use `TextField` with a visible label.
- **macOS's menu bar** carries the app's menus (`applicationMenu` in
  `src/shell/WindowBars.tsx`): the app menu with Settings, Hide and Quit,
  File, Edit, View, Play, Tools, Window and Help.
- **Rust** (`ext/lumtub-native`): the NSH bridge over the crates in
  `../crates` (extraction, player, database, subtitles, learning, downloads,
  casting, settings, discovery, platform, transport), which hold the logic
  and are shared with the Flutter app's core; one `#[native_module]` at the crate root,
  every export documented (it is the TypeScript declaration), the core's
  lints (`undocumented_unsafe_blocks`, `unwrap_used`, `redundant_clone`,
  `needless_for_each`), `// SAFETY:` on every `unsafe`, clippy clean on
  Linux, Windows, Android, iOS and macOS.

### Kept deviations

- **Icons are the Phosphor icon fonts** the Flutter app ships, not SVGs
  (see "Icons"): the same glyphs by the same names on every platform.
- **The window's chrome** (`src/shell/WindowBars.tsx`: title bar, menu
  bar, window buttons) is drawn from `nsh/base` (`MenuBar`'s parts,
  `TitleBar`, `Toolbar`) with the skin's `titlebar-*` and `menubar-*`
  roles: it is the skin's own control, shown once, not a feature's.
- **TV remote stops** (`src/shell/TvNav.tsx`, `src/features/tv-search.tsx`,
  `src/features/player-tv.tsx`) are views with `role="button"` and the
  app's own focus (`app/tv.ts`, docs/TV.md), as the remote moves focus by
  the app's rules rather than the platform's.
- **The TV player's lock** stands inside the 5 % safe area (docs/TV.md
  section 1); Flutter draws it 12 points from the screen's edge.
- **Motion beyond the Flutter app's** (menus growing from their trigger,
  a press scale, rows arriving as a wave, glyph swaps) is not added yet: the
  motion inventory above says what moves.
- **Pulling to refresh** shows the platform's own indicator (Android's
  Material disc, iOS's `UIRefreshControl`), where Flutter draws Material's
  disc in the skin's accent everywhere.
- **Quote and tier bars**: a wander pick's note and a Super Chat keep a
  bar at their start edge (`border-s-3`), as the Flutter app and YouTube
  draw them; it marks a quotation, not a selection.
- **A finger on the video**: a double tap plays or pauses in the middle
  third only; at a side it steps back or forward by the arrow keys' step,
  and each tap right after goes further. A swipe on the left half sets the
  screen's own brightness on phones and tablets, given back when the video
  leaves the screen; Flutter changed the picture's, which washed it out.
- **The Right arrow held** plays faster until let go, as a held mouse
  button does; Flutter steps once.
- **The watch page's player stays** while what is under it scrolls, also
  beside the side panel and in theater mode; in the Flutter app's wide
  layouts the player scrolls away with the page.
- **Subtitles in a large picture-in-picture window** stop growing at 18
  points and then follow the window's area as in any player
  (`sub_style.rs` `SMALL_MOST`); Flutter keeps them at 5.5 % of the short
  side up to 32 points, twice a normal player's of that size.
- **A setting's help line** stands only where it adds to the name: what
  follows from the switch, what is sent to whom, the value now. Flutter also
  has one where it says the name again ("Auto fullscreen: go fullscreen when
  a video starts playing") and lists a page's contents under its heading;
  those are left out.
- **"For you" at a launch** is filled once: it starts with the videos ranked
  last time and never shown, and the new ones follow them
  (`home_feed.rs`), where Flutter shows the last feed and replaces it some
  seconds later.
- **The window's least size** is 480 x 360 on every desktop (`nsh.json`
  `window.minSize` is one value for all); Flutter held Windows to 960 x 600.
- **Nothing is asked for ahead on battery** (a pointed-at card, the next
  video; `ahead.rs`), as the resource rules ask; Flutter did.
