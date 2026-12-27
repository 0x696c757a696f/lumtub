#!/usr/bin/env bash
# Makes the Flatpak bundle from the NSH AppImage (ci/linux-flatpak.yml), then
# installs and starts it: no library may be missing.
#
#   linux-flatpak.sh <AppImage> <folder of all libmpv libraries> <bundle>
# For this machine's processor. A bundle named without nsh- is a formal
# release's, with the released app's id. Needs flatpak, flatpak-builder, xvfb and
# the flathub remote for the user.
set -euo pipefail
image=$(realpath "$1")
libmpv=$(realpath "$2")
bundle=$(realpath -m "$3")
here=$(cd "$(dirname "$0")" && pwd)
arch=$(uname -m)
app=io.github.lumtub.nsh
[[ $(basename "$bundle") == *_nsh-* ]] || app=io.github.lumtub.lumtub
work=$(mktemp -d)
trap 'rm -rf "${work:?}"' EXIT
sed "s/^app-id: .*/app-id: $app/" "$here/linux-flatpak.yml" > "$work/$app.yml"
cp "$image" "$work/lumtub.AppImage"
cp -a "$libmpv" "$work/libmpv"
cd "$work"
flatpak-builder --user --install-deps-from=flathub --disable-rofiles-fuse --force-clean \
  --arch="$arch" --default-branch=stable --repo=repo build "$app.yml"
flatpak build-bundle --arch="$arch" --runtime-repo=https://dl.flathub.org/repo/flathub.flatpakrepo \
  repo "$bundle" "$app" stable
ls -l "$bundle"

flatpak install -y --user --noninteractive "$bundle"
# libmpv is loaded only when a video plays, so its libraries are listed too.
libraries=$(flatpak run --user --command=sh "$app" -c \
  'LD_LIBRARY_PATH=/app/lumtub/usr/lib/libmpv ldd /app/lumtub/usr/lib/libmpv/libmpv.so.2 /app/lumtub/usr/lib/io.github.lumtub.nsh/Lumtub')
if grep 'not found' <<< "$libraries"; then
  echo "::error::A library is missing in the Flatpak"
  exit 1
fi
# Started on a virtual display for 20 seconds, as packages.yml does.
code=0
timeout 20 xvfb-run -a flatpak run --user "$app" > run.log 2>&1 || code=$?
cat run.log
if grep -E 'error while loading shared libraries|cannot open shared object file' run.log; then
  echo "::error::A library is missing in the Flatpak"
  exit 1
fi
echo "Exit code $code"
