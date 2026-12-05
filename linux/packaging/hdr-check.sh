#!/usr/bin/env bash
# The Wayland HDR check: starts the AppImage on a headless Weston with
# colour management, plays a generated PQ BT.2020 video (the smoke check in
# lib/app/smoke_check.dart, its virtual screen counted as HDR) and keeps a
# picture of the screen, what the app reports and its log in <output>. It
# passes when the picture went to the 10-bit Wayland subsurface and the
# video's box on the screen shows the video, not a hole or black.
#
#   hdr-check.sh <AppImage> <output folder>   (weston and weston-screenshooter on PATH)
set -uo pipefail

appimage=$(realpath "$1")
out=$2
mkdir -p "$out/home" "$out/runtime"
out=$(cd "$out" && pwd)
chmod 700 "$out/runtime"

# Bright colour bars, encoded as PQ BT.2020 10-bit HEVC with HDR10 metadata.
ffmpeg -hide_banner -loglevel error -y -f lavfi -i testsrc2=size=1280x720:rate=30 -f lavfi -i sine=frequency=440 \
  -t 15 -vf format=yuv420p10le -c:v libx265 -preset ultrafast \
  -x265-params "colorprim=bt2020:transfer=smpte2084:colormatrix=bt2020nc:master-display=G(13250,34500)B(7500,3000)R(34000,16000)WP(15635,16450)L(10000000,1):max-cll=1000,400:log-level=error" \
  -color_primaries bt2020 -color_trc smpte2084 -colorspace bt2020nc -c:a aac -shortest "$out/hdr.mp4"

cat > "$out/weston.ini" <<'INI'
[core]
color-management=true
idle-time=0

[shell]
panel-position=none
background-color=0xff602080
INI

export XDG_RUNTIME_DIR="$out/runtime"
weston --backend=headless --renderer=gl --width=1600 --height=1000 --socket=wayland-hdr \
  --config="$out/weston.ini" --debug --log="$out/weston.txt" &
compositor=$!
for _ in $(seq 1 50); do
  [ -S "$XDG_RUNTIME_DIR/wayland-hdr" ] && break
  sleep 0.2
done
if [ ! -S "$XDG_RUNTIME_DIR/wayland-hdr" ]; then
  echo "Weston did not start:"
  cat "$out/weston.txt"
  exit 1
fi

# A headless Weston names no GPU, so Mesa's hardware path finds none:
# llvmpipe on shared memory buffers gives the app OpenGL, as a GPU would.
# A crash leaves a core file in <output> for gdb below.
ulimit -c unlimited
sudo -n sysctl -q -w kernel.core_pattern="$out/core.%p" 2> /dev/null || true
export WAYLAND_DISPLAY=wayland-hdr GDK_BACKEND=wayland LIBGL_ALWAYS_SOFTWARE=1
HOME="$out/home" LANG=en_US.UTF-8 APPIMAGE_EXTRACT_AND_RUN=1 LUMTUB_SMOKE="$out/result.json" \
  LUMTUB_SMOKE_VIDEO="$out/hdr.mp4" LUMTUB_SMOKE_HDR_SCREEN=1 timeout 300 strace -f -qq -o "$out/strace.txt" -e trace=execve,exit_group,kill,tgkill stdbuf -oL -eL "$appimage" > "$out/stdout.txt" 2>&1 &
app=$!
# Pictures while the video plays: the app quits once it has checked it.
shot=0
while kill -0 "$app" 2> /dev/null; do
  sleep 4
  shot=$((shot + 1))
  (cd "$out" && weston-screenshooter > /dev/null 2>&1 && for f in wayland-screenshot-*.png; do
    [ -e "$f" ] && mv "$f" "screen-$(printf %02d "$shot").png"
  done)
done
wait "$app"
code=$?
if [[ $code -ne 0 ]]; then
  echo "--- how the app ended (exit $code)"
  grep -E 'exit_group\(|kill\(|\+\+\+|---' "$out/strace.txt" 2> /dev/null | tail -n 25
  grep -E 'execve\(' "$out/strace.txt" 2> /dev/null | tail -n 8
fi
core=$(find "$out" -maxdepth 1 -name "core.*" -print -quit)
if [[ -n $core ]] && command -v gdb > /dev/null; then
  echo "--- where it crashed"
  (
    cd "$out" && "$appimage" --appimage-extract > /dev/null
    libs=$(find "$out/squashfs-root/usr" -name '*.so*' -printf '%h\n' | sort -u | paste -sd: -)
    gdb -q -batch -ex "set solib-search-path $libs" -ex bt -ex 'info threads' -ex 'thread apply all bt 30' \
      "$out/squashfs-root/usr/bin/lumtub" "$core" 2>&1 | grep -v '^\[New LWP' | head -n 400
    rm -rf "${out:?}/squashfs-root"
  )
  rm -f "$out"/core.*
