// The WPF test app. usage: ProofWpf <name> <log file>
using System.Windows;
using System.Windows.Automation;
using System.Windows.Controls;
using System.Windows.Input;
using System.Windows.Interop;

static class Program
{
    [STAThread]
    static void Main()
    {
        InputManager.Current.PreProcessInput += (_, e) =>
        {
            switch (e.StagingItem.Input)
            {
                case KeyEventArgs { RoutedEvent.Name: "PreviewKeyDown" } k: Log.Write("key", "", k.Key.ToString()); break;
                case MouseButtonEventArgs { RoutedEvent.Name: "PreviewMouseDown" or "PreviewMouseUp" } m: Log.Write("mouse", "", new { kind = m.ButtonState.ToString() }); break;
                case MouseWheelEventArgs { RoutedEvent.Name: "PreviewMouseWheel" }: Log.Write("scroll"); break;
            }
        };
        new Application().Run(new MainWindow());
    }
}

public sealed class Line { public string First { get; set; } = ""; public string Second { get; set; } = ""; }

/// A field that says it has the cursor, whoever has it.
sealed class Claims : TextBox
{
    protected override System.Windows.Automation.Peers.AutomationPeer OnCreateAutomationPeer() => new Says(this);
    sealed class Says(TextBox of) : System.Windows.Automation.Peers.TextBoxAutomationPeer(of) { protected override bool HasKeyboardFocusCore() => true; }
}

sealed class MainWindow : Window
{
    readonly TextBox name = Field("Full name"), email = Field("Email"), note = Field("Note", 100);
    readonly ComboBox plan = new() { ItemsSource = Shared.Plans, SelectedIndex = 0, Width = 200, HorizontalAlignment = HorizontalAlignment.Left };
    readonly CheckBox news = new() { Content = "Newsletter" };
    readonly ListBox orders = new() { ItemsSource = Shared.Orders, Height = 120, Width = 260, HorizontalAlignment = HorizontalAlignment.Left };
    readonly TextBlock status = Said("Ready");

    public MainWindow()
    {
        Title = $"Proof {Log.App}"; Width = 500; Height = 640; Left = 80; Top = 80; ShowActivated = false;
        AutomationProperties.SetName(plan, "Plan"); AutomationProperties.SetName(orders, "Parcels");
        name.TextChanged += (_, _) => Log.Write("changed", "Full name", name.Text);
        email.TextChanged += (_, _) => Log.Write("changed", "Email", email.Text);
        note.TextChanged += (_, _) => Log.Write("changed", "Note", note.Text);
        plan.SelectionChanged += (_, _) => Log.Write("changed", "Plan", plan.SelectedItem);
        news.Click += (_, _) => Log.Write("changed", "Newsletter", news.IsChecked);
        orders.SelectionChanged += (_, _) => Log.Write("selected", "Parcels", orders.SelectedItem);
        var refresh = new MenuItem { Header = "Refresh" }; refresh.Click += (_, _) => Log.Write("menu", "Actions > Refresh");
        var actions = new MenuItem { Header = "Actions" }; actions.Items.Add(refresh);
        var menu = new Menu(); menu.Items.Add(actions);
        var buttons = Stack(Orientation.Horizontal, Press("Save", Save), Press("Check", Check), Press("Rename…", Rename), Press("Attach…", Attach));
        var clears = Stack(Orientation.Horizontal, [note, .. Shared.Clears.Select(ms => Press($"Clear after {ms} ms", () => Clear(ms)))]);
        Content = Stack(Orientation.Vertical, menu, Said("Full name"), name, Said("Email"), email, Said("Plan"), plan, news, buttons, orders, Press("Delete everything", () => Log.Write("deleted", "Delete everything")), status, clears);
        if (Shared.Asks) { var ask = new CheckBox { Content = "Ask" }; ask.Checked += (_, _) => Shared.Ask(new WindowInteropHelper(this).Handle); ((StackPanel)Content).Children.Insert(1, ask); }
        if (Shared.Moves)
        {
            var after = Field("Moves after"); var secret = new PasswordBox { Width = 240 }; AutomationProperties.SetName(secret, "Password");
            name.PreviewKeyDown += (_, k) => Log.Write("key there", "Full name", k.Key.ToString()); secret.PreviewKeyDown += (_, k) => Log.Write("key there", "Password", k.Key.ToString());
            after.TextChanged += (_, _) => Shared.Move(after.Text, () => name.Focus(), () => secret.Focus());
            ((StackPanel)Content).Children.Insert(1, Stack(Orientation.Horizontal, after, secret));
        }
        var town = new ComboBox { IsEditable = true, ItemsSource = new[] { "Aachen", "Aalen", "Bonn" }, Width = 200 }; AutomationProperties.SetName(town, "Town");
        var rows = new ListBox { ItemsSource = new[] { "Row one", "Row two", "Row three", "Row four", "Row five" }, Height = 90, Width = 200 }; AutomationProperties.SetName(rows, "Rows");
        var table = new DataGrid { ItemsSource = Enumerable.Range(1, 6).Select(n => new Line { First = $"Cell {n}", Second = $"Other {n}" }).ToList(), Height = 130, Width = 300, CanUserAddRows = false }; AutomationProperties.SetName(table, "Table");
        var kinds = Stack(Orientation.Vertical, Field("Plain"), town, rows, table);
        if (Environment.GetEnvironmentVariable("PROOF_KIND") is string only) foreach (var one in kinds.Children.Cast<UIElement>().Where(e => AutomationProperties.GetName(e) != only).ToArray()) kinds.Children.Remove(one);
        kinds.PreviewKeyDown += (_, k) => Log.Write("key there", "", k.Key.ToString());
        ((StackPanel)Content).Children.Insert(1, kinds);
        if (Shared.Claims)
        {
            var claims = new Claims { Width = 240 }; AutomationProperties.SetName(claims, "Claims");
            foreach (var f in new[] { name, claims }) f.PreviewKeyDown += (_, k) => Log.Write("key there", AutomationProperties.GetName(f), k.Key.ToString());
            ((StackPanel)Content).Children.Insert(1, new GroupBox { Header = "Deeper", Content = claims });
        }
        Activated += (_, _) => Log.Activated(true); Deactivated += (_, _) => Log.Activated(false);
        SourceInitialized += (_, _) => Log.PutBehind(new WindowInteropHelper(this).Handle); ContentRendered += (_, _) => { if (Shared.Beside) Theirs(); Log.Write("ready"); };
    }

