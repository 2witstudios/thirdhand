# Builds the Windows test apps into build\proof, side by side. Name some to build only those.
param([string[]]$Apps = @('win32', 'winforms', 'wpf', 'winui'))
$ErrorActionPreference = 'Stop'
$root = Resolve-Path "$PSScriptRoot\..\..\.."; $out = "$root\build\proof"; New-Item -ItemType Directory -Force $out | Out-Null
$jobs = foreach ($app in $Apps) {
  Start-ThreadJob {
    if ($using:app -eq 'win32') { Set-Location "$using:PSScriptRoot\win32"; cargo build --release --target-dir "$using:out\cargo" 2>&1; if (!$LASTEXITCODE) { Copy-Item "$using:out\cargo\release\proof-win32.exe" $using:out } }
    else { dotnet publish "$using:PSScriptRoot\$using:app" -c Release -o "$using:out\$using:app" --nologo -v q 2>&1 }
    if ($LASTEXITCODE) { throw "$using:app didn't build" }
  }
}
$jobs | Receive-Job -Wait -ErrorAction Stop
