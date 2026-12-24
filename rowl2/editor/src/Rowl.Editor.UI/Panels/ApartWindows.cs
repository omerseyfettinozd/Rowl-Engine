// SPDX-License-Identifier: FSL-1.1-MIT
using Avalonia;
using Avalonia.Controls;
using Avalonia.Input;
using Avalonia.Media;
using Rowl.Editor.Core;
using Rowl.Editor.Core.Panels;
using Rowl.Editor.Core.ViewModels;
using Rowl.Editor.UI.Theme;

namespace Rowl.Editor.UI.Panels;

/// <summary>The panels that have windows of their own. Closing one brings its panel back to the others.</summary>
internal sealed class ApartWindows(ShellViewModel shell, PanelViews views, Look look) : IDisposable
{
    private readonly Dictionary<string, Window> open = [];

    /// <summary>Closes those whose panels are among the others again.</summary>
    public void Leave(Desk desk)
    {
        foreach (var (panel, window) in open.Where(one => !desk.IsApart(one.Key)).ToList())
        {
            open.Remove(panel);
            Empty(window);
            window.Close();
        }
    }

    public void Show(Desk desk, Window? owner)
    {
        foreach (var loose in desk.Apart.Where(one => !open.ContainsKey(one.Panel)))
        {
            Open(loose, owner);
        }
    }

    public void Dispose()
    {
        foreach (var window in open.Values.ToList())
        {
            Empty(window);
        }
        var windows = open.Values.ToList();
        open.Clear();
        windows.ForEach(window => window.Close());
    }

    private void Open(LoosePanel loose, Window? owner)
    {
        var (panel, area) = (loose.Panel, loose.Area);
        var scaled = new LayoutTransformControl { LayoutTransform = new ScaleTransform(look.Scale, look.Scale), Child = views.Get(panel) };
        var window = new Window
        {
            Title = $"{Words.Get(shell.Registry.Find(panel)?.TitleKey ?? panel)} — {shell.Title}",
            Width = area.Width,
            Height = area.Height,
            MinWidth = Desk.LeastWidth,
            MinHeight = Desk.LeastHeight,
            FlowDirection = Words.IsRightToLeft ? FlowDirection.RightToLeft : FlowDirection.LeftToRight,
            Content = scaled,
        };
        var place = new PixelPoint((int)area.X, (int)area.Y);
        window.WindowStartupLocation = area is { X: 0, Y: 0 } || !window.Screens.All.Any(screen => screen.WorkingArea.Contains(place))
            ? WindowStartupLocation.CenterScreen
            : WindowStartupLocation.Manual;
        if (window.WindowStartupLocation == WindowStartupLocation.Manual)
        {
            window.Position = place;
        }
        void Fit()
        {
            window.Classes.Set("still", look.LessMotion);
            scaled.LayoutTransform = new ScaleTransform(look.Scale, look.Scale);
        }
        void Keep()
        {
            if (open.GetValueOrDefault(panel) == window && window is { IsVisible: true, WindowState: WindowState.Normal })
            {
                shell.Arrange(desk => desk.Place(panel, new Area(window.Position.X, window.Position.Y, window.ClientSize.Width, window.ClientSize.Height)));
            }
        }
        look.Changed += Fit;
        Fit();
        window.PositionChanged += (_, _) => Keep();
        window.Resized += (_, _) => Keep();
        // Keys with Alt move the panels of the workspace, and this one is in none.
        window.KeyDown += (_, what) => what.Handled = what.Handled
            || !what.KeyModifiers.HasFlag(KeyModifiers.Alt) && Keyboard.Find(shell.Actions, what)?.TryRun() == true;
        window.Closed += (_, _) => look.Changed -= Fit;
        window.Closing += (_, what) =>
        {
            if (what.CloseReason != WindowCloseReason.WindowClosing)
            {
                // The whole editor ends; next time this window is there again.
                open.Remove(panel);
                return;
            }
            if (open.Remove(panel))
            {
                Empty(window);
                shell.Arrange(desk => desk.Fasten(panel, shell.Room));
            }
        };
        open[panel] = window;
        if (owner is { IsVisible: true })
        {
            window.Show(owner);
        }
        else
        {
            window.Show();
        }
    }

    /// <summary>The control goes on living at another place.</summary>
    private static void Empty(Window window) => ((LayoutTransformControl)window.Content!).Child = null;
}
