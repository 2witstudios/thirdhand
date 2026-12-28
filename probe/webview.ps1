param($to)
$ErrorActionPreference = 'Stop'
New-Item -ItemType Directory -Force $to | Out-Null
Invoke-WebRequest https://www.nuget.org/api/v2/package/Microsoft.Web.WebView2 -OutFile "$to/p.zip"
Expand-Archive "$to/p.zip" "$to/p" -Force
$lib = Get-ChildItem "$to/p/lib" -Directory | Where-Object Name -like 'net4*' | Select-Object -First 1
Copy-Item "$($lib.FullName)/*.dll" $to
Copy-Item "$to/p/runtimes" $to -Recurse -Force
Set-Location $to
Add-Type -OutputAssembly "$to/Host.exe" -OutputType WindowsApplication -ReferencedAssemblies System.Windows.Forms, System.Drawing, "$to/Microsoft.Web.WebView2.WinForms.dll", "$to/Microsoft.Web.WebView2.Core.dll" -TypeDefinition @'
using System; using System.Windows.Forms; using Microsoft.Web.WebView2.WinForms;
public class Host : Form {
  [STAThread] public static void Main(string[] a) {
    Host f = new Host(); f.Text = "Keys1 host"; f.StartPosition = FormStartPosition.Manual; f.SetBounds(20, 20, 640, 440);
    WebView2 w = new WebView2(); w.Dock = DockStyle.Fill; f.Controls.Add(w); w.Source = new Uri(a[0]); Application.Run(f);
  }
}
'@