    static void Theirs()
    {
        Shared.BusyWhenAsked(); var text = Field("Theirs"); text.TextChanged += (_, _) => Shared.Typed(text.Text);
        new Window { Title = "Theirs", Width = 320, Height = 200, Left = 680, Top = 80, Content = Stack(Orientation.Vertical, text) }.Show();
    }

    static StackPanel Stack(Orientation way, params UIElement[] all) { var s = new StackPanel { Orientation = way, Margin = new(6) }; foreach (var e in all) s.Children.Add(e); return s; }
    static TextBox Field(string label, int width = 240) { var t = new TextBox { Width = width, HorizontalAlignment = HorizontalAlignment.Left }; AutomationProperties.SetName(t, label); return t; }
    static TextBlock Said(string text) => new() { Text = text };
    static Button Press(string text, Action then) { var b = new Button { Content = text, Margin = new(2), HorizontalAlignment = HorizontalAlignment.Left }; b.Click += (_, _) => then(); return b; }

    void Save() { Log.Write("saved", "Save", new { name = name.Text, email = email.Text, plan = plan.SelectedItem, newsletter = news.IsChecked }); status.Text = "Saved"; }
    async void Clear(int ms) { await Task.Delay(ms); Log.Write("cleared", "Note", note.Text); note.Text = ""; status.Text = "Cleared"; }
    async void Check() { Log.Write("pressed", "Check"); status.Text = "Checking…"; await Task.Delay(Shared.Late); status.Text = "All is well"; Log.Write("answered", "Check"); }
    void Rename()
    {
        Log.Write("pressed", "Rename…");
        var text = Field("New name"); var dialog = new Window { Title = "Rename", Width = 300, Height = 160, Owner = this, ShowActivated = false };
        dialog.Content = Stack(Orientation.Vertical, Said("New name"), text, Press("Use this name", () => { Log.Write("renamed", "New name", text.Text); status.Text = "Renamed"; dialog.Close(); }), Press("Cancel", () => { Log.Write("pressed", "Cancel"); dialog.Close(); }));
        dialog.ShowDialog();
    }
    void Attach()
    {
        Log.Write("pressed", "Attach…"); var pick = new Microsoft.Win32.OpenFileDialog();
        Log.Write("attached", "Attach…", pick.ShowDialog(this) == true ? pick.FileName : null);
    }
}
