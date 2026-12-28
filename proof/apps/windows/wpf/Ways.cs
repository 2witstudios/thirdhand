// Controls that can show something their app was never told. `clicked` is the Click handler, `changed` the state itself,
// `told` what a bound field gives its app, and `shown` what stands in that field.
using System.Windows;
using System.Windows.Automation;
using System.Windows.Controls;
using System.Windows.Controls.Primitives;
using System.Windows.Data;

sealed class WaysWindow : Window
{
    sealed class Model { string city = ""; public string City { get => city; set { city = value; Log.Write("told", "City", value); } } }

    public WaysWindow()
    {
        Title = $"Proof {Log.App}"; Width = 500; Height = 640; Left = 80; Top = 80; ShowActivated = false;
        var tabs = new TabControl { Height = 90 };
        foreach (var name in new[] { "General", "Details" }) tabs.Items.Add(new TabItem { Header = name, Content = new TextBlock { Text = $"{name} page" } });
        tabs.SelectionChanged += (_, _) => Log.Write("changed", (string)((TabItem)tabs.SelectedItem).Header, true);
        var rows = new ListBox { Height = 220, ItemsSource = Shared.Orders.Take(8) };
        rows.SelectionChanged += (_, _) => Log.Write("changed", (string)rows.SelectedItem, true);
        var city = new TextBox { DataContext = new Model() }; city.SetBinding(TextBox.TextProperty, new Binding("City"));
        city.TextChanged += (_, _) => Log.Write("shown", "City", city.Text); AutomationProperties.SetName(city, "City");
        var all = new StackPanel { Margin = new(6) };
        foreach (var e in new UIElement[] { Tick(new CheckBox(), "Newsletter"), Tick(new ToggleButton(), "Bold"), Tick(new RadioButton(), "Weekly"), Tick(new RadioButton(), "Monthly"), city, tabs, rows }) all.Children.Add(e);
        Content = all; PreviewKeyDown += (_, e) => Log.Write("key to", "Ways", e.Key.ToString());
        if (Environment.GetEnvironmentVariable("PROOF_BESIDE") == "1") ContentRendered += (_, _) => Theirs();
        Activated += (_, _) => Log.Activated(true); Deactivated += (_, _) => Log.Activated(false);
        SourceInitialized += (_, _) => Log.PutBehind(new System.Windows.Interop.WindowInteropHelper(this).Handle); ContentRendered += (_, _) => Log.Write("ready");
    }

    /// A second window of the same app, as somebody has two documents open. The person types in this one.
    static void Theirs()
    {
        var text = new TextBox { AcceptsReturn = true, TextWrapping = TextWrapping.Wrap }; AutomationProperties.SetName(text, "Letter");
        text.PreviewKeyDown += (_, e) => Log.Write("key to", "Theirs", e.Key.ToString());
        new Window { Title = "Theirs", Width = 380, Height = 240, Left = 600, Top = 80, Content = text }.Show();
    }

    static ToggleButton Tick(ToggleButton b, string name)
    {
        b.Content = name; b.Click += (_, _) => Log.Write("clicked", name, b.IsChecked);
        b.Checked += (_, _) => Log.Write("changed", name, true); b.Unchecked += (_, _) => Log.Write("changed", name, false); return b;
    }
}