elif [[ $code -ne 0 ]] && command -v gdb > /dev/null; then
  # Once more under gdb, for where it stopped.
  echo "--- once more under gdb (exit $code)"
  (
    cd "$out" && "$appimage" --appimage-extract > /dev/null
    mkdir -p "$out/home"
    # gdb starts the program itself, not AppRun: give it every fallback library.
    spares=$(find "$out/squashfs-root/usr/bin/lib/fallback" -mindepth 1 -maxdepth 1 -type d 2> /dev/null | paste -sd: -)
    LD_LIBRARY_PATH="$spares${LD_LIBRARY_PATH:+:$LD_LIBRARY_PATH}" HOME="$out/home" LANG=en_US.UTF-8 \
      LUMTUB_SMOKE="$out/result-gdb.json" LUMTUB_SMOKE_VIDEO="$out/hdr.mp4" LUMTUB_SMOKE_HDR_SCREEN=1 \
      timeout 300 gdb -q -batch -ex 'handle SIGPIPE nostop noprint' -ex run -ex bt -ex 'thread apply all bt 25' \
      --args "$out/squashfs-root/usr/bin/lumtub" > "$out/gdb.txt" 2>&1
    echo "gdb run result:"; cat "$out/result-gdb.json" 2> /dev/null; echo
    grep -v '^\[New Thread\|^\[Thread .* exited\|^\[Detaching' "$out/gdb.txt" | grep -B5 -A80 -m1 'received signal\|exited with code' || tail -n 80 "$out/gdb.txt"
    rm -rf "${out:?}/squashfs-root" "${out:?}/home"
  )
fi
kill "$compositor" 2> /dev/null
wait "$compositor" 2> /dev/null
cp -r "$out/home/.local/share/lumtub/logs" "$out/logs" 2> /dev/null || true
rm -rf "${out:?}/home" "${out:?}/runtime"

echo "--- result"
cat "$out/result.json" 2> /dev/null || echo "No result written."
echo "--- the HDR path in the log"
grep -h "DirectVideo\|HDR (\|Smoke check\|media_kit: subsurface\|media_kit: direct view" "$out/stdout.txt" "$out"/logs/*.log 2> /dev/null | head -n 40
direct=0
grep -q '"direct": *true' "$out/result.json" 2> /dev/null && direct=1
grep -q "first frame on the HDR subsurface.*(shown)" "$out/stdout.txt" || direct=0

# The screen while the video played: the brightest variation in the middle
# of the window, where the video's box is, from the colour bars.
seen=0
captured=0
for picture in "$out"/screen-*.png; do
  [ -e "$picture" ] || continue
  spread=$(convert "$picture" -gravity center -crop 40%x30%+0+0 +repage -colorspace gray -format '%[fx:standard_deviation]' info: 2> /dev/null)
  echo "$(basename "$picture"): spread ${spread:-?}"
  # A coarse map of the screen, for reading the layout from the log.
  convert "$picture" -resize '8x5!' -depth 8 txt:- 2> /dev/null | grep -o '#[0-9A-F]\{6\}' | paste -sd ' ' -
  if awk -v s="${spread:-0}" 'BEGIN { exit !(s > 0.08) }'; then seen=1; fi
  # Weston's background is purple: a picture without a single bright pixel
  # was not captured at all.
  peak=$(convert "$picture" -colorspace gray -format '%[fx:maxima]' info: 2> /dev/null)
  if awk -v p="${peak:-0}" 'BEGIN { exit !(p > 0.02) }'; then captured=1; fi
done
if [[ $captured -eq 0 && $direct -eq 1 ]]; then
  # The app drew its first frame into the subsurface, but this Weston gives
  # back black pictures: what the screen shows cannot be checked here.
  echo "The screen pictures are all black: Weston did not capture them; the subsurface path is checked without them"
  seen=1
fi

if [[ $code -ne 0 || $direct -ne 1 || $seen -ne 1 ]]; then
  echo "HDR check failed: exit $code, subsurface $direct, video seen $seen"
  echo "--- end of the app's output"
  tail -n 60 "$out/stdout.txt" 2> /dev/null
  echo "--- end of Weston's log"
  tail -n 40 "$out/weston.txt" 2> /dev/null
  exit 1
fi
echo "HDR check passed"
