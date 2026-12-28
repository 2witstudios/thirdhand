Add-Type -AssemblyName UIAutomationClient, UIAutomationTypes, WindowsBase
Add-Type @'
using System; using System.Text; using System.Runtime.InteropServices;
public static class N {
  [DllImport("user32")] public static extern IntPtr FindWindow(string c, string t);
  [DllImport("kernel32")] static extern IntPtr OpenProcess(uint a, bool b, int p);
  [DllImport("kernel32", CharSet=CharSet.Unicode)] static extern int GetApplicationUserModelId(IntPtr h, ref int n, StringBuilder s);
  public static string Id(int pid) { var h = OpenProcess(0x1000, false, pid); int n = 300; var s = new StringBuilder(n); int r = GetApplicationUserModelId(h, ref n, s); return r == 0 ? s.ToString() : "none " + r; }
}
'@
$t = "$env:TEMP\named"; New-Item -ItemType Directory -Force $t | Out-Null
Copy-Item "$env:SystemRoot\System32\charmap.exe" "$t\Contract.exe"
Start-Process "$t\Contract.exe"; Start-Process charmap.exe; Start-Process notepad.exe; Start-Process explorer.exe $t; Start-Process mspaint.exe -ErrorAction SilentlyContinue
$chrome = "C:\Program Files\Google\Chrome\Application\chrome.exe"; if (Test-Path $chrome) { Start-Process $chrome "--no-first-run","about:blank" }
Start-Sleep 12
Get-Process | Where-Object MainWindowTitle | ForEach-Object { "app: [$($_.MainWindowTitle)] $($_.Path) id=$([N]::Id($_.Id))" }
$bar = [Windows.Automation.AutomationElement]::FromHandle([N]::FindWindow("Shell_TrayWnd", $null))
$is = New-Object Windows.Automation.PropertyCondition ([Windows.Automation.AutomationElement]::ControlTypeProperty), ([Windows.Automation.ControlType]::Button)
$spots = foreach ($b in $bar.FindAll("Descendants", $is)) { $c = $b.Current; $r = $c.BoundingRectangle; "button: id=[$($c.AutomationId)] name=[$($c.Name)] class=[$($c.ClassName)] at $r" | Out-Host; ,@(($r.X + $r.Width / 2), ($r.Y + $r.Height / 2)) }
$r = $bar.Current.BoundingRectangle; $spots += ,@(($r.X + $r.Width * .72), ($r.Y + $r.Height / 2))
foreach ($s in $spots) {
  $w = [Diagnostics.Stopwatch]::StartNew(); $e = [Windows.Automation.AutomationElement]::FromPoint((New-Object Windows.Point $s[0], $s[1])); $c = $e.Current
  "at $($s[0]),$($s[1]): id=[$($c.AutomationId)] name=[$($c.Name)] class=[$($c.ClassName)] type=$($c.ControlType.ProgrammaticName) in $($w.Elapsed.TotalMilliseconds) ms"
}
