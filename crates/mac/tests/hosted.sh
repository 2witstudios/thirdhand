#!/bin/bash
# The tests that open windows, on a hosted Mac: `hosted.sh stage` runs one, and `hosted.sh` says whether each of them ran,
# or `hosted.sh without files` whether all but that one did.
# One that says it didn't run fails, and so does one that nobody ran: else a test could be left out without anybody seeing.
set -euo pipefail
cd "$(dirname "$0")/.."
[ "${RUNNER_ENVIRONMENT:-}" = github-hosted ] || { echo "this opens windows: only on a hosted machine" >&2; exit 1; }
said=$RUNNER_TEMP/said
mkdir -p "$said"

# Each test has browsers of its own and leaves none open: an app is found by its name, so one of an earlier test would be taken for this
# one's. Safari opens the tabs of one that was killed again.
fresh() {
  for app in Cover "Google Chrome" Safari; do
    for how in TERM KILL; do
      pkill "-$how" -x "$app" || break
      for _ in $(seq 25); do pgrep -qx "$app" || break; sleep 0.2; done
    done
    if pgrep -lx "$app"; then echo "FAILED: $app doesn't end" >&2; exit 1; fi
  done
  for kept in "$HOME"/Library/{,Containers/com.apple.Safari/Data/Library/}{Safari/LastSession.plist,"Saved Application State/com.apple.Safari.savedState"}; do
    [ ! -e "$kept" ] || rm -rf "$kept" || echo "stays: ${kept##*/}"
  done
}

if [ $# = 1 ]; then
  program=$(cargo test -p mac-hands --locked --test "$1" --no-run --message-format json | python3 -c "import json, sys; print([m['executable'] for m in map(json.loads, sys.stdin) if m.get('executable')][-1])")
  # As launchd starts the app (app/mac/bundle/agent.plist). What the runner starts has its waits end up to 85 ms late, and what
  # is started like this up to 15 (macOS 15 and 26, run 52197548466).
  job=gui/$UID/mac-hands.$1 plist=$RUNNER_TEMP/$1.plist
  python3 - "$program" "mac-hands.$1" "$said/$1" "$PWD" > "$plist" <<'P'
import os, plistlib, sys
program, label, said, folder = sys.argv[1:]
job = {"Label": label, "ProgramArguments": [program, "--ignored"], "ProcessType": "Interactive", "RunAtLoad": True,
       "WorkingDirectory": folder, "EnvironmentVariables": dict(os.environ), "StandardOutPath": said, "StandardErrorPath": said}
sys.stdout.buffer.write(plistlib.dumps(job))
P
  : > "$said/$1"
  fresh
  tail -f "$said/$1" & shows=$!
  # Also when the step runs out of time: launchd would let it go on into the next one.
  trap 'launchctl bootout "$job" 2>/dev/null || true; kill $shows; fresh' EXIT
  launchctl bootstrap "gui/$UID" "$plist"
  ended='s/^[[:space:]]*(last exit code = [0-9]+|last terminating signal = ).*/&/p'
  until how=$(launchctl print "$job" | sed -nE "$ended") && [ -n "$how" ]; do sleep 1; done
  sleep 1
  if grep '^not run: ' "$said/$1" >&2; then echo "FAILED: $1 has to run here" >&2; exit 1; fi
  grep -qE 'last exit code = 0$' <<< "$how" || { echo "FAILED: $1, $how" >&2; exit 1; }
  exit
fi

# Those with a harness of their own open windows. None found would be a change to Cargo.toml that this doesn't read.
all=$(awk -F'"' '/^\[/ {name = ""} /^name = / {name = $2} /^harness = false/ {print name}' Cargo.toml | grep -vxF "${2:-nothing}")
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
