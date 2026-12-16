# Lumtub on NSH (test shell)

An experiment, never merged into main: Lumtub's search and watch pages in
TSX on [NSH](https://github.com/longbridge/nsh) (NativeShell), over the same
Rust core as the Flutter app (`native/lumtub_core`), to compare start-up
time and memory with the Flutter app.

- `App.tsx`, `src/features`: the pages. `src/ui`: the app's ui layer
  (DESIGN.md).
- `ext/lumtub-native`: the Rust the TSX imports: YouTube search and stream
  resolving on the core's HTTP client, the skins as themes, the fonts and
  interface languages, and libmpv as a native component that the TSX
  controls lie over: on Windows it draws into a composition swap chain, on
  Linux into a GTK GL area through libmpv's render API, on the Mac (as on
  iOS) libmpv's avfoundation output hands VideoToolbox's frames to an
  AVSampleBufferDisplayLayer, as the Flutter app's macOS build shows them
  (`player_macos.rs`). The media keys and the desktop's media panel control
  it (SMTC on Windows, MPRIS on Linux, Now Playing on the Mac).
  Traffic follows the system's proxy as the Flutter app's default does
  (`proxy.rs`): the core's client and yt-dlp take it as it is, libmpv an
  HTTP one or the core's local SOCKS bridge. The core is built
  without its own QuickJS (`default-features = false`): NSH links one, and
  two QuickJS builds in one program bind each other's C symbols.
- `NSH_COMMIT`: the NSH commit it builds against; `fetch-nsh.sh` checks it
  out into `.nsh-src` (and with `--cli` builds the `nsh` CLI from it).
- `.github/workflows/nsh-shell.yml`: tests, the Windows package, pictures
  and the measurement against the Flutter app's latest release, and the
  Android, iOS and Mac packages (the Mac's DMGs from `ci/macos-*.sh`).

## Run it

```sh
./fetch-nsh.sh --cli
export PATH="$PWD/.nsh-src/target/release:$PATH"
nsh check && nsh test App.test.tsx
nsh package --target windows   # then put libmpv-2.dll beside Lumtub.exe
```

The pictures of a playing video need a real window and a video file:
`LUMTUB_NSH_BENCH_VIDEO=<file> nsh test review/playing.test.tsx --target linux`
(under `xvfb-run` without a display). Its screenshots show NSH's own
drawing; the picture itself shows only in a screenshot of the screen.

On Linux the picture is drawn with gpu-next (libplacebo) only by a libmpv
built from mpv master; released mpv, up to 0.42, draws the render API with
the old gpu renderer. `ci/linux-libmpv.sh <folder>` puts the Flutter app's
libmpv there; run with `LD_LIBRARY_PATH=<folder>`.

## Not done yet

- yt-dlp is the Flutter app's copy (its components folder): open Lumtub once
  to install it. The proxy is always the system's; there is no setting to
  turn it off or enter one yet.
- On the Mac the picture always stays in the system video layer: picture
  settings, upscaling and the other mpv renderer options, which the Flutter
  app moves the picture into its texture for, do not reach it. The Mac
  build needs macOS 14 (NSH's own minimum), the Flutter app 12.
- Settings has only the skin, the interface language and the font so far.
