// Two fields bound to the app's data: "City" as a bound text box is by default, "Street" so that it hands over each change.
// PROOF_BOUND says what comes after "City": "Town", which is bound the same way and has something in it ("field"), "button", "radio", "list", "rows", nothing at
// all but a field in another window ("only"), or a message when it is left ("checks"). "selects" is "field" with a "City" that
// selects all its text whenever it is entered, and "keeps" is "field" with a "Town" that can't be left.
using System.Windows;
using System.Windows.Automation;
using System.Windows.Controls;
using System.Windows.Data;

sealed class BoundWindow : Window
{
    public BoundWindow()
    {
        Title = $"Proof {Log.App}"; Width = 460; Height = 300; Left = 80; Top = 80; ShowActivated = false;
        var data = new Data(); var save = new Button { Content = "Save", IsDefault = true }; save.Click += (_, _) => data.Save();
        var all = new StackPanel { Margin = new(6) };
        var city = Field("City", UpdateSourceTrigger.Default); var kind = Environment.GetEnvironmentVariable("PROOF_BOUND"); var town = Field("Town", UpdateSourceTrigger.Default); var next = kind is "field" or "selects" or "keeps" ? [town, save] : Next(kind);
        if (kind == "checks") city.LostFocus += (_, _) => { Log.Write("message", "City"); MessageBox.Show(this, "Is that a town?", "Check"); Log.Write("message closed", "City"); };
        if (kind == "keeps") town.PreviewLostKeyboardFocus += (_, e) => e.Handled = e.NewFocus is not null;
        if (kind == "selects") city.GotKeyboardFocus += (_, _) => city.SelectAll();
        foreach (var e in next is null ? new UIElement[] { city, Field("Street", UpdateSourceTrigger.PropertyChanged), save } : [city, .. next]) all.Children.Add(e);
        if (kind == "checks") { var ask = new CheckBox { Content = "Ask" }; ask.Checked += (_, _) => { Log.Write("message", "Ask"); MessageBox.Show(this, "Is that a town?", "Check"); Log.Write("message closed", "Ask"); }; all.Children.Add(ask); }
        Content = all; DataContext = data;
        PreviewKeyDown += (_, e) => { if (e.Key == System.Windows.Input.Key.S && System.Windows.Input.Keyboard.Modifiers == System.Windows.Input.ModifierKeys.Control) { data.Save(); e.Handled = true; } };
        Activated += (_, _) => Log.Activated(true); Deactivated += (_, _) => Log.Activated(false);
        SourceInitialized += (_, _) => Log.PutBehind(new System.Windows.Interop.WindowInteropHelper(this).Handle);
        ContentRendered += (_, _) =>
        {
            if (kind == "only") { var other = new Window { Title = "Other", Width = 300, Height = 160, Left = 560, Top = 80, ShowActivated = false, Content = Field("Other", UpdateSourceTrigger.Explicit) }; other.SourceInitialized += (_, _) => Log.PutBehind(new System.Windows.Interop.WindowInteropHelper(other).Handle); other.Show(); }
            Log.Write("ready");
        };
    }

    /// What tells of being pressed, ticked or opened, which taking the focus must never do.
    static UIElement[]? Next(string? kind)
    {
        var send = new Button { Content = "Next" }; send.Click += (_, _) => Log.Write("did", "Next", "pressed");
        var radio = new RadioButton { Content = "Next" }; radio.Checked += (_, _) => Log.Write("did", "Next", "ticked");
        var list = new ComboBox { ItemsSource = Shared.Plans }; AutomationProperties.SetName(list, "Next"); list.DropDownOpened += (_, _) => Log.Write("did", "Next", "opened"); list.SelectionChanged += (_, _) => Log.Write("did", "Next", "chosen");
        var rows = new ListBox { ItemsSource = Shared.Plans }; AutomationProperties.SetName(rows, "Next rows"); rows.SelectionChanged += (_, _) => Log.Write("did", "Next rows", "chosen");
        return kind switch { "rows" => [rows, send], "button" => [send], "radio" => [radio], "list" => [list], "only" => [], _ => null };
    }

    static TextBox Field(string name, UpdateSourceTrigger when)
    {
        var t = new TextBox(); AutomationProperties.SetName(t, name); t.SetBinding(TextBox.TextProperty, new Binding(name) { Mode = BindingMode.TwoWay, UpdateSourceTrigger = when }); return t;
    }
}
