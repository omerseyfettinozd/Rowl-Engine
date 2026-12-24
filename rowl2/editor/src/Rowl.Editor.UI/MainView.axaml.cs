// SPDX-License-Identifier: FSL-1.1-MIT
using System.ComponentModel;
using Avalonia;
using Avalonia.Controls;
using Avalonia.Controls.Platform;
using Avalonia.Interactivity;
using Avalonia.Media;
using Avalonia.Threading;
using Rowl.Editor.Core;
using Rowl.Editor.Core.Panels;
using Rowl.Editor.Core.Services;
using Rowl.Editor.Core.ViewModels;
using Rowl.Editor.UI.Panels;
using Rowl.Editor.UI.Settings;
using Rowl.Editor.UI.Theme;

namespace Rowl.Editor.UI;

/// <summary>The commands above and the panels below.</summary>
public sealed partial class MainView : UserControl
{
    private readonly ShellViewModel shell;
    private readonly PanelViewRegistry views;
    private readonly IPlatform platform;
    private readonly SettingsService settings;
    private readonly Look look;
    private LayoutView? layout;
    private TopLevel? window;
    private bool narrow;
    private bool picking;
    private string? front;

    /// <summary>Below this there is only room for one panel at a time.</summary>
    private const double Narrow = 600;

    public MainView(ShellViewModel shell, PanelViewRegistry views, IPlatform platform, SettingsService settings, Look look)
    {
        (this.platform, this.settings, this.look) = (platform, settings, look);
        this.shell = shell;
        this.views = views;
        DataContext = shell;
        InitializeComponent();
    }

    /// <summary>As large and as lively as the author wants it.</summary>
    private void Fit()
    {
        window?.Classes.Set("still", look.LessMotion);
        if (Scaled.LayoutTransform is not ScaleTransform now || now.ScaleX != look.Scale)
        {
            Scaled.LayoutTransform = new ScaleTransform(look.Scale, look.Scale);
        }
    }

    private void OnSettings(object? sender, RoutedEventArgs what)
    {
        if (Front.Child is null)
        {
            Front.Child = new SettingsView(new SettingsViewModel(settings, () => look.Device), CloseSettings);
        }
    }

    private void CloseSettings()
    {
        if (Front.Child is not { } view)
        {
            return;
        }
        Front.Child = null;
        (view.DataContext as IDisposable)?.Dispose();
        Settings.Focus();
    }

    private void OnShell(object? sender, PropertyChangedEventArgs what)
    {
        switch (what.PropertyName)
        {
            case nameof(shell.Panels):
                ShowPanels();
                break;
            case nameof(shell.Layout) when layout is not null:
                ShowLayout();
                break;
        }
    }

    private void ShowPanels()
    {
        layout = shell.Panels is { } panels
            ? new LayoutView(new PanelViews(views, panels), shell.Registry, Change)
            : null;
        ShowLayout();
        Place.Child = layout;
    }

    /// <summary>On a phone all panels are in one box; where they are on larger screens stays as it was.</summary>
    private void ShowLayout()
    {
        var panels = shell.Layout.Panels.ToList();
        layout?.Show(narrow ? new TabsLayout(panels, front is { } one && panels.Contains(one) ? one : panels[0]) : shell.Layout);
    }

    private void Change(PanelLayout next)
    {
        if (narrow)
        {
            front = (next as TabsLayout)?.Front;
            ShowLayout();
        }
        else
        {
            shell.Layout = next;
        }
    }

    protected override void OnSizeChanged(SizeChangedEventArgs e)
    {
        base.OnSizeChanged(e);
        if (narrow != e.NewSize.Width < Narrow)
        {
            narrow = !narrow;
            ShowLayout();
        }
        Dispatcher.UIThread.Post(FitKeyboard);
    }

    protected override void OnAttachedToVisualTree(VisualTreeAttachmentEventArgs e)
    {
        base.OnAttachedToVisualTree(e);
        // On a phone the editor lives longer than its window, and must not hold on to old ones.
        shell.PropertyChanged += OnShell;
        ShowPanels();
        window = TopLevel.GetTopLevel(this);
        window?.Classes.Set("touch", platform.IsTouch);
        look.Changed += Fit;
        Fit();
        if (window?.InputPane is { } keyboard)
        {
            keyboard.StateChanged += OnKeyboard;
        }
        if (window?.InsetsManager is { } edges)
        {
            // As on new phones: elsewhere the system would make room for the keyboard by itself, and twice.
            edges.DisplayEdgeToEdgePreference = true;
            edges.SafeAreaChanged += OnEdges;
        }
    }

    protected override void OnDetachedFromVisualTree(VisualTreeAttachmentEventArgs e)
    {
        if (window?.InputPane is { } keyboard)
        {
            keyboard.StateChanged -= OnKeyboard;
        }
        if (window?.InsetsManager is { } edges)
        {
            edges.SafeAreaChanged -= OnEdges;
        }
        shell.PropertyChanged -= OnShell;
        look.Changed -= Fit;
        CloseSettings();
        window = null;
        base.OnDetachedFromVisualTree(e);
    }

    /// <summary>
    /// Newer phones only tell of a keyboard that slides; one that is gone after the phone was turned is
    /// only seen when it is looked for. What the system tells is not true before it has finished telling.
    /// </summary>
    private void OnEdges(object? sender, SafeAreaChangedArgs what) => Dispatcher.UIThread.Post(FitKeyboard);

    private void OnKeyboard(object? sender, InputPaneStateEventArgs what) => Dispatcher.UIThread.Post(FitKeyboard);

    /// <summary>The panels end above the keyboard of the screen, or nobody could see what they write.</summary>
    private void FitKeyboard()
    {
        if (window?.InputPane is not { } keyboard)
        {
            return;
        }
        var bottom = this.TranslatePoint(new Point(0, Bounds.Height), window)?.Y ?? 0;
        var covered = keyboard is { State: InputPaneState.Open, OccludedRect.Height: > 0 } ? Math.Max(bottom - keyboard.OccludedRect.Top, 0) : 0;
        if (Math.Abs(Everything.Margin.Bottom - covered) < 0.5)
        {
            return;
        }
        var opened = covered > Everything.Margin.Bottom;
        Everything.Margin = new Thickness(0, 0, 0, covered);
        if (opened)
        {
            Dispatcher.UIThread.Post(
                () => (window?.FocusManager?.GetFocusedElement() as Control)?.BringIntoView(),
                DispatcherPriority.Background);
        }
    }

    private async void OnOpen(object? sender, RoutedEventArgs what)
    {
        if (picking || window is not { } top)
        {
            return;
        }
        picking = true;
        try
        {
            if (await platform.Projects.PickAsync(top, shell.Folder) is { } folder)
            {
                await shell.OpenAsync(folder);
            }
        }
        catch (Exception error) when (error is IOException or UnauthorizedAccessException)
        {
            shell.Tell(Words.Get("App.CopyFailed", error.Message));
        }
        finally
        {
            picking = false;
        }
    }
}
