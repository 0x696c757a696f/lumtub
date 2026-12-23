#!/usr/bin/env bash
# Runs a file of app tests. A test that failed is run once more by itself:
# the step fails if it fails again, and a test that passed the second time
# is named in a warning, so that it is seen and made steady. More than
# MOST failures are a broken build, not chance, and nothing is run again.
#
#   app-tests.sh <test file>      from nsh-shell, with nsh on the PATH
set -uo pipefail

file=${1:?the test file}
most=3
log=$(mktemp)
trap 'rm -f "$log"' EXIT

nsh test "$file" 2>&1 | tee "$log"
status=${PIPESTATUS[0]}
if [ "$status" -eq 0 ]; then
  exit 0
fi

# "✗ App.test.tsx › the name (6.3s)", colours taken off.
mapfile -t failed < <(
  sed -e 's/\x1b\[[0-9;]*m//g' "$log" |
    sed -n 's/^.*✗ [^›]*› \(.*\) ([^()]*)[[:space:]]*$/\1/p' |
    sort -u
)
if [ "${#failed[@]}" -eq 0 ] || [ "${#failed[@]}" -gt "$most" ]; then
  exit "$status"
fi

for name in "${failed[@]}"; do
  echo "Running again: $name"
  if ! nsh test "$file" --filter "$name"; then
    echo "::error::Failed twice: $name"
    exit 1
  fi
  echo "::warning::Passed only the second time: $name"
done
