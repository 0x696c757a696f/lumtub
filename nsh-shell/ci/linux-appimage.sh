#!/usr/bin/env bash
# Makes the Linux update package, the AppImage the self-updater installs
# (nsh-shell/ext/lumtub-native/src/updater.rs): `nsh package --target linux
# --format appimage` with the Flutter app's libmpv (ci/linux-libmpv.sh)
# and the licences inside it, the first found through AppRun's
# LD_LIBRARY_PATH. NSH runs appimagetool
# itself once the AppDir is made, so a wrapper put in NSH_APPIMAGETOOL adds
# the libraries to that AppDir first and then runs the pinned tool, with the
# update information AppImageUpdate reads and the .zsync it points at.
#
#   linux-appimage.sh <libmpv folder> <out folder> <version>
# LUMTUB_PACKAGE, the name compiled into the build, is nsh-linux-x64,
# nsh-linux-x64-v3 (for AVX2 CPUs; AppRun refuses others) or
# nsh-linux-arm64. Writes <out folder>/Lumtub_<version>_<package>.AppImage
# and its .zsync. Run from nsh-shell with `nsh` on the PATH.
set -euo pipefail
libmpv=$(cd "$1" && pwd)
out=$2
version=$3
here=$(cd "$(dirname "$0")" && pwd)
# shellcheck source=/dev/null
. "$here/../../.github/pins.env"
package=${LUMTUB_PACKAGE:?}
case "$package $(uname -m)" in
  "nsh-linux-x64 x86_64" | "nsh-linux-x64-v3 x86_64") arch=x86_64 sum=$APPIMAGETOOL_SHA256_X86_64 ;;
  "nsh-linux-arm64 aarch64") arch=aarch64 sum=$APPIMAGETOOL_SHA256_AARCH64 ;;
  *) echo "Cannot make $package on $(uname -m)" >&2; exit 1 ;;
esac
work=$(mktemp -d)
trap 'rm -rf "${work:?}"' EXIT
tool="$work/appimagetool-real"
curl -fsSL --retry 10 --retry-delay 10 --retry-all-errors -o "$tool" \
  "https://github.com/AppImage/appimagetool/releases/download/$APPIMAGETOOL_VERSION/appimagetool-$arch.AppImage"
echo "$sum  $tool" | sha256sum -c -
chmod +x "$tool"
mkdir -p "$out"
out=$(cd "$out" && pwd)
name="Lumtub_${version}_$package.AppImage"
# The .zsync of this package in the newest prerelease, where NSH builds ship.
repository=${GITHUB_REPOSITORY:-0x696c757a696f/lumtub}
update_info="gh-releases-zsync|${repository%%/*}|${repository#*/}|latest-pre|Lumtub_*_$package.AppImage.zsync"
# As the Flutter app's x64-v3 AppRun: a CPU without AVX2 gets a message.
cat > "$work/avx2" <<'CHECK'
if ! grep -qw avx2 /proc/cpuinfo 2>/dev/null; then
  message="This Lumtub package needs a CPU with AVX2. Please download the linux-x64 AppImage instead."
  echo "$message" >&2
  command -v notify-send > /dev/null && notify-send Lumtub "$message"
  exit 1
fi
CHECK
# The last two arguments NSH passes are the AppDir and the image. The image
# is written under its release name, which the .zsync records and which
# zsyncmake writes to the current folder, then copied to the name NSH asked
# for. The paths come in by environment, so no value is pasted into the
# script.
cat > "$work/appimagetool" <<'WRAP'
#!/usr/bin/env bash
set -euo pipefail
appdir=${*: -2:1}
image=${*: -1}
mkdir -p "$appdir/usr/lib/libmpv"
cp -a "$LUMTUB_LIBMPV"/. "$appdir/usr/lib/libmpv/"
mkdir -p "$appdir/usr/share/doc/lumtub"
cp "$LUMTUB_ROOT/LICENSE" "$LUMTUB_ROOT/NOTICE" "$appdir/usr/share/doc/lumtub/"
sed -i '/^HERE=/a export LD_LIBRARY_PATH="$HERE/usr/lib/libmpv${LD_LIBRARY_PATH:+:$LD_LIBRARY_PATH}"' "$appdir/AppRun"
grep -q libmpv "$appdir/AppRun"
if [ "$LUMTUB_PACKAGE" = nsh-linux-x64-v3 ]; then
  sed -i "/^HERE=/r $LUMTUB_AVX2_CHECK" "$appdir/AppRun"
  grep -q avx2 "$appdir/AppRun"
fi
cd "$(dirname "$LUMTUB_IMAGE")"
"$LUMTUB_APPIMAGETOOL_REAL" "${@:1:$#-2}" --updateinformation "$LUMTUB_UPDATE_INFO" "$appdir" "$LUMTUB_IMAGE"
cp "$LUMTUB_IMAGE" "$image"
printf '%s' "$image" > "$LUMTUB_NSH_IMAGE"
WRAP
chmod +x "$work/appimagetool"
LUMTUB_ROOT="$here/../.." LUMTUB_LIBMPV="$libmpv" \
  LUMTUB_APPIMAGETOOL_REAL="$tool" LUMTUB_IMAGE="$out/$name" \
  LUMTUB_UPDATE_INFO="$update_info" LUMTUB_AVX2_CHECK="$work/avx2" LUMTUB_NSH_IMAGE="$work/nsh-image" \
  NSH_APPIMAGETOOL="$work/appimagetool" \
  nsh package --target linux --format appimage --out "$out"
# Only the release name is kept.
rm -f "$(cat "$work/nsh-image")"
[ -s "$out/$name" ] || { echo "NSH made no AppImage" >&2; exit 1; }
[ -s "$out/$name.zsync" ] || { echo "No .zsync was written" >&2; exit 1; }
objcopy -O binary --only-section=.upd_info "$out/$name" "$work/upd_info"
embedded=$(tr -d '\0' < "$work/upd_info")
[ "$embedded" = "$update_info" ] || { echo "Embedded update information is '$embedded'" >&2; exit 1; }
find "$out" -maxdepth 1 -name '*.AppImage*' -ls
