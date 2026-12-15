#!/bin/bash
# Links MPVKit's static libraries (mpv, FFmpeg, libplacebo, libass and the
# rest, listed in mpvkit.lock) into the one dynamic Mpv.framework that
# media_kit loads, for arm64 and x86_64, and wraps it in Mpv.xcframework.
#
#   build_mpv_framework.sh <lock file> <cache folder> <output xcframework>
#
# With LUMTUB_MPV_DIR set to an unpacked libmpv-macos-universal release of
# lumtub-media-builds (lib/libmpv.a, lib/libplacebo.a, include/mpv), its
# libmpv and libplacebo are linked in place of MPVKit's: mpv master with the
# gpu-next renderer in the render API, built against the same MPVKit release.
# A release that also carries FFmpeg (lib/libavcodec.a and the rest, with
# dav1d) brings our slim FFmpeg too: it replaces MPVKit's, and the
# libraries only MPVKit's FFmpeg needed (TLS, Vulkan, uavs3d) are left out.

set -euo pipefail

LOCK="$1"
CACHE="$2"
OUT="$3"
MIN_MACOS=12.0

mkdir -p "$CACHE/zip"
WORK="$(mktemp -d)"
trap 'rm -rf "$WORK"' EXIT

libs=()
extra=()
mpv=
own_ffmpeg=
if [ -n "${LUMTUB_MPV_DIR:-}" ] && [ -f "$LUMTUB_MPV_DIR/lib/libavcodec.a" ]; then
  own_ffmpeg=1
  for lib in libavcodec libavdevice libavfilter libavformat libavutil libswresample libswscale libdav1d; do
    [ -f "$LUMTUB_MPV_DIR/lib/$lib.a" ] || { echo "$LUMTUB_MPV_DIR has no lib/$lib.a" >&2; exit 1; }
    libs+=("$LUMTUB_MPV_DIR/lib/$lib.a")
  done
fi
while read -r name sum url; do
  case "$name" in ''|'#'*) continue ;; esac
  if [ -n "$own_ffmpeg" ]; then
    case "$name" in
      Libavcodec|Libavdevice|Libavfilter|Libavformat|Libavutil|Libswresample|Libswscale|Libdav1d) continue ;;
      Libssl|Libcrypto|gmp|nettle|hogweed|gnutls|Libuavs3d|MoltenVK|Libshaderc_combined) continue ;;
    esac
  fi
  zip="$CACHE/zip/$name-$sum.zip"
  if [ ! -f "$zip" ]; then
    curl -fsSL --retry 3 -o "$zip.tmp" "$url"
    mv "$zip.tmp" "$zip"
  fi
  if ! echo "$sum  $zip" | shasum -a 256 -c --status; then
    rm -f "$zip"
    echo "Checksum mismatch for $name ($url)" >&2
    exit 1
  fi
  mkdir -p "$WORK/$name"
  unzip -q -o "$zip" -d "$WORK/$name"
  slice=$(find "$WORK/$name" -maxdepth 2 -type d -name 'macos-*' | head -n1)
  if [ -z "$slice" ]; then
    echo "$name has no macOS slice" >&2
    exit 1
  fi
  framework=$(find "$slice" -maxdepth 1 -name '*.framework' | head -n1)
  if [ -n "$framework" ]; then
    lib="$framework/$(basename "$framework" .framework)"
  else
    lib=$(find "$slice" -maxdepth 1 -name '*.a' | head -n1)
  fi
  if [ "$name" = Libmpv ]; then
    mpv="$lib"
    headers="$framework/Headers"
  elif [ "$name" = Libplacebo ] && [ -n "${LUMTUB_MPV_DIR:-}" ]; then
    libs+=("$LUMTUB_MPV_DIR/lib/libplacebo.a")
  else
    libs+=("$lib")
  fi
done < "$LOCK"

