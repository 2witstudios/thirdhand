# Trial: holds a button and a field of a frame while its page goes to another website, and says what they and their numbers are before and after. held.ps1 WINDOW SECONDS
param([long]$Window, [double]$Seconds)
Add-Type -AssemblyName UIAutomationClient, UIAutomationTypes
$A = [System.Windows.Automation.AutomationElement]; $T = [System.Windows.Automation.TreeScope]
function Find { foreach ($n in 'Forbidden button', 'Forbidden field') { $by = New-Object System.Windows.Automation.AndCondition((New-Object System.Windows.Automation.PropertyCondition($A::NameProperty, $n)), (New-Object System.Windows.Automation.PropertyCondition($A::IsKeyboardFocusableProperty, $true))); $A::FromHandle([IntPtr]$Window).FindFirst($T::Descendants, $by) } }
function Say($when, $e) { try { "HELD $when`: $($e.Current.ControlType.ProgrammaticName) '$($e.Current.Name)' number $($e.GetRuntimeId() -join '.')" } catch { "HELD $when`: doesn't answer any more, $($_.Exception.InnerException.GetType().Name) $($_.Exception.GetType().Name)" } }
$held = @(Find); $held | ForEach-Object { Say 'before' $_ }
Start-Sleep $Seconds
$held | ForEach-Object { Say 'after, the one that was held' $_ }; Find | ForEach-Object { Say 'after, found anew' $_ }
