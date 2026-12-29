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
  [DllImport("user32.dll", CharSet = CharSet.Unicode)] public static extern int GetClassName(IntPtr h, System.Text.StringBuilder c, int n);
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
# The first Alt+Tab and the first Win+Tab here can take 10 s, or stay on the screen as long, whoever does what
# meanwhile. The first quick settings of Server 2025 can come back by themselves once closed, or leave nothing in front. Each
# once, before anything counts. It goes by the list itself: Explorer is in front without it too.
function Up($class) { $c = [Text.StringBuilder]::new(80); [void][W.U]::GetClassName([W.U]::GetForegroundWindow(), $c, 80); "$c" -eq $class }
function Key($key, $does) { [W.U]::keybd_event($key, 0, $does, [UIntPtr]::Zero) }
$list = 'XamlExplorerHostIslandWindow'

$ways = @{ escape = { Key 27 0; Key 27 2 }
  again = { if ($first.key -eq 18) { Key 18 0; Key 9 0; Key 9 2; Key 18 2 } else { Key 91 0; Key $first.with 0; Key $first.with 2; Key 91 2 } }
  process = { Stop-Process -Name $(if ($first.with -eq 65) { 'ShellHost' } else { 'explorer' }) -Force -ErrorAction SilentlyContinue }
  alt = { Key 18 0; Key 18 2 } }
function Who { $p = 0; [void][W.U]::GetWindowThreadProcessId([W.U]::GetForegroundWindow(), [ref]$p); $c = [Text.StringBuilder]::new(80); [void][W.U]::GetClassName([W.U]::GetForegroundWindow(), $c, 80); "$((Get-Process -Id $p -ErrorAction SilentlyContinue).Name)/$c" }
# Not in front for a whole second.
function Gone($class, $ms) { $good = 0; $s = Get-Date
  while (((Get-Date) - $s).TotalMilliseconds -lt $ms) { if (Up $class) { $good = 0 } else { $good++ }; if ($good -ge 20) { return $true }; Start-Sleep -Milliseconds 50 }; $false }
$until = (Get-Date).AddMinutes(18); $round = 0
while ((Get-Date) -lt $until) {
foreach ($first in @{ name = 'Alt+Tab'; key = 18; with = 9; class = $list }, @{ name = 'Win+Tab'; key = 91; with = 9; class = $list }, @{ name = 'Win+A'; key = 91; with = 65; class = 'ControlCenterWindow' }) {
  $since = Get-Date; Key $first.key 0; Key $first.with 0; Key $first.with 2
  if ($first.key -eq 91) { Key 91 2 }
  for ($i = 0; $i -lt 150 -and -not (Up $first.class); $i++) { Start-Sleep -Milliseconds 100 }
  $there = Up $first.class; $came = [int]((Get-Date) - $since).TotalMilliseconds
  if ($first.key -eq 18) { Key 18 2 }
  Start-Sleep -Milliseconds 700
  $line = "ROUND $round $($first.name): came $there after $came ms, still up after 700 ms: $(Up $first.class);"
  $order = if ($round % 2) { 'escape', 'again', 'process', 'alt' } else { 'escape', 'alt', 'again', 'process' }
  foreach ($way in $order) {
    if (Gone $first.class 1200) { break }
    $s = Get-Date; & $ways[$way]; $g = Gone $first.class 4000; $line += " $way $g $([int]((Get-Date) - $s).TotalMilliseconds) ms;" }
  $w = Who; Start-Sleep -Seconds 3; "$line then $w, and 3 s later $(Who)"
}
# As new again.
Stop-Process -Name ShellHost, explorer -Force -ErrorAction SilentlyContinue; Start-Sleep -Seconds 6
if (-not (Get-Process explorer -ErrorAction SilentlyContinue)) { Start-Process explorer; Start-Sleep -Seconds 4 }
$round++ }
"in front: $n"
exit 0
