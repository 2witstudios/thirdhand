# What UI Automation itself says of a browser's page, with everything that a look leaves out. raw.ps1 WINDOW
param([long]$Window)
Add-Type -AssemblyName UIAutomationClient, UIAutomationTypes
$walk = [System.Windows.Automation.TreeWalker]::RawViewWalker
function Show($e, $deep) {
    if ($deep -gt 40 -or $script:n++ -gt 900) { return }
    $c = $e.Current; $kind = $c.ControlType.ProgrammaticName -replace 'ControlType.', ''; $p = $null; $value = ''
    if ($e.TryGetCurrentPattern([System.Windows.Automation.ValuePattern]::Pattern, [ref]$p)) { $value = $p.Current.Value }
    if ($script:in -or $c.ClassName -eq 'Chrome_RenderWidgetHostHWND' -or $kind -eq 'Document') {
        "RAW $('  ' * $deep)$kind '$($c.Name)' class '$($c.ClassName)' id '$($c.AutomationId)' says '$($c.LocalizedControlType)' value '$value' framework $($c.FrameworkId) process $($c.ProcessId) window $($c.NativeWindowHandle) number $($e.GetRuntimeId() -join '.') control $($c.IsControlElement)"
    }
    $was = $script:in; if ($kind -eq 'Document') { $script:in = $true }
    $k = $walk.GetFirstChild($e); while ($k) { Show $k ($deep + 1); $k = $walk.GetNextSibling($k) }
    $script:in = $was
}
$n = 0; $in = $false; Show ([System.Windows.Automation.AutomationElement]::FromHandle([IntPtr]$Window)) 0
