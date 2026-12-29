#!/usr/bin/env bash
# Makes .android/python.aar (nsh.json `android.libraries`): the Flutter
# app's Python for yt-dlp, made by android/packaging/python.sh from the
# same pins (.github/pins.env: python.org's CPython for Android and the
# yt-dlp zip app, each checked against its SHA-256, yt-dlp's sums also
# against yt-dlp's signature), as an Android library: jni/<abi>/ holds the
# launcher libpython.so, CPython's libraries and the standard library
# (libpython.zip.so), assets/lumtub/ytdlp the yt-dlp zip app. PythonSetup
# (android/java) unpacks them.
#
#   android-python.sh <work folder> [abi ...]
#
# Needs ANDROID_NDK_HOME, the NDK's llvm-readelf on PATH and the pins in
# the environment, as python.sh does. Downloads are kept in
# <work folder>/downloads.
set -euo pipefail
here=$(cd "$(dirname "$0")" && pwd)
work=$1
shift
abis=("$@")
[ ${#abis[@]} -gt 0 ] || abis=(arm64-v8a x86_64)
out="$(cd "$here/.." && pwd)/.android/python.aar"
stage=$(mktemp -d)
trap 'rm -rf "$stage"' EXIT
mkdir -p "$stage/aar"
PYTHON_ABIS="${abis[*]}" PYTHON_JNI="$stage/aar/jni" YTDLP_OUT="$stage/aar/assets/lumtub/ytdlp" \
  "$here/../../android/packaging/python.sh" "$work"
for abi in "${abis[@]}"; do
  [ -f "$stage/aar/jni/$abi/libpython.so" ] || { echo "No Python for $abi" >&2; exit 1; }
done
cat > "$stage/aar/AndroidManifest.xml" <<'XML'
<?xml version="1.0" encoding="utf-8"?>
<manifest xmlns:android="http://schemas.android.com/apk/res/android" package="io.github.lumtub.python" />
XML
mkdir -p "$(dirname "$out")"
rm -f "$out"
(cd "$stage/aar" && zip -q -r -X "$out" AndroidManifest.xml jni assets)
echo "Python and yt-dlp for ${abis[*]}: $out ($(stat -c %s "$out") bytes)"
