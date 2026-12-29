#!/usr/bin/env bash
# Checks that what a user has in the released Flutter app is there after the
# update to this one: starts the release's AppImage so that it makes its data
# folder, puts review/upgrade-data.json into it, starts it again so that it
# has read and kept all of it, then runs review/upgrade.test.tsx on the same
# folder. The release's own lists must be the same afterwards.
#
#   upgrade.sh <AppImage> <libmpv folder>    from nsh-shell, with nsh on the
#                                            PATH, in a window system (xvfb-run)
set -euo pipefail

image=$(realpath "${1:?the AppImage of the release}")
libmpv=${2:?the folder with libmpv}
work=$(mktemp -d)
trap 'rm -rf "$work"' EXIT
data="$work/share/lumtub"
log="$data/logs/lumtub.log"

(cd "$work" && chmod +x "$image" && "$image" --appimage-extract > /dev/null)

# Runs the released app until it has shown itself [1] times, and a few
# seconds more for its saves.
old_app() {
  # In a process group of its own, so that the app ends with its bus.
  XDG_DATA_HOME="$work/share" LIBGL_ALWAYS_SOFTWARE=1 \
    setsid dbus-run-session -- "$work/squashfs-root/AppRun" \
    > "$work/old.log" 2>&1 &
  local app=$!
  for _ in $(seq 60); do
    if [ "$(grep -cs 'First frame shown' "$log")" = "$1" ]; then
      sleep 5
      kill -- "-$app"
      wait "$app" 2> /dev/null || true
      return
    fi
    sleep 1
  done
  tail -n 40 "$work/old.log" "$log" || true
  echo "::error::The released app did not start"
  exit 1
}

old_app 1
python3 -I ci/upgrade.py seed "$data"
old_app 2

python3 -I ci/upgrade.py lists "$data" > "$work/before"
[ -s "$work/before" ]
XDG_DATA_HOME="$work/share" LD_LIBRARY_PATH="$libmpv" LUMTUB_NSH_NO_HARDWARE=1 \
  nsh test review/upgrade.test.tsx --target linux
python3 -I ci/upgrade.py lists "$data" | diff "$work/before" -
