# What CI builds

`.github/workflows/build.yml` tests the app and makes its packages.
`checks.yml` runs the quick checks (formatting, clippy, the scripts, the
translations, the Rust crates' tests) on Linux and Windows x64 for every push
and pull request.

| Started by | What Build makes |
| --- | --- |
| a pull request that changes something a package carries | the tests, and the Linux and Windows x64 packages |
| a push to `main` that does | every package; a prerelease `v<version>-<tree>-nsh` once Linux, Windows and Android passed, the iPhone and Mac packages added when they are done; none while the version is the released one |
| Run workflow | every package, and nothing published |
| Run workflow with `formal`, then with `packages_run` | a formal release ([RELEASING.md](RELEASING.md)) |

A newer push to `main` or to a pull request cancels the older run of the same
branch. The daily and weekly runs that move pins and lockfiles push to the
`deps/*` branches, start Build there, and Merge dependency updates brings
them into `main` once it passed.

A run that a workflow started (a `deps/*` branch's Build, a release tag's)
wakes no `workflow_run`. Build's last job, "Start the merge and the report",
starts Retry and report, and for `deps/*` Merge dependency updates, with the
run's id; both wait for the run to end and read its result from GitHub.

Audit checks the Cargo.lock files of the core, of lumtub-native and of the
skin designer under `native/lumtub_core/deny.toml`. Dependabot raises only the
core's Rust crates: the other two build against the NSH checkout, which it
does not have.

## Heavy dependencies are built elsewhere

Nothing that takes long to compile is compiled in this repository's CI.
[lumtub-media-builds](https://github.com/0x696c757a696f/lumtub-media-builds)
builds it on a daily schedule and publishes a release; `build.yml` downloads
the release pinned in `.github/pins.env` and checks its SHA-256. The weekly
upstream run (`.github/scripts/upstream.py`) moves the pins to newer releases.

| Dependency | Built by | Release name | Pins |
| --- | --- | --- | --- |
| libmpv for Linux (x86_64, x86_64-v3, aarch64) | `libmpv.yml` | `libmpv-<date>-<mpv commit>` | `MPV_*` |
| libmpv for Windows and Android | the same repository | `libmpv-<date>-<commit>` | `WINDOWS_MPV_*`, `ANDROID_MPV_*` |
| libmpv for iOS (picture in picture patch) | `libmpv-ios.yml`, recipe read from `vendor/media_kit_libs_ios_video/ios` | `libmpv-ios-<MPVKit release>-<recipe hash>` | `IOS_LIBMPV_*` |

Where a trustworthy ready-made build already exists, it is used directly
instead: MPVKit's other libraries for iOS and macOS.

Rules:

- A new heavy dependency gets a workflow in lumtub-media-builds and a pin
  here, never a build step in `build.yml`.
- A dependency whose recipe lives in this repository (the iOS libmpv) is
  named after a hash of the recipe. A change that edits the recipe builds it
  locally once (cached by that hash); after merging, media-builds publishes
  it the next day and the upstream run pins it.
- The tools the jobs download (`rustup-init`, `appimagetool`) are pinned in
  `pins.env` too and checked by SHA-256. The daily upstream run moves the
  Windows libmpv, so every release ships the newest one.
- The upstream run compares every pinned checksum with the one GitHub lists
  for the file before it pushes, so a wrong pin ends there and not in a
  build. MPVKit and Python for iOS move on a day of their own: when their
  build fails, the other systems still get their updates.
- An update must not wait unseen. The issue "Updates that are stuck" is open
  while a libmpv release has waited more than 10 days for a pin, or mpv
  commits more than 3 days for a release, and a bot's branch whose build
  fails has an issue of its own (`alarm.yml`).

## yt-dlp on phones

Android and iOS answer YouTube's challenges with the core's QuickJS, so a
yt-dlp whose solver starts using something QuickJS lacks breaks them.

- `streams.yml` lets phones update yt-dlp only up to the newest nightly the
  latest release's solver answered right with (`ytDlpPhone`); the APK
  starts with that nightly too (`YTDLP_VERSION`, moved by the upstream run).
- `quickjs-gaps.yml` reads the newest solver and today's player every day
  with the solver's own parser, through real scopes, and asks Node and the
  core's QuickJS about everything they use; what QuickJS lacks and the
  solver reads while answering in Node is a candidate. QuickJS decides:
  if it answers as Node does, nothing is missing; otherwise the candidates
  are filled from the pinned core-js (`.github/quickjs`), QuickJS must then
  answer right, and each fill it answers right without is dropped. The
  rest goes into `crates/lumtub-extractor/src/js_polyfills.js`; a core built
  with it must give Deno's answers, then `deps/quickjs` is built and merged
  like the other dependency branches. When nothing core-js has helps, the
  run fails and opens an issue. Every run also takes structuredClone out of
  QuickJS and checks it is found and filled (the 2026-12-06 break).
  Never edit `js_polyfills.js` by hand.
