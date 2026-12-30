#!/bin/bash
# Lets these tests use Accessibility: `allow.sh stage web`. A hosted machine is thrown away afterwards, and lets root write this.
# Never do it on a person's Mac.
set -euo pipefail
cd "$(dirname "$0")/.."
[ "${RUNNER_ENVIRONMENT:-}" = github-hosted ] || { echo "this changes what programs may do: only on a hosted machine" >&2; exit 1; }
for test in "$@"; do
  program=$(cargo test -p mac-hands --locked --test "$test" --no-run --message-format json | python3 -c "import json, sys; print([m['executable'] for m in map(json.loads, sys.stdin) if m.get('executable')][-1])")
  sudo sqlite3 "/Library/Application Support/com.apple.TCC/TCC.db" "INSERT OR REPLACE INTO access (service, client, client_type, auth_value, auth_reason, auth_version, indirect_object_identifier_type, indirect_object_identifier, flags) VALUES ('kTCCServiceAccessibility', '$program', 1, 2, 4, 1, 0, 'UNUSED', 0);"
done
# The image's Chrome is marked as downloaded, so macOS would ask whether to open it.
sudo xattr -dr com.apple.quarantine "/Applications/Google Chrome.app"
sudo pkill -x tccd || true
