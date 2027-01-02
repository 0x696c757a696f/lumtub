#!/usr/bin/env bash
# Makes the Linux update package, the AppImage the self-updater installs
# (nsh-shell/ext/lumtub-native/src/updater.rs): `nsh package --target linux
# --format appimage` with the Flutter app's libmpv and the licences inside
# it, the first found through AppRun's LD_LIBRARY_PATH. NSH runs appimagetool
# itself once the AppDir is made, so a wrapper put in NSH_APPIMAGETOOL adds
# the libraries to that AppDir first and then runs the pinned tool, with the
# update information AppImageUpdate reads and the .zsync it points at.
#
#   linux-appimage.sh <libmpv folder> <GTK folder> <out folder> <version>
# The libmpv folder has libmpv and every library it came with
# (LUMTUB_LIBMPV_ALL of ci/linux-libmpv.sh). The GTK folder is the bundle ci/linux-gtk.sh made: AppRun takes it on a
# system whose own GTK is older than 4.14 or missing.
# LUMTUB_PACKAGE, the name compiled into the build, is nsh-linux-x64,
# nsh-linux-x64-v3 (for AVX2 CPUs; AppRun refuses others) or
# nsh-linux-arm64, without nsh- in a formal release. Writes
# <out folder>/Lumtub_<version>_<package>.AppImage and its .zsync. Run from
# nsh-shell in Ubuntu 22.04 (ci/linux-jammy.sh) with `nsh` on the PATH.
set -euo pipefail
libmpv=$(cd "$1" && pwd)
gtk=$(cd "$2" && pwd)
out=$3
version=$4
here=$(cd "$(dirname "$0")" && pwd)
# shellcheck source=/dev/null
. "$here/../../.github/pins.env"
package=${LUMTUB_PACKAGE:?}
case "${package#nsh-} $(uname -m)" in
  "linux-x64 x86_64" | "linux-x64-v3 x86_64") arch=x86_64 sum=$APPIMAGETOOL_SHA256_X86_64 ;;
  "linux-arm64 aarch64") arch=aarch64 sum=$APPIMAGETOOL_SHA256_AARCH64 ;;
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
# The .zsync of this package in the newest prerelease, where test builds
# ship, or in the latest release.
repository=${GITHUB_REPOSITORY:-0x696c757a696f/lumtub}
newest=latest
[ "$package" = "${package#nsh-}" ] || newest=latest-pre
update_info="gh-releases-zsync|${repository%%/*}|${repository#*/}|$newest|Lumtub_*_$package.AppImage.zsync"
# What AppRun does before it starts the app. As the Flutter app's x64-v3
# AppRun: a CPU without AVX2 gets a message.
: > "$work/start"
if [ "$arch" = x86_64 ] && [ "$package" != "${package%-v3}" ]; then
  cat >> "$work/start" <<'START'
if ! grep -qw avx2 /proc/cpuinfo 2>/dev/null; then
  message="This Lumtub package needs a CPU with AVX2. Please download the linux-x64 AppImage instead."
  echo "$message" >&2
  command -v notify-send > /dev/null && notify-send Lumtub "$message"
  exit 1
fi
START
fi
# Each folder under lib/spare is used only where the system lacks a library
# in it, so a graphics driver still finds the libva it was built for.
# libgtk-4.so.1.1400.5 is GTK 4.14.5. With the package's GTK the input
# methods are still the system's.
cat >> "$work/start" <<'START'
line='
'
known="$line$({ ldconfig -p || /sbin/ldconfig -p; } 2> /dev/null | sed -n 's/.*\(x86-64\|AArch64\).* => //p')$line"
# Sets $found to the system's library [1], or to nothing.
find_library() {
  found=
  case $known in *"/$1$line"*)
    found=${known%%"/$1$line"*}
    found="${found##*"$line"}/$1"
    return ;;
  esac
  for folder in "/usr/lib/$(uname -m)-linux-gnu" /usr/lib64 /usr/lib; do
    [ -e "$folder/$1" ] && found="$folder/$1" && return
  done
}
paths=
for spare in "$HERE"/usr/lib/spare/*/; do
  for file in "$spare"*; do
    find_library "${file##*/}"
    [ -n "$found" ] || { paths="$paths:${spare%/}"; break; }
  done
