#!/usr/bin/env bash
# Opens the DMG, starts the app inside it and checks that it starts: the
# app's start line ("Lumtub started", logged once the UI is mounted)
# appears in its log, no crash report of it is written, and its process
# still runs 20 seconds later. Leaves the logs, a picture of the screen and
# any crash report in the output folder, as the Flutter app's
# macos/packaging/smoke.sh does.
#
#   macos-start.sh <DMG> <output folder>
set -uo pipefail
dmg=$1
out=$2
mkdir -p "$out"
out=$(cd "$out" && pwd)
reports="$HOME/Library/Logs/DiagnosticReports"
mkdir -p "$reports"
marker="$out/.started"
touch "$marker"

mount=$(mktemp -d)
hdiutil attach -nobrowse -readonly -mountpoint "$mount" "$dmg" > /dev/null || exit 1
ditto "$mount/Lumtub.app" "$out/Lumtub.app"
hdiutil detach "$mount" > /dev/null
executable=$(/usr/libexec/PlistBuddy -c 'Print :CFBundleExecutable' "$out/Lumtub.app/Contents/Info.plist")
id=$(/usr/libexec/PlistBuddy -c 'Print :CFBundleIdentifier' "$out/Lumtub.app/Contents/Info.plist")

"$out/Lumtub.app/Contents/MacOS/$executable" > "$out/stdout.txt" 2>&1 &
app=$!
started=$(date +%s)

# The app's log files (NSH writes them under Application Support, in the
# app's data folder) and the unified log, where the runner also writes.
log_files() {
  find "$HOME/Library/Application Support" "$HOME/Library/Logs" -name '*.log*' -newer "$marker" 2> /dev/null
}

lines() {
  cat "$out/stdout.txt" 2> /dev/null
  log_files | while read -r file; do cat "$file"; done
  log show --last 10m --style compact --info --debug \
    --predicate "subsystem == \"$id\" OR process == \"$executable\"" 2> /dev/null
}

finish() {
  screencapture -x "$out/start.png" 2> /dev/null || true
  kill "$app" 2> /dev/null
  wait "$app" 2> /dev/null
  lines > "$out/log.txt"
  mkdir -p "$out/logs"
  log_files | while read -r file; do cp "$file" "$out/logs/"; done
  find "$reports" -newer "$marker" -name "$executable*" -exec cp {} "$out/" \; 2> /dev/null
  rm -rf "$out/Lumtub.app"
  tail -60 "$out/log.txt"
}
trap finish EXIT

crashed() {
  [ -n "$(find "$reports" -newer "$marker" -name "$executable*" 2> /dev/null)" ]
}

seen=
for _ in $(seq 1 90); do
  if crashed || ! kill -0 "$app" 2> /dev/null; then
    sleep 5
    echo "::error::Lumtub ended or crashed while starting"
    exit 1
  fi
  if lines | grep -q 'Lumtub started'; then
    seen=1
    break
  fi
  sleep 2
done
if [ -z "$seen" ]; then
  echo "::error::Lumtub did not log its start within three minutes"
  exit 1
fi
echo "Started in about $(($(date +%s) - started)) s"

# Still running, without a crash, after the first pages have loaded.
sleep 20
if crashed; then
  echo "::error::Lumtub crashed after starting"
  exit 1
fi
if ! kill -0 "$app" 2> /dev/null; then
  echo "::error::Lumtub is no longer running"
  exit 1
fi
echo "Lumtub started and keeps running"
