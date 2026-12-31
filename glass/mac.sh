#!/usr/bin/env bash
set -uxo pipefail
mkdir -p out; m=$(mktemp -d); hdiutil attach -nobrowse -readonly -mountpoint "$m" $1 > /dev/null; ditto "$m/Lumtub.app" Lumtub.app; hdiutil detach "$m"
sw_vers; exe=$(/usr/libexec/PlistBuddy -c 'Print :CFBundleExecutable' Lumtub.app/Contents/Info.plist)
run() { "Lumtub.app/Contents/MacOS/$exe" > run.txt 2>&1 & app=$!; sleep $1; }
run 40; kill $app; sleep 3
dir=$(dirname "$(find "$HOME/Library/Application Support" -name storage.json -o -name storage.log | head -1)")
wear() {
  python3 - "$dir" $1 <<'P'
import json,pathlib,sys
d=pathlib.Path(sys.argv[1]); w,l=d/'storage.json',d/'storage.log'; e={}
if w.exists(): e=json.loads(w.read_text())
for line in (l.read_text().splitlines() if l.exists() else []):
    k,*c=json.loads(line)
    if k=='set': e[c[0]]=c[1]
    elif k=='remove': e.pop(c[0],None)
e['skin']=sys.argv[2]; e['language']='zh-Hans'; w.write_text(json.dumps(e)); l.write_text('')
P
}
for skin in aero aurora prism; do
  wear $skin
  run 25
  osascript -e "tell application \"System Events\" to tell (first process whose unix id is $app)" -e 'set frontmost to true' -e 'get {position, size} of window 1' -e 'end tell' > out/$skin-window.txt 2>&1
  screencapture -x out/$skin-home.png
  python3 - out/$skin-window.txt $skin <<'P' > at.txt
import re,sys
n=list(map(int,re.findall(r'-?\d+',open(sys.argv[1]).read())))
print({'aero':'375 372','aurora':'375 345','prism':'373 347'}[sys.argv[2]])
P
  read -r x y < at.txt
  # The first card's menu.
  [ -n "${x:-}" ] && osascript -l JavaScript -e "ObjC.import('CoreGraphics'); const p={x:$x,y:$y}; for (const t of [5,1,2]) { \$.CGEventPost(0,\$.CGEventCreateMouseEvent(null,t,p,0)); delay(0.15) }"
  sleep 2; screencapture -x out/$skin-menu.png
  kill $app; sleep 3
done
# Every other skin's window buttons.
for skin in afterglow aquarium azure bento brutal candlelight candy cassette chrome city clay desktop disc dunes dusk-hills falling-petals flourish handheld hexatron high-contrast holo homepage ink-bamboo lacquer linen livingroom meadow messenger metal mint night-voyage obsidian ocean onebit paper pine-soot pinstripe platinum player rice-paper rime sandstone scholar shelf silkwave silver sixteen softclub ; do
  wear $skin; run 9
  screencapture -x -R0,31,1024,674 out/all-$skin.png; sips -s format jpeg -s formatOptions 85 out/all-$skin.png --out out/all-$skin.jpg > /dev/null; rm -f out/all-$skin.png
  kill $app; sleep 1
done
