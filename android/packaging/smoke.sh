#!/usr/bin/env bash
# Installs the x86_64 APK on a running emulator, starts it and checks that
# Lumtub opens and stays up; leaves a screenshot and the log in $1.
set -uo pipefail
apk="$1"; out="$2"
mkdir -p "$out"
timeout 240 adb wait-for-device || { echo "::error::The emulator did not come up"; exit 1; }
until [ "$(adb shell getprop sys.boot_completed | tr -d '\r')" = 1 ]; do sleep 2; done
adb shell settings put global window_animation_scale 0
adb install -r "$apk" || exit 1
adb logcat -c
adb shell am start -W -n io.github.lumtub.lumtub/.MainActivity
sleep 45
adb exec-out screencap -p > "$out/home.png"
adb logcat -d > "$out/logcat.txt"
pid=$(adb shell pidof io.github.lumtub.lumtub | tr -d '\r')
grep -E 'flutter|Lumtub|AndroidRuntime|DEBUG' "$out/logcat.txt" | tail -80
if [ -z "$pid" ]; then echo "::error::Lumtub is not running 45 s after start"; exit 1; fi
# Only Lumtub's own crashes: the emulator's system apps sometimes crash too.
if grep -A1 'FATAL EXCEPTION' "$out/logcat.txt" | grep -q 'Process: io.github.lumtub' || grep 'Fatal signal' "$out/logcat.txt" | grep -q 'lumtub'; then echo "::error::Lumtub crashed"; exit 1; fi
echo "Lumtub is running (pid $pid)"
# yt-dlp, run by the APK's Python, answers its version on first start.
grep -E 'Lumtub: yt-dlp' "$out/logcat.txt" || true
if ! grep -q 'Lumtub: yt-dlp .* runs with Python' "$out/logcat.txt"; then echo "::error::yt-dlp did not run with the bundled Python"; exit 1; fi

# Pictures and a short video for people to look at: a phone, a tablet and a
# TV sized screen. Nothing here decides whether the test passed.
shot() { adb exec-out screencap -p > "$out/$1.png"; }
# The first run asks about block lists; Back closes that dialog.
adb shell input keyevent KEYCODE_BACK; sleep 3; shot home-ready
adb shell screenrecord --time-limit 30 --bit-rate 6000000 /sdcard/phone.mp4 &
rec=$!
sleep 2
adb shell input swipe 540 1700 540 900 400; sleep 4; shot phone-scrolled
adb shell input swipe 540 900 540 1700 400; sleep 4
adb shell input swipe 540 1700 540 500 300; sleep 5; shot phone-more
adb shell input swipe 540 500 540 1700 300; sleep 4
adb shell input tap 945 2330; sleep 5; shot phone-library
adb shell input tap 135 2330; sleep 3
wait "$rec" 2> /dev/null
adb pull /sdcard/phone.mp4 "$out/phone.mp4" > /dev/null 2>&1

adb shell settings put system accelerometer_rotation 0
for form in "tablet 2560x1600 320" "tv 1920x1080 240"; do
  read -r name size density <<< "$form"
  adb shell wm size "$size"; adb shell wm density "$density"; sleep 12
  shot "$name-home"
  adb shell input keyevent KEYCODE_DPAD_DOWN; sleep 1
  adb shell input keyevent KEYCODE_DPAD_RIGHT; sleep 2; shot "$name-focus"
done
adb shell screenrecord --time-limit 25 --bit-rate 6000000 /sdcard/tv.mp4 &
rec=$!
sleep 2
for key in DOWN DOWN RIGHT RIGHT RIGHT DOWN LEFT; do adb shell input keyevent "KEYCODE_DPAD_$key"; sleep 2; done
sleep 4
wait "$rec" 2> /dev/null
adb pull /sdcard/tv.mp4 "$out/tv.mp4" > /dev/null 2>&1
adb shell wm size reset; adb shell wm density reset

# Playback: Lumtub plays a generated video through libmpv once (see
# lib/app/smoke_check.dart), reports which video output drew it and quits.
pkg=io.github.lumtub.lumtub
dir=/storage/emulated/0/Android/data/$pkg/files/smoke
ffmpeg -hide_banner -loglevel error -y -f lavfi -i testsrc2=size=1280x720:rate=30 -f lavfi -i sine=frequency=440 \
  -t 15 -c:v libx264 -pix_fmt yuv420p -c:a aac -shortest "$out/test.mp4" || exit 1
