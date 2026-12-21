#!/usr/bin/env bash
# Finishes the app `nsh package --target ios` made and packs it in an IPA
# for sideloading, as the Flutter app's ios/packaging/package.sh does:
# libmpv (Mpv.framework, from ios-libmpv.sh) and Python with yt-dlp
# (ios/packaging/python.sh: yt-dlp runs inside the app, which may not
# start other programs) in its Frameworks folder, the licences and the
# fonts libmpv draws subtitles in. The core is linked into the app's
# executable, so there is no LumtubCore.framework.
#
#   ios-package.sh <Lumtub.app> <Mpv.framework> <work folder> <ipa>
#
# Without an Apple developer account the app is signed ad hoc only:
# SideStore, AltStore and Sideloadly sign it again with the user's own
# Apple ID.
set -euo pipefail
app=$1
mpv=$2
work=$3
ipa=$4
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
cp "$root/ios/packaging/subtitle-fonts"/*.[ot]tf "$app/SubtitleFonts/"

# Python's modules are frameworks too (python.sh): each is signed before
# the app, whose signature seals them.
for binary in "$app/Frameworks/"*.framework; do
  name=$(/usr/libexec/PlistBuddy -c 'Print :CFBundleExecutable' "$binary/Info.plist")
  lipo -info "$binary/$name"
  codesign --force --sign - "$binary"
done
codesign --force --sign - "$app"
codesign --verify --deep --strict "$app"

stage=$(mktemp -d)
trap 'rm -rf "$stage"' EXIT
mkdir "$stage/Payload"
cp -R "$app" "$stage/Payload/"
rm -f "$ipa"
ipa_path=$(cd "$(dirname "$ipa")" && pwd)/$(basename "$ipa")
(cd "$stage" && zip -qry "$ipa_path" Payload)
ls -l "$ipa"
