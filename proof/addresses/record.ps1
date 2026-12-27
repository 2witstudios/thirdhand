# What a browser's own record says of its pages, a JSON line whenever that changes.
#   record.ps1 <program> <seconds> [all]     with `all`, every named thing outside the pages too
param([string]$program, [double]$seconds, [string]$all)
Add-Type -AssemblyName UIAutomationClient, UIAutomationTypes
[Console]::OutputEncoding = [Text.UTF8Encoding]::new($false)
$A = [Windows.Automation.AutomationElement]; $T = [Windows.Automation.ControlType]; $down = [Windows.Automation.TreeScope]::Descendants
function Is($property, $value) { New-Object Windows.Automation.PropertyCondition $property, $value }
$documents = Is $A::ControlTypeProperty $T::Document; $edits = Is $A::ControlTypeProperty $T::Edit; $texts = Is $A::ControlTypeProperty $T::Text
$walk = [Windows.Automation.TreeWalker]::RawViewWalker
function Value($e) { $p = $null; if ($e.TryGetCurrentPattern([Windows.Automation.ValuePattern]::Pattern, [ref]$p)) { $p.Current.Value } else { '' } }
function Around($e, $pages) { for ($p = $walk.GetParent($e); $p; $p = $walk.GetParent($p)) { for ($i = 0; $i -lt $pages.Count; $i++) { if ($A::Equals($p, $pages[$i])) { return $i } } }; -1 }
$began = Get-Date; $last = ''
do {
  $windows = @()
  foreach ($w in $A::RootElement.FindAll([Windows.Automation.TreeScope]::Children, [Windows.Automation.Condition]::TrueCondition)) {
    try {
      if ((Get-Process -Id $w.Current.ProcessId -ErrorAction Stop).ProcessName -ne $program) { continue }
      $pages = @($w.FindAll($down, $documents)); $seen = @(); $fields = @(); $others = @()
      foreach ($d in $pages) {
        $holds = (@($d.FindAll($down, $texts)) | Select-Object -First 3 | ForEach-Object { $_.Current.Name } | Select-Object -Unique) -join ' | '
        $seen += [ordered]@{ url = Value $d; name = $d.Current.Name; in = Around $d $pages; holds = $holds.Substring(0, [Math]::Min(90, $holds.Length)) }
      }
      foreach ($f in $w.FindAll($down, $edits)) { $fields += [ordered]@{ name = $f.Current.Name; value = Value $f; page = Around $f $pages } }
      if ($all) { foreach ($e in $w.FindAll($down, [Windows.Automation.Condition]::TrueCondition)) { if ($e.Current.Name -and (Around $e $pages) -eq -1) { $others += "$($e.Current.ControlType.ProgrammaticName): $($e.Current.Name)" } } }
      $windows += [ordered]@{ title = $w.Current.Name; pages = $seen; fields = $fields; others = $others }
    } catch { }  # it went away while it was read
  }
  $now = ConvertTo-Json -Compress -Depth 6 @($windows)
  if ($now -ne $last) { "{`"ms`": $([int]((Get-Date) - $began).TotalMilliseconds), `"windows`": $now}"; $last = $now }
  Start-Sleep -Milliseconds 50
} while (((Get-Date) - $began).TotalSeconds -lt $seconds)
