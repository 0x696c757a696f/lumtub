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

# What the release's lists hold.
lists() {
  python3 - "$data" << 'PY'
import pathlib, sqlite3, sys
root = pathlib.Path(sys.argv[1])
database = sqlite3.connect(root / "data/lumtub.db")
for row in database.execute("SELECT list, key, body FROM entry ORDER BY list, pos"):
    print(row)
PY
}

old_app 1
python3 - "$data" review/upgrade-data.json << 'PY'
import json, pathlib, sqlite3, sys
root = pathlib.Path(sys.argv[1])
given = json.loads(pathlib.Path(sys.argv[2]).read_text())
with sqlite3.connect(root / "data/lumtub.db") as database:
    database.executemany(
        "INSERT INTO entry(list, key, pos, body) VALUES (?, ?, ?, ?)",
        [(name, key, at, json.dumps(body)) for at, (name, key, body) in enumerate(given["entry"])],
    )
for name, body in given["files"].items():
    (root / name).write_text(json.dumps(body))
PY
old_app 2

lists > "$work/before"
[ -s "$work/before" ]
XDG_DATA_HOME="$work/share" LD_LIBRARY_PATH="$libmpv" LUMTUB_NSH_NO_HARDWARE=1 \
  nsh test review/upgrade.test.tsx --target linux
lists | diff "$work/before" -
