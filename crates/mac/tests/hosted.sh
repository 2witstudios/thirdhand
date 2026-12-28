#!/bin/bash
# The tests that open windows, on a hosted Mac: `hosted.sh stage` runs one, and `hosted.sh` says whether each of them ran.
# One that says it didn't run fails, and so does one that nobody ran: else a test could be left out without anybody seeing.
set -euo pipefail
cd "$(dirname "$0")/.."
[ "${RUNNER_ENVIRONMENT:-}" = github-hosted ] || { echo "this opens windows: only on a hosted machine" >&2; exit 1; }
said=$RUNNER_TEMP/said
mkdir -p "$said"

if [ $# = 1 ]; then
  cargo test -p mac-hands --locked --test "$1" -- --ignored 2>&1 | tee "$said/$1"
  if grep '^not run: ' "$said/$1" >&2; then echo "FAILED: $1 has to run here" >&2; exit 1; fi
  exit
fi

# Those with a harness of their own open windows. None found would be a change to Cargo.toml that this doesn't read.
all=$(awk -F'"' '/^\[/ {name = ""} /^name = / {name = $2} /^harness = false/ {print name}' Cargo.toml)
[ -n "$all" ] || { echo "FAILED: Cargo.toml names no window test" >&2; exit 1; }
failed=0
for name in $all; do
  if [ ! -s "$said/$name" ] || ! grep -q '^ok ' "$said/$name"; then echo "FAILED: $name didn't run" >&2; failed=1; fi
done
# A slow machine can leave a loss of memory untold. One is no failure, and it stands on the run's own page. More, and the run has told
# too little.
slow=$(cat "$said"/* | sed -n 's/^too slow to tell: //p')
if [ -n "$slow" ]; then
  count=$(wc -l <<< "$slow" | tr -d ' ')
  [ "$count" = 1 ] && as=warning || { as=error; failed=1; }
  echo "::$as::$count of the measurements of memory were too slow to tell: ${slow//$'\n'/, }"
fi
[ $failed = 0 ] && echo "all ran: ${all//$'\n'/ }"
exit $failed
