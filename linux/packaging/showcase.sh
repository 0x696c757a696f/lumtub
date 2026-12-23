#!/usr/bin/env bash
# Starts the AppImage on a virtual X display with a fresh home folder and
# takes the pictures it asks for (see runShowcase in lib/app/smoke_check.dart).
#
#   showcase.sh <AppImage> <output folder>
set -uo pipefail

appimage=$(realpath "$1")
out=$2
mkdir -p "$out/home"
out=$(cd "$out" && pwd)

# Open films to play: YouTube's bot check refuses the build's computers, so
# nothing streams here. A minute of Big Buck Bunny, and a minute of Sintel
# with one of its lines in English and Chinese (both films are CC BY,
# Blender Foundation). Without them the app tries YouTube as before.
films="$out/home/films"
mkdir -p "$films"
line() { printf '1\n00:00:00,500 --> 00:00:59,000\n%s\n' "$1"; }
line 'This blade has a dark past.' > "$films/en.srt"
line '这把剑有一段黑暗的过去。' > "$films/zh.srt"
# film <name> <seconds to skip> <address>...: a minute of the first address
# that answers, as $films/<name>.mkv. The short test clips are taken whole.
film() {
  local name=$1 skip=$2 address length
  shift 2
  for address in "$@"; do
    [[ "$address" == *10s* ]] && skip=0
    timeout 300 ffmpeg -hide_banner -loglevel error -y -user_agent "Lumtub-build/1.0" -ss "$skip" -i "$address" \
      -t 60 -map 0:v:0 -map 0:a:0? -c copy "$films/$name.part.mkv" < /dev/null
    length=$(ffprobe -v error -show_entries format=duration -of csv=p=0 "$films/$name.part.mkv" 2> /dev/null)
    if [ -n "$length" ] && [ "${length%.*}" -ge 8 ]; then
      mv "$films/$name.part.mkv" "$films/$name.mkv"
      echo "$name: $address"
      return 0
    fi
    echo "$name: nothing from $address"
    rm -f "$films/$name.part.mkv"
  done
  return 1
}
film bunny 100 \
  https://archive.org/download/BigBuckBunny_124/Content/big_buck_bunny_720p_surround.mp4 \
  https://download.blender.org/peach/bigbuckbunny_movies/BigBuckBunny_640x360.m4v \
  https://test-videos.co.uk/vids/bigbuckbunny/mp4/h264/1080/Big_Buck_Bunny_1080_10s_5MB.mp4 \
  https://upload.wikimedia.org/wikipedia/commons/c/c0/Big_Buck_Bunny_4K.webm
if film sintel-plain 100 \
  https://archive.org/download/Sintel/sintel-2048-surround.mp4 \
  https://test-videos.co.uk/vids/sintel/mp4/h264/1080/Sintel_1080_10s_5MB.mp4 \
  https://download.blender.org/durian/trailer/sintel_trailer-720p.mp4 \
  https://upload.wikimedia.org/wikipedia/commons/f/f1/Sintel_movie_4K.webm; then
  ffmpeg -hide_banner -loglevel error -y -i "$films/sintel-plain.mkv" -i "$films/en.srt" -i "$films/zh.srt" \
    -map 0 -map 1 -map 2 -c copy -c:s srt -metadata:s:s:0 language=eng -metadata:s:s:1 language=chi \
    "$films/sintel.mkv" < /dev/null || rm -f "$films/sintel.mkv"
fi
ls -l "$films"

cat > "$out/run.sh" <<'RUN'
#!/usr/bin/env bash
out=$1 appimage=$2
HOME="$out/home" LANG=en_US.UTF-8 APPIMAGE_EXTRACT_AND_RUN=1 LUMTUB_SHOWCASE="$out" LUMTUB_SHOWCASE_FILMS="$out/home/films" LUMTUB_TOUR=1 timeout 1800 "$appimage" > "$out/stdout.txt" 2>&1 &
app=$!
recorder=
while kill -0 "$app" 2> /dev/null; do
  window=$(xdotool search --onlyvisible --name Lumtub | head -n 1)
  if [ -e "$out/rec-start" ]; then
    eval "$(xdotool getwindowgeometry --shell "$window")"
    ffmpeg -hide_banner -loglevel error -y -f x11grab -draw_mouse 0 -framerate 30 -video_size "${WIDTH}x${HEIGHT}" -i "$DISPLAY+$X,$Y" \
      -c:v libx264 -preset veryfast -crf 16 -pix_fmt yuv420p "$out/$(cat "$out/rec-start")" < /dev/null &
    recorder=$!
    sleep 1
    rm -f "$out/rec-start"
  fi
  for xdo in "$out"/xdo-*; do
    [ -e "$xdo" ] || continue
    # shellcheck disable=SC2046
    xdotool $(sed "s/%W/$window/g" "$xdo")
    rm -f "$xdo"
  done
  if [ -e "$out/rec-stop" ]; then
    [ -n "$recorder" ] && kill -INT "$recorder" && wait "$recorder"
    recorder=
    rm -f "$out/rec-stop"
  fi
  for want in "$out"/want-*; do
    [ -e "$want" ] || continue
    name=${want##*/want-}
    import -window "${window:-root}" "$out/$name.tmp.png" 2> /dev/null && mv "$out/$name.tmp.png" "$out/$name.png"
    rm -f "$want"
  done
  sleep 0.5
done
wait "$app"
[ -n "$recorder" ] && kill -INT "$recorder" && wait "$recorder"
RUN
chmod +x "$out/run.sh"
xvfb-run -a -s "-screen 0 1920x1200x24" "$out/run.sh" "$out" "$appimage"
cp "$out/home/.local/share/lumtub/logs/lumtub.log" "$out/" 2> /dev/null || true
rm -rf "${out:?}/home" "${out:?}/run.sh"
ls -l "$out"
tail -n 40 "$out/stdout.txt"
