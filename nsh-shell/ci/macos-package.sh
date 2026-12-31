#!/usr/bin/env bash
# Finishes the app `nsh package --target macos` made and
# packs it in a DMG, as the Flutter app's macos/packaging/package.sh does:
# libmpv (Mpv.framework, from macos-libmpv.sh) in its Frameworks folder and
# the licences in its Resources; given a CPU, the DMG holds a copy thinned
# to it, about half the size. yt-dlp and Deno are no part of it: Lumtub
# installs and updates them itself (components.rs).
#
#   macos-package.sh <Lumtub.app> <Mpv.framework> <dmg> [arm64|x86_64]
#
# Without an Apple developer account the app is signed ad hoc: Apple
# silicon runs no unsigned code, and the first start needs "Open Anyway".
set -euo pipefail
app=$1
mpv=$2
dmg=$3
arch=${4:-}
here=$(cd "$(dirname "$0")" && pwd)
root=$(cd "$here/../.." && pwd)
case "$arch" in
  ''|arm64|x86_64) ;;
  *) echo "Unexpected CPU: $arch" >&2; exit 1 ;;
esac

work=$(mktemp -d)
trap 'rm -rf "$work"' EXIT
# The package `nsh package` made stays as it was, for the other CPU.
ditto "$app" "$work/full/Lumtub.app"
app="$work/full/Lumtub.app"
mkdir -p "$app/Contents/Frameworks"
rm -rf "$app/Contents/Frameworks/Mpv.framework"
cp -R "$mpv" "$app/Contents/Frameworks/"
cp "$root/LICENSE" "$root/NOTICE" "$app/Contents/Resources/"
if [[ -n "$arch" ]]; then
  ditto --arch "$arch" "$app" "$work/thin/Lumtub.app"
  app="$work/thin/Lumtub.app"
fi

# yt-dlp solves YouTube's challenges with this instead of starting Deno
# (ytdlp.rs `solver`), for the CPUs and from the macOS the app is for.
core="$root/native/lumtub_core"
MACOSX_DEPLOYMENT_TARGET=$(/usr/libexec/PlistBuddy -c 'Print :LSMinimumSystemVersion' "$app/Contents/Info.plist")
export MACOSX_DEPLOYMENT_TARGET
halves=()
for cpu in ${arch:-arm64 x86_64}; do
  target=${cpu/arm64/aarch64}-apple-darwin
  rustup target add "$target"
  cargo build --release --locked --manifest-path "$core/Cargo.toml" -p lumtub-solver --target "$target"
  halves+=("$core/target/$target/release/liblumtub_solver.dylib")
done
solver="$app/Contents/Frameworks/liblumtub_solver.dylib"
lipo -create "${halves[@]}" -output "$solver"

# The framework is signed before the app, whose signature seals it; the
# app keeps the entitlements `nsh package` signed it with (nsh.json
# macos.entitlements).
executable=$(/usr/libexec/PlistBuddy -c 'Print :CFBundleExecutable' "$app/Contents/Info.plist")
codesign --force --sign - "$app/Contents/Frameworks/Mpv.framework"
codesign --force --sign - "$solver"
codesign --force --sign - --preserve-metadata=entitlements "$app"
codesign --verify --deep --strict "$app"
lipo -info "$app/Contents/MacOS/$executable"
lipo -info "$app/Contents/Frameworks/Mpv.framework/Versions/A/Mpv"
if [[ -n "$arch" ]]; then
  for binary in "$app/Contents/MacOS/$executable" "$app/Contents/Frameworks/Mpv.framework/Versions/A/Mpv"; do
    [ "$(lipo -archs "$binary")" = "$arch" ] || { echo "$binary is not $arch alone" >&2; exit 1; }
  done
fi

mkdir "$work/stage"
cp -R "$app" "$work/stage/"
ln -s /Applications "$work/stage/Applications"
# A scan of the image just mounted can hold it ("Resource busy"): waited out,
# as the hour of work before it is good.
for wait in 10 30 60 0; do
  rm -f "$dmg"
  hdiutil create -volname Lumtub -srcfolder "$work/stage" -fs HFS+ -format UDZO "$dmg" && break
  [ "$wait" != 0 ] || exit 1
  sleep "$wait"
done
ls -l "$dmg"
