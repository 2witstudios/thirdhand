#!/bin/bash
# Opens one of the apps behind the person's and measures its lists. usage: one.sh <app>
set -euo pipefail
[ "${RUNNER_ENVIRONMENT:-}" = github-hosted ] || exit 1
t=$RUNNER_TEMP; log=$t/$1.log; : > "$log"
open -g --env PROBE_LOG="$log" "$t/$1.app"
for i in $(seq 20); do grep -q up "$log" && break; sleep 1; done; sleep 2
probe/list/as-app.sh 13 "$t/native" "$1" "$(pgrep -x "$1")" "$log" "$(pgrep -x Writer)" "$t/keys.log"
pkill -x "$1"
