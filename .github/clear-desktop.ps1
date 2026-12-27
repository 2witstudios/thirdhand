# Clears the desktop of a hosted machine that is thrown away afterwards. Never run it on a person's.
if (-not $env:GITHUB_ACTIONS) { throw 'only for hosted machines' }
reg add HKLM\SOFTWARE\Policies\Microsoft\Windows\OOBE /v DisablePrivacyExperience /t REG_DWORD /d 1 /f
Stop-Process -Name WWAHost -Force -ErrorAction SilentlyContinue
# It greets new accounts with a window that takes the front, whenever it is ready.
reg delete HKCU\Software\Microsoft\Windows\CurrentVersion\Run /v OneDriveSetup /f 2>$null; reg delete HKCU\Software\Microsoft\Windows\CurrentVersion\Run /v OneDrive /f 2>$null
Stop-Process -Name OneDrive, OneDriveSetup -Force -ErrorAction SilentlyContinue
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
"in front: $n"
exit 0
