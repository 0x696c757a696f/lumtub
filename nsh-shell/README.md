# Lumtub on NSH (test shell)

An experiment, never merged into main: Lumtub's search and watch pages in
TSX on [NSH](https://github.com/longbridge/nsh) (NativeShell), over the same
Rust core as the Flutter app (`native/lumtub_core`), to compare start-up
time and memory with the Flutter app.

- `App.tsx`, `src/features`: the pages. `src/ui`: the app's ui layer
  (DESIGN.md).
- `ext/lumtub-native`: the Rust the TSX imports: YouTube search and stream
  resolving on the core's HTTP client, the skins as themes, the fonts and
  interface languages, and libmpv as a native component (Windows only for
  now) that draws into a composition swap chain, so the TSX controls lie
  over the picture.
- `NSH_COMMIT`: the NSH commit it builds against; `fetch-nsh.sh` checks it
  out into `.nsh-src` (and with `--cli` builds the `nsh` CLI from it).
- `.github/workflows/nsh-shell.yml`: tests, the Windows package, pictures
  and the measurement against the Flutter app's latest release.

## Run it

```sh
./fetch-nsh.sh --cli
export PATH="$PWD/.nsh-cli/bin:$PATH"
nsh check && nsh test App.test.tsx
nsh package --target windows   # then put libmpv-2.dll beside Lumtub.exe
```

## Not done yet

- yt-dlp is the Flutter app's copy (its components folder): open Lumtub once
  to install it. No proxy is passed to it or to mpv yet.
- The player is Windows only.
- Media keys (SMTC) are Windows only, like the player. Settings has only the
  skin, the interface language and the font so far.
