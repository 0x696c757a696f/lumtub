# Lumtub on NSH

Lumtub from 0.3.0 on, for Windows, macOS, Linux, Android, Android TV and
iOS: the interface in TSX on [NSH](https://github.com/longbridge/nsh)
(NativeShell), over the Rust crates in `crates/`. It is made and released
from this branch, `nsh-shell`; `main` holds the Flutter app, whose last
version is 0.2.96. How a release is made: DESIGN.md, "Making the formal
release".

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
  and the measurement against a release of the Flutter app, and the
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

What still differs from the Flutter app, page by page, is in PARITY.md.

- On the Mac the picture always stays in the system video layer: picture
  settings, upscaling and the other mpv renderer options, which the Flutter
  app moves the picture into its texture for, do not reach it. The Mac
  build needs macOS 14 (NSH's own minimum), the Flutter app 12.
