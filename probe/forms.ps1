Add-Type -AssemblyName System.Windows.Forms
$f = New-Object Windows.Forms.Form; $f.Text = 'Probe Forms'; $f.StartPosition = 'Manual'; $f.Left = 20; $f.Top = 20; $f.Width = 360; $f.Height = 200
$t = New-Object Windows.Forms.TextBox; $t.Text = 'words'; $t.Left = 60; $t.Top = 40; $t.Width = 200; $t.TabStop = $false; $f.Controls.Add($t)
[Windows.Forms.Application]::Run($f)
