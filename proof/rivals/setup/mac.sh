#!/usr/bin/env bash
# Each tool as its makers' documentation says, on a hosted Mac. DO_NOT_TRACK is the first thing Cua Driver looks at
# before it sends anything; the other two send nothing that we found.
set -euo pipefail
[ "${RUNNER_ENVIRONMENT:-}" = github-hosted ] || { echo "only on a hosted Mac" >&2; exit 2; }
export DO_NOT_TRACK=1
db="/Library/Application Support/com.apple.TCC/TCC.db"
# What a person allows in System Settings. A hosted machine is thrown away afterwards, and lets root write it.
allow() { sudo sqlite3 "$db" "INSERT OR REPLACE INTO access (service, client, client_type, auth_value, auth_reason, auth_version, indirect_object_identifier_type, indirect_object_identifier, flags) VALUES ('$1', '$2', $3, 2, 4, 1, 0, 'UNUSED', 0);"; }
for service in kTCCServiceAccessibility kTCCServiceScreenCapture; do allow $service com.trycua.driver 0; done
# https://cua.ai/docs/cua-driver, "Install". Without its closing test, which would wait for a person to allow it.
/bin/bash -c "$(curl -fsSL https://cua.ai/driver/install.sh)" install --no-connect --no-test
echo "$HOME/.local/bin" >> "$GITHUB_PATH"
# https://github.com/vercel-labs/agent-desktop, "Install"
npm install -g agent-desktop
for at in "$(npm root -g)"/agent-desktop/bin/*; do [ -f "$at" ] && file -b "$at" | grep -q Mach-O && for service in kTCCServiceAccessibility kTCCServiceScreenCapture; do allow $service "$at" 1; done; done
# https://github.com/microsoft/playwright-mcp, "Getting started": npx @playwright/mcp@latest. Fetched beforehand, so that no job pays for it.
npm install -g @playwright/mcp@latest
sudo pkill -x tccd || true
agent-desktop permissions; "$HOME/.local/bin/cua-driver" permissions status || true
