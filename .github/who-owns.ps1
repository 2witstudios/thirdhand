# Which windows of a console lie there, whose they are, and since when. Programs by name only.
if (-not $env:GITHUB_ACTIONS) { throw 'only for hosted machines' }
$all = @{}; Get-CimInstance Win32_Process | ForEach-Object { $all[[int]$_.ProcessId] = $_ }
function Line($p) { $names = @(); for ($i = 0; $p -and $i -lt 7; $i++) { $names += "$($p.Name) $($p.ProcessId) from $($p.CreationDate.ToString('HH:mm:ss.f'))"; $p = $all[[int]$p.ParentProcessId] }; $names -join '  <-  ' }
"now $((Get-Date).ToString('HH:mm:ss')), started $((Get-CimInstance Win32_OperatingSystem).LastBootUpTime.ToString('HH:mm:ss'))"
$all.Values | Where-Object { $_.Name -match '^(WindowsTerminal|OpenConsole|conhost|wsl|cmd)\.exe$' } | Sort-Object CreationDate | ForEach-Object { "  $(Line $_)" }
Get-Process WindowsTerminal, conhost -ErrorAction SilentlyContinue | Where-Object MainWindowHandle | ForEach-Object { "  window of $($_.Name) $($_.Id): '$($_.MainWindowTitle)'" }
exit 0
