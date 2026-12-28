Add-Type -AssemblyName PresentationFramework
$w = New-Object Windows.Window; $w.Title = 'Probe Wpf'; $w.WindowStartupLocation = 'Manual'; $w.Left = 20; $w.Top = 20; $w.Width = 376; $w.Height = 240
$c = New-Object Windows.Controls.Canvas; $a = New-Object Windows.Controls.TextBox; $a.Text = 'words'; $b = New-Object Windows.Controls.PasswordBox; $b.Password = 'words'; $y = 20
foreach ($t in $a, $b) { $t.Width = 200; $t.Height = 24; $t.IsTabStop = $false; [Windows.Controls.Canvas]::SetLeft($t, 60); [Windows.Controls.Canvas]::SetTop($t, $y); [void]$c.Children.Add($t); $y += 40 }
$w.Content = $c; [void]$w.ShowDialog()
