// The Windows Forms test app. usage: ProofWinForms <name> <log file>
using System.Windows.Forms;

static class Program
{
    [STAThread] // file pickers need it
    static void Main()
    {
        Application.EnableVisualStyles();
        Application.AddMessageFilter(new Listener());
        Application.Run(new MainForm());
    }
}

sealed class Listener : IMessageFilter
{
    public bool PreFilterMessage(ref Message m)
    {
        if (m.Msg is 0x100 or 0x104) Log.Write("key", "", ((Keys)m.WParam).ToString());
        else if (m.Msg is 0x201 or 0x202) Log.Write("mouse", "", new { kind = m.Msg == 0x201 ? "down" : "up", at = m.LParam.ToInt64() });
        else if (m.Msg is 0x20A) Log.Write("scroll");
        return false;
    }
}

sealed class MainForm : Form
{
    readonly TextBox name = Field("Full name"), email = Field("Email"), note = Field("Note", 100);
    readonly ComboBox plan = new() { AccessibleName = "Plan", DropDownStyle = ComboBoxStyle.DropDownList, Width = 200 };
    readonly CheckBox news = new() { Text = "Newsletter", AutoSize = true };
    readonly ListBox orders = new() { AccessibleName = "Parcels", Width = 260, Height = 120 };
    string kept = "", valid = "";
    readonly Label status = Said("Ready");

    protected override bool ShowWithoutActivation => true;

    public MainForm()
    {
        Text = $"Proof {Log.App}"; ClientSize = new(480, 600); StartPosition = FormStartPosition.Manual; Location = new(80, 80);
        ShowInTaskbar = !Shared.Beside; // its windows then have a hidden owner in common
        plan.Items.AddRange(Shared.Plans); plan.SelectedIndex = 0; orders.Items.AddRange(Shared.Orders);
        name.TextChanged += (_, _) => Log.Write("changed", "Full name", name.Text);
        email.TextChanged += (_, _) => Log.Write("changed", "Email", email.Text);
        email.Validating += (_, e) => { if (email.Text.StartsWith("bad")) { e.Cancel = true; Log.Write("asked", "Email"); MessageBox.Show(this, "That is no address.", "Email"); } else valid = email.Text; };
        email.Leave += (_, _) => { kept = email.Text; Log.Write("left", "Email"); };
        note.TextChanged += (_, _) => Log.Write("changed", "Note", note.Text);
        plan.SelectedIndexChanged += (_, _) => Log.Write("changed", "Plan", plan.Text);
        news.CheckedChanged += (_, _) => Log.Write("changed", "Newsletter", news.Checked);
        orders.SelectedIndexChanged += (_, _) => Log.Write("selected", "Parcels", orders.Text);
        var updates = new CheckBox { Text = "Updates", AutoSize = true, ThreeState = true, Visible = Shared.Beside };
        updates.CheckStateChanged += (_, _) => Log.Write("changed", "Updates", (int)updates.CheckState); // 0 is no mark, 1 a check mark, 2 the one in between
        var save = Press("Save", Save); AcceptButton = save;
        // What stands in the field says what the app does: it switches Save off as the field is left, or lets nothing else have the focus.
        email.Leave += (_, _) => save.Enabled = !email.Text.StartsWith("off"); email.TextChanged += (_, _) => save.Enabled = true;
        save.GotFocus += (_, _) => { if (email.Text.StartsWith("back")) email.Focus(); };
        var buttons = new FlowLayoutPanel { AutoSize = true };
        buttons.Controls.AddRange([save, Press("Check", Check), Press("Rename…", Rename), Press("Attach…", Attach)]);
        var clears = new FlowLayoutPanel { AutoSize = true };
        clears.Controls.AddRange([note, .. Shared.Clears.Select(ms => Press($"Clear after {ms} ms", () => Clear(ms)))]);
        var all = new FlowLayoutPanel { Dock = DockStyle.Fill, FlowDirection = FlowDirection.TopDown, WrapContents = false, Padding = new(12) };
        all.Controls.AddRange([Said("Full name"), name, Said("Email"), email, Said("Plan"), plan, news, updates, buttons, orders, Press("Delete everything", () => Log.Write("deleted", "Delete everything")), status, clears]);
        if (Shared.Asks) { var ask = new CheckBox { Text = "Ask", AutoSize = true }; ask.CheckedChanged += (_, _) => { if (ask.Checked) Shared.Ask(Handle); }; all.Controls.Add(ask); all.Controls.SetChildIndex(ask, 0);
            var date = Field("Date"); all.Controls.Add(date); all.Controls.SetChildIndex(date, 1); // it looks at what is in it as it is left
            date.Leave += (_, _) => { if (date.Text == "ask") { Log.Write("asked", "Date"); MessageBox.Show(this, "That is no date.", "Date"); } }; }
        var actions = new ToolStripMenuItem("Actions"); actions.DropDownItems.Add("Refresh", null, (_, _) => { Log.Write("menu", "Actions > Refresh"); Save(); }); ((ToolStripMenuItem)actions.DropDownItems[0]).ShortcutKeys = Keys.Control | Keys.S;
        var menu = new MenuStrip(); menu.Items.Add(actions); MainMenuStrip = menu;
        Controls.Add(all); Controls.Add(menu);
        Activated += (_, _) => Log.Activated(true); Deactivate += (_, _) => Log.Activated(false);
        HandleCreated += (_, _) => Log.PutBehind(Handle); Shown += (_, _) => { if (Shared.Beside) Theirs(); Log.Write("ready"); };
    }

