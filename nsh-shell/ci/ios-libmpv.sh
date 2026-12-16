#!/usr/bin/env bash
# Makes Mpv.framework for iPhone and iPad (arm64) as the Flutter app's iOS
# build does (vendor/media_kit_libs_ios_video/ios): libmpv with the
# avfoundation video output, from the lumtub-media-builds release named
# after the recipe's hash and pinned by checksum in .github/pins.env
# (IOS_LIBMPV_RELEASE, IOS_LIBMPV_SHA256); a recipe not released yet is
# built here (or taken from .libmpv when a cache restored it). MPVKit's
# libraries, each checked against mpvkit.lock, are then linked with it
# into the one dynamic framework, which the app loads from its Frameworks
# folder (src/mpv.rs). Copies it to <output folder>/Mpv.framework.
#
#   ios-libmpv.sh <output folder>
#
# Needs Xcode and the pins in the environment.
set -euo pipefail
here=$(cd "$(dirname "$0")" && pwd)
out=$1
recipe="$here/../../vendor/media_kit_libs_ios_video/ios"
: "${IOS_LIBMPV_RELEASE:?the pins (.github/pins.env) are not in the environment}"
: "${IOS_LIBMPV_SHA256:?the pins (.github/pins.env) are not in the environment}"

cd "$recipe"
release=$(awk '$1 == "Libmpv" { print $3 }' mpvkit.lock | sed -n 's#.*/releases/download/\([^/]*\)/.*#\1#p')
tag="libmpv-ios-$release-$(cat mpvkit.lock build_libmpv.sh patch/*.patch | shasum -a 256 | cut -c1-10)"
case "$tag" in
  *[!A-Za-z0-9._-]*) echo "Unexpected release name: $tag" >&2; exit 1 ;;
esac
if [ "$tag" = "$IOS_LIBMPV_RELEASE" ]; then
  work=$(mktemp -d)
  trap 'rm -rf "$work"' EXIT
  curl -fsSL --retry 10 --retry-delay 10 --retry-all-errors -o "$work/libmpv.tar.gz" \
    "https://github.com/0x696c757a696f/lumtub-media-builds/releases/download/$tag/$tag.tar.gz"
  echo "$IOS_LIBMPV_SHA256  $work/libmpv.tar.gz" | shasum -a 256 -c -
  rm -rf .libmpv
  mkdir -p .libmpv
  tar -xzf "$work/libmpv.tar.gz" -C .libmpv
elif [ -f .libmpv/libmpv.a ]; then
  echo "This recipe is $tag; pins.env has $IOS_LIBMPV_RELEASE. Using the one built before."
else
  echo "This recipe is $tag; pins.env has $IOS_LIBMPV_RELEASE. Building it here."
  make .libmpv/libmpv.a
fi
# Newer than the recipe, so make keeps it.
touch .libmpv/libmpv.a
make Frameworks/Mpv.xcframework

framework=Frameworks/Mpv.xcframework/ios-arm64/Mpv.framework
[ -f "$framework/Mpv" ] || { echo "No device slice in Mpv.xcframework" >&2; exit 1; }
mkdir -p "$out"
rm -rf "$out/Mpv.framework"
cp -R "$framework" "$out/"
rm -rf "$out/Mpv.framework/Headers"
echo "$tag: $out/Mpv.framework"