done
find_library libgtk-4.so.1
system=$(readlink -f "$found")
system=${system##*.so.1.}
if ! [ "${system%%.*}" -ge 1400 ] 2> /dev/null; then
  paths=":$HERE/usr/lib/gtk$paths"
  export GSETTINGS_SCHEMA_DIR="$HERE/usr/lib/gtk/schemas"
  export GTK_PATH="/usr/lib/$(uname -m)-linux-gnu/gtk-4.0:/usr/lib64/gtk-4.0:/usr/lib/gtk-4.0${GTK_PATH:+:$GTK_PATH}"
fi
# libmpv needs libwayland-client 1.23 or newer. Ours stands in only for an
# older one: for GTK and the graphics driver too, which its stable interface
# allows.
find_library libwayland-client.so.0
grep -qa wl_display_create_queue_with_name "${found:-/dev/null}" 2> /dev/null ||
  paths=":$HERE/usr/lib/wayland$paths"
export LD_LIBRARY_PATH="$HERE/usr/lib/libmpv$paths${LD_LIBRARY_PATH:+:$LD_LIBRARY_PATH}"
START
# The last two arguments NSH passes are the AppDir and the image. The image
# is written under its release name, which the .zsync records and which
# zsyncmake writes to the current folder, then copied to the name NSH asked
# for. The paths come in by environment, so no value is pasted into the
# script.
# yt-dlp solves YouTube's challenges with this instead of starting Deno
# (ytdlp.rs `solver`).
solver="$here/../../native/lumtub_core"
cargo build --release --locked --manifest-path "$solver/Cargo.toml" -p lumtub-solver
solver="$(cd "$solver" && pwd)/target/release/liblumtub_solver.so"
[ -s "$solver" ] || { echo "No liblumtub_solver.so" >&2; exit 1; }
# The menu entry's words, as the Flutter app's; NSH writes none of them.
cat > "$work/entry" <<'ENTRY'
GenericName=YouTube player
GenericName[zh_CN]=YouTube 播放器
GenericName[zh_TW]=YouTube 播放器
GenericName[ja]=YouTube プレーヤー
GenericName[ko]=YouTube 플레이어
GenericName[de]=YouTube-Player
GenericName[fr]=Lecteur YouTube
GenericName[es]=Reproductor de YouTube
GenericName[pt]=Reprodutor do YouTube
GenericName[ru]=Плеер для YouTube
Comment=A lightweight YouTube player
Comment[zh_CN]=轻量级 YouTube 播放器
Comment[zh_TW]=輕量級 YouTube 播放器
Comment[ja]=軽量な YouTube プレーヤー
Comment[ko]=가벼운 YouTube 플레이어
Comment[de]=Ein schlanker YouTube-Player
Comment[fr]=Un lecteur YouTube léger
Comment[es]=Un reproductor de YouTube ligero
Comment[pt]=Um reprodutor leve do YouTube
Comment[ru]=Лёгкий плеер для YouTube
Keywords=YouTube;video;player;
ENTRY
cat > "$work/appimagetool" <<'WRAP'
#!/usr/bin/env bash
set -euo pipefail
appdir=${*: -2:1}
image=${*: -1}
lib="$appdir/usr/lib"
mkdir -p "$lib/libmpv" "$lib/gtk" "$lib/wayland" "$lib/spare/libva"
cp -a "$LUMTUB_GTK"/. "$lib/gtk/"
for file in "$LUMTUB_LIBMPV"/*.so*; do
  name=$(basename "$file")
  case $name in
    libmpv*) cp -a "$file" "$lib/libmpv/" ;;
    libwayland*) cp -a "$file" "$lib/wayland/" ;;
    # The graphics driver's and the window system's.
    libEGL* | libGL* | libdrm* | libgbm* | libX* | libxcb*) ;;
    # Its parts call into each other, so one of these beside the system's
    # others crashes.
    libva*) cp -L "$file" "$lib/spare/libva/" ;;
    *) mkdir "$lib/spare/$name" && cp -L "$file" "$lib/spare/$name/" ;;
  esac
done
program=$(find "$lib" -maxdepth 2 -type f -name Lumtub -print -quit)
[ -n "$program" ] || { echo "The AppDir has no Lumtub" >&2; exit 1; }
cp "$LUMTUB_SOLVER" "$(dirname "$program")/"
entries=0
while IFS= read -r entry; do
  sed -i -e '/^\(GenericName\|Comment\|Keywords\)\(\[[^]]*\]\)\?=/d' \
    -e '/^Categories=/d' -e "/^\[Desktop Entry\]/r $LUMTUB_ENTRY" "$entry"
  sed -i '/^\[Desktop Entry\]/a Categories=AudioVideo;Video;Player;' "$entry"
  entries=$((entries + 1))
done < <(find "$appdir" -name '*.desktop' -type f)
[ "$entries" -gt 0 ] || { echo "The AppDir has no menu entry" >&2; exit 1; }
mkdir -p "$appdir/usr/share/doc/lumtub" "$appdir/usr/share/doc/libmpv"
cp -R "$LUMTUB_LIBMPV"/{manifest.txt,licenses} "$appdir/usr/share/doc/libmpv/"
cp "$LUMTUB_ROOT/LICENSE" "$LUMTUB_ROOT/NOTICE" "$appdir/usr/share/doc/lumtub/"
sed -i "/^HERE=/r $LUMTUB_START" "$appdir/AppRun"
grep -q libmpv "$appdir/AppRun"
cd "$(dirname "$LUMTUB_IMAGE")"
"$LUMTUB_APPIMAGETOOL_REAL" "${@:1:$#-2}" --updateinformation "$LUMTUB_UPDATE_INFO" "$appdir" "$LUMTUB_IMAGE"
cp "$LUMTUB_IMAGE" "$image"
printf '%s' "$image" > "$LUMTUB_NSH_IMAGE"
WRAP
chmod +x "$work/appimagetool"
LUMTUB_ENTRY="$work/entry" LUMTUB_ROOT="$here/../.." LUMTUB_LIBMPV="$libmpv" LUMTUB_GTK="$gtk" LUMTUB_SOLVER="$solver" \
  LUMTUB_APPIMAGETOOL_REAL="$tool" LUMTUB_IMAGE="$out/$name" \
  LUMTUB_UPDATE_INFO="$update_info" LUMTUB_START="$work/start" LUMTUB_NSH_IMAGE="$work/nsh-image" \
  NSH_APPIMAGETOOL="$work/appimagetool" \
  nsh package --target linux --format appimage --out "$out"
# Only the release name is kept.
rm -f "$(cat "$work/nsh-image")"
[ -s "$out/$name" ] || { echo "NSH made no AppImage" >&2; exit 1; }
[ -s "$out/$name.zsync" ] || { echo "No .zsync was written" >&2; exit 1; }
objcopy -O binary --only-section=.upd_info "$out/$name" "$work/upd_info"
embedded=$(tr -d '\0' < "$work/upd_info")
[ "$embedded" = "$update_info" ] || { echo "Embedded update information is '$embedded'" >&2; exit 1; }
# Nothing in it may ask for a newer glibc than Ubuntu 22.04's. (objdump fails
# on the scripts among them.)
(cd "$work" && "$out/$name" --appimage-extract > /dev/null)
newest=$({ find "$work/squashfs-root" -type f \( -name '*.so*' -o -perm -u+x \) -exec objdump -T {} + || true; } 2> /dev/null |
  grep -o 'GLIBC_2\.[0-9]*' | sort -uV | tail -1)
echo "Newest glibc asked for: $newest"
if [ "$(printf '%s\n' "$newest" GLIBC_2.35 | sort -V | tail -1)" != GLIBC_2.35 ]; then
  echo "::error::The AppImage needs $newest; Ubuntu 22.04 has GLIBC_2.35"
  exit 1
fi
find "$out" -maxdepth 1 -name '*.AppImage*' -ls
