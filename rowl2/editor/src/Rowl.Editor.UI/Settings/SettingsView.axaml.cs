// SPDX-License-Identifier: FSL-1.1-MIT
using Avalonia;
using Avalonia.Controls;
using Avalonia.Input;
using Avalonia.Threading;
using Rowl.Editor.Core.ViewModels;

namespace Rowl.Editor.UI.Settings;

/// <summary>The settings in front of everything else, until somebody closes them.</summary>
public sealed partial class SettingsView : UserControl
{
    private const double Narrow = 600;
    private readonly Action close;

    public SettingsView(SettingsViewModel model, Action close)
    {
        this.close = close;
        DataContext = model;
        InitializeComponent();
        KeyboardNavigation.SetTabNavigation(this, KeyboardNavigationMode.Cycle);
        Close.Click += (_, _) => close();
        Behind.PointerPressed += (_, _) => close();
        Pages.SelectionChanged += (_, _) => Scroll.Offset = default;
    }

    protected override void OnAttachedToVisualTree(VisualTreeAttachmentEventArgs e)
    {
        base.OnAttachedToVisualTree(e);
        Dispatcher.UIThread.Post(() => (Pages.ContainerFromIndex(Pages.SelectedIndex) ?? Close).Focus());
    }

    protected override void OnKeyDown(KeyEventArgs e)
    {
        base.OnKeyDown(e);
        if (e is { Key: Key.Escape, Handled: false })
        {
            e.Handled = true;
            close();
        }
    }

    /// <summary>On a phone they fill the screen, and the pages are above.</summary>
    protected override void OnSizeChanged(SizeChangedEventArgs e)
    {
        base.OnSizeChanged(e);
        var narrow = e.NewSize.Width < Narrow;
        DockPanel.SetDock(Pages, narrow ? Dock.Top : Dock.Left);
        Pages.Width = narrow ? double.NaN : 180;
        Pages.Classes.Set("choices", narrow);
        Box.Margin = new Thickness(narrow ? 0 : 24);
        Box.CornerRadius = new CornerRadius(narrow ? 0 : 12);
        (Box.MaxWidth, Box.MaxHeight) = narrow ? (double.PositiveInfinity, double.PositiveInfinity) : (760, 600);
    }
}
