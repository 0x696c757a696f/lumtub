#!/usr/bin/env bash
# Installs huacnlee/cargo (DESIGN.md "Cargo") the way its own installer
# does: the latest release, as $CARGO_HOME/bin/cargo, rustup's cargo kept
# beside it as cargo.rustup, its own daily self-update left on. On Windows
# its install.ps1 does the same.
#
# Usage: ci/cargo-fork.sh
# In GitHub Actions it also writes the build environment to GITHUB_ENV;
# elsewhere it prints `export` lines for `eval "$(ci/cargo-fork.sh)"`.
set -euo pipefail

source_url=https://raw.githubusercontent.com/huacnlee/cargo/main
fetch() { curl --proto '=https' --tlsv1.2 -fsSL --retry 4 "$1"; }
repository=https://github.com/huacnlee/cargo
# The newest release: the tags are read from git rather than the releases
# page, which some proxies refuse, and the newest one whose packages are
# published is taken. A tag is pushed before its packages are built, and
# a build of theirs can fail, so the newest tag may have none.
published() {
  curl --proto '=https' --tlsv1.2 -fsSIL --retry 2 -o /dev/null \
    "$repository/releases/download/v$1/SHA256SUMS" 2> /dev/null
}
latest=
for tag in $(git ls-remote --tags --refs "$repository" 'v*' |
  sed 's#.*refs/tags/v##' | sort -rV | head -5); do
  if published "$tag"; then latest="$tag"; break; fi
  echo "cargo-fork: $tag has no packages yet, trying the one before" >&2
done
[ -n "$latest" ] || { echo 'cargo-fork: no release found' >&2; exit 1; }
export CARGO_FORK_VERSION="$latest"

case "$(uname -s)" in
  MINGW* | MSYS* | CYGWIN*)
    script="$(mktemp -d)/install.ps1"
    fetch "$source_url/install.ps1" > "$script"
    powershell.exe -NoProfile -ExecutionPolicy Bypass -File "$(cygpath -w "$script")" -Version "$latest" >&2
    ;;
  *) fetch "$source_url/install.sh" | sh >&2 ;;
esac

# Cranelift on nightly is left to release-like LLVM builds; ~/.cargo/targets
# is collected after every build within what a CI runner's disk and cache
# hold. The caller's own values win.
env_lines=(
  "CARGO_DEV_CRANELIFT=${CARGO_DEV_CRANELIFT:-0}"
  "CARGO_BUILD_GC_FREQUENCY=${CARGO_BUILD_GC_FREQUENCY:-always}"
  "CARGO_BUILD_GC_MAX_SIZE=${CARGO_BUILD_GC_MAX_SIZE:-auto}"
  "CARGO_BUILD_GC_SHARED_MAX_SIZE=${CARGO_BUILD_GC_SHARED_MAX_SIZE:-10 GiB}"
  "CARGO_BUILD_GC_PROJECTS_MAX_SIZE=${CARGO_BUILD_GC_PROJECTS_MAX_SIZE:-10 GiB}"
)
# In CI no edit follows a build: incremental caches would only double what
# ~/.cargo/targets holds and the cache saves.
if [ -n "${GITHUB_ENV:-}" ]; then env_lines+=("CARGO_INCREMENTAL=${CARGO_INCREMENTAL:-0}"); fi
for line in "${env_lines[@]}"; do export "${line?}"; done

cargo -V >&2
if [ -n "${GITHUB_ENV:-}" ]; then
  printf '%s\n' "${env_lines[@]}" >> "$GITHUB_ENV"
else
  for line in "${env_lines[@]}"; do printf 'export %s=%q\n' "${line%%=*}" "${line#*=}"; done
fi
