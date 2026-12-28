// Two fields bound to the app's data: "City" as a bound text box is by default, "Street" so that it hands over each change.
// With PROOF_BESIDE=1 there is a second window, for a person who works in the same app.
using Microsoft.UI.Xaml;
using Microsoft.UI.Xaml.Automation;
using Microsoft.UI.Xaml.Controls;
using Microsoft.UI.Xaml.Data;
using Microsoft.UI.Xaml.Input;

namespace ProofWinUI;

sealed partial class BoundWindow : Window
{
    static Window? theirs;

    public BoundWindow()
    {
        Title = $"Proof {Log.App}"; var data = new Data(); var save = new Button { Content = "Save" }; save.Click += (_, _) => data.Save();
        var all = new StackPanel { Margin = new(6), Spacing = 4 };
        foreach (var e in new UIElement[] { Field(data, "City", UpdateSourceTrigger.Default), Field(data, "Street", UpdateSourceTrigger.PropertyChanged), save }) all.Children.Add(e);
        Heard(all, "ours"); all.Loaded += (_, _) => { if (Environment.GetEnvironmentVariable("PROOF_BESIDE") == "1") Theirs(); Log.Write("ready"); };
        Content = all; Activated += (_, e) => Log.Activated(e.WindowActivationState != WindowActivationState.Deactivated);
    }

    static TextBox Field(Data data, string name, UpdateSourceTrigger when)
    {
        var t = new TextBox(); AutomationProperties.SetName(t, name);
        t.SetBinding(TextBox.TextProperty, new Binding { Source = data, Path = new PropertyPath(name), Mode = BindingMode.TwoWay, UpdateSourceTrigger = when }); return t;
    }

    static void Heard(UIElement e, string whose) => e.AddHandler(UIElement.KeyDownEvent, new KeyEventHandler((_, k) => Log.Write("key to", whose, k.Key.ToString())), true);

    static void Theirs()
    {
        var text = new TextBox { TextWrapping = TextWrapping.Wrap, Height = 160 }; Heard(text, "theirs");
        theirs = new Window { Title = "Theirs", Content = text }; theirs.AppWindow.MoveAndResize(new(650, 80, 360, 260)); theirs.Activate();
    }
}
