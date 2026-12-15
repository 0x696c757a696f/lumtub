#!/usr/bin/env bash
# Puts the Flutter app's Linux libmpv (mpv master from lumtub-media-builds,
# pinned in .github/pins.env, whose render API draws with gpu-next) in
# folder $1, with only the libraries it brings that this system lacks or
# has too old (Wayland's client). The system keeps its own GTK stack: the
# copies of GLib, HarfBuzz and the like built for Ubuntu 22.04 would break
# NSH's GTK 4 if they were found first.
set -euo pipefail
out=$1
here=$(cd "$(dirname "$0")" && pwd)
# shellcheck source=/dev/null
. "$here/../../.github/pins.env"
name="libmpv-linux-x86_64-$MPV_RELEASE"
work=$(mktemp -d)
trap 'rm -rf "$work"' EXIT
curl -fsSL --retry 5 --retry-delay 10 --retry-all-errors -o "$work/mpv.tar.gz" \
  "https://github.com/0x696c757a696f/lumtub-media-builds/releases/download/$MPV_RELEASE/$name.tar.gz"
echo "$MPV_SHA256_X86_64  $work/mpv.tar.gz" | sha256sum -c -
tar -xzf "$work/mpv.tar.gz" -C "$work"
mkdir -p "$out"
for file in "$work/$name"/lib/*.so*; do
  base=$(basename "$file")
  case $base in
    libmpv*|libwayland*) cp -a "$file" "$out/" ;;
    *) [ -e "/usr/lib/$(uname -m)-linux-gnu/$base" ] || cp -a "$file" "$out/" ;;
  esac
done
ls "$out"
