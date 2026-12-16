#!/usr/bin/env bash
# Makes Mpv.framework for the Mac (Apple silicon and Intel in one) as the
# Flutter app's macOS build does (build.yml's macOS job,
# vendor/media_kit_libs_macos_video): the lumtub-media-builds release
# pinned by checksum in .github/pins.env (MACOS_MPV_RELEASE,
# MACOS_MPV_SHA256), whose libmpv has the avfoundation video output and
# the gpu-next renderer and whose FFmpeg replaces MPVKit's, linked with the
# other libraries of the MPVKit release mpvkit.lock names (each checked
# against its SHA-256) into the one dynamic framework, which the app loads
# from Contents/Frameworks (src/mpv.rs). A release built against another
# MPVKit release than mpvkit.lock names is not used, as there: MPVKit's own
# libmpv is linked then. Copies it to <output folder>/Mpv.framework.
#
#   macos-libmpv.sh <output folder>
#
# Needs Xcode and the pins in the environment.
set -euo pipefail
here=$(cd "$(dirname "$0")" && pwd)
out=$1
recipe="$here/../../vendor/media_kit_libs_macos_video/macos"
: "${MACOS_MPV_RELEASE:?the pins (.github/pins.env) are not in the environment}"

work=$(mktemp -d)
trap 'rm -rf "$work"' EXIT
if [ "$MACOS_MPV_RELEASE" = none ]; then
  echo "No macOS libmpv pinned; MPVKit's libmpv is linked."
  unset LUMTUB_MPV_DIR
else
  : "${MACOS_MPV_SHA256:?the pins (.github/pins.env) are not in the environment}"
  case "$MACOS_MPV_RELEASE" in
    *[!A-Za-z0-9._-]*) echo "Unexpected release name: $MACOS_MPV_RELEASE" >&2; exit 1 ;;
  esac
  name="libmpv-macos-universal-$MACOS_MPV_RELEASE"
  curl -fsSL --retry 10 --retry-delay 10 --retry-all-errors -o "$work/$name.tar.gz" \
    "https://github.com/0x696c757a696f/lumtub-media-builds/releases/download/$MACOS_MPV_RELEASE/$name.tar.gz"
  echo "$MACOS_MPV_SHA256  $work/$name.tar.gz" | shasum -a 256 -c -
  tar -xzf "$work/$name.tar.gz" -C "$work"
  dir="$work/$name"
  lock=$(sed -n 's/^# MPVKit release \([^:]*\):.*/\1/p' "$recipe/mpvkit.lock")
  built=$(sed -n 's/^MPVKit \([^ ]*\) .*/\1/p' "$dir/versions.txt")
  if [ "$lock" != "$built" ]; then
    echo "::warning::$name was built against MPVKit $built, mpvkit.lock has $lock; MPVKit's libmpv is linked."
    unset LUMTUB_MPV_DIR
  else
    cat "$dir/versions.txt"
    export LUMTUB_MPV_DIR="$dir"
  fi
fi

# Made anew: a framework left by an earlier run may hold another libmpv.
rm -rf "$recipe/Frameworks/Mpv.xcframework"
make -C "$recipe" Frameworks/Mpv.xcframework

framework=$(find "$recipe/Frameworks/Mpv.xcframework" -maxdepth 2 -path '*/macos-*/Mpv.framework' | head -n1)
[ -n "$framework" ] || { echo "No macOS slice in Mpv.xcframework" >&2; exit 1; }
mkdir -p "$out"
rm -rf "$out/Mpv.framework"
# -R keeps the framework's links (Versions/Current and the rest).
cp -R "$framework" "$out/"
rm -rf "$out/Mpv.framework/Headers" "$out/Mpv.framework/Versions/A/Headers"
lipo -info "$out/Mpv.framework/Versions/A/Mpv"
echo "Mpv.framework: $out/Mpv.framework"
