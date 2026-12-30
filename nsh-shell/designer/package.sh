#!/usr/bin/env bash
# Builds the skin designer for the web into $1 (served at /skin-preview/):
# the NSH app of this folder, and beside it the built-in skins' folders,
# which the page reads when one is chosen. Needs `nsh` on the PATH, or built
# by ../fetch-nsh.sh --cli.
set -euo pipefail
out="${1:?usage: package.sh <output folder>}"
# Named from where the caller stands, before the script moves.
case "$out" in
  /*) ;;
  *) out="$PWD/$out" ;;
esac
here="$(cd "$(dirname "$0")" && pwd)"
skins="$here/../../skins"
cd "$here"
if ! command -v nsh >/dev/null; then
  PATH="$here/../.nsh-src/target/release:$PATH"
fi

# An app's files must lie inside its folder: the fonts are copies of the
# app's, named in src/fonts.ts.
mkdir -p fonts
sed -n "s|^import '\.\./fonts/\(.*\)';$|\1|p" src/fonts.ts | while read -r font; do
  cp "../fonts/$font" "fonts/$font"
done

nsh package App.tsx --target web
rm -rf "$out"
mkdir -p "$out"
cp -r ".nsh/out/Lumtub skin designer/." "$out/"
# GitHub Pages compresses what it serves itself and never reads these.
find "$out" -type f \( -name '*.br' -o -name '*.gz' \) -delete

mkdir "$out/skins"
for skin in "$skins"/*/; do
  id="$(basename "$skin")"
  [ -f "$skin/skin.jsonc" ] || continue
  [ "$id" = template ] && continue
  cp -r "$skin" "$out/skins/$id"
done
du -sh "$out"
