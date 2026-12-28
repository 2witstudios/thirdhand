#!/usr/bin/env bash
# as-an-app.sh <command...>: runs it as launchd starts an app that someone uses, and shows and ends as it does. Only on GitHub's hosted Macs.
# What their runner starts itself gets its timers late: a wait of 20 ms took up to 102 ms, and up to 15 ms longer than asked when
# started like this (macOS 15 and 26, run 52197548466). Whatever the command starts has it too: `waits.py` measures that.
set -euo pipefail
[ "${RUNNER_ENVIRONMENT:-}" = github-hosted ] || { echo "as-an-app.sh is only for a hosted machine" >&2; exit 2; }
at=$(mktemp -d); label=proof.$$; job=gui/$UID/$label; : > "$at/said"
# bash stays the job's own program, because the image lets that one use other apps. What a Homebrew Python starts, macOS puts down to that Python
# instead (run 52201648887), so it has to be allowed by itself, as in rivals/setup/mac.sh.
python3 - "$at" "$label" "$PWD" "$@" > "$at/job.plist" <<'P'
import os, plistlib, sys
at, label, folder, *command = sys.argv[1:]
sys.stdout.buffer.write(plistlib.dumps({"Label": label, "ProgramArguments": ["/bin/bash", "-c", '"$@"; echo $? > "$0/code"', at, *command], "ProcessType": "Interactive", "RunAtLoad": True,
                                        "WorkingDirectory": folder, "EnvironmentVariables": dict(os.environ), "StandardOutPath": at + "/said", "StandardErrorPath": at + "/said"}))
P
tail -f "$at/said" & shows=$!
trap 'launchctl bootout "$job" 2> /dev/null || true; kill $shows' EXIT
launchctl bootstrap "gui/$UID" "$at/job.plist"
until [ -s "$at/code" ]; do
  # Ended without having said how: killed, or never begun.
  launchctl print "$job" 2> /dev/null | grep -qE '^[[:space:]]*(last exit code = [0-9]|last terminating signal = )' && { sleep 1; [ -s "$at/code" ] || { echo "it ended without a word" >&2; exit 1; }; }
  sleep 1
done
sleep 1; exit "$(cat "$at/code")"
