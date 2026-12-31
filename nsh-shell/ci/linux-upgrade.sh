#!/usr/bin/env bash
# Updates the released Flutter app to this one on the oldest Linux both run
# on, a fresh Ubuntu 22.04 with a desktop's libraries but no GTK 4, as that
# app does it itself: its AppImage is replaced by the new one. The released
# app runs first, so that it makes its data folder, gets
# review/upgrade-data.json and has kept all of it; afterwards this app must
# start and have the library and the settings, and what the released app
# kept is unchanged. (upgrade.sh looks at this app's pages on such data.)
# Then the release before this one, made with NSH too, is updated on the
# same data.
#
#   docker run … ubuntu:22.04 linux-upgrade.sh <released AppImage> <new AppImage> <last release's AppImage>
set -euo pipefail
old=$1
new=$2
last=$3
here=$(cd "$(dirname "$0")" && pwd)
work=$(mktemp -d)
export XDG_DATA_HOME="$work/share" LIBGL_ALWAYS_SOFTWARE=1 APPIMAGE_EXTRACT_AND_RUN=1
data="$XDG_DATA_HOME/lumtub"
log="$data/logs/lumtub.log"

export DEBIAN_FRONTEND=noninteractive
apt-get update > /dev/null
apt-get install -y --no-install-recommends xvfb xauth dbus file python3 libgtk-3-0 libgl1-mesa-dri libegl1 libgles2 \
  libasound2 libpulse0 fonts-dejavu-core > "$work/apt.log" 2>&1 || { tail "$work/apt.log"; exit 1; }
if ldconfig -p | grep libgtk-4; then
  echo "::error::GTK 4 is here, so the package's own is not tried"
  exit 1
fi

shown() { grep -cs 'First frame shown' "$log" || true; }

# Runs the AppImage until its log says once more that it has shown itself,
# and ten seconds longer for its saves.
run() {
  local before app
  before=$(shown)
  # In a process group of its own, so that the app ends with its bus.
  setsid xvfb-run -a -s "-screen 0 1600x1000x24" dbus-run-session -- "$work/Lumtub.AppImage" \
    > "$work/out.log" 2>&1 &
  app=$!
  for _ in $(seq 90); do
    if [ "$(shown)" != "$before" ]; then
      sleep 10
      if ! kill -0 "$app" 2> /dev/null; then
        local code=0
        wait "$app" || code=$?
        tail -n 40 "$work/out.log" "$log" || true
        echo "::error::It ended by itself with $code (128 and more: a crash)"
        exit 1
      fi
      kill -- "-$app"
      wait "$app" 2> /dev/null || true
      sleep 2
      return
    fi
    sleep 1
  done
  tail -n 40 "$work/out.log" "$log" || true
  echo "::error::It did not show itself in 90 seconds"
  exit 1
}

cp "$old" "$work/Lumtub.AppImage"
chmod +x "$work/Lumtub.AppImage"
run
python3 -I "$here/upgrade.py" seed "$data"
run
python3 -I "$here/upgrade.py" lists "$data" > "$work/before"
[ -s "$work/before" ]

# The new AppImage in the place of the one there.
update() {
  cp "$new" "$work/Lumtub.AppImage.update"
  chmod +x "$work/Lumtub.AppImage.update"
  mv "$work/Lumtub.AppImage.update" "$work/Lumtub.AppImage"
}

update
run
storage=$(find "$XDG_DATA_HOME" -name storage.json -o -name storage.log | head -1)
[ -n "$storage" ] || { echo "::error::This app kept no storage"; exit 1; }
python3 -I "$here/upgrade.py" check "$(dirname "$storage")"
python3 -I "$here/upgrade.py" lists "$data" | diff "$work/before" -

rm -rf "$(dirname "${storage:?}")"
cp "$last" "$work/Lumtub.AppImage"
chmod +x "$work/Lumtub.AppImage"
run
python3 -I "$here/upgrade.py" check "$(dirname "$storage")"
update
run
python3 -I "$here/upgrade.py" check "$(dirname "$storage")"
