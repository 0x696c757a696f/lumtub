#!/usr/bin/env bash
# Builds the skin preview (lib/skin_preview, Flutter for the web) into
# $1/skin-preview, served at /skin-preview/ next to the website. The app's
# translations, search phrases and other files the preview never reads are
# left out, and so are the debug symbols.
set -euo pipefail
out="${1:?usage: skin-preview.sh <site dist folder>}"
root="$(cd "$(dirname "$0")/.." && pwd)"
cd "$root"
flutter build web -t lib/skin_preview/main.dart --release --no-wasm-dry-run \
  --no-web-resources-cdn --base-href /skin-preview/
rm -rf "$out/skin-preview"
cp -r build/web "$out/skin-preview"
cd "$out/skin-preview"
rm -rf assets/assets/l10n assets/assets/search_phrases.json assets/assets/learning \
  assets/assets/botguard assets/python assets/wander canvaskit/*.symbols flutter.js.map
du -sh .
