// SPDX-License-Identifier: FSL-1.1-MIT
using System.ComponentModel;
using Avalonia;
using Avalonia.Controls;
using Avalonia.Controls.ApplicationLifetimes;
using Avalonia.Controls.Platform;
using Avalonia.Input;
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
    private readonly DispatcherTimer saving = new() { Interval = TimeSpan.FromSeconds(1) };
    private DeskView? desk;
    private ApartWindows? apart;
    private TopLevel? window;
    private bool narrow;
    private bool picking;

    /// <summary>Below this there is only room for one panel at a time.</summary>
    private const double Narrow = 600;

    public MainView(ShellViewModel shell, PanelViewRegistry views, IPlatform platform, SettingsService settings, Look look)
    {
        (this.platform, this.settings, this.look) = (platform, settings, look);
        this.shell = shell;
        this.views = views;
        DataContext = shell;
        InitializeComponent();
        AddHandler(KeyDownEvent, OnKeyFirst, RoutingStrategies.Tunnel);
        AddHandler(KeyDownEvent, OnEscape, RoutingStrategies.Bubble, handledEventsToo: true);
        saving.Tick += (_, _) =>
        {
            saving.Stop();
            shell.SaveLayout();
        };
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
            case nameof(shell.Desk):
                ShowDesk();
                // Moving something changes this many times in a second.
                saving.Stop();
                saving.Start();
                break;
        }
    }

    private void ShowPanels()
    {
        CloseWindows();
        var panels = shell.Panels is { } open ? new PanelViews(views, open) : null;
        desk = panels is null ? null : new DeskView(shell, panels, CanSetApart) { Narrow = narrow };
        apart = panels is not null && CanSetApart ? new ApartWindows(shell, panels, look) : null;
        Place.Child = desk;
        ShowDesk();
    }

    /// <summary>Phones and tablets have one window.</summary>
    private static bool CanSetApart => Application.Current?.ApplicationLifetime is not ISingleViewApplicationLifetime;

    private void ShowDesk()
    {
        Workspaces.Show(shell);
        // A panel that got its own window must be let go of first, and the other way round.
        apart?.Leave(shell.Desk);
        desk?.Show(shell.Desk);
        apart?.Show(shell.Desk, window as Window);
    }

    private void CloseWindows()
    {
        apart?.Dispose();
        apart = null;
    }

    private void OnPanels(object? sender, RoutedEventArgs what) =>
        desk?.PanelMenu(AddPanel, id => shell.Arrange(now => now.Open(id, shell.Room)));

    /// <summary>
    /// Keys that are held together with others come before what is written in, or a box would undo only
    /// its own letters; single ones come after it.
    /// </summary>
    private void OnKeyFirst(object? sender, KeyEventArgs what)
    {
        if ((what.KeyModifiers & ~KeyModifiers.Shift) != KeyModifiers.None && Front.Child is null)
        {
            Run(what);
        }
    }

    protected override void OnKeyDown(KeyEventArgs e)
    {
        base.OnKeyDown(e);
        if (e.Handled || Front.Child is not null)
        {
            return;
        }
        Run(e);
    }

    /// <summary>Boxes to write in also want this key, though most often for nothing.</summary>
    private void OnEscape(object? sender, KeyEventArgs what)
    {
        if (what is { Key: Key.Escape, KeyModifiers: KeyModifiers.None } && Front.Child is null && shell.Desk.Now.Full is not null)
        {
            shell.Arrange(now => now.LeaveFull());
            what.Handled = true;
        }
    }

    private void Run(KeyEventArgs what) => what.Handled |= Keyboard.Find(shell.Actions, what)?.TryRun() == true;

    protected override void OnSizeChanged(SizeChangedEventArgs e)
    {
        base.OnSizeChanged(e);
        if (narrow != e.NewSize.Width < Narrow)
        {
            narrow = !narrow;
            if (desk is not null)
            {
                desk.Narrow = narrow;
            }
        }
        Dispatcher.UIThread.Post(FitKeyboard);
    }

    protected override void OnAttachedToVisualTree(VisualTreeAttachmentEventArgs e)
    {
        base.OnAttachedToVisualTree(e);
        // On a phone the editor lives longer than its window, and must not hold on to old ones.
        shell.PropertyChanged += OnShell;
        window = TopLevel.GetTopLevel(this);
        ShowPanels();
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
        CloseWindows();
        Place.Child = desk = null;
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
