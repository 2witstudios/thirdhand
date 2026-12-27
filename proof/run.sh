#!/usr/bin/env bash
# Run one suite with a time limit, and keep what explains a failure in proof/out/<name>: what it printed,
# thirdhand's own record, and pictures of the screen. Only for GitHub's hosted Macs, which nobody looks at.
#   usage: proof/run.sh <name> <seconds> <command...>
set -uo pipefail
cd "$(dirname "$0")/.."
[ "${RUNNER_ENVIRONMENT:-}" = github-hosted ] || { echo "proof/run.sh takes pictures of the screen: only on a hosted machine" >&2; exit 2; }
name=$1 limit=$2; shift 2
out=proof/out/$name; mkdir -p "$out"
export PROOF_OUT="$PWD/$out" PYTHONUNBUFFERED=1 PYTHONFAULTHANDLER=1

"$@" > >(tee "$out/log.txt") 2>&1 &
suite=$!
( sleep "$limit"
  echo "FAIL $name: still running after $limit s" | tee -a "$out/log.txt"
  screencapture -x "$out/hung.png"
  kill -ABRT "$suite"; sleep 2; kill -KILL "$suite" ) 2>/dev/null &
limiter=$!
wait "$suite"; code=$?
kill "$limiter" $(pgrep -P "$limiter") 2>/dev/null  # itself first: with only its sleep ended it would go on to say that time is up
wait "$limiter" 2>/dev/null  # or bash reports its end, with the words above in it
if [ "$code" != 0 ]; then
  screencapture -x "$out/end.png"
  cp ~/.thirdhand/log.jsonl "$out/thirdhand.jsonl" 2>/dev/null
  cp ~/Library/Logs/DiagnosticReports/*.ips "$out/" 2>/dev/null
  { sw_vers; ps -axo pid,etime,%cpu,command; } > "$out/machine.txt"
fi
exit "$code"
