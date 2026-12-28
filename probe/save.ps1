param($title, $kind)
Add-Type -ReferencedAssemblies System.Windows.Forms, System.Drawing -TypeDefinition @'
using System.Windows.Forms;
public class Quiet : Form {
  public int Saves; public bool Was;
  protected override bool ShowWithoutActivation { get { return true; } }
  protected override void OnActivated(System.EventArgs e) { Was = true; base.OnActivated(e); }
  protected override bool ProcessCmdKey(ref Message m, Keys k) {
    if (k == (Keys.Control | Keys.S)) { Saves++; Text = Name + " saved " + Saves; return true; }
    return base.ProcessCmdKey(ref m, k);
  }
}
'@
$f = New-Object Quiet; $f.Name = $title; $f.Text = $title; $f.StartPosition = 'Manual'; $f.Left = 20; $f.Top = 20; $f.Width = 376; $f.Height = 240
if ($kind -eq 'field') { $t = New-Object Windows.Forms.TextBox; $t.AccessibleName = 'City'; $t.Text = 'words'; $t.Left = 60; $t.Top = 20; $t.Width = 200; $f.Controls.Add($t) }
else { $t = New-Object Windows.Forms.Label; $t.Text = 'Nothing here takes the cursor'; $t.Left = 60; $t.Top = 20; $t.Width = 200; $f.Controls.Add($t) }
[Windows.Forms.Application]::Run($f)
