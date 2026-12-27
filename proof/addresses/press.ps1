# Does what a person would to the browser's page: presses keys, or with an address goes there from the address bar. Says which window had them.
param([string]$program, [string]$keys, [string]$address)
Add-Type -AssemblyName UIAutomationClient, UIAutomationTypes, System.Windows.Forms
Add-Type 'using System; using System.Runtime.InteropServices; public class Win { [DllImport("user32.dll")] public static extern IntPtr GetForegroundWindow(); }'
$A = [Windows.Automation.AutomationElement]; $T = [Windows.Automation.ControlType]
function First($e, $scope, $type) { $e.FindFirst($scope, (New-Object Windows.Automation.PropertyCondition $A::ControlTypeProperty, $type)) }
$w = $A::RootElement.FindAll([Windows.Automation.TreeScope]::Children, [Windows.Automation.Condition]::TrueCondition) | Where-Object { (Get-Process -Id $_.Current.ProcessId).ProcessName -eq $program } | Select-Object -First 1
$at = First $w ([Windows.Automation.TreeScope]::Descendants) $(if ($address) { $T::Edit } else { $T::Document })
$at.SetFocus(); Start-Sleep -Milliseconds 300
if ($address) { $at.GetCurrentPattern([Windows.Automation.ValuePattern]::Pattern).SetValue($address); $keys = '{ENTER}' }
"in front: $($A::FromHandle([Win]::GetForegroundWindow()).Current.Name), in focus: $($A::FocusedElement.Current.Name)"
[Windows.Forms.SendKeys]::SendWait($keys)
