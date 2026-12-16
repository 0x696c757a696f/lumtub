#!/usr/bin/env bash
# Makes .android/libmpv.aar (nsh.json `android.libraries`): the Flutter
# app's Android libmpv, the lumtub-media-builds release and checksums that
# vendor/media_kit_libs_android_video/android/build.gradle pins (moved by
# .github/scripts/upstream.py), as an Android library whose jni/<abi>/
# holds libmpv.so for each ABI given (default: arm64-v8a x86_64). The
# release's jars also carry media_kit's JNI helper, which this app does
# not use.
#
#   android-libmpv.sh [abi ...]
set -euo pipefail
here=$(cd "$(dirname "$0")" && pwd)
gradle="$here/../../vendor/media_kit_libs_android_video/android/build.gradle"
out="$here/../.android/libmpv.aar"
abis=("$@")
[ ${#abis[@]} -gt 0 ] || abis=(arm64-v8a x86_64)

release=$(sed -n 's/^ *def libmpvRelease = "\([^"]*\)".*/\1/p' "$gradle")
case "$release" in
  libmpv-*) ;;
  *) echo "No libmpv release in $gradle" >&2; exit 1 ;;
esac
case "$release" in
  *[!A-Za-z0-9._-]*) echo "Unexpected release name: $release" >&2; exit 1 ;;
esac

work=$(mktemp -d)
trap 'rm -rf "$work"' EXIT
mkdir -p "$work/aar"
for abi in "${abis[@]}"; do
  case "$abi" in
    arm64-v8a|armeabi-v7a|x86_64) ;;
    *) echo "Unknown ABI: $abi" >&2; exit 1 ;;
  esac
  sum=$(sed -n "s/^ *\"$abi\": \"\([0-9a-f]\{64\}\)\".*/\1/p" "$gradle")
  [ -n "$sum" ] || { echo "No checksum for $abi in $gradle" >&2; exit 1; }
  name="libmpv-android-$abi-$release.jar"
  curl -fsSL --retry 5 --retry-delay 10 --retry-all-errors -o "$work/$name" \
    "https://github.com/0x696c757a696f/lumtub-media-builds/releases/download/$release/$name"
  echo "$sum  $work/$name" | sha256sum -c -
  mkdir -p "$work/aar/jni/$abi"
  unzip -q -j "$work/$name" "lib/$abi/libmpv.so" -d "$work/aar/jni/$abi"
  rm "$work/$name"
done
cat > "$work/aar/AndroidManifest.xml" <<'XML'
<?xml version="1.0" encoding="utf-8"?>
<manifest xmlns:android="http://schemas.android.com/apk/res/android" package="io.github.lumtub.libmpv" />
XML
mkdir -p "$(dirname "$out")"
rm -f "$out"
(cd "$work/aar" && zip -q -r -X "$out" AndroidManifest.xml jni)
echo "$release for ${abis[*]}: $out"
