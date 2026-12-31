#!/usr/bin/env bash
set -uxo pipefail
apk=$1; package=io.github.lumtub.lumtub; mkdir -p out
adb wait-for-device; adb root; sleep 3; adb wait-for-device
adb install -r $apk
start() { adb shell monkey -p $package -c android.intent.category.LAUNCHER 1 > /dev/null; for _ in $(seq 60); do adb shell pidof $package && break; sleep 1; done; sleep ${1:-30}; }
start 40
dir=$(dirname "$(adb shell "find /data/data/$package -name storage.json -o -name storage.log" | tr -d '\r' | head -1)")
echo "storage in $dir"
tap() {
  adb shell uiautomator dump /sdcard/ui.xml > /dev/null; adb pull /sdcard/ui.xml ui.xml > /dev/null
  at=$(python3 - "$1" <<'P'
import re,sys
s=open('ui.xml',encoding='utf-8').read()
for n in re.findall(r'<node[^>]*>',s):
    if re.search(r'(?:text|content-desc)="[^"]*%s'%sys.argv[1],n):
        a=list(map(int,re.findall(r'bounds="\[(\d+),(\d+)\]\[(\d+),(\d+)\]"',n)[0])); print((a[0]+a[2])//2,(a[1]+a[3])//2); break
P
)
  [ -n "$at" ] && adb shell input tap $at
}
for skin in aero aurora prism messenger aquarium azure city dunes meadow ocean afterglow; do
  case $skin in messenger|ocean|city) night=yes;; *) night=no;; esac; adb shell cmd uimode night $night
  adb shell am force-stop $package; sleep 2
  adb pull "$dir" store > /dev/null
  python3 - "$skin" <<'P'
import json,pathlib,sys
d=pathlib.Path('store'); w,l=d/'storage.json',d/'storage.log'; e={}
if w.exists(): e=json.loads(w.read_text())
for line in (l.read_text().splitlines() if l.exists() else []):
    k,*c=json.loads(line)
    if k=='set': e[c[0]]=c[1]
    elif k=='remove': e.pop(c[0],None)
e['skin']=sys.argv[1]; e['language']='zh-Hans'; w.write_text(json.dumps(e)); l.write_text('')
P
  adb push store/storage.json "$dir/storage.json"; adb push store/storage.log "$dir/storage.log"
  owner=$(adb shell stat -c %u:%g /data/data/$package | tr -d '\r'); adb shell chown -R $owner "$dir"; adb shell restorecon -R /data/data/$package
  rm -rf store
  start 25
  adb exec-out screencap -p > out/$skin-home.png
  case $skin in aero|aurora|messenger|ocean) ;; *) continue;; esac
  tap 设置; sleep 3
  adb exec-out screencap -p > out/$skin-settings.png
  tap 播放设置; sleep 3
  tap 播放顺序; sleep 2
  adb exec-out screencap -p > out/$skin-menu.png
  cp ui.xml out/$skin.xml
done
adb logcat -d | grep -E ' nsh *:' | grep -i "error\|warn\|glass" | tail -30 > out/log.txt || true
