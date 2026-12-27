# Writes down who starts Edge and the shell's own windows. Hosted machines only.
$log = Join-Path $PWD 'who.txt'; $seen = @{}
'started' | Set-Content $log
while ($true) {
  Get-CimInstance Win32_Process | Where-Object { $_.Name -match '^(msedge|SearchHost|WidgetBoard|Widgets|StartMenuExperienceHost|OpenWith|cookie_exporter|MicrosoftEdgeUpdate)' } | ForEach-Object {
    if (-not $seen[$_.ProcessId] -and $_.CommandLine -notmatch '--type=') {
      $seen[$_.ProcessId] = 1; $id = $_.ParentProcessId; $p = Get-CimInstance Win32_Process -Filter "ProcessId=$id"
      '{0:HH:mm:ss.f} {1} {2} by {3} {4} :: {5} :: {6}' -f $_.CreationDate.ToUniversalTime(), $_.ProcessId, $_.Name, $id, $p.Name, $_.CommandLine, $p.CommandLine | Add-Content $log
    }
  }
  Start-Sleep -Milliseconds 300
}
