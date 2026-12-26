#!/usr/bin/env bash
# Writes the notes of an NSH prerelease to stdout: what it is, what changed
# since the NSH prerelease before it, and which file suits which device.
#
#   prerelease-notes.sh <tag>      with GH_TOKEN and GITHUB_REPOSITORY set
#
# The changes are the "- " lines of this branch's own commits
# ("nsh-shell: ..."), or the first line of one without them, the newest
# commit first, a line two commits share once, at most 40. With no earlier
# prerelease, or when GitHub cannot be asked, the section is left out: the
# notes never stop a prerelease.
set -uo pipefail

tag=${1:?the tag}
repo=${GITHUB_REPOSITORY:?}
[[ $tag =~ ^v[0-9][0-9A-Za-z.+_-]*-nsh$ ]] || { echo "Not an NSH tag: $tag" >&2; exit 1; }
most=40

previous=$(gh api "repos/$repo/releases?per_page=30" 2>/dev/null |
  jq -r --arg tag "$tag" '
    [.[] | select(.tag_name | endswith("-nsh")) | select(.tag_name != $tag)]
    | sort_by(.published_at) | last | .tag_name // ""' 2>/dev/null) || previous=""

changes=""
count=0
if [[ $previous =~ ^v[0-9][0-9A-Za-z.+_-]*-nsh$ ]]; then
  subjects=$(gh api "repos/$repo/compare/$previous...$tag" 2>/dev/null |
    jq -r '
      [.commits[].commit.message
       | select(test("^nsh-shell[^:]*: "))
       | sub("^nsh-shell[^:]*: *"; "")
       | split("\n- ")
       | if length > 1 then .[1:] else [.[0] | split("\n")[0]] end
       | map(gsub("\\s+"; " "))]
      | reverse | add // [] | .[]' 2>/dev/null | awk '!seen[$0]++') || subjects=""
  if [[ -n $subjects ]]; then
    count=$(wc -l <<<"$subjects")
    # Each on a line of its own, its first letter a capital; what a subject
    # holds stays text (no link, picture or mention is made of it).
    changes=$(head -n "$most" <<<"$subjects" | while IFS= read -r line; do
      line=${line//[\[\]<>@\`]/}
      printf -- '- %s%s\n' "$(tr '[:lower:]' '[:upper:]' <<<"${line:0:1}")" "${line:1}"
    done)
  fi
fi

cat <<EOF
Test build of the next Lumtub: the same app on NSH and Rust, without Flutter. It is for trying out, not yet for every day. It updates itself from the next NSH test build, and the released Lumtub never offers it.

EOF

if [[ -n $changes ]]; then
  echo "## What changed since ${previous#v}"
  echo
  echo "$changes"
  if ((count > most)); then
    echo "- and $((count - most)) more"
  fi
  echo
  echo "[Every change](https://github.com/$repo/compare/$previous...$tag)"
  echo
fi

cat <<'EOF'
## Which file to download

| Your device | File |
|---|---|
| Windows PC from 2015 on (AVX2), **pick this if unsure** | `nsh-windows-x64-v3-setup.exe` (installer) or `nsh-windows-x64-v3.zip` |
| Older Windows PC | `nsh-windows-x64-setup.exe` or `nsh-windows-x64.zip` |
| Windows on ARM | `nsh-windows-arm64-setup.exe` or `nsh-windows-arm64.zip` |
| Mac with Apple silicon (M1 and later) | `nsh-macos-arm64.dmg` |
| Intel Mac | `nsh-macos-x64.dmg` |
| Linux PC from 2015 on (AVX2), **pick this if unsure** | `nsh-linux-x64-v3.AppImage` |
| Older 64-bit Linux PC | `nsh-linux-x64.AppImage` or `nsh-linux-x64.flatpak` |
| ARM64 Linux, such as a Raspberry Pi 5 | `nsh-linux-arm64.AppImage` or `nsh-linux-arm64.flatpak` |
| Most Android phones, tablets and TVs, **pick this if unsure** | `nsh-android.apk` |
| Older 32-bit Android devices and many TV boxes | `nsh-android-armeabi-v7a.apk` |
| Android emulators and x86 Chromebooks | `nsh-android-x86_64.apk` |
| iPhone and iPad (sideloaded) | `nsh-ios.ipa`, or `nsh-ios-trollstore.tipa` for TrollStore |

The Mac and iPhone files are built last and join this page up to two hours after the others; one that is missing did not build this time.

## Good to know

- On Windows and Linux it installs beside the released Lumtub, and its first start brings over the watch history, follows, playlists and searches of the released app.
- The Android package is signed as the released Lumtub is: it takes that app's place and keeps what it stored. An NSH test build from before 24 December 2026 carries another key, so export a backup in Settings and remove it once.
- On iPhone and iPad it takes the place of a sideloaded Lumtub and keeps what that one stored.
- Each file has a `.sig` next to it, which Lumtub checks before it installs an update.
EOF
