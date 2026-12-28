// Controls of every sort that thirdhand may call told, and those where the window can show more than the app has heard.
// `changed` is what the control tells its app as somebody uses it, `bound` what data binding gives it.
using System.Windows.Forms;

sealed class WaysForm : Form
{
    sealed class Model { string city = ""; public string City { get => city; set { city = value; Log.Write("bound", "City", value); } } }

    /// Shows what is chosen in it and never tells its app: what a check of the receipts has to catch.
    sealed class Deaf : ComboBox
    {
        const int Reflected = 0x2111; // the WM_COMMAND that its parent sends back to it
        protected override void WndProc(ref Message m) { if (m.Msg != Reflected) base.WndProc(ref m); }
    }

    protected override bool ShowWithoutActivation => true;

    public WaysForm()
    {
        Text = $"Proof {Log.App}"; ClientSize = new(480, 640); StartPosition = FormStartPosition.Manual; Location = new(80, 80);
        var all = new FlowLayoutPanel { Dock = DockStyle.Fill, FlowDirection = FlowDirection.TopDown, WrapContents = false, Padding = new(12) };
        var model = new Model(); var city = Field(new TextBox(), "City"); city.DataBindings.Add("Text", model, "City");
        // Three ways to save, and only the button takes the focus from the field. What is saved is what the app holds, not what stands in the field.
        var save = new Button { Text = "Save", AutoSize = true }; save.Click += (_, _) => Log.Write("saved", "Save", model.City);
        var item = new ToolStripMenuItem("Save all") { ShortcutKeys = Keys.Control | Keys.S }; item.Click += (_, _) => Log.Write("saved", "Save all", model.City);
        var file = new ToolStripMenuItem("File"); file.DropDownItems.Add(item); var menu = new MenuStrip(); menu.Items.Add(file);
        all.Controls.AddRange([Field(new TextBox(), "Name"), Field(new TextBox { Multiline = true, Height = 50 }, "Note"), Field(new RichTextBox { Height = 50 }, "Letter"), city,
            List(new ComboBox(), "Plan"), List(new Deaf(), "Deaf"), Tick(new CheckBox(), "Newsletter"), Tick(new RadioButton(), "Weekly"), Tick(new RadioButton(), "Monthly"), save]);
        Controls.Add(all); Controls.Add(menu); MainMenuStrip = menu;
        Activated += (_, _) => Log.Activated(true); Deactivate += (_, _) => Log.Activated(false);
        HandleCreated += (_, _) => Log.PutBehind(Handle); Shown += (_, _) => Log.Write("ready");
    }

    static TextBoxBase Field(TextBoxBase t, string name) { t.AccessibleName = name; t.Width = 240; t.TextChanged += (_, _) => Log.Write("changed", name, t.Text); return t; }
    static ComboBox List(ComboBox c, string name)
    {
        c.AccessibleName = name; c.DropDownStyle = ComboBoxStyle.DropDownList; c.Items.AddRange(Shared.Plans); c.SelectedIndex = 0;
        c.SelectedIndexChanged += (_, _) => Log.Write("changed", name, c.Text); return c;
    }
    static CheckBox Tick(CheckBox b, string name) { b.Text = name; b.AutoSize = true; b.CheckedChanged += (_, _) => Log.Write("changed", name, b.Checked); return b; }
    static RadioButton Tick(RadioButton b, string name) { b.Text = name; b.AutoSize = true; b.CheckedChanged += (_, _) => Log.Write("changed", name, b.Checked); return b; }
}
