#!/usr/bin/env bash
# Makes .android/lumtub-java.jar (nsh.json `android.libraries`): the app's
# own Java in android/java (the playback service and media session, picture
# in picture, Python for yt-dlp), compiled against the SDK's android.jar.
# NSH turns it into dex with the runtime's; the Rust extension calls it
# through JNI and hears it through broadcasts.
#
#   android-java.sh <android.jar>
set -euo pipefail
here=$(cd "$(dirname "$0")" && pwd)
android_jar=$1
[ -f "$android_jar" ] || { echo "No android.jar at $android_jar" >&2; exit 1; }
out="$(cd "$here/.." && pwd)/.android/lumtub-java.jar"
work=$(mktemp -d)
trap 'rm -rf "$work"' EXIT
find "$here/../android/java" -name '*.java' > "$work/sources"
javac --release 8 -Xlint:deprecation,unchecked -Xlint:-options -cp "$android_jar" -d "$work/classes" "@$work/sources"
mkdir -p "$(dirname "$out")"
rm -f "$out"
jar --create --file "$out" -C "$work/classes" .
echo "$(wc -l < "$work/sources") Java sources: $out"
