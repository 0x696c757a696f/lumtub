#!/usr/bin/env bash
# Puts the Flutter app's Linux libmpv (mpv master from lumtub-media-builds,
# pinned in .github/pins.env, whose render API draws with gpu-next) in
# folder $1, with only the libraries it brings that this system lacks or
# has too old (Wayland's client). The system keeps its own GTK stack: the
# copies of GLib, HarfBuzz and the like built for Ubuntu 22.04 would break
# NSH's GTK 4 if they were found first.
#
#   linux-libmpv.sh <folder> [x86_64|x86_64-v3|aarch64]
# The second argument is the libmpv build, this machine's baseline one by
# default. With LUMTUB_LIBMPV_ALL set to a folder, every library of the
# download is also put there, with its manifest and licences, for the
# packages (ci/linux-appimage.sh, ci/linux-flatpak.sh).
set -euo pipefail
out=$1
flavor=${2:-$(uname -m)}
here=$(cd "$(dirname "$0")" && pwd)
# shellcheck source=/dev/null
. "$here/../../.github/pins.env"
case $flavor in
  x86_64) sum=$MPV_SHA256_X86_64 ;;
  x86_64-v3) sum=$MPV_SHA256_X86_64_V3 ;;
  aarch64) sum=$MPV_SHA256_AARCH64 ;;
  *) echo "No libmpv pinned for $flavor" >&2; exit 1 ;;
esac
name="libmpv-linux-$flavor-$MPV_RELEASE"
work=$(mktemp -d)
trap 'rm -rf "$work"' EXIT
curl -fsSL --retry 5 --retry-delay 10 --retry-all-errors -o "$work/mpv.tar.gz" \
  "https://github.com/0x696c757a696f/lumtub-media-builds/releases/download/$MPV_RELEASE/$name.tar.gz"
echo "$sum  $work/mpv.tar.gz" | sha256sum -c -
tar -xzf "$work/mpv.tar.gz" -C "$work"
mkdir -p "$out"
for file in "$work/$name"/lib/*.so*; do
  base=$(basename "$file")
  case $base in
    libmpv*|libwayland*) cp -a "$file" "$out/" ;;
    *) [ -e "/usr/lib/$(uname -m)-linux-gnu/$base" ] || cp -a "$file" "$out/" ;;
  esac
done
if [ -n "${LUMTUB_LIBMPV_ALL:-}" ]; then
  mkdir -p "$LUMTUB_LIBMPV_ALL"
  cp -a "$work/$name"/lib/*.so* "$work/$name"/{manifest.txt,licenses} "$LUMTUB_LIBMPV_ALL/"
fi
ls "$out"
