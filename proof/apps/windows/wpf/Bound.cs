// Two fields bound to the app's data: "City" as a bound text box is by default, "Street" so that it hands over each change.
// PROOF_BOUND says what comes after "City": "Town", which is bound the same way and has something in it ("field"), "button", "radio", "list", nothing at
// all ("only"), or a message when it is left ("checks"). "selects" is "field" with a "City" that selects all its text whenever it is entered.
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
        var city = Field("City", UpdateSourceTrigger.Default); var kind = Environment.GetEnvironmentVariable("PROOF_BOUND"); var next = kind is "field" or "selects" ? [Field("Town", UpdateSourceTrigger.Default), save] : Next(kind);
        if (kind == "checks") city.LostFocus += (_, _) => { Log.Write("message", "City"); MessageBox.Show(this, "Is that a town?", "Check"); Log.Write("message closed", "City"); };
        if (kind == "selects") city.GotKeyboardFocus += (_, _) => city.SelectAll();
        foreach (var e in next is null ? new UIElement[] { city, Field("Street", UpdateSourceTrigger.PropertyChanged), save } : [city, .. next]) all.Children.Add(e);
        Content = all; DataContext = data;
        PreviewKeyDown += (_, e) => { if (e.Key == System.Windows.Input.Key.S && System.Windows.Input.Keyboard.Modifiers == System.Windows.Input.ModifierKeys.Control) { data.Save(); e.Handled = true; } };
        Activated += (_, _) => Log.Activated(true); Deactivated += (_, _) => Log.Activated(false);
        SourceInitialized += (_, _) => Log.PutBehind(new System.Windows.Interop.WindowInteropHelper(this).Handle);
        ContentRendered += (_, _) => Log.Write("ready");
    }

    /// What tells of being pressed, ticked or opened, which taking the focus must never do.
    static UIElement[]? Next(string? kind)
    {
        var send = new Button { Content = "Next" }; send.Click += (_, _) => Log.Write("did", "Next", "pressed");
        var radio = new RadioButton { Content = "Next" }; radio.Checked += (_, _) => Log.Write("did", "Next", "ticked");
        var list = new ComboBox { ItemsSource = Shared.Plans }; AutomationProperties.SetName(list, "Next"); list.DropDownOpened += (_, _) => Log.Write("did", "Next", "opened"); list.SelectionChanged += (_, _) => Log.Write("did", "Next", "chosen");
        return kind switch { "button" => [send], "radio" => [radio], "list" => [list], "only" => [], _ => null };
    }

    static TextBox Field(string name, UpdateSourceTrigger when)
    {
        var t = new TextBox(); AutomationProperties.SetName(t, name); t.SetBinding(TextBox.TextProperty, new Binding(name) { Mode = BindingMode.TwoWay, UpdateSourceTrigger = when }); return t;
    }
}
