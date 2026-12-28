Add-Type -AssemblyName System.Windows.Forms
$f = New-Object Windows.Forms.Form; $f.Text = 'Probe Forms'; $f.StartPosition = 'Manual'; $f.Left = 20; $f.Top = 20; $f.Width = 376; $f.Height = 240
foreach ($y in 20, 60) { $t = New-Object Windows.Forms.TextBox; $t.Text = 'words'; $t.Left = 60; $t.Top = $y; $t.Width = 200; $t.TabStop = $false; if ($y -eq 60) { $t.UseSystemPasswordChar = $true }; $f.Controls.Add($t) }
[Windows.Forms.Application]::Run($f)
