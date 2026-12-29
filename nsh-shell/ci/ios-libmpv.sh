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
work=$(mktemp -d)
trap 'rm -rf "$work"' EXIT
# The pinned build, while lumtub-media-builds still has it (older releases
# are pruned there); else the one built before, else built here.
if [ "$tag" = "$IOS_LIBMPV_RELEASE" ] &&
  curl -fsSL --retry 3 --retry-delay 10 --retry-all-errors -o "$work/libmpv.tar.gz" \
    "https://github.com/0x696c757a696f/lumtub-media-builds/releases/download/$tag/$tag.tar.gz"; then
  echo "$IOS_LIBMPV_SHA256  $work/libmpv.tar.gz" | shasum -a 256 -c -
  rm -rf .libmpv
  mkdir -p .libmpv
  tar -xzf "$work/libmpv.tar.gz" -C .libmpv
elif [ -f .libmpv/libmpv.a ]; then
  echo "No $IOS_LIBMPV_RELEASE to download for recipe $tag. Using the one built before."
else
  echo "No $IOS_LIBMPV_RELEASE to download for recipe $tag. Building it here."
  # Meson and Ninja from PyPI, pinned: Homebrew's meson drags in a new
  # Python whose link step fails on the runners.
  if ! command -v meson >/dev/null || ! command -v ninja >/dev/null; then
    cat > "$work/requirements.txt" <<'PINNED'
meson==1.8.2 --hash=sha256:274b49dbe26e00c9a591442dd30f4ae9da8ce11ce53d0f4682cd10a45d50f6fd
ninja==1.13.0 --hash=sha256:fa2a8bfc62e31b08f83127d1613d10821775a0eb334197154c4d6067b7068ff1
PINNED
    python3 -m pip install --user --break-system-packages --require-hashes --only-binary=:all: \
      -r "$work/requirements.txt"
    PATH="$(python3 -m site --user-base)/bin:$PATH"
    export PATH
  fi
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
