#!/usr/bin/env bash
# Runs a command in Ubuntu 22.04, whose glibc 2.35 sets the oldest Linux the
# packages run on: the oldest Ubuntu LTS in standard support, as build.yml
# builds the Flutter app's. The container stays for the whole job; this
# repository and RUNNER_TEMP are at the paths they have outside it, and what
# it writes belongs to the user who calls this.
#
#   linux-jammy.sh start        makes it, with the build tools
#   linux-jammy.sh <command>    runs it in nsh-shell; LUMTUB_*, RUSTFLAGS and
#                               GITHUB_REPOSITORY go along, and it builds
#                               against $RUNNER_TEMP/gtk (linux-gtk.sh)
set -euo pipefail
root=$(cd "$(dirname "$0")/../.." && pwd)
name=lumtub-jammy
home="$RUNNER_TEMP/jammy-home"

if [ "$1" != start ]; then
  pass=()
  for variable in RUSTFLAGS GITHUB_REPOSITORY $(compgen -e LUMTUB_ || true); do pass+=(-e "$variable"); done
  # shellcheck disable=SC2016
  exec docker exec "${pass[@]}" -e PKG_CONFIG_PATH="$RUNNER_TEMP/gtk/lib/pkgconfig:$RUNNER_TEMP/gtk/share/pkgconfig" \
    -e LD_LIBRARY_PATH="$RUNNER_TEMP/gtk/lib" "$name" bash -c \
    '. "$HOME/cargo-env"; export PATH="$HOME/.cargo/bin:$PWD/.nsh-src/target/release:$PATH"; exec "$@"' bash "$@"
fi

# shellcheck source=/dev/null
. "$root/.github/pins.env"
mkdir -p "$home"
# ubuntu:22.04, by the digest build.yml has, from Amazon's or Google's copy of
# Docker's official images, or from Docker: each turns runners away at times.
for registry in public.ecr.aws/docker/library mirror.gcr.io/library docker.io/library; do
  image="$registry/ubuntu@sha256:b000e69a50ff940390233025e7a337fb8469b509e2334fa4d018ac30f3e18cdb"
  docker pull --quiet "$image" && break
done
docker run -d --name "$name" --network host --user "$(id -u):$(id -g)" \
  -v "$root:$root" -v "$RUNNER_TEMP:$RUNNER_TEMP" -w "$root/nsh-shell" \
  -e HOME="$home" -e RUNNER_TEMP="$RUNNER_TEMP" -e CARGO_INCREMENTAL=0 \
  "$image" \
  sleep infinity > /dev/null

# On Azure's mirror first, as build.yml: the main archive can crawl.
docker exec -i --user root -e DEBIAN_FRONTEND=noninteractive "$name" bash -s > "$RUNNER_TEMP/jammy.log" <<'TOOLS' ||
set -eu
echo 'Acquire::Retries "5";' > /etc/apt/apt.conf.d/80retries
sed -i -e 's#http://\(archive\|security\).ubuntu.com#http://azure.archive.ubuntu.com#' \
  -e 's#http://ports.ubuntu.com#http://azure.ports.ubuntu.com#' /etc/apt/sources.list
install_tools() {
  timeout 300 apt-get update
  timeout 900 apt-get install -y --no-install-recommends ca-certificates curl git file xz-utils \
    clang libclang-dev cmake ninja-build pkg-config python3-venv python3-packaging binutils desktop-file-utils \
    bison gettext sassc libffi-dev libpcre2-dev libmount-dev zlib1g-dev libexpat1-dev \
    libpango1.0-dev libcairo2-dev libgdk-pixbuf-2.0-dev libgraphene-1.0-dev libepoxy-dev libxkbcommon-dev \
    libtiff-dev libjpeg-dev libpng-dev libdrm-dev iso-codes libegl-dev libgles-dev \
    libx11-dev libxext-dev libxi-dev libxrandr-dev libxcursor-dev libxdamage-dev libxfixes-dev libxinerama-dev
}
install_tools || {
  sed -i 's#http://azure\.\(archive\|ports\)\.ubuntu\.com#http://\1.ubuntu.com#' /etc/apt/sources.list
  install_tools
}
TOOLS
  { tail -n 40 "$RUNNER_TEMP/jammy.log"; exit 1; }

case "$(uname -m)" in
  x86_64) triple=x86_64-unknown-linux-gnu sum=$RUSTUP_SHA256_X86_64_LINUX ;;
  aarch64) triple=aarch64-unknown-linux-gnu sum=$RUSTUP_SHA256_AARCH64_LINUX ;;
  *) echo "No rustup-init pinned for $(uname -m)" >&2; exit 1 ;;
esac
curl -fsSL --retry 5 --retry-all-errors -o "$RUNNER_TEMP/rustup-init" \
  "https://static.rust-lang.org/rustup/archive/$RUSTUP_VERSION/$triple/rustup-init"
echo "$sum  $RUNNER_TEMP/rustup-init" | sha256sum -c -
chmod +x "$RUNNER_TEMP/rustup-init"
docker exec "$name" "$RUNNER_TEMP/rustup-init" -y -q --profile minimal --default-toolchain stable --no-modify-path
# Both checkouts are the caller's; the Cargo fork as on the runner itself
# (DESIGN.md "Cargo").
docker exec "$name" git config --global --add safe.directory '*'
docker exec "$name" bash -c 'PATH="$HOME/.cargo/bin:$PATH" ci/cargo-fork.sh > "$HOME/cargo-env"'
