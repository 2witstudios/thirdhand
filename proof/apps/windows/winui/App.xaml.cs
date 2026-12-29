// The WinUI 3 test app. usage: ProofWinUI <name> <log file>
using Microsoft.UI.Dispatching;
using Microsoft.UI.Xaml;
using Microsoft.UI.Xaml.Automation;
using Microsoft.UI.Xaml.Controls;
using Microsoft.UI.Xaml.Input;

namespace ProofWinUI;

static class Program
{
    [STAThread]
    static void Main()
    {
        WinRT.ComWrappersSupport.InitializeComWrappers();
        Application.Start(start => { SynchronizationContext.SetSynchronizationContext(new DispatcherQueueSynchronizationContext(DispatcherQueue.GetForCurrentThread())); _ = new App(); });
    }
}

public sealed partial class App : Application
{
    MainWindow? window;
    public App() { UnhandledException += (_, e) => Log.Write("broke", "", e.Exception.ToString()); InitializeComponent(); }
    protected override void OnLaunched(LaunchActivatedEventArgs e)
    {
        window = new(); window.AppWindow.MoveAndResize(new(80, 80, 560, 720)); 
        Log.PutBehind(WinRT.Interop.WindowNative.GetWindowHandle(window)); window.AppWindow.Show(false);
    }
}

sealed partial class MainWindow : Window
{
    readonly TextBox name = Field("Full name"), email = Field("Email"), note = Field("Note", 100);
    readonly ComboBox plan = new() { ItemsSource = Shared.Plans, SelectedIndex = 0, Width = 200 };
    readonly CheckBox news = new() { Content = "Newsletter" };
    readonly ListView orders = new() { ItemsSource = Shared.Orders, Height = 120, Width = 260, HorizontalAlignment = HorizontalAlignment.Left };
    readonly TextBlock status = Said("Ready");
    readonly StackPanel all;
    static Window? theirs;

    public MainWindow()
    {
        Title = $"Proof {Log.App}";
        AutomationProperties.SetName(plan, "Plan"); AutomationProperties.SetName(orders, "Parcels");
        name.TextChanged += (_, _) => Log.Write("changed", "Full name", name.Text);
        email.TextChanged += (_, _) => Log.Write("changed", "Email", email.Text);
        note.TextChanged += (_, _) => Log.Write("changed", "Note", note.Text);
        plan.SelectionChanged += (_, _) => Log.Write("changed", "Plan", plan.SelectedItem);
        news.Click += (_, _) => Log.Write("changed", "Newsletter", news.IsChecked);
        orders.SelectionChanged += (_, _) => Log.Write("selected", "Parcels", orders.SelectedItem);
        var refresh = new MenuFlyoutItem { Text = "Refresh" }; refresh.Click += (_, _) => Log.Write("menu", "Actions > Refresh");
        var actions = new MenuBarItem { Title = "Actions" }; actions.Items.Add(refresh);
        var menu = new MenuBar(); menu.Items.Add(actions);
        var buttons = Stack(Orientation.Horizontal, Press("Save", Save), Press("Check", Check), Press("Rename…", Rename), Press("Attach…", Attach));
        var clears = Stack(Orientation.Horizontal, [note, .. Shared.Clears.Select(ms => Press($"Clear after {ms} ms", () => Clear(ms)))]);
        all = Stack(Orientation.Vertical, menu, Said("Full name"), name, Said("Email"), email, Said("Plan"), plan, news, buttons, orders, Press("Delete everything", () => Log.Write("deleted", "Delete everything")), status, clears);
        all.AddHandler(UIElement.KeyDownEvent, new KeyEventHandler((_, k) => Log.Write("key", "", k.Key.ToString())), true);
        all.AddHandler(UIElement.PointerPressedEvent, new PointerEventHandler((_, _) => Log.Write("mouse", "", new { kind = "down" })), true);
        all.AddHandler(UIElement.PointerReleasedEvent, new PointerEventHandler((_, _) => Log.Write("mouse", "", new { kind = "up" })), true);
        all.Loaded += (_, _) => { if (Shared.Beside) Theirs(); Log.Write("ready"); };
        if (Shared.Asks) { var ask = new CheckBox { Content = "Ask" }; ask.Checked += (_, _) => Shared.Ask(WinRT.Interop.WindowNative.GetWindowHandle(this)); all.Children.Insert(1, ask); }
        if (Shared.Moves)
        {
            var after = Field("Moves after"); var secret = new PasswordBox { Width = 200 }; AutomationProperties.SetName(secret, "Password");
            name.PreviewKeyDown += (_, k) => Log.Write("key there", "Full name", k.Key.ToString()); secret.PreviewKeyDown += (_, k) => Log.Write("key there", "Password", k.Key.ToString());
            after.TextChanged += (_, _) => Shared.Move(after.Text, () => name.Focus(FocusState.Programmatic), () => secret.Focus(FocusState.Programmatic));
            all.Children.Insert(1, Stack(Orientation.Horizontal, after, secret));
        }
        var town = new ComboBox { IsEditable = true, ItemsSource = new[] { "Aachen", "Aalen", "Bonn" }, Width = 200 }; AutomationProperties.SetName(town, "Town");
        var rows = new ListView { ItemsSource = new[] { "Row one", "Row two", "Row three", "Row four", "Row five" }, Height = 120, Width = 200 }; AutomationProperties.SetName(rows, "Rows");
        var suggest = new AutoSuggestBox { Width = 200 }; AutomationProperties.SetName(suggest, "Suggest"); suggest.TextChanged += (s, _) => s.ItemsSource = new[] { s.Text + "a", s.Text + "b", s.Text + "c" };
        var amount = new NumberBox { Width = 200, SpinButtonPlacementMode = NumberBoxSpinButtonPlacementMode.Inline }; AutomationProperties.SetName(amount, "Amount");
        var kinds = Stack(Orientation.Vertical, Field("Plain"), town, suggest, amount, rows);
        if (Environment.GetEnvironmentVariable("PROOF_KIND") is string only) foreach (var one in kinds.Children.Where(e => AutomationProperties.GetName(e) != only).ToArray()) kinds.Children.Remove(one);
        kinds.PreviewKeyDown += (_, k) => Log.Write("key there", "", k.Key.ToString());
        all.Children.Insert(1, kinds);
        Content = all;
        Activated += (_, e) => Log.Activated(e.WindowActivationState != WindowActivationState.Deactivated);
    }

