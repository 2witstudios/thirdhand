# Builds the Windows test apps into build\proof, side by side.
$ErrorActionPreference = 'Stop'
$root = Resolve-Path "$PSScriptRoot\..\..\.."; $out = "$root\build\proof"; New-Item -ItemType Directory -Force $out | Out-Null
$jobs = @(
  Start-ThreadJob { Set-Location "$using:PSScriptRoot\win32"; cargo build --release --target-dir "$using:out\cargo" 2>&1; if ($LASTEXITCODE) { throw 'win32' }; Copy-Item "$using:out\cargo\release\proof-win32.exe" $using:out }
  foreach ($app in 'winforms', 'wpf', 'winui') {
    Start-ThreadJob { dotnet publish "$using:PSScriptRoot\$using:app" -c Release -o "$using:out\$using:app" --nologo -v q 2>&1; if ($LASTEXITCODE) { throw $using:app } }
  }
)
$jobs | Receive-Job -Wait -ErrorAction Stop
