# Each tool as its makers' documentation says, on a hosted Windows machine. DO_NOT_TRACK is the first thing
# Cua Driver looks at before it sends anything; the other two send nothing that we found.
$ErrorActionPreference = 'Stop'
if ($env:RUNNER_ENVIRONMENT -ne 'github-hosted') { throw 'only on a hosted machine' }
$env:DO_NOT_TRACK = '1'
# https://cua.ai/docs/cua-driver, "Install"
$env:CUA_DRIVER_RS_VERSION = '0.86.0'; irm https://cua.ai/driver/install.ps1 | iex
# https://github.com/vercel-labs/agent-desktop, "Install"
npm install -g agent-desktop@1.4.1
# https://github.com/microsoft/playwright-mcp, "Getting started": npx @playwright/mcp@latest. Fetched beforehand, so that no job pays for it.
npm install -g '@playwright/mcp@0.0.88'
# A later step is another shell, and the installer changed only this one and those of the next logon.
"$env:LOCALAPPDATA\Programs\Cua\cua-driver\bin" | Out-File -Append $env:GITHUB_PATH
