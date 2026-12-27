# Clears the desktop of a hosted machine that is thrown away afterwards. Never run it on a person's.
if (-not $env:GITHUB_ACTIONS) { throw 'only for hosted machines' }
reg add HKLM\SOFTWARE\Policies\Microsoft\Windows\OOBE /v DisablePrivacyExperience /t REG_DWORD /d 1 /f
# The board of widgets opens itself when the pointer rests near its button, over half the screen, and starts Edge.
reg add HKLM\SOFTWARE\Policies\Microsoft\Dsh /v AllowNewsAndInterests /t REG_DWORD /d 0 /f
# So does the search, near its box.
reg add HKCU\Software\Microsoft\Windows\CurrentVersion\Search /v SearchboxTaskbarMode /t REG_DWORD /d 0 /f
Stop-Process -Name Widgets, WidgetBoard, WidgetService, WWAHost -Force -ErrorAction SilentlyContinue
# It greets new accounts with a window that takes the front, whenever it is ready.
reg delete HKCU\Software\Microsoft\Windows\CurrentVersion\Run /v OneDriveSetup /f 2>$null; reg delete HKCU\Software\Microsoft\Windows\CurrentVersion\Run /v OneDrive /f 2>$null
# SystemPropertiesPerformance: a dialog of the image's own setup that nobody closes.
Stop-Process -Name OneDrive, OneDriveSetup, AzureArcSetup, SystemPropertiesPerformance -Force -ErrorAction SilentlyContinue
# GitHub's own agent on these machines asks wsl.exe something every 30 s. Where WSL isn't installed, that opens a console to
# offer it, over whatever is in front. So wsl.exe starts nothing here.
reg add 'HKLM\SOFTWARE\Microsoft\Windows NT\CurrentVersion\Image File Execution Options\wsl.exe' /v Debugger /t REG_SZ /d 'cmd.exe /d /c exit 1 &' /f
Stop-Process -Name wsl -Force -ErrorAction SilentlyContinue
# Chrome's first start on a new machine can take over 20 s. Once, unseen and with a profile of its own, before anything is timed.
$chrome = "$env:ProgramFiles\Google\Chrome\Application\chrome.exe"; $since = Get-Date
if (Test-Path $chrome) {
  $first = Start-Process $chrome '--headless=new', "--user-data-dir=$env:RUNNER_TEMP\chrome-first", '--no-first-run', '--dump-dom', 'about:blank' -PassThru -RedirectStandardOutput "$env:RUNNER_TEMP\chrome-first.txt"
  if (-not $first.WaitForExit(90000)) { $first.Kill($true); "Chrome's first start didn't end" }
  "Chrome's first start: $([int]((Get-Date) - $since).TotalMilliseconds) ms"
}
for ($i = 0; $i -lt 40 -and -not (Get-Process explorer -ErrorAction SilentlyContinue); $i++) { Start-Sleep -Milliseconds 250 }
Add-Type -Namespace W -Name U -MemberDefinition '
  [DllImport("user32.dll")] public static extern IntPtr GetForegroundWindow();
  [DllImport("user32.dll")] public static extern uint GetWindowThreadProcessId(IntPtr h, out uint p);
  [DllImport("user32.dll")] public static extern void keybd_event(byte k, byte s, uint f, UIntPtr e);'
# The Start menu opens itself at the first sign-in, some time after the desktop.
$good = 0
for ($i = 0; $i -lt 60 -and $good -lt 12; $i++) {
  $p = 0; [void][W.U]::GetWindowThreadProcessId([W.U]::GetForegroundWindow(), [ref]$p); $n = (Get-Process -Id $p -ErrorAction SilentlyContinue).Name
  if ($n -match 'SearchHost|StartMenu|WWAHost|CloudExperience') { "closing $n"; $good = 0; [W.U]::keybd_event(27, 0, 0, [UIntPtr]::Zero); [W.U]::keybd_event(27, 0, 2, [UIntPtr]::Zero) } else { $good++ }
  Start-Sleep -Milliseconds 250
}
# Nobody has ever pressed a key here. Until someone does, Windows lets any app come forward.
[W.U]::keybd_event(16, 0, 0, [UIntPtr]::Zero); [W.U]::keybd_event(16, 0, 2, [UIntPtr]::Zero)
# The first Alt+Tab here can stay on the screen for 10 s, whoever does what meanwhile. Once, before anything counts.
function InFront { $p = 0; [void][W.U]::GetWindowThreadProcessId([W.U]::GetForegroundWindow(), [ref]$p); (Get-Process -Id $p -ErrorAction SilentlyContinue).Name }
$since = Get-Date; $was = InFront
foreach ($key in @(18, 0), @(9, 0), @(9, 2)) { [W.U]::keybd_event($key[0], 0, $key[1], [UIntPtr]::Zero) }
for ($i = 0; $i -lt 40 -and (InFront) -ne 'explorer'; $i++) { Start-Sleep -Milliseconds 100 }
[W.U]::keybd_event(18, 0, 2, [UIntPtr]::Zero); Start-Sleep -Milliseconds 300
for ($i = 0; $i -lt 60 -and (InFront) -eq 'explorer' -and $was -ne 'explorer'; $i++) { [W.U]::keybd_event(27, 0, 0, [UIntPtr]::Zero); [W.U]::keybd_event(27, 0, 2, [UIntPtr]::Zero); Start-Sleep -Milliseconds 250 }
"the first Alt+Tab: from $was to $(InFront), $([int]((Get-Date) - $since).TotalMilliseconds) ms"
# So can the first view of all windows, with Win+Tab.
$since = Get-Date; $was = InFront
foreach ($key in @(91, 0), @(9, 0), @(9, 2), @(91, 2)) { [W.U]::keybd_event($key[0], 0, $key[1], [UIntPtr]::Zero) }
for ($i = 0; $i -lt 150 -and (InFront) -ne 'explorer'; $i++) { Start-Sleep -Milliseconds 100 }
$came = [int]((Get-Date) - $since).TotalMilliseconds; Start-Sleep -Milliseconds 700
for ($i = 0; $i -lt 20 -and (InFront) -eq 'explorer' -and $was -ne 'explorer'; $i++) { [W.U]::keybd_event(27, 0, 0, [UIntPtr]::Zero); [W.U]::keybd_event(27, 0, 2, [UIntPtr]::Zero); Start-Sleep -Milliseconds 250 }
"the first Win+Tab: from $was to $(InFront), there after $came ms"
"in front: $n"
exit 0
