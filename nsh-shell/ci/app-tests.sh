#!/usr/bin/env bash
# Runs a file of app tests. They mostly wait for the app, so the file is run
# in parts side by side, each with data of its own. A test that failed is run
# again at once by nsh (`--retry`), and one that failed both times once more
# by itself: the step fails if it fails again, and a test that passed only on
# a later try is named in a warning, so that it is seen and made steady. More
# than MOST failures are a broken build, not chance, and nothing is run by
# itself.
#
#   app-tests.sh <test file> [parts]      from nsh-shell, with nsh on the PATH
set -uo pipefail

file=${1:?the test file}
parts=${2:-3}
most=3
# A runner of macOS takes five times as long as a desk computer, more than
# the 30 seconds a test has by itself.
limit_ms=90000
logs=$(mktemp -d)
name=${file%.test.tsx}
trap 'rm -rf "$logs" "$name".part[0-9].test.tsx' EXIT

# Runs nsh test over a data folder of its own.
run() {
  local home
  home=$(mktemp -d "$logs/home.XXXXXX")
  if command -v cygpath > /dev/null; then home=$(cygpath -m "$home"); fi
  LUMTUB_HOME=$home nsh test "$@" --retry 1
}

# Names the tests nsh ran again itself, from lines like
# "✓ App.part0.test.tsx › the name (2.5s) (flaky, attempt 2)".
flaky() {
  cat "$logs"/*.log | sed -e 's/\x1b\[[0-9;]*m//g' |
    sed -n 's/^.*✓ [^›]*› \(.*\) ([^()]*) (flaky, attempt [0-9]*)[[:space:]]*$/::warning::Passed only the second time: \1/p' |
    sort -u
}

# Writes part [1] of [2] of the file: every [2]th test, from the [1]th on.
split() {
  sed "s|^import {expect, open, test, type App\\(.*\\)} from 'nsh/test';|import {expect, open, test as each, type App\\1} from 'nsh/test';\\
let nth = 0;\\
const test = (name: string, run: Parameters<typeof each>[1]) => {\\
  if (nth++ % $2 === $1) each(name, run, $limit_ms);\\
};|" "$file" > "$name.part$1.test.tsx"
  grep -q "test as each" "$name.part$1.test.tsx" ||
    { echo "::error::$file imports nsh/test another way than this script expects"; return 1; }
}

part() {
  split "$1" "$parts" && run "$name.part$1.test.tsx"
}

pids=()
for ((i = 0; i < parts; i++)); do
  part "$i" > "$logs/$i.log" 2>&1 &
  pids+=($!)
  # The first one builds the app; the others find it built.
  while [ "$i" -eq 0 ] && kill -0 "${pids[0]}" 2> /dev/null && ! grep -q Bundled "$logs/0.log"; do
    sleep 1
  done
done
status=0
unbuilt=()
for ((i = 0; i < parts; i++)); do
  wait "${pids[$i]}" && continue
  if grep -q '✗' "$logs/$i.log"; then status=1; else unbuilt+=("$i"); fi
done
# A part that failed with no failed test did not build its runner: Windows
# does not replace a program that another part is running. With the others
# ended it is run once more.
for i in ${unbuilt[@]+"${unbuilt[@]}"}; do
  part "$i" > "$logs/$i.log" 2>&1 || status=1
done
for ((i = 0; i < parts; i++)); do
  echo "::group::Part $((i + 1)) of $parts"
  cat "$logs/$i.log"
  echo "::endgroup::"
done
flaky
if [ "$status" -eq 0 ]; then
  exit 0
fi

# "✗ App.part0.test.tsx › the name (6.3s) (2 attempts)", colours taken off.
# macOS has bash 3.2, which knows no mapfile.
failed=()
while IFS= read -r test; do
  failed+=("$test")
done < <(
  cat "$logs"/*.log | sed -e 's/\x1b\[[0-9;]*m//g' -e 's/ ([0-9]* attempts)[[:space:]]*$//' |
    sed -n 's/^.*✗ [^›]*› \(.*\) ([^()]*)[[:space:]]*$/\1/p' |
    sort -u
)
if [ "${#failed[@]}" -eq 0 ] || [ "${#failed[@]}" -gt "$most" ]; then
  echo "::error::${#failed[@]} app tests failed"
  exit "$status"
fi

split 0 1
for test in "${failed[@]}"; do
  echo "Running again: $test"
  if ! run "$name.part0.test.tsx" --filter "$test"; then
    echo "::error::Failed twice: $test"
    exit 1
  fi
  echo "::warning::Passed only the second time: $test"
done
