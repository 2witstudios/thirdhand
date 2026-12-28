#!/bin/bash
# trial.sh <what> <commit> <commit of the form>: the tests of an app that starts, three times.
set -euo pipefail
git reset -q --hard "$GITHUB_SHA"
cp crates/mac/tests/trial.py "$RUNNER_TEMP/trial.py"
git checkout -q --force "$2"
git show "$3:crates/mac/tests/mac/form/main.swift" > crates/mac/tests/mac/form/main.swift
python3 "$RUNNER_TEMP/trial.py"
program=$(cargo test -p mac-hands --locked --test stage --no-run --message-format json | python3 -c "import json, sys; print([m['executable'] for m in map(json.loads, sys.stdin) if m.get('executable')][-1])")
sudo sqlite3 "/Library/Application Support/com.apple.TCC/TCC.db" "INSERT OR REPLACE INTO access (service, client, client_type, auth_value, auth_reason, auth_version, indirect_object_identifier_type, indirect_object_identifier, flags) VALUES ('kTCCServiceAccessibility', '$program', 1, 2, 4, 1, 0, 'UNUSED', 0);"
sudo pkill -x tccd || true
for n in 1 2 3; do
  THIRDHAND_TRACE=1 THIRDHAND_ONLY="an app that starts" bash crates/mac/tests/hosted.sh stage 2>&1 | sed "s/^/[$1 $n] /" || true
done
