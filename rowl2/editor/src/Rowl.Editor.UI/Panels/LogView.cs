// SPDX-License-Identifier: FSL-1.1-MIT
using System.ComponentModel;
using Avalonia;
using Avalonia.Automation;
using Avalonia.Controls;
using Avalonia.Controls.Primitives;
using Avalonia.Controls.Templates;
using Avalonia.Input;
using Avalonia.Interactivity;
using Avalonia.Layout;
using Avalonia.Markup.Xaml.MarkupExtensions;
using Avalonia.Media;
using Avalonia.Platform.Storage;
using Avalonia.Threading;
using Rowl.Editor.Core;
using Rowl.Editor.Core.ViewModels;
using Rowl.Editor.UI.Theme;

namespace Rowl.Editor.UI.Panels;

/// <summary>What the engine and the editor do, line by line, the latest below.</summary>
public sealed class LogView : UserControl
{
    private static readonly TimeSpan Often = TimeSpan.FromMilliseconds(500);
    private readonly LogViewModel model;
    private readonly DispatcherTimer timer;
    private readonly ListBox list = new() { Name = "LogList", Background = Brushes.Transparent };
    private readonly TextBlock empty = new() { Classes = { "quiet" }, TextWrapping = TextWrapping.Wrap, Margin = new Thickness(12), Text = Words.Get("Log.Empty") };
    private readonly List<(LogFilter Filter, ToggleButton Button)> filters = [];
    private readonly Button pause;
    private readonly Icon pauseIcon = new() { Size = 14 };
    private readonly Button folder;
    private readonly SelectableTextBlock whole = new() { TextWrapping = TextWrapping.Wrap, Classes = { "second" } };
    private readonly Border foot;
    private bool isAtEnd = true;

    public LogView(LogViewModel model)
    {
        (DataContext, this.model) = (model, model);
        timer = new DispatcherTimer(Often, DispatcherPriority.Background, (_, _) => _ = model.ReadAsync());
        timer.Stop();
        AutomationProperties.SetName(list, Words.Get("Panel.Log"));
        ScrollViewer.SetHorizontalScrollBarVisibility(list, ScrollBarVisibility.Disabled);
        list.ItemTemplate = new FuncDataTemplate<LogRow>((row, _) => row is null ? new Panel() : RowOf(row));
        list.ItemsSource = model.Rows;
        list.SelectionChanged += (_, _) => model.Selected = list.SelectedItem as LogRow;
        // Whoever scrolls back wants to stay there.
        list.AddHandler(ScrollViewer.ScrollChangedEvent, (_, what) =>
        {
            if (what.Source is not ScrollViewer view)
            {
                return;
            }
            if (what.ExtentDelta.Y != 0 || what.ViewportDelta.Y != 0)
            {
                // The list only guesses how long it is, and knows better on the way: nobody has scrolled.
                Dispatcher.UIThread.Post(ToEnd, DispatcherPriority.Background);
            }
            else if (what.OffsetDelta.Y != 0)
            {
                isAtEnd = view.Offset.Y >= view.Extent.Height - view.Viewport.Height - 4;
            }
        });

        var tabs = new WrapPanel { ItemSpacing = 4, LineSpacing = 4 };
        foreach (var filter in Enum.GetValues<LogFilter>())
        {
            var button = new ToggleButton { Classes = { "tab" }, Content = Words.Get($"Log.{filter}") };
            button.Click += (_, _) =>
            {
                model.Filter = filter;
                Show();
            };
            filters.Add((filter, button));
            tabs.Children.Add(button);
        }
        var search = new TextBox { PlaceholderText = Words.Get("Log.Search"), MinWidth = 120, MaxWidth = 260 };
        AutomationProperties.SetName(search, Words.Get("Log.Search"));
        search.TextChanged += (_, _) => model.Query = search.Text ?? "";
        tabs.Children.Add(search);
        pause = Rows.Small("Pause", Words.Get("Log.Pause"), () => model.IsPaused = !model.IsPaused);
        pause.Content = pauseIcon;
        folder = Rows.Small("Folder", Words.Get("Log.Folder"), OpenFolder);
        var right = new StackPanel
        {
            Orientation = Orientation.Horizontal,
            VerticalAlignment = VerticalAlignment.Top,
            Children = { pause, Rows.Small("Commit", Words.Get("Log.Copy"), () => _ = Board.WriteAsync(this, model.Copied(), _ => { })), folder, Rows.Small("Trash", Words.Get("Log.Clear"), model.Clear) },
        };
        DockPanel.SetDock(right, Dock.Right);
        var head = new DockPanel { HorizontalSpacing = 8, Margin = new Thickness(8, 6), Children = { right, tabs } };
        DockPanel.SetDock(head, Dock.Top);
        foot = new Border { BorderThickness = new Thickness(0, 1, 0, 0), Padding = new Thickness(12, 8), Child = new ScrollViewer { Content = whole, MaxHeight = 160 } };
        foot[!Border.BorderBrushProperty] = new DynamicResourceExtension("Rowl.LineThin");
        DockPanel.SetDock(foot, Dock.Bottom);
        Content = new DockPanel { Children = { head, foot, new Panel { Children = { empty, list } } } };
    }

