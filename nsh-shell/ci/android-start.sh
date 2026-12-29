#!/usr/bin/env bash
# Installs the APK on the running emulator or device, starts it from the
# launcher and checks that it starts: the app's start line ("Lumtub
# started", logged once the UI is mounted) appears in the log, no crash of
# the app is logged, and its process still runs a while later. Leaves the
# log and a picture of the screen in the output folder.
#
#   android-start.sh <apk> <application id> <output folder>
set -euo pipefail
apk=$1
package=$2
out=$3
case "$package" in
  *[!A-Za-z0-9._]*|"") echo "Unexpected application id: $package" >&2; exit 1 ;;
esac
mkdir -p "$out"

adb wait-for-device
adb install -r "$apk"
adb logcat -c
adb logcat -b crash -c || true
started=$(date +%s)
adb shell monkey -p "$package" -c android.intent.category.LAUNCHER 1 > /dev/null

finish() {
  adb logcat -d > "$out/logcat.txt" || true
  adb logcat -d -b crash > "$out/crash.txt" || true
  adb exec-out screencap -p > "$out/start.png" || true
  # The app's own lines (NSH logs under the tag nsh), for the job's log.
  grep -E ' nsh *:' "$out/logcat.txt" | tail -60 || true
}
trap finish EXIT

crashed() {
  adb logcat -d -b crash | grep -q -F "$package" ||
    adb logcat -d | grep -E 'FATAL EXCEPTION|Fatal signal|ANR in' | grep -q -F "$package"
}

seen=
for _ in $(seq 1 90); do
  if crashed; then
    echo "::error::$package crashed while starting"
    exit 1
  fi
  if adb logcat -d -s nsh:I | grep -q 'Lumtub started'; then
    seen=1
    break
  fi
  sleep 2
done
if [ -z "$seen" ]; then
  echo "::error::$package did not log its start within three minutes"
  exit 1
fi
echo "Started in about $(( $(date +%s) - started )) s"

# Still running, without a crash, after the first pages have loaded.
sleep 20
if crashed; then
  echo "::error::$package crashed after starting"
  exit 1
fi
if ! adb shell pidof "$package" > /dev/null; then
  echo "::error::$package is no longer running"
  exit 1
fi
echo "$package started and keeps running"
