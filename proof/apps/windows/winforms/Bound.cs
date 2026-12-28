// Two fields bound to the app's data: "City" as a binding is by default, "Street" so that it hands over each change.
// PROOF_BOUND says what comes after "City": "button", "radio", "list", nothing at all ("only"), or a message when it is left ("checks").
// With PROOF_BESIDE=1 there is a second window, for a person who works in the same app.
using System.Windows.Forms;

sealed class BoundForm : Form
{
    protected override bool ShowWithoutActivation => true;

    public BoundForm()
    {
        Text = $"Proof {Log.App}"; ClientSize = new(440, 260); StartPosition = FormStartPosition.Manual; Location = new(80, 80); KeyPreview = true;
        var data = new Data(); var save = new Button { Text = "Save", AutoSize = true }; save.Click += (_, _) => data.Save();
        TextBox city = new() { AccessibleName = "City", Width = 240 }, street = new() { AccessibleName = "Street", Width = 240 };
        city.DataBindings.Add("Text", data, "City"); street.DataBindings.Add("Text", data, "Street", true, DataSourceUpdateMode.OnPropertyChanged);
        var all = new FlowLayoutPanel { Dock = DockStyle.Fill, FlowDirection = FlowDirection.TopDown, WrapContents = false, Padding = new(12) };
        var next = Next(Environment.GetEnvironmentVariable("PROOF_BOUND")); all.Controls.AddRange(next is null ? new Control[] { city, street, save } : [city, .. next]);
        if (Environment.GetEnvironmentVariable("PROOF_BOUND") == "checks") city.Validating += (_, e) => { Log.Write("message", "City"); MessageBox.Show(this, "Is that a town?", "Check"); Log.Write("message closed", "City"); };
        Controls.Add(all); KeyDown += (_, e) => Log.Write("key to", "ours", e.KeyCode.ToString());
        Activated += (_, _) => Log.Activated(true); Deactivate += (_, _) => Log.Activated(false); HandleCreated += (_, _) => Log.PutBehind(Handle);
        Shown += (_, _) => { if (Environment.GetEnvironmentVariable("PROOF_BESIDE") == "1") Theirs(); Log.Write("ready"); };
    }

    /// What tells of being pressed, ticked or opened, which taking the focus must never do.
    static Control[]? Next(string? kind)
    {
        var send = new Button { Text = "Next", AutoSize = true }; send.Click += (_, _) => Log.Write("did", "Next", "pressed");
        var radio = new RadioButton { Text = "Next", AutoSize = true }; radio.CheckedChanged += (_, _) => Log.Write("did", "Next", "ticked");
        var list = new ComboBox { AccessibleName = "Next", DropDownStyle = ComboBoxStyle.DropDownList }; list.Items.AddRange(Shared.Plans); list.DropDown += (_, _) => Log.Write("did", "Next", "opened"); list.SelectedIndexChanged += (_, _) => Log.Write("did", "Next", "chosen");
        return kind switch { "button" => [send], "radio" => [radio], "list" => [list], "only" => [], _ => null };
    }

    static void Theirs()
    {
        var text = new TextBox { Multiline = true, Dock = DockStyle.Fill }; text.KeyDown += (_, e) => Log.Write("key to", "theirs", e.KeyCode.ToString());
        var window = new Form { Text = "Theirs", ClientSize = new(360, 200), StartPosition = FormStartPosition.Manual, Location = new(600, 80) }; window.Controls.Add(text); window.Show();
    }
}
