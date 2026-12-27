# Builds build\windows\thirdhand.exe and the test fixture.
$ErrorActionPreference = 'Stop'
$root = Split-Path $PSScriptRoot
Push-Location $PSScriptRoot
try { cargo build --release --target-dir "$root\build\target"; if ($LASTEXITCODE) { exit 1 } } finally { Pop-Location }
# Windows won't replace a program that is running.
$exe = "$root\build\windows\thirdhand.exe"
if (Test-Path $exe) { & $exe quit | Out-Null; Start-Sleep -Milliseconds 400 }
New-Item -ItemType Directory -Force "$root\build\windows" | Out-Null
Copy-Item "$root\build\target\release\thirdhand.exe", "$root\build\target\release\HandFixture.exe", "$root\build\target\release\witness.exe" "$root\build\windows"
foreach ($n in "HandOrders", "HandEntry", "HandSettings") { Copy-Item "$root\build\target\release\HandFixture.exe" "$root\build\windows\$n.exe" }
