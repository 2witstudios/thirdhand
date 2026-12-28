// The form of wpf/Bound.cs in Windows Forms, where a bound text box hands its text over once it is left, too. The same kinds in PROOF_BOUND, and "refuses":
// a "City" that can't be left.
using System.Windows.Forms;

sealed class BoundForm : Form
{
    protected override bool ShowWithoutActivation => true;

    public BoundForm()
    {
        Text = $"Proof {Log.App}"; ClientSize = new(440, 260); StartPosition = FormStartPosition.Manual; Location = new(80, 80);
        var data = new Data(); var kind = Environment.GetEnvironmentVariable("PROOF_BOUND");
        var city = Field("City", data, DataSourceUpdateMode.OnValidation); var save = new Button { Text = "Save", AutoSize = true }; save.Click += (_, _) => data.Save(); AcceptButton = save;
        var item = new ToolStripMenuItem("Save all") { ShortcutKeys = Keys.Control | Keys.S }; item.Click += (_, _) => data.Save();
        var file = new ToolStripMenuItem("File"); file.DropDownItems.Add(item); var menu = new MenuStrip(); menu.Items.Add(file);
        if (kind == "checks") city.Validating += (_, _) => { Log.Write("message", "City"); MessageBox.Show(this, "Is that a town?", "Check"); Log.Write("message closed", "City"); };
        if (kind == "refuses") city.Validating += (_, e) => e.Cancel = true;
        if (kind == "selects") city.Enter += (_, _) => city.SelectAll();
        Control[] next = kind switch
        {
            "field" or "selects" or "refuses" => [Field("Town", data, DataSourceUpdateMode.OnValidation), save],
            "button" or "radio" or "list" or "rows" or "only" => Next(kind),
            _ => [Field("Street", data, DataSourceUpdateMode.OnPropertyChanged), save],
        };
        var all = new FlowLayoutPanel { Dock = DockStyle.Fill, FlowDirection = FlowDirection.TopDown, WrapContents = false, Padding = new(12) };
        all.Controls.Add(city); all.Controls.AddRange(next); Controls.Add(all); Controls.Add(menu); MainMenuStrip = menu;
        Activated += (_, _) => Log.Activated(true); Deactivate += (_, _) => Log.Activated(false);
        HandleCreated += (_, _) => Log.PutBehind(Handle); Shown += (_, _) => Log.Write("ready");
    }

    static Control[] Next(string kind)
    {
        var send = new Button { Text = "Next", AutoSize = true }; send.Click += (_, _) => Log.Write("did", "Next", "pressed");
        var radio = new RadioButton { Text = "Next", AutoSize = true }; radio.CheckedChanged += (_, _) => Log.Write("did", "Next", "ticked"); radio.Click += (_, _) => Log.Write("did", "Next", "clicked");
        var list = new ComboBox { AccessibleName = "Next", DropDownStyle = ComboBoxStyle.DropDownList }; list.Items.AddRange(Shared.Plans); list.DropDown += (_, _) => Log.Write("did", "Next", "opened"); list.SelectedIndexChanged += (_, _) => Log.Write("did", "Next", "chosen");
        var rows = new ListBox { AccessibleName = "Next rows", Height = 60 }; rows.Items.AddRange(Shared.Plans); rows.SelectedIndexChanged += (_, _) => Log.Write("did", "Next rows", "chosen");
        return kind switch { "button" => [send], "radio" => [radio], "list" => [list], "rows" => [rows, send], _ => [] };
    }

    static TextBox Field(string name, Data data, DataSourceUpdateMode when)
    {
        var t = new TextBox { AccessibleName = name, Width = 240 }; t.DataBindings.Add(new Binding("Text", data, name, false, when)); return t;
    }
}