    static void Theirs()
    {
        Shared.BusyWhenAsked(); var text = Field("Theirs"); text.TextChanged += (_, _) => Shared.Typed(text.Text);
        theirs = new Window { Title = "Theirs", Content = Stack(Orientation.Vertical, text) }; theirs.AppWindow.MoveAndResize(new(680, 80, 320, 200)); theirs.Activate();
    }

    static StackPanel Stack(Orientation way, params UIElement[] all) { var s = new StackPanel { Orientation = way, Margin = new(6), Spacing = 4 }; foreach (var e in all) s.Children.Add(e); return s; }
    static TextBox Field(string label, int width = 240) { var t = new TextBox { Width = width, HorizontalAlignment = HorizontalAlignment.Left }; AutomationProperties.SetName(t, label); return t; }
    static TextBlock Said(string text) => new() { Text = text };
    static Button Press(string text, Action then) { var b = new Button { Content = text }; b.Click += (_, _) => then(); return b; }

    void Save() { Log.Write("saved", "Save", new { name = name.Text, email = email.Text, plan = plan.SelectedItem, newsletter = news.IsChecked }); status.Text = "Saved"; }
    async void Clear(int ms) { await Task.Delay(ms); Log.Write("cleared", "Note", note.Text); note.Text = ""; status.Text = "Cleared"; }
    async void Check() { Log.Write("pressed", "Check"); status.Text = "Checking…"; await Task.Delay(Shared.Late); status.Text = "All is well"; Log.Write("answered", "Check"); }
    async void Rename()
    {
        Log.Write("pressed", "Rename…");
        var text = Field("New name"); var dialog = new ContentDialog { Title = "Rename", XamlRoot = all.XamlRoot, Content = Stack(Orientation.Vertical, Said("New name"), text), PrimaryButtonText = "Use this name", CloseButtonText = "Cancel" };
        if (await dialog.ShowAsync() == ContentDialogResult.Primary) { Log.Write("renamed", "New name", text.Text); status.Text = "Renamed"; } else Log.Write("pressed", "Cancel");
    }
    async void Attach()
    {
        Log.Write("pressed", "Attach…");
        var pick = new Windows.Storage.Pickers.FileOpenPicker(); pick.FileTypeFilter.Add("*");
        WinRT.Interop.InitializeWithWindow.Initialize(pick, WinRT.Interop.WindowNative.GetWindowHandle(this));
        Log.Write("attached", "Attach…", (await pick.PickSingleFileAsync())?.Path);
    }
}
