#!/usr/bin/env bash
# Each tool as its makers' documentation says, on a hosted Mac. With `ours`, only ours and the simulated person. DO_NOT_TRACK is the first thing Cua Driver looks at
# before it sends anything; the other two send nothing that we found. The versions are the newest of 2026-12-27, so that all runs measure
# the same; they are looked up again just before the five runs of the table.
set -euo pipefail
[ "${RUNNER_ENVIRONMENT:-}" = github-hosted ] || { echo "only on a hosted Mac" >&2; exit 2; }
export DO_NOT_TRACK=1
db="/Library/Application Support/com.apple.TCC/TCC.db"
# What a person allows in System Settings. A hosted machine is thrown away afterwards, and lets root write it.
allow() { sudo sqlite3 "$db" "INSERT OR REPLACE INTO access (service, client, client_type, auth_value, auth_reason, auth_version, indirect_object_identifier_type, indirect_object_identifier, flags) VALUES ('$1', '$2', $3, 2, 4, 1, 0, 'UNUSED', 0);"; }
# Our new one, built beforehand. It needs no more than this.
allow kTCCServiceAccessibility "$PWD/proof/rivals/new/target/release/thirdhand-new" 1
# Under as-an-app.sh macOS holds the Python that runs the comparison responsible for all it starts, as it would the agent's own program,
# and asks whether that one may do it. Without this the simulated person's clicks are lost (run 52201648887).
python=$(python3 -c 'import os, sys; print(os.path.realpath(sys.executable))')
for service in kTCCServiceAccessibility kTCCServicePostEvent; do allow $service "$python" 1; done
[ "${1:-}" = ours ] && { sudo pkill -x tccd || true; exit; }
# https://cua.ai/docs/cua-driver, "Install". Without its guide to the permissions, which would wait for a person. It may clear old
# permissions of its own, so they are given afterwards.
export CUA_DRIVER_RS_TELEMETRY_ENABLED=0 CUA_DRIVER_RS_VERSION=0.86.0
/bin/bash -c "$(curl -fsSL https://cua.ai/driver/install.sh)" install --no-permissions
"$HOME/.local/bin/cua-driver" telemetry disable
for service in kTCCServiceAccessibility kTCCServiceScreenCapture; do allow $service com.trycua.driver 0; done
# macOS asks once more at an app's first picture, and Cua Driver takes none before that was answered. A person does it while setting
# it up; here it is written down as its makers do for their own tests (scripts/ci/macos/run-hosted-rust-e2e.sh).
seen="$HOME/Library/Group Containers/group.com.apple.replayd/ScreenCaptureApprovals.plist"; mkdir -p "$(dirname "$seen")"
defaults write "$seen" com.trycua.driver -dict kScreenCaptureApprovalLastAlerted -date "3024-01-01 00:00:00 +0000" kScreenCaptureApprovalLastUsed -date "3024-01-01 00:00:00 +0000"
killall -HUP replayd || true
echo "$HOME/.local/bin" >> "$GITHUB_PATH"
# https://github.com/vercel-labs/agent-desktop, "Install"
npm install -g agent-desktop@1.4.1
for at in "$(npm root -g)"/agent-desktop/bin/*; do [ -f "$at" ] && file -b "$at" | grep -q Mach-O && for service in kTCCServiceAccessibility kTCCServiceScreenCapture; do allow $service "$at" 1; done; done
# https://github.com/microsoft/playwright-mcp, "Getting started": npx @playwright/mcp@latest, which was this one. Fetched beforehand, so that no job pays for it.
npm install -g @playwright/mcp@0.0.88
sudo pkill -x tccd || true
agent-desktop permissions; "$HOME/.local/bin/cua-driver" permissions status || true
