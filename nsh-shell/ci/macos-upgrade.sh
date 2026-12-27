#!/usr/bin/env bash
# Updates the released Flutter app to this one on a Mac, as that app does it
# itself (lib/app_updater.dart, replaceMacApp): its bundle is replaced by
# the one in the new disk image. The released app runs first, so that it
# makes its data folder, gets review/upgrade-data.json and has kept all of
# it; afterwards this app must start and have the library and the settings,
# and what the released app kept is unchanged.
#
#   macos-upgrade.sh <released DMG> <new DMG>    on a Mac without Lumtub
set -euo pipefail
old=$1
new=$2
here=$(cd "$(dirname "$0")" && pwd)
support="$HOME/Library/Application Support"
data="$support/Lumtub"
log="$data/logs/lumtub.log"
work=$(mktemp -d)
app="$work/Lumtub.app"
trap 'rm -rf "${work:?}"' EXIT

# Copies the app of the disk image [1] to [2].
unpack() {
  mkdir -p "$work/mount"
  hdiutil attach -nobrowse -readonly -noautoopen -mountpoint "$work/mount" "$1" > /dev/null
  ditto "$work/mount"/*.app "$2"
  hdiutil detach -force "$work/mount" > /dev/null
}

shown() { grep -cs 'First frame shown' "$log" || true; }

# Runs the app until its log says once more that it has shown itself, and
# ten seconds longer for its saves.
run() {
  local before executable pid
  before=$(shown)
  executable=$(/usr/libexec/PlistBuddy -c 'Print :CFBundleExecutable' "$app/Contents/Info.plist")
  "$app/Contents/MacOS/$executable" > "$work/out.log" 2>&1 &
  pid=$!
  for _ in $(seq 120); do
    if [ "$(shown)" != "$before" ]; then
      sleep 10
      kill "$pid"
      wait "$pid" 2> /dev/null || true
      return
    fi
    sleep 1
  done
  tail -n 40 "$work/out.log" "$log" || true
  echo "::error::$executable of $app did not show itself in two minutes"
  exit 1
}

[ ! -e "$data" ] || { echo "Lumtub has data here already" >&2; exit 1; }
unpack "$old" "$app"
run
python3 -I "$here/upgrade.py" seed "$data"
run
python3 -I "$here/upgrade.py" lists "$data" > "$work/before"
[ -s "$work/before" ]

unpack "$new" "$app.update"
mv "$app" "$app.old"
mv "$app.update" "$app"
run
storage=$(find "$support" -name storage.json -o -name storage.log | head -1)
[ -n "$storage" ] || { echo "::error::This app kept no storage"; exit 1; }
python3 -I "$here/upgrade.py" check "$(dirname "$storage")"
python3 -I "$here/upgrade.py" lists "$data" | diff "$work/before" -