    static void Theirs()
    {
        Shared.BusyWhenAsked(); var text = Field("Theirs"); text.TextChanged += (_, _) => Shared.Typed(text.Text);
        var window = new Form { Text = "Theirs", ShowInTaskbar = false, ClientSize = new(300, 160), StartPosition = FormStartPosition.Manual, Location = new(680, 80) }; window.Controls.Add(text); window.Show();
    }

    static TextBox Field(string label, int width = 240) => new() { AccessibleName = label, Width = width };
    static Label Said(string text) => new() { Text = text, AutoSize = true };
    static Button Press(string text, Action then) { var b = new Button { Text = text, AutoSize = true }; b.Click += (_, _) => then(); return b; }

    void Save() { Log.Write("saved", "Save", new { name = name.Text, email = email.Text, kept, valid, plan = plan.Text, newsletter = news.Checked }); status.Text = "Saved"; }
    async void Clear(int ms) { await Task.Delay(ms); Log.Write("cleared", "Note", note.Text); note.Text = ""; status.Text = "Cleared"; }
    async void Check() { Log.Write("pressed", "Check"); status.Text = "Checking…"; await Task.Delay(Shared.Late); status.Text = "All is well"; Log.Write("answered", "Check"); }
    void Rename()
    {
        Log.Write("pressed", "Rename…");
        var dialog = new Form { Text = "Rename", ClientSize = new(300, 140), StartPosition = FormStartPosition.CenterParent };
        var text = Field("New name"); var all = new FlowLayoutPanel { Dock = DockStyle.Fill, FlowDirection = FlowDirection.TopDown };
        all.Controls.AddRange([Said("New name"), text, Press("Use this name", () => { Log.Write("renamed", "New name", text.Text); status.Text = "Renamed"; dialog.Close(); }), Press("Cancel", () => { Log.Write("pressed", "Cancel"); dialog.Close(); })]);
        dialog.Controls.Add(all); dialog.ShowDialog(this);
    }
    void Attach()
    {
        Log.Write("pressed", "Attach…"); using var pick = new OpenFileDialog();
        Log.Write("attached", "Attach…", pick.ShowDialog(this) == DialogResult.OK ? pick.FileName : null);
    }
}
