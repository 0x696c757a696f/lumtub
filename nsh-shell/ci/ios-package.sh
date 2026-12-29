#!/usr/bin/env bash
# Finishes the app `nsh package --target ios` made and packs it in an IPA
# for sideloading, as the Flutter app's ios/packaging/package.sh does:
# libmpv (Mpv.framework, from ios-libmpv.sh) and Python with yt-dlp
# (ios/packaging/python.sh: yt-dlp runs inside the app, which may not
# start other programs) in its Frameworks folder, the licences and the
# fonts libmpv draws subtitles in. The core is linked into the app's
# executable, so there is no LumtubCore.framework.
#
#   ios-package.sh <Lumtub.app> <Mpv.framework> <work folder> <ipa> [tipa]
#
# Without an Apple developer account the app is signed ad hoc only:
# SideStore, AltStore and Sideloadly sign it again with the user's own
# Apple ID. With [tipa] the same app is packed once more for TrollStore,
# signed with ios/packaging/trollstore.entitlements (VideoToolbox's VP9
# and AV1 decoders before iOS 26.2), as the Flutter app's .tipa is.
set -euo pipefail
app=$1
mpv=$2
work=$3
ipa=$4
tipa=${5:-}
here=$(cd "$(dirname "$0")" && pwd)
root=$(cd "$here/../.." && pwd)
executable=$(/usr/libexec/PlistBuddy -c 'Print :CFBundleExecutable' "$app/Info.plist")
lipo -info "$app/$executable"

mkdir -p "$app/Frameworks"
rm -rf "$app/Frameworks/Mpv.framework"
cp -R "$mpv" "$app/Frameworks/"

"$root/ios/packaging/python.sh" "$app" "$work"

# Python imports each compiled module through the framework its .fwork
# file names; one that is missing fails yt-dlp's start on the device, which
# the simulator build (no Python) cannot show.
fworks=0
while IFS= read -r fwork; do
  fworks=$((fworks + 1))
  [ -f "$app/$(cat "$fwork")" ] || { echo "::error::$fwork names a missing $(cat "$fwork")"; exit 1; }
done < <(find "$app/python" -name '*.fwork')
[ "$fworks" -gt 0 ] || { echo "::error::Python has no compiled modules"; exit 1; }
echo "Python's $fworks compiled modules are all in Frameworks"

cp "$root/LICENSE" "$root/NOTICE" "$app/"
rm -rf "$app/SubtitleFonts"
mkdir "$app/SubtitleFonts"
# libmpv is given these fonts alone, so the Chinese face is among them
# (10.6 MB): asking Core Text for one stalled playback for seconds.
cp "$root/ios/packaging/subtitle-fonts"/*.[ot]tf "$root/assets/fonts/NotoSansSC-Regular.ttf" \
  "$app/SubtitleFonts/"

# Python's modules are frameworks too (python.sh): each is signed before
# the app, whose signature seals them.
for binary in "$app/Frameworks/"*.framework; do
  name=$(/usr/libexec/PlistBuddy -c 'Print :CFBundleExecutable' "$binary/Info.plist")
  lipo -info "$binary/$name"
  codesign --force --sign - "$binary"
done
codesign --force --sign - "$app"
codesign --verify --deep --strict "$app"

# Packs the app as it is now signed into [1].
pack() {
  local stage out
  stage=$(mktemp -d)
  mkdir "$stage/Payload"
  cp -R "$app" "$stage/Payload/"
  rm -f "$1"
  out=$(cd "$(dirname "$1")" && pwd)/$(basename "$1")
  (cd "$stage" && zip -qry "$out" Payload)
  rm -rf "$stage"
  ls -l "$1"
}
pack "$ipa"

if [ -n "$tipa" ]; then
  codesign --force --sign - --entitlements "$root/ios/packaging/trollstore.entitlements" "$app"
  codesign --verify --deep --strict "$app"
  pack "$tipa"
fi
