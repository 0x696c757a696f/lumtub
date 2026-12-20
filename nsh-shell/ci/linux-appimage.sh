#!/usr/bin/env bash
# Makes the Linux update package, the AppImage the self-updater installs
# (nsh-shell/ext/lumtub-native/src/updater.rs): `nsh package --target linux
# --format appimage` with the Flutter app's libmpv (ci/linux-libmpv.sh)
# inside it, found through AppRun's LD_LIBRARY_PATH. NSH runs appimagetool
# itself once the AppDir is made, so a wrapper put in NSH_APPIMAGETOOL adds
# the libraries to that AppDir first and then runs the pinned tool.
#
#   linux-appimage.sh <libmpv folder> <out folder> <version>
# Writes <out folder>/Lumtub_<version>_nsh-linux-x64.AppImage. Run from
# nsh-shell with `nsh` on the PATH.
set -euo pipefail
libmpv=$(cd "$1" && pwd)
out=$2
version=$3
here=$(cd "$(dirname "$0")" && pwd)
# shellcheck source=/dev/null
. "$here/../../.github/pins.env"
[ "$(uname -m)" = x86_64 ] || { echo "Only x86_64 packages are made" >&2; exit 1; }
work=$(mktemp -d)
trap 'rm -rf "${work:?}"' EXIT
tool="$work/appimagetool-real"
curl -fsSL --retry 10 --retry-delay 10 --retry-all-errors -o "$tool" \
  "https://github.com/AppImage/appimagetool/releases/download/$APPIMAGETOOL_VERSION/appimagetool-x86_64.AppImage"
echo "$APPIMAGETOOL_SHA256_X86_64  $tool" | sha256sum -c -
chmod +x "$tool"
# The last two arguments NSH passes are the AppDir and the image. The paths
# come in by environment, so no value is pasted into the script.
cat > "$work/appimagetool" <<'WRAP'
#!/usr/bin/env bash
set -euo pipefail
appdir=${*: -2:1}
mkdir -p "$appdir/usr/lib/libmpv"
cp -a "$LUMTUB_LIBMPV"/. "$appdir/usr/lib/libmpv/"
sed -i '/^HERE=/a export LD_LIBRARY_PATH="$HERE/usr/lib/libmpv${LD_LIBRARY_PATH:+:$LD_LIBRARY_PATH}"' "$appdir/AppRun"
grep -q libmpv "$appdir/AppRun"
exec "$LUMTUB_APPIMAGETOOL_REAL" "$@"
WRAP
chmod +x "$work/appimagetool"
mkdir -p "$out"
LUMTUB_LIBMPV="$libmpv" LUMTUB_APPIMAGETOOL_REAL="$tool" NSH_APPIMAGETOOL="$work/appimagetool" \
  nsh package --target linux --format appimage --out "$out"
image=$(find "$out" -maxdepth 1 -name '*.AppImage' -print -quit)
[ -n "$image" ] || { echo "NSH made no AppImage" >&2; exit 1; }
mv "$image" "$out/Lumtub_${version}_nsh-linux-x64.AppImage"
find "$out" -maxdepth 1 -name '*.AppImage' -ls
