#!/usr/bin/env bash
# The standard range picture in the system video layer under Flutter's
# view: opens the DMG and plays a standard range video on the watch page
# twice (the smoke check in lib/app/smoke_check.dart, LUMTUB_SMOKE_HOLD
# seconds of playing measured): first as the app does, with the picture in
# the AVSampleBufferDisplayLayer under Flutter's view, then with
# LUMTUB_UNDER_WINDOW=0, with the picture in Flutter's texture. The player
# draws a pure green box over the picture (LUMTUB_SMOKE_SENTINEL=1).
# It passes when the first run went to the layer, its screen shows the
# video and the green box over it (Flutter's drawing on top, as the
# controls must be), and the second stayed in the texture. The CPU time and
# the frames Flutter drew in both are printed to compare.
#
#   under-window-check.sh <DMG> <output folder>
#
# FFMPEG names the ffmpeg that makes the video.
set -uo pipefail

dmg=$1
out=$2
mkdir -p "$out"
out=$(cd "$out" && pwd)

mount=$(mktemp -d)
hdiutil attach -nobrowse -readonly -mountpoint "$mount" "$dmg" > /dev/null
ditto "$mount/Lumtub.app" "$out/Lumtub.app"
hdiutil detach "$mount" > /dev/null
ffmpeg=${FFMPEG:-ffmpeg}
"$ffmpeg" -hide_banner -loglevel error -y -f lavfi -i testsrc2=size=1280x720:rate=30 -f lavfi -i sine=frequency=440 \
  -t 60 -c:v h264_videotoolbox -b:v 4M -c:a aac -shortest "$out/sdr.mp4" \
  || "$ffmpeg" -hide_banner -loglevel error -y -f lavfi -i testsrc2=size=1280x720:rate=30 -f lavfi -i sine=frequency=440 \
    -t 60 -c:v mpeg4 -q:v 4 -c:a aac -shortest "$out/sdr.mp4"

# Green, and the brightness spread, in the middle of the screen, where the
# video's box is (the picture read as BMP, Python's standard library only).
measure() {
  sips -s format bmp "$1" --out "$1.bmp" > /dev/null 2>&1 || { echo "0 0"; return; }
  python3 - "$1.bmp" <<'PY'
import struct, sys
data = open(sys.argv[1], 'rb').read()
offset = struct.unpack_from('<I', data, 10)[0]
width, height = struct.unpack_from('<ii', data, 18)
bits = struct.unpack_from('<H', data, 28)[0]
step = bits // 8
row = (width * step + 3) & ~3
top_down = height < 0
height = abs(height)
def pixel(x, y):
    line = y if top_down else height - 1 - y
    at = offset + line * row + x * step
    b, g, r = data[at], data[at + 1], data[at + 2]
    return r, g, b
green = 0
values = []
for i in range(60):
    for j in range(40):
        r, g, b = pixel(int(width * (0.15 + 0.7 * i / 60)), int(height * (0.15 + 0.7 * j / 40)))
        if g > 200 and r < 60 and b < 60:
            green += 1
        values.append((r + g + b) / 765)
mean = sum(values) / len(values)
spread = (sum((v - mean) ** 2 for v in values) / len(values)) ** 0.5
print(f'{green / 2400:.3f} {spread:.3f}')
PY
  rm -f "$1.bmp"
}

# One run; prints what the screen showed. $2: LUMTUB_UNDER_WINDOW.
run() {
  local name=$1 dir="$out/$1"
  mkdir -p "$dir"
  LUMTUB_SMOKE="$dir/result.json" LUMTUB_SMOKE_VIDEO="$out/sdr.mp4" LUMTUB_SMOKE_WATCH_PAGE=1 LUMTUB_SMOKE_HOLD=20 \
    LUMTUB_SMOKE_SENTINEL=1 LUMTUB_UNDER_WINDOW=$2 "$out/Lumtub.app/Contents/MacOS/Lumtub" > "$dir/stdout.txt" 2>&1 &
  local app=$! shot=0
  echo 0 > "$dir/best"
  for _ in $(seq 100); do
    kill -0 "$app" 2> /dev/null || break
    sleep 3
    shot=$((shot + 1))
    local picture
    picture="$dir/screen-$(printf %02d "$shot").png"
    screencapture -x "$picture" 2> /dev/null || continue
    read -r green spread < <(measure "$picture")
    echo "$name screen-$(printf %02d $shot): green $green, spread $spread"
    if awk -v g="$green" -v s="$spread" 'BEGIN { exit !(g > 0.02 && s > 0.08) }'; then echo 1 > "$dir/best"; fi
  done
  kill "$app" 2> /dev/null
  wait "$app"
  echo "$name exit $?"
  cp -r "$HOME/Library/Application Support/Lumtub/logs" "$dir/logs" 2> /dev/null || true
  echo "--- $name"
  grep -h "macOS: \|Smoke check: frames" "$dir/stdout.txt" "$dir"/logs/*.log 2> /dev/null | tail -n 20
}

run under-window ''
run texture 0
rm -rf "$out/Lumtub.app"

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
for label, result in (('under Flutter\'s view', under), ('in the texture', texture)):
    hold = ((result or {}).get('local') or {}).get('hold') or {}
    print(f"{label}: direct {hold.get('direct')}, CPU {hold.get('cpuPercent')}%, Flutter frames "
          f"{hold.get('flutterFrames')} (raster {hold.get('rasterMs')} ms), played {hold.get('played')} s")
local = (under or {}).get('local') or {}
direct = local.get('direct') is True and (local.get('hold') or {}).get('shownDirect') is True
texture_direct = ((texture or {}).get('local') or {}).get('direct') is True
texture_played = ((texture or {}).get('local') or {}).get('played') is True
seen = open(os.path.join(out, 'under-window', 'best')).read().strip() == '1'
if not (direct and seen and not texture_direct and texture_played):
    print(f'Under-window check failed: layer {direct}, video with the green box over it {seen}, '
          f'texture run direct {texture_direct}, played {texture_played}')
    sys.exit(1)
print('Under-window check passed')
PY
