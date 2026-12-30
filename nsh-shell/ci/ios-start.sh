#!/usr/bin/env bash
# Packages the app for the iOS simulator, installs and starts it there
# (`nsh package --target ios-simulator --run`, which boots an iPhone
# simulator) and checks that it starts: the app's start line ("Lumtub
# started", logged once the UI is mounted) appears in the unified log
# under the app's id, no crash report of it is written, and its process
# still runs a while later. Then starts it again to see that the page of
# the YouTube sign-in opens (an empty one, `ios_web_sign_in.rs`). Leaves the log and a picture of the screen in
# the output folder. The simulator build carries neither libmpv nor
# Python (both are built for devices only), so it checks the app, not
# playback.
#
#   ios-start.sh <app id> <output folder>
#
# Run from nsh-shell/, with nsh on PATH.
set -euo pipefail
id=$1
out=$2
case "$id" in
  *[!A-Za-z0-9.-]*|"") echo "Unexpected app id: $id" >&2; exit 1 ;;
esac
mkdir -p "$out"
reports="$HOME/Library/Logs/DiagnosticReports"
mkdir -p "$reports"
marker="$out/.started"
touch "$marker"
since=$(date '+%Y-%m-%d %H:%M:%S')

nsh package --target ios-simulator --id "$id" --out "$out/app" --run
started=$(date +%s)

# Everything since the first start: one reading can take a quarter of a
# minute on a busy machine, and "the last minutes" would lose the start.
lines() {
  xcrun simctl spawn booted log show --start "$since" --style compact --info --debug \
    --predicate "subsystem == \"$id\"" 2> /dev/null || true
}

# shellcheck disable=SC2329 # the trap calls it.
finish() {
  lines > "$out/log.txt"
  xcrun simctl io booted screenshot "$out/start.png" > /dev/null 2>&1 || true
  find "$reports" -newer "$marker" -name 'Lumtub*' -exec cp {} "$out/" \; 2> /dev/null || true
  tail -120 "$out/log.txt" || true
  for shot in running start; do
    sips -Z 700 -s format jpeg -s formatOptions 45 "$out/$shot.png" --out "$out/$shot.jpg" > /dev/null 2>&1 || true
    echo "SHOT $shot $(base64 < "$out/$shot.jpg" | tr -d '\n')"
  done
}
trap finish EXIT

crashed() {
  [ -n "$(find "$reports" -newer "$marker" -name 'Lumtub*' 2> /dev/null)" ]
}

running() {
  xcrun simctl spawn booted launchctl list 2> /dev/null |
    awk -v id="UIKitApplication:$id" 'index($3, id) == 1 && $1 ~ /^[0-9]+$/ { found = 1 } END { exit !found }'
}

seen=
for _ in $(seq 1 90); do
  if crashed; then
    echo "::error::$id crashed while starting"
    exit 1
  fi
  if lines | grep -q 'Lumtub started'; then
    seen=1
    break
  fi
  sleep 2
done
if [ -z "$seen" ]; then
  echo "::error::$id did not log its start within three minutes"
  exit 1
fi
echo "Started in about $(( $(date +%s) - started )) s"

# Still running, without a crash, after the first pages have loaded.
sleep 20
if crashed; then
  echo "::error::$id crashed after starting"
  exit 1
fi
if ! running; then
  echo "::error::$id is no longer running"
  exit 1
fi
echo "$id started and keeps running"

xcrun simctl io booted screenshot "$out/running.png" > /dev/null 2>&1 || true
xcrun simctl terminate booted "$id"
SIMCTL_CHILD_LUMTUB_NSH_CHECK_SIGN_IN=1 xcrun simctl launch booted "$id"
until=$(( $(date +%s) + 300 ))
while [ "$(date +%s)" -lt "$until" ]; do
  now=$(lines)
  if grep -q 'The sign-in page is open' <<< "$now"; then
    echo "The sign-in page opens"
    exit 0
  fi
  if grep -q 'The sign-in page \(could not open\|found no window\)' <<< "$now"; then
    break
  fi
  sleep 2
done
echo "::error::The YouTube sign-in's page did not open"
exit 1
