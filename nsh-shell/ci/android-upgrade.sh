#!/usr/bin/env bash
# Updates the released Flutter app to this one on a running emulator whose
# adb may be root. The released app runs first, so that it makes its data
# folder, gets review/upgrade-data.json and has kept all of it; Android then
# installs this app over it, which must start and have the library and the
# settings, and what the released app kept is unchanged. Both are signed
# with one key made here: that the release's own keys agree is checked where
# they are (the prerelease job).
#
#   android-upgrade.sh <released apk> <new apk> <application id>
set -euo pipefail
old=$1
new=$2
package=$3
case "$package" in
  *[!A-Za-z0-9._]*|"") echo "Unexpected application id: $package" >&2; exit 1 ;;
esac
here=$(cd "$(dirname "$0")" && pwd)
files="/data/data/$package/files"
log="$files/logs/lumtub.log"
tools=$(find "$ANDROID_HOME/build-tools" -mindepth 1 -maxdepth 1 | sort -V | tail -1)
work=$(mktemp -d)
trap 'rm -rf "${work:?}"' EXIT

keytool -genkeypair -keystore "$work/key.jks" -storepass throwaway -keyalg RSA -keysize 2048 \
  -alias key -dname CN=Test -validity 2 2> /dev/null
# Puts the APK [1], signed with that key, into the work folder as [2].
sign() {
  cp "$1" "$work/$2"
  "$tools/apksigner" sign --ks "$work/key.jks" --ks-pass pass:throwaway "$work/$2"
}
sign "$old" old.apk
sign "$new" new.apk

adb wait-for-device
adb root > /dev/null
sleep 3
adb wait-for-device

shown() { adb shell "grep -c 'First frame shown' $log 2> /dev/null" | tr -d '\r' || true; }

# Starts the app from the launcher until its log says once more that it has
# shown itself, and ten seconds longer for its saves.
run() {
  local before
  before=$(shown)
  adb shell monkey -p "$package" -c android.intent.category.LAUNCHER 1 > /dev/null
  for _ in $(seq 90); do
    if [ "$(shown)" != "$before" ]; then
      sleep 10
      adb shell am force-stop "$package"
      return
    fi
    sleep 2
  done
  adb logcat -d -b crash | tail -40 || true
  adb shell "tail -n 40 $log" || true
  echo "::error::$package did not show itself in three minutes"
  exit 1
}

# The app's data and settings, to [1].
fetch() {
  rm -rf "${work:?}/$1"
  mkdir "$work/$1"
  adb pull "$files/data" "$work/$1/data" > /dev/null
  adb pull "$files/config" "$work/$1/config" > /dev/null
}

adb install "$work/old.apk"
run
fetch seeded
python3 -I "$here/upgrade.py" seed "$work/seeded"
owner=$(adb shell stat -c %u:%g "$files" | tr -d '\r')
adb shell "rm -rf $files/data $files/config"
adb push "$work/seeded/data" "$files/data" > /dev/null
adb push "$work/seeded/config" "$files/config" > /dev/null
adb shell "chown -R $owner $files/data $files/config && restorecon -R $files"
run
fetch before
python3 -I "$here/upgrade.py" lists "$work/before" > "$work/before.txt"
[ -s "$work/before.txt" ]

adb install -r "$work/new.apk"
run
storage=$(adb shell "find /data/data/$package -name storage.json -o -name storage.log" | tr -d '\r' | head -1)
[ -n "$storage" ] || { echo "::error::This app kept no storage"; exit 1; }
adb pull "$(dirname "$storage")" "$work/storage" > /dev/null
python3 -I "$here/upgrade.py" check "$work/storage"
fetch after
python3 -I "$here/upgrade.py" lists "$work/after" | diff "$work/before.txt" -
