#!/usr/bin/env bash
# Checks out NSH at the commit NSH_COMMIT names into .nsh-src (the crates
# ext/lumtub-native builds against) and, with --cli, builds its `nsh` CLI
# in the checkout's own target directory (.nsh-src/target/release): an nsh
# built anywhere else, as `cargo install` does, takes nsh's released crates
# from crates.io instead of the checkout's, and the app then links two
# nsh-cores. Also packs the Flutter app's translations into l10n/, since an
# NSH app ships only files inside its folder (its fonts are in fonts/, as
# WOFF2, written by tools/fonts.py).
set -euo pipefail
here="$(cd "$(dirname "$0")" && pwd)"
commit="$(tr -d '[:space:]' < "$here/NSH_COMMIT")"
case "$commit" in
  *[!0-9a-f]*|"") echo "NSH_COMMIT is not a commit hash" >&2; exit 1 ;;
esac
src="$here/.nsh-src"
if [ ! -d "$src/.git" ]; then
  git init -q "$src"
  git -C "$src" remote add origin https://github.com/longbridge/nsh.git
fi
if [ "$(git -C "$src" rev-parse -q --verify HEAD 2>/dev/null || true)" != "$commit" ]; then
  git -C "$src" fetch -q --depth 1 origin "$commit"
  # -f: drops the patch below applied to the commit before.
  git -C "$src" checkout -q -f --detach FETCH_HEAD
fi
# A checkout from before may hold an older version of a patch: start clean.
git -C "$src" checkout -q -f HEAD -- .
# NSH writes the Android activity's manifest itself and has no setting for
# picture in picture, which Android allows only to an activity that says
# so (ci/nsh-picture-in-picture.patch), nor for a TV's launcher: its
# banner, LEANBACK_LAUNCHER, and no touch screen needed (ci/nsh-tv.patch),
# nor for an app whose launcher entries are its own, one for each icon
# (ci/nsh-launcher-entries.patch). Applied once, in that order, where Android
# and iOS apps are packaged; Windows checkouts turn line ends into CRLF,
# which the patches do not match.
case "$(uname -s)" in
  MINGW*|MSYS*|CYGWIN*) ;;
  *)
    for patch in picture-in-picture tv launcher-entries; do
      git -C "$src" apply "$here/ci/nsh-$patch.patch"
    done
    ;;
esac
# The rest is applied everywhere: --ignore-whitespace lets a patch match
# Windows' CRLF line ends.
# `activity::start_for_result`'s future borrows nothing it was given, but
# under the 2024 edition its `impl Future` captures the arguments'
# lifetimes, so no caller could keep it past the JNI call
# (ci/nsh-activity-result.patch).
git -C "$src" apply --ignore-whitespace "$here/ci/nsh-activity-result.patch"
# On Windows NSH hands freed memory back when its window hides by walking
# every heap of the process, and dies when a graphics driver destroys one
# of its own meanwhile; only the process's heap is compacted and the rest
# is left to Windows (ci/nsh-heap-release.patch).
git -C "$src" apply --ignore-whitespace "$here/ci/nsh-heap-release.patch"
# A Windows copy with a portable.txt beside it keeps the interface's own data
# there too (`userdata\nsh`), not in %APPDATA%, and each data folder has one
# running instance of its own (ci/nsh-portable.patch).
git -C "$src" apply --ignore-whitespace "$here/ci/nsh-portable.patch"
# Icons stand in the middle of their boxes on Linux
# (ci/nsh-icon-baseline.patch).
git -C "$src" apply --ignore-whitespace "$here/ci/nsh-icon-baseline.patch"
# The app tests sweep every page for controls without a name, out of a
# finger's reach or with their words cut; `app.layoutTree()` tells them what
# takes presses, how far a touch reaches it, its role and label, and how wide
# a text's words are against the room they got (ci/nsh-test-sweep.patch).
git -C "$src" apply --ignore-whitespace "$here/ci/nsh-test-sweep.patch"
# Windows shows the desktop through a window only if the window was made
# see-through, and the app's is made before its settings are read: the app
# keeps its wish in its storage (`nsh.window:main:transparent`) and the
# runner reads it before making the window
# (ci/nsh-window-kept-transparent.patch).
git -C "$src" apply --ignore-whitespace "$here/ci/nsh-window-kept-transparent.patch"
# On Windows a text as wide as its box to the bit lost its last word to a
# second line, or to an ellipsis, wherever the box's border or padding was no
# whole point (a pixel at 150 % or 175 %): the layout's sums in `f32` hand
# it 47.999996 for 48, and DirectWrite breaks the line. Text of whole-point
# glyphs has no room to spare, so Chinese, Japanese and Korean labels were
# the ones hit. Widths are taken on a grid of 1/1024 point, as on Linux
# (ci/nsh-text-width-grid.patch).
git -C "$src" apply --ignore-whitespace "$here/ci/nsh-text-width-grid.patch"
# Android: a TV remote's Info key reaches the app as "Info"
# (ci/nsh-android-info-key.patch), and Android 10 lets downloads go on into
# the shared Download folder, as the app before did
# (ci/nsh-android-legacy-storage.patch).
git -C "$src" apply --ignore-whitespace "$here/ci/nsh-android-info-key.patch"
git -C "$src" apply --ignore-whitespace "$here/ci/nsh-android-legacy-storage.patch"
# Remote pictures go through the app's own transport, and so its proxy:
# macOS's NSURLSession only stands in while there is none, and iOS's and
# Android's own loaders hand the download to it
# (ci/nsh-picture-transport.patch).
git -C "$src" apply --ignore-whitespace "$here/ci/nsh-picture-transport.patch"
# Android: the pictures of a page that stays covered by another are let go,
# so their memory goes to those in sight; they come back with the page
# (ci/nsh-android-covered-images.patch).
git -C "$src" apply --ignore-whitespace "$here/ci/nsh-android-covered-images.patch"
# Android: a TV remote's channel keys reach the app as "PageUp" and
# "PageDown" (ci/nsh-android-channel-keys.patch), and a macOS menu can
# hold "Bring All to Front" (ci/nsh-macos-bring-to-front.patch); NSH puts
# Services into an app menu by itself.
git -C "$src" apply --ignore-whitespace "$here/ci/nsh-android-channel-keys.patch"
git -C "$src" apply --ignore-whitespace "$here/ci/nsh-macos-bring-to-front.patch"
# Views that were not made yet, waiting for a next frame or far from what a
# scroll view shows, were never made when the part of the page around them
# was put elsewhere: the first cards of Subscriptions stayed blank, and the
# watch page lost its texts as the window went from narrow to wide
# (ci/nsh-paced-views.patch).
git -C "$src" apply --ignore-whitespace "$here/ci/nsh-paced-views.patch"
# Translations ship packed (tools/l10n.py): 36 MiB of JSON becomes about 6.
# Windows runners name it python.
python="$(command -v python3 || command -v python)"
(cd "$here" && "$python" -I tools/l10n.py)
if [ "${1:-}" = "--cli" ]; then
  cargo build --release --locked --manifest-path "$src/Cargo.toml" -p nsh-cli
fi
