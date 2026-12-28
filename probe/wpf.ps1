Add-Type -AssemblyName PresentationFramework
$w = New-Object Windows.Window; $w.Title = 'Probe Wpf'; $w.WindowStartupLocation = 'Manual'; $w.Left = 20; $w.Top = 20; $w.Width = 360; $w.Height = 200
$c = New-Object Windows.Controls.Canvas; $t = New-Object Windows.Controls.TextBox; $t.Text = 'words'; $t.Width = 200; $t.IsTabStop = $false
[Windows.Controls.Canvas]::SetLeft($t, 60); [Windows.Controls.Canvas]::SetTop($t, 40); [void]$c.Children.Add($t); $w.Content = $c
[void]$w.ShowDialog()
