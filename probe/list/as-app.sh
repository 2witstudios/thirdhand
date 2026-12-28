#!/bin/bash
# Runs a program as launchd starts the app, so that its waits end in time, and shows what it says. usage: as-app.sh <minutes> <program> <arguments>
set -euo pipefail
[ "${RUNNER_ENVIRONMENT:-}" = github-hosted ] || exit 1
most=$1; shift; label=list.$RANDOM; said=$RUNNER_TEMP/$label.txt; : > "$said"
python3 - "$label" "$said" "$PWD" "$@" > "$RUNNER_TEMP/$label.plist" <<'P'
import os, plistlib, sys
label, said, folder, *run = sys.argv[1:]
sys.stdout.buffer.write(plistlib.dumps({"Label": label, "ProgramArguments": run, "ProcessType": "Interactive", "RunAtLoad": True, "WorkingDirectory": folder, "EnvironmentVariables": dict(os.environ), "StandardOutPath": said, "StandardErrorPath": said}))
P
launchctl bootstrap "gui/$UID" "$RUNNER_TEMP/$label.plist"
for ((i = 0; i < most * 60; i++)); do how=$(launchctl print "gui/$UID/$label" | sed -nE 's/^[[:space:]]*(last exit code = [0-9]+|last terminating signal = ).*/&/p'); [ -z "$how" ] || break; sleep 1; done
cat "$said"; echo "ended: ${how:-NOT IN TIME}"; launchctl bootout "gui/$UID/$label" || true
