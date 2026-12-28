param($to)
Add-Type -OutputAssembly $to -OutputType WindowsApplication -ReferencedAssemblies System.Windows.Forms, System.Drawing -TypeDefinition @'
using System.Windows.Forms;
public class Quiet : Form {
  int saves, moves;
  protected override bool ShowWithoutActivation { get { return true; } }
  protected override bool ProcessCmdKey(ref Message m, Keys k) {
    if (k == (Keys.Control | Keys.S)) { saves++; Text = Name + " saved " + saves + " moved " + moves; return true; }
    if (k == Keys.Down || k == Keys.Right) { moves++; Text = Name + " saved " + saves + " moved " + moves; return true; }
    return base.ProcessCmdKey(ref m, k);
  }
  [System.STAThread] public static void Main(string[] a) {
    Quiet f = new Quiet(); f.Name = a[0]; f.Text = a[0]; f.StartPosition = FormStartPosition.Manual; f.SetBounds(20, 20, 376, 240);
    Control t = a[1] == "field" ? (Control)new TextBox() : new Label();
    t.AccessibleName = "City"; t.Text = "words"; t.SetBounds(60, 20, 200, 24); f.Controls.Add(t);
    if (a[2] == "used") { Button b = new Button(); b.Text = "Mark"; b.TabIndex = 9; b.SetBounds(60, 80, 90, 26); f.Controls.Add(b); }
    Application.Run(f);
  }
}
'@
