#!/usr/bin/env bash
# Writes the notes of a formal release to stdout: release-notes/<version>.md
# and which file suits which device (release-notes/_which-file.md), each file
# linked to that release's own copy, with the package managers that list
# Lumtub, as build.yml does for the Flutter app.
#
#   release-notes.sh <tag>      with GH_TOKEN set, from the repository's root
set -euo pipefail

tag=${1:?the tag}
repo=${GITHUB_REPOSITORY:-0x696c757a696f/lumtub}
[[ $tag =~ ^v([0-9]+\.[0-9]+\.[0-9]+)-[0-9a-f]{7}$ ]] || { echo "Not the tag of a formal release: $tag" >&2; exit 1; }
version=${BASH_REMATCH[1]}

managers=()
if gh api repos/microsoft/winget-pkgs/contents/manifests/l/Lumtub/Lumtub --silent 2> /dev/null; then
  # shellcheck disable=SC2016 # the backticks are Markdown.
  managers+=('- Windows: `winget install Lumtub.Lumtub`')
fi
if gh api repos/ScoopInstaller/Extras/contents/bucket/lumtub.json --silent 2> /dev/null; then
  # shellcheck disable=SC2016 # the backticks are Markdown.
  managers+=('- Windows: `scoop bucket add extras` then `scoop install lumtub`')
fi

cat "release-notes/$version.md"
python3 -I - "$tag" "$repo" "${managers[@]}" <<'PY'
import re, sys
tag, repo, *managers = sys.argv[1:]
text = open("release-notes/_which-file.md", encoding="utf-8").read()
base = f"https://github.com/{repo}/releases/download/{tag}/Lumtub_{tag[1:]}_"
text = re.sub(r"`([a-z0-9_-]+(?:-setup\.exe|\.zip|\.AppImage|\.flatpak|\.dmg|\.apk|\.ipa|\.tipa))`",
              lambda m: f"[`{m[1]}`]({base}{m[1]})", text)
block = "\nOr with a package manager:\n\n" + "\n".join(managers) + "\n" if managers else ""
sys.stdout.write(text.replace("<!-- package managers -->\n", block))
PY
