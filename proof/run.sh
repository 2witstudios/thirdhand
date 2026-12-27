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
pkill -P "$limiter"; kill "$limiter" 2>/dev/null
if [ "$code" != 0 ]; then
  screencapture -x "$out/end.png"
  cp ~/.thirdhand/log.jsonl "$out/thirdhand.jsonl" 2>/dev/null
  cp ~/Library/Logs/DiagnosticReports/*.ips "$out/" 2>/dev/null
  { sw_vers; ps -axo pid,etime,%cpu,command; } > "$out/machine.txt"
fi
exit "$code"
