// An app that opens Windows' own window for files in the folder it is given, once, and says which file it got.
// Filebox.exe open|save FOLDER
using System; using System.Windows.Forms;
static class Filebox {
    [STAThread] static void Main(string[] args) {
        Application.EnableVisualStyles();
        var form = new Form { Text = "Filebox", Width = 900, Height = 600 };
        form.Shown += delegate {
            FileDialog ask = args[0] == "save" ? (FileDialog)new SaveFileDialog { FileName = "new.txt", OverwritePrompt = true } : new OpenFileDialog { CheckFileExists = true };
            ask.InitialDirectory = args[1]; ask.Filter = "All|*.*"; ask.RestoreDirectory = true; ask.AddExtension = false;
            var got = ask.ShowDialog(form) == DialogResult.OK;
            Console.Out.WriteLine(got ? "got " + ask.FileName : "nothing"); Console.Out.Flush(); form.Close();
        };
        Application.Run(form);
    }
}
