// SPDX-License-Identifier: FSL-1.1-MIT
using Avalonia;
using Avalonia.Automation;
using Avalonia.Controls;
using Avalonia.Input;
using Avalonia.Interactivity;
using Rowl.Editor.Core;
using Rowl.Editor.Core.ViewModels;

namespace Rowl.Editor.UI.Settings;

/// <summary>Shows the keys of an action. After a click it listens for other ones.</summary>
public sealed class KeyBox : Button
{
    public static readonly StyledProperty<string> KeysProperty = AvaloniaProperty.Register<KeyBox, string>(nameof(Keys), "");

    private bool listening;

    public KeyBox()
    {
        MinWidth = 120;
        AddHandler(KeyDownEvent, OnKeys, RoutingStrategies.Tunnel);
        LostFocus += (_, _) => Listen(false);
    }

    public string Keys
    {
        get => GetValue(KeysProperty);
        set => SetValue(KeysProperty, value);
    }

    protected override Type StyleKeyOverride => typeof(Button);

    protected override void OnClick()
    {
        base.OnClick();
        Listen(true);
    }

    protected override void OnDataContextChanged(EventArgs e)
    {
        base.OnDataContextChanged(e);
        Listen(false);
    }

    protected override void OnPropertyChanged(AvaloniaPropertyChangedEventArgs change)
    {
        base.OnPropertyChanged(change);
        if (change.Property == KeysProperty)
        {
            Listen(false);
        }
    }

    private void Listen(bool now)
    {
        listening = now;
        var words = Keys.Length == 0 ? Words.Get("Settings.Keys.None") : Keyboard.InWords(Keys);
        Content = now ? Words.Get("Settings.Keys.Press") : words;
        Classes.Set("primary", now);
        AutomationProperties.SetName(this, Words.Get("Settings.Keys.Change", (DataContext as KeyRow)?.Name ?? ""));
        AutomationProperties.SetItemStatus(this, words);
    }

    private void OnKeys(object? sender, KeyEventArgs what)
    {
        if (!listening || DataContext is not KeyRow row)
        {
            return;
        }
        // Tab goes on to the next one, as everywhere.
        if (what.Key == Key.Tab)
        {
            Listen(false);
            return;
        }
        what.Handled = true;
        if (what is { Key: Key.Escape, KeyModifiers: KeyModifiers.None })
        {
            Listen(false);
        }
        else if (what is { Key: Key.Back or Key.Delete, KeyModifiers: KeyModifiers.None })
        {
            row.Choose("");
            Listen(false);
        }
        else if (Keyboard.Write(what) is { } keys)
        {
            row.Choose(keys);
            Listen(false);
        }
    }
}
