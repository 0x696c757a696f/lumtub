#!/usr/bin/env bash
# The standard range picture under the window on Wayland: starts the
# AppImage on a headless sway (wlroots) and plays a standard range video on
# the watch page twice (the smoke check in lib/app/smoke_check.dart,
# LUMTUB_SMOKE_HOLD seconds of playing measured): first as the app does,
# with the picture in an 8-bit subsurface under the window, then with
# LUMTUB_UNDER_WINDOW=0, with the picture in Flutter's texture. The player
# draws a pure green box over the picture (LUMTUB_SMOKE_SENTINEL=1).
# It passes when the first run went to the subsurface, its screen shows
# the video and the green box over it (Flutter's drawing on top, as the
# controls must be), and the second stayed in the texture. The CPU time
# and the frames Flutter drew in both are printed to compare.
#
#   under-window-check.sh <AppImage> <output folder>   (sway and grim on PATH)
set -uo pipefail

appimage=$(realpath "$1")
out=$2
mkdir -p "$out"
out=$(cd "$out" && pwd)

# Moving colour bars, standard range H.264.
ffmpeg -hide_banner -loglevel error -y -f lavfi -i testsrc2=size=1280x720:rate=30 -f lavfi -i sine=frequency=440 \
  -t 60 -c:v libx264 -preset ultrafast -pix_fmt yuv420p -c:a aac -shortest "$out/sdr.mp4"

mkdir -p "$out/runtime"
chmod 700 "$out/runtime"
export XDG_RUNTIME_DIR="$out/runtime"
cat > "$out/sway.conf" <<'CONF'
output HEADLESS-1 resolution 1600x1000 scale 1 bg #602080 solid_color
default_border none
CONF
WLR_BACKENDS=headless WLR_LIBINPUT_NO_DEVICES=1 WLR_RENDERER=pixman sway -c "$out/sway.conf" > "$out/sway.txt" 2>&1 &
compositor=$!
socket=
for _ in $(seq 1 50); do
  for candidate in "$XDG_RUNTIME_DIR"/wayland-*; do
    case "$candidate" in
      *.lock | *'wayland-*') ;;
      *) socket=$(basename "$candidate") && break ;;
    esac
  done
  [ -n "$socket" ] && break
  sleep 0.2
done
if [ -z "$socket" ]; then
  echo "sway did not start:"
  cat "$out/sway.txt"
  exit 1
fi
export WAYLAND_DISPLAY=$socket GDK_BACKEND=wayland LIBGL_ALWAYS_SOFTWARE=1

# Green, and the brightness spread, in the middle of the screen, where the
# video's box is; then a coarse map of the screen.
measure() {
  python3 - "$1" <<'PY'
import sys
from PIL import Image
im = Image.open(sys.argv[1]).convert('RGB')
w, h = im.size
green = 0
values = []
for i in range(60):
    for j in range(40):
        r, g, b = im.getpixel((int(w * (0.15 + 0.7 * i / 60)), int(h * (0.15 + 0.7 * j / 40))))
        if g > 200 and r < 60 and b < 60:
            green += 1
        values.append((r + g + b) / 765)
mean = sum(values) / len(values)
spread = (sum((v - mean) ** 2 for v in values) / len(values)) ** 0.5
print(f'{green / 2400:.3f} {spread:.3f}')
PY
}

# One run; prints what the screen showed. $2: LUMTUB_UNDER_WINDOW.
run() {
  local name=$1 dir="$out/$1"
  mkdir -p "$dir/home"
  HOME="$dir/home" LANG=en_US.UTF-8 APPIMAGE_EXTRACT_AND_RUN=1 LUMTUB_SMOKE="$dir/result.json" \
    LUMTUB_SMOKE_VIDEO="$out/sdr.mp4" LUMTUB_SMOKE_WATCH_PAGE=1 LUMTUB_SMOKE_HOLD=20 LUMTUB_SMOKE_SENTINEL=1 \
    LUMTUB_UNDER_WINDOW=$2 timeout 300 stdbuf -oL -eL "$appimage" > "$dir/stdout.txt" 2>&1 &
  local app=$! shot=0
  echo 0 > "$dir/best"
  while kill -0 "$app" 2> /dev/null; do
    sleep 3
    shot=$((shot + 1))
    local picture
    picture="$dir/screen-$(printf %02d "$shot").png"
    grim "$picture" 2> /dev/null || continue
    read -r green spread < <(measure "$picture")
    echo "$name screen-$(printf %02d $shot): green $green, spread $spread"
    # A frame with the moving picture and the green box over it.
    if awk -v g="$green" -v s="$spread" 'BEGIN { exit !(g > 0.02 && s > 0.08) }'; then echo 1 > "$dir/best"; fi
  done
  wait "$app"
  echo "$name exit $?"
  cp -r "$dir/home/.local/share/lumtub/logs" "$dir/logs" 2> /dev/null || true
  rm -rf "${dir:?}/home"
  echo "--- $name"
  grep -h "DirectVideo\|Linux: \|Smoke check: frames" "$dir/stdout.txt" "$dir"/logs/*.log 2> /dev/null | tail -n 20
}

run under-window ''
run texture 0
kill "$compositor" 2> /dev/null
wait "$compositor" 2> /dev/null

python3 - "$out" <<'PY'
import json, os, sys
out = sys.argv[1]
def load(name):
    try:
        with open(os.path.join(out, name, 'result.json')) as f:
            return json.load(f)
    except Exception:
        return None
under, texture = load('under-window'), load('texture')
print('--- what playing cost (20 s on the watch page)')
for label, result in (('under the window', under), ('in the texture', texture)):
    hold = ((result or {}).get('local') or {}).get('hold') or {}
    print(f"{label}: direct {hold.get('direct')}, CPU {hold.get('cpuPercent')}%, Flutter frames "
          f"{hold.get('flutterFrames')} (raster {hold.get('rasterMs')} ms), played {hold.get('played')} s")
local = (under or {}).get('local') or {}
direct = local.get('direct') is True and (local.get('hold') or {}).get('shownDirect') is True
texture_direct = ((texture or {}).get('local') or {}).get('direct') is True
texture_played = ((texture or {}).get('local') or {}).get('played') is True
seen = open(os.path.join(out, 'under-window', 'best')).read().strip() == '1'
first = 'first frame on the standard range subsurface' in open(os.path.join(out, 'under-window', 'stdout.txt'), errors='replace').read()
if not (direct and first and seen and not texture_direct and texture_played):
    print(f'Under-window check failed: subsurface {direct}, first frame {first}, '
          f'video with the green box over it {seen}, texture run direct {texture_direct}, played {texture_played}')
    sys.exit(1)
print('Under-window check passed')
PY