adb shell am force-stop "$pkg"
adb shell am start -W -n "$pkg/.MainActivity" --ez lumtub_smoke_folder true > /dev/null
sleep 5
adb shell am force-stop "$pkg"
adb shell ls -ln "$(dirname "$dir")" || true
adb push "$out/test.mp4" "$dir/test.mp4" > /dev/null || exit 1
adb shell rm -f "$dir/result.json"
adb shell touch "$dir/run"
adb logcat -c
adb shell am start -W -n "$pkg/.MainActivity"
# The result is written after each play and again, with "passed", at the
# end; wait for the end, up to 6 minutes.
# A first play that has no result after 75 s has stalled: every thread's
# stack is kept then, to show what libmpv waits on.
for i in $(seq 120); do
  adb shell "grep -q passed $dir/result.json" 2> /dev/null && break
  if [ "$i" = 25 ] && ! adb shell "grep -q local $dir/result.json" 2> /dev/null; then
    pid=$(adb shell pidof "$pkg" | tr -d '\r')
    adb root > /dev/null 2>&1 && adb wait-for-device
    adb shell debuggerd -b "$pid" > "$out/stacks.txt" 2>&1
    adb shell debuggerd -j "$pid" > "$out/stacks-java.txt" 2>&1
    echo "--- stalled play: threads of $pid"
    # Whole stacks of the threads that draw or play: the app's main thread,
    # Flutter's, and any in libmpv, EGL or the buffer queue.
    awk -v main="sysTid=$pid" '
      function flush() { if (block != "" && (keep || index(head, main))) printf "%s", block; block = ""; keep = 0 }
      /^"/ { flush(); head = $0; block = $0 "\n"; frames = 0; next }
      /#[0-9]+ pc/ { if (++frames <= 30) block = block $0 "\n"
        if ($0 ~ /libmpv|libflutter|libEGL|libGLES|libgui|libnativewindow|placebo|mediacodec|libstagefright|libcodec2|libmedia/) keep = 1; next }
      END { flush() }' "$out/stacks.txt" | sed -E 's/ \(BuildId: [0-9a-f]+\)//; s|/data/app/[^ ]*/lib/x86_64/||' | head -400
    echo "--- stalled play: Java main thread"
    awk '/^"main"/{on=1} on&&/^$/{exit} on' "$out/stacks-java.txt" | head -60
    # MediaCodec waits on its codec, which runs in a service process of
    # its own: the threads there that are inside a codec.
    for codec in $(adb shell ps -A -o PID,NAME | awk '$2 ~ /codec|c2|mediaserver/ {print $1}' | tr -d '\r'); do
      echo "--- stalled play: codec process $codec"
      adb shell debuggerd -b "$codec" 2>&1 | awk '
        function flush() { if (block != "" && keep) printf "%s", block; block = ""; keep = 0 }
        /^Cmd line:|^"/ { flush(); block = $0 "\n"; frames = 0; keep = /^Cmd line:/; next }
        /#[0-9]+ pc/ { if (++frames <= 25) block = block $0 "\n"
          if ($0 ~ /codec2|C2|goldfish|stagefright|omx|OMX|pipe/) keep = 1; next }
        END { flush() }' | sed -E 's/ \(BuildId: [0-9a-f]+\)//' | head -200
    done
  fi
  sleep 3
done
adb logcat -d > "$out/logcat-playback.txt"
adb pull "$dir/result.json" "$out/playback.json" > /dev/null 2>&1
adb pull "$dir/result.json.local.png" "$out/playback-local.png" > /dev/null 2>&1
adb pull "$dir/result.json.rendered.png" "$out/playback-rendered.png" > /dev/null 2>&1
adb shell ls -ln "$dir" || true
if adb pull "$dir/lumtub.log" "$out/lumtub.log" > /dev/null 2>&1; then
  grep -v ' DEBUG ' "$out/lumtub.log" | tail -80
  echo "--- video output and track changes"
  grep -E 'Set property: (wid|vid|vo|hwdec|android-surface-size)=|Track switched|VideoOutput|direct surface|Android:' "$out/lumtub.log" | tail -80
  echo "--- libmpv's last notes"
  grep ' DEBUG ' "$out/lumtub.log" | tail -150
fi
grep -E ' flutter ?:' "$out/logcat-playback.txt" | tail -60
[ -s "$out/playback.json" ] || { echo "::error::The playback check wrote no result"; exit 1; }
cat "$out/playback.json"
# Two plays: as Lumtub picks (MediaCodec straight to the screen where it
# can), then with a picture setting, so libmpv's renderer draws.
python3 - "$out/playback.json" <<'PY' || exit 1
import json, sys
r = json.load(open(sys.argv[1]))
ok = True
for name in ("local", "rendered"):
    play = r.get(name) or {}
    print(f"{name}: played={play.get('played')} direct={play.get('direct')} vo={play.get('current-vo')} hwdec={play.get('hwdec-current')}")
    if play.get("played") is not True:
        print(f"::error::The {name} play of the generated video failed")
        ok = False
local = r.get("local") or {}
if ok and (local.get("direct") is not True or local.get("current-vo") != "mediacodec_embed"):
    print(f"::error::MediaCodec did not draw straight to the screen (direct={local.get('direct')}, vo={local.get('current-vo')})")
    ok = False
rendered = (r.get("rendered") or {}).get("current-vo")
if ok and rendered != "gpu-next":
    print(f"::error::libmpv's renderer is {rendered}, not gpu-next")
    ok = False
sys.exit(0 if ok else 1)
PY
ls -l "$out"
