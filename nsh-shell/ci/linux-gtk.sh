#!/usr/bin/env bash
# Builds GTK 4.14, which NSH needs, for a Linux that has an older one or
# none (Ubuntu 22.04 has 4.6, Debian 12 has 4.8), with what it needs newer
# than Ubuntu 22.04's: GLib and Wayland's client. Run in Ubuntu 22.04
# (ci/linux-jammy.sh), so that they ask for its glibc 2.35 at most. The AppImage
# carries <prefix>/bundle, them and the libraries of Ubuntu 22.04 they use,
# and takes it only where the system's GTK is too old (ci/linux-appimage.sh);
# the app is built against <prefix>.
#
#   linux-gtk.sh <prefix>
set -euo pipefail
prefix=$1
# shellcheck source=/dev/null
. "$(dirname "$0")/linux-gtk.env"
work=$(mktemp -d)
trap 'rm -rf "${work:?}"' EXIT

fetch() {
  curl -fsSL --retry 5 --retry-delay 10 --retry-all-errors -o "$work/$2" "$1"
  echo "$3  $work/$2" | sha256sum -c -
}
fetch "$MESON_URL" "$(basename "$MESON_URL")" "$MESON_SHA256"
python3 -m venv --system-site-packages "$work/python"
"$work/python/bin/pip" install -q --no-index --no-deps "$work/$(basename "$MESON_URL")"

export PATH="$work/python/bin:$prefix/bin:$PATH"
export PKG_CONFIG_PATH="$prefix/lib/pkgconfig:$prefix/share/pkgconfig"
export LD_LIBRARY_PATH="$prefix/lib"

# [1]: the name in linux-gtk.env; the rest: its Meson options.
build() {
  local name=$1 url sum
  shift
  url="${name}_URL" sum="${name}_SHA256"
  fetch "${!url}" "$name.tar" "${!sum}"
  mkdir "$work/$name"
  tar -xf "$work/$name.tar" -C "$work/$name" --strip-components 1
  meson setup "$work/$name/build" "$work/$name" --prefix "$prefix" --libdir lib \
    --buildtype release --strip --wrap-mode nofallback "$@"
  meson install -C "$work/$name/build" --quiet
  install -Dm644 "$work/$name/COPYING" "$prefix/licenses/${name,,}.txt"
}

build GLIB -Dtests=false -Dman-pages=disabled -Dselinux=disabled -Dintrospection=disabled
build WAYLAND -Dtests=false -Ddocumentation=false -Ddtd_validation=false
build WAYLAND_PROTOCOLS -Dtests=false
# Printing, media playback and Vulkan are left to the system's GTK: NSH
# prints nothing, libmpv plays, and an old system draws with OpenGL.
build GTK -Dbuild-demos=false -Dbuild-examples=false -Dbuild-tests=false -Dbuild-testsuite=false \
  -Dintrospection=disabled -Dmedia-gstreamer=disabled -Dprint-cups=disabled -Dprint-cpdb=disabled \
  -Dvulkan=disabled
glib-compile-schemas "$prefix/share/glib-2.0/schemas"

# Every library GTK loads but those that belong to the system: glibc's and
# the compiler's, the graphics driver's, X11's, and the fonts' (as the
# AppImage project's list of what not to ship says).
bundle="$prefix/bundle"
rm -rf "${bundle:?}"
mkdir -p "$bundle/schemas"
cp "$prefix/share/glib-2.0/schemas/gschemas.compiled" "$bundle/schemas/"
cp -R "$prefix/licenses" "$bundle/licenses"
ldd "$prefix/lib/libgtk-4.so.1" | sed -n 's/^[[:space:]]*\([^ ]*\) => \(\/[^ ]*\) .*/\1 \2/p' |
  while read -r name file; do
    case $name in
      libc.so* | libm.so* | libdl.so* | libpthread.so* | librt.so* | libresolv.so*) ;;
      libstdc++.so* | libgcc_s.so*) ;;
      libGL* | libEGL* | libdrm.so* | libgbm.so*) ;;
      libX* | libxcb* | libfontconfig.so* | libfreetype.so* | libexpat.so* | libz.so* | libuuid.so*) ;;
      *)
        cp -L "$file" "$bundle/$name"
        case $file in "$prefix"/*) continue ;; esac
        owner=$(dpkg -S "*/$(basename "$(realpath "$file")")" | sed -n "1s/:.*//p")
        cp "/usr/share/doc/$owner/copyright" "$bundle/licenses/$owner.txt"
        ;;
    esac
  done
cp -L "$prefix/lib/libgtk-4.so.1" "$bundle/"
[ -e "$bundle/libglib-2.0.so.0" ]
strip --strip-unneeded "$bundle"/*.so*
du -sh "$bundle"