if [ -n "${LUMTUB_MPV_DIR:-}" ]; then
  for file in lib/libmpv.a lib/libplacebo.a include/mpv/client.h include/mpv/render.h; do
    [ -f "$LUMTUB_MPV_DIR/$file" ] || { echo "$LUMTUB_MPV_DIR has no $file" >&2; exit 1; }
  done
  mpv="$LUMTUB_MPV_DIR/lib/libmpv.a"
  headers="$LUMTUB_MPV_DIR/include"
  echo "libmpv and libplacebo from $LUMTUB_MPV_DIR:"
  cat "$LUMTUB_MPV_DIR/versions.txt" 2>/dev/null || true
  # mpv master streams http(s) with libcurl when it is there; macOS has it.
  extra+=(-lcurl)
  # MPVKit's FFmpeg (its libplacebo filter) was built against MPVKit's
  # libplacebo and asks for pl_log_create_<that API version>; this libplacebo
  # has only its own. pl_log_create and struct pl_log_params are the same
  # in both, so the old name forwards to the new one. The filter itself
  # needs Vulkan, which this libplacebo leaves out, so it never starts.
  want=$(nm -u "${libs[@]}" 2>/dev/null | sed -n 's/^ *_\(pl_log_create_[0-9]*\)$/\1/p' | sort -u || true)
  have=$(nm -gU "$LUMTUB_MPV_DIR/lib/libplacebo.a" 2>/dev/null | sed -n 's/^.* T _\(pl_log_create_[0-9]*\)$/\1/p' | sort -u | awk 'NR == 1' || true)
  [ -n "$have" ] || { echo "libplacebo.a has no pl_log_create" >&2; exit 1; }
  shim="$WORK/placebo_compat.c"
  {
    echo 'struct pl_log_params;'
    echo "const void *$have(int api_ver, const struct pl_log_params *params);"
    for name in $want; do
      [ "$name" = "$have" ] && continue
      echo "const void *$name(int api_ver, const struct pl_log_params *params) { return $have(api_ver, params); }"
    done
  } > "$shim"
  if grep -q '{' "$shim"; then
    echo "Forwarded to $have:" $want
    xcrun clang -c -O2 -arch arm64 -arch x86_64 -mmacosx-version-min="$MIN_MACOS" -o "$WORK/placebo_compat.o" "$shim"
    extra+=("$WORK/placebo_compat.o")
  fi
fi

if [ -z "$mpv" ]; then
  echo "mpvkit.lock has no Libmpv" >&2
  exit 1
fi

fw="$WORK/out/Mpv.framework"
mkdir -p "$fw/Versions/A/Headers/mpv" "$fw/Versions/A/Resources"
# MPVKit keeps them in Headers/mpv; plain Headers also works.
client=$(find "$headers" -name client.h | head -n1)
[ -n "$client" ] || { echo "Libmpv has no client.h" >&2; exit 1; }
cp "$(dirname "$client")"/*.h "$fw/Versions/A/Headers/mpv/"

# mpv's macOS code is partly Swift: link the Swift compatibility shims
# from the toolchain; the Swift runtime itself is part of macOS 12.
toolchain=$(dirname "$(dirname "$(xcrun -f swiftc)")")
swift_libs=(-L"$toolchain/lib/swift/macosx" -L"$(xcrun --show-sdk-path)/usr/lib/swift" -Wl,-rpath,/usr/lib/swift)

xcrun clang -dynamiclib \
  -arch arm64 -arch x86_64 \
  -mmacosx-version-min="$MIN_MACOS" \
  -install_name @rpath/Mpv.framework/Versions/A/Mpv \
  -o "$fw/Versions/A/Mpv" \
  -Wl,-force_load,"$mpv" \
  "${libs[@]}" \
  ${extra[@]+"${extra[@]}"} \
  -Wl,-exported_symbol,'_mpv_*' \
  -Wl,-dead_strip \
  -framework AVFoundation -framework AppKit -framework AudioToolbox \
  -framework CoreAudio -framework CoreFoundation -framework CoreGraphics \
  -framework CoreMedia -framework CoreServices -framework CoreText \
  -framework CoreVideo -framework Foundation -framework IOKit \
  -framework IOSurface -framework Metal -framework OpenGL \
  -framework QuartzCore -framework Security -framework SystemConfiguration \
  -framework VideoToolbox \
  -lbz2 -lc++ -lexpat -liconv -lresolv -lxml2 -lz \
  "${swift_libs[@]}"

cat > "$fw/Versions/A/Resources/Info.plist" <<PLIST
<?xml version="1.0" encoding="UTF-8"?>
<!DOCTYPE plist PUBLIC "-//Apple//DTD PLIST 1.0//EN" "http://www.apple.com/DTDs/PropertyList-1.0.dtd">
<plist version="1.0">
<dict>
  <key>CFBundleExecutable</key><string>Mpv</string>
  <key>CFBundleIdentifier</key><string>io.mpv.Mpv</string>
  <key>CFBundleName</key><string>Mpv</string>
  <key>CFBundlePackageType</key><string>FMWK</string>
  <key>CFBundleShortVersionString</key><string>1.0</string>
  <key>CFBundleVersion</key><string>1</string>
  <key>LSMinimumSystemVersion</key><string>$MIN_MACOS</string>
</dict>
</plist>
PLIST
ln -s A "$fw/Versions/Current"
ln -s Versions/Current/Mpv "$fw/Mpv"
ln -s Versions/Current/Headers "$fw/Headers"
ln -s Versions/Current/Resources "$fw/Resources"

lipo -info "$fw/Mpv"
otool -L "$fw/Mpv"
if nm -gU "$fw/Mpv" | grep -v ' _mpv_' | grep -q ' [TDS] '; then
  echo "Mpv exports more than mpv_* symbols:" >&2
  nm -gU "$fw/Mpv" | grep -v ' _mpv_' | head >&2
  exit 1
fi
nm -gU "$fw/Mpv" | grep -c ' _mpv_' | sed 's/^/mpv functions exported: /'

rm -rf "$OUT"
xcodebuild -create-xcframework -framework "$fw" -output "$OUT" > /dev/null
echo "Built $OUT"
