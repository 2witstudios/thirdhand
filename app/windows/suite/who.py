"""Who starts wsl.exe here?"""
import subprocess, time
print(subprocess.run(["powershell", "-NoProfile", "-Command", "Get-ScheduledTask | % { $t=$_; $_.Actions | ? { \"$($_.Execute) $($_.Arguments)\" -match 'wsl' } | % { \"TASK $($t.TaskPath)$($t.TaskName) $($_.Execute) $($_.Arguments)\" } }; Get-ItemProperty HKCU:/Software/Microsoft/Windows/CurrentVersion/Run, HKLM:/Software/Microsoft/Windows/CurrentVersion/Run, HKCU:/Software/Microsoft/Windows/CurrentVersion/RunOnce, HKLM:/Software/Microsoft/Windows/CurrentVersion/RunOnce -ErrorAction SilentlyContinue | Out-String -Width 300"], capture_output=True, text=True).stdout, flush=True)
seen = set(); end = time.time() + 230
while time.time() < end:
    r = subprocess.run(["powershell", "-NoProfile", "-Command", "$a=@{}; Get-CimInstance Win32_Process | % { $a[[int]$_.ProcessId]=$_ }; $a.Values | ? { $_.Name -match 'wsl.exe|WindowsTerminal|OpenConsole' } | % { $p=$_; $s=@(); while ($p -and $s.Count -lt 6) { $s += \"$($p.Name) $($p.ProcessId) [$($p.CommandLine)]\"; $p=$a[[int]$p.ParentProcessId] }; $s -join ' <- ' }"], capture_output=True, text=True).stdout
    for l in r.splitlines():
        if l not in seen: seen.add(l); print(round(end - time.time()), l, flush=True)