    protected override void OnAttachedToVisualTree(VisualTreeAttachmentEventArgs e)
    {
        base.OnAttachedToVisualTree(e);
        model.PropertyChanged += OnChanged;
        timer.Start();
        _ = model.ReadAsync();
        Show();
        ToEnd();
    }

    protected override void OnDetachedFromVisualTree(VisualTreeAttachmentEventArgs e)
    {
        base.OnDetachedFromVisualTree(e);
        model.PropertyChanged -= OnChanged;
        timer.Stop();
    }

    private void OnChanged(object? sender, PropertyChangedEventArgs what)
    {
        Show();
        if (what.PropertyName == nameof(LogViewModel.Rows))
        {
            ToEnd();
        }
    }

    private void ToEnd()
    {
        // Whoever cleared it begins at the end again.
        isAtEnd |= model.Rows.Count == 0;
        if (isAtEnd && model.Rows.Count > 0)
        {
            list.ScrollIntoView(model.Rows.Count - 1);
        }
    }

    private void Show()
    {
        foreach (var (filter, button) in filters)
        {
            button.IsChecked = model.Filter == filter;
        }
        pauseIcon.Kind = model.IsPaused ? "Play" : "Pause";
        var name = Words.Get(model.IsPaused ? "Log.Resume" : "Log.Pause");
        ToolTip.SetTip(pause, name);
        AutomationProperties.SetName(pause, name);
        folder.IsVisible = model.Folder is not null && !OperatingSystem.IsAndroid();
        (empty.IsVisible, list.IsVisible) = (model.Rows.Count == 0, model.Rows.Count > 0);
        list.SelectedItem = model.Selected;
        (whole.Text, foot.IsVisible) = (model.Selected?.Whole, model.Selected is not null);
    }

    private async void OpenFolder()
    {
        try
        {
            if (TopLevel.GetTopLevel(this) is { } window && model.Folder is { } place)
            {
                await window.Launcher.LaunchDirectoryInfoAsync(new DirectoryInfo(place));
            }
        }
        catch (Exception error) when (error is not OutOfMemoryException)
        {
            // Every system fails in its own way when it has no program for folders.
            Core.Services.Activity.Note(error);
        }
    }

    private static DockPanel RowOf(LogRow row)
    {
        var time = new TextBlock { Text = row.Time, Classes = { "quiet" }, FontFeatures = [FontFeature.Parse("tnum")] };
        DockPanel.SetDock(time, Dock.Left);
        var text = new TextBlock { Text = row.Text, TextTrimming = TextTrimming.CharacterEllipsis };
        if (row.IsMistake || row.IsWarning)
        {
            text[!TextBlock.ForegroundProperty] = new DynamicResourceExtension(row.IsMistake ? "Rowl.Error" : "Rowl.Warning");
        }
        DockPanel.SetDock(text, Dock.Left);
        return new DockPanel
        {
            HorizontalSpacing = 10,
            Background = Brushes.Transparent,
            Children = { time, text, new TextBlock { Text = row.Detail, Classes = { "quiet" }, TextTrimming = TextTrimming.CharacterEllipsis } },
        };
    }
}
