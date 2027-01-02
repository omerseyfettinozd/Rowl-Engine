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
using Avalonia.Media.Imaging;
using Rowl.Editor.Core;
using Rowl.Editor.Core.ViewModels;
using Rowl.Editor.UI.Theme;

namespace Rowl.Editor.UI.Panels;

/// <summary>What happened, day by day, and beside it or below what is different since then.</summary>
public sealed class HistoryView : UserControl
{
    /// <summary>From here on both parts are beside each other.</summary>
    private const double Wide = 640;

    private readonly HistoryViewModel model;
    private readonly ListBox list = new() { Name = "MomentList", Background = Brushes.Transparent };
    private readonly TextBlock empty = new() { Classes = { "quiet" }, TextWrapping = TextWrapping.Wrap, Margin = new Thickness(12) };
    private readonly TextBlock notice = new() { Classes = { "second" }, TextWrapping = TextWrapping.Wrap, Margin = new Thickness(12, 4) };
    private readonly List<(HistoryFilter Filter, ToggleButton Button)> filters = [];
    private readonly TextBox name = new() { Name = "MomentName", PlaceholderText = Words.Get("History.NamePrompt"), Margin = new Thickness(8, 0, 8, 6) };
    private readonly Border trial;
    private readonly Button more = new() { Name = "MoreMoments", Content = Words.Get("History.More"), Margin = new Thickness(8), HorizontalAlignment = HorizontalAlignment.Center };
    private readonly Grid body = new();
    private readonly Border detail = new();
    private readonly StackPanel things = new() { Spacing = 2, Margin = new Thickness(8, 4, 8, 12) };
    private readonly Image picture = new() { Stretch = Stretch.Uniform, MaxHeight = 220, Margin = new Thickness(0, 4, 0, 6) };
    private readonly Button back;
    private WriteableBitmap? pixels;
    private bool isWide;
    private bool wasOpen;

    public HistoryView(HistoryViewModel model)
    {
        (DataContext, this.model) = (model, model);
        AutomationProperties.SetName(list, Words.Get("Panel.History"));
        AutomationProperties.SetName(name, Words.Get("History.NamePrompt"));
        AutomationProperties.SetLiveSetting(notice, AutomationLiveSetting.Polite);
        AutomationProperties.SetName(picture, Words.Get("History.Picture"));
        ScrollViewer.SetHorizontalScrollBarVisibility(list, ScrollBarVisibility.Disabled);
        list.ItemTemplate = new FuncDataTemplate<MomentRow>((row, _) => row is null ? new Panel() : RowOf(row));
        list.SelectionChanged += (_, _) =>
        {
            if (list.SelectedItem is MomentRow row)
            {
                model.Selected = row;
            }
        };

        var tabs = new WrapPanel { ItemSpacing = 4, LineSpacing = 4 };
        foreach (var filter in Enum.GetValues<HistoryFilter>())
        {
            var button = new ToggleButton { Classes = { "tab" }, Content = Words.Get($"History.Filter.{filter}") };
            button.Click += (_, _) =>
            {
                model.Filter = filter;
                Show();
            };
            filters.Add((filter, button));
            tabs.Children.Add(button);
        }
        var right = new StackPanel
        {
            Orientation = Orientation.Horizontal,
            VerticalAlignment = VerticalAlignment.Top,
            Children =
            {
                Rows.Small("Flag", Words.Get("History.Name"), () => model.IsNaming = !model.IsNaming),
                Rows.Small("Branch", Words.Get("History.Try"), () => _ = model.TryAsync()),
            },
        };
        right.Children[1].Name = "TryOut";
        DockPanel.SetDock(right, Dock.Right);
        var head = new DockPanel { HorizontalSpacing = 8, Margin = new Thickness(8, 6), Children = { right, tabs } };
        name.KeyDown += OnNameKey;
        trial = Trial(model);
        back = new Button { Name = "GoBack", Classes = { "primary" }, Content = Words.Get("History.Back"), HorizontalAlignment = HorizontalAlignment.Stretch, HorizontalContentAlignment = HorizontalAlignment.Center };
        back.Click += (_, _) => _ = model.BackAsync();
        more.Click += (_, _) => model.ShowMore();
        DockPanel.SetDock(more, Dock.Bottom);

        var foot = new Border { Padding = new Thickness(8), Child = back };
        DockPanel.SetDock(foot, Dock.Bottom);
        detail.Child = new DockPanel { Children = { foot, new ScrollViewer { Content = things } } };
        detail[!Border.BorderBrushProperty] = new DynamicResourceExtension("Rowl.LineThin");
        body.Children.Add(new DockPanel { Children = { more, new Panel { Children = { empty, list } } } });
        body.Children.Add(detail);
        SizeChanged += (_, size) =>
        {
            if (isWide != size.NewSize.Width >= Wide)
            {
                isWide = !isWide;
                Place();
            }
        };
        foreach (var part in new Control[] { head, trial, name })
        {
            DockPanel.SetDock(part, Dock.Top);
        }
        DockPanel.SetDock(notice, Dock.Bottom);
        Content = new DockPanel { Children = { head, trial, name, notice, body } };
        Place();
    }

    private static Border Trial(HistoryViewModel model)
    {
        var keep = new Button { Name = "KeepTrial", Content = Words.Get("History.Keep") };
        keep.Click += (_, _) => _ = model.KeepAsync();
        var drop = new Button { Name = "DropTrial", Classes = { "danger" }, Content = Words.Get("History.Drop") };
        drop.Click += (_, _) => _ = model.DropAsync();
        var trial = new Border
        {
            Margin = new Thickness(8, 0, 8, 6),
            Padding = new Thickness(10, 8),
            CornerRadius = new CornerRadius(8),
            Child = new StackPanel
            {
                Spacing = 8,
                Children =
                {
                    new TextBlock { Text = Words.Get("History.Trying"), TextWrapping = TextWrapping.Wrap },
                    new WrapPanel { ItemSpacing = 8, LineSpacing = 8, Children = { keep, drop } },
                },
            },
        };
        trial[!Border.BackgroundProperty] = new DynamicResourceExtension("Rowl.AccentSoft");
        return trial;
    }

    private void OnNameKey(object? sender, KeyEventArgs what)
    {
        switch (what.Key)
        {
            case Key.Enter:
                what.Handled = true;
                _ = model.NameAsync(name.Text ?? "");
                name.Text = "";
                break;
            case Key.Escape:
                what.Handled = true;
                model.IsNaming = false;
                break;
        }
    }

    protected override void OnAttachedToVisualTree(VisualTreeAttachmentEventArgs e)
    {
        base.OnAttachedToVisualTree(e);
        model.PropertyChanged += OnChanged;
        model.PictureReady += OnPicture;
        Show();
        ShowThings();
        FocusName();
    }

    protected override void OnDetachedFromVisualTree(VisualTreeAttachmentEventArgs e)
    {
        base.OnDetachedFromVisualTree(e);
        model.PropertyChanged -= OnChanged;
        model.PictureReady -= OnPicture;
    }

    private void OnChanged(object? sender, PropertyChangedEventArgs what)
    {
        Show();
        switch (what.PropertyName)
        {
            case nameof(model.IsNaming):
                FocusName();
                break;
            case nameof(model.Things):
            case nameof(model.Open):
                ShowThings();
                break;
        }
    }

    private void OnPicture(int width, int height, ReadOnlyMemory<byte> drawn)
    {
        Pixels.Copy(ref pixels, width, height, drawn);
        (picture.Source, picture.IsVisible) = (pixels, true);
        picture.InvalidateVisual();
    }

    private void FocusName()
    {
        if (model.IsNaming)
        {
            // It can be seen only after this.
            Avalonia.Threading.Dispatcher.UIThread.Post(() => name.Focus(), Avalonia.Threading.DispatcherPriority.Input);
        }
    }

    private void Place()
    {
        body.ColumnDefinitions = new ColumnDefinitions(isWide ? "2*,3*" : "*");
        body.RowDefinitions = new RowDefinitions(isWide ? "*" : "*,*");
        Grid.SetColumn(detail, isWide ? 1 : 0);
        Grid.SetRow(detail, isWide ? 0 : 1);
        detail.BorderThickness = isWide ? new Thickness(1, 0, 0, 0) : new Thickness(0, 1, 0, 0);
        Show();
    }

    private void Show()
    {
        if (!ReferenceEquals(list.ItemsSource, model.Rows))
        {
            list.ItemsSource = model.Rows;
        }
        if (!ReferenceEquals(list.SelectedItem, model.Selected))
        {
            list.SelectedItem = model.Selected;
        }
        foreach (var (filter, button) in filters)
        {
            button.IsChecked = model.Filter == filter;
        }
        (empty.Text, empty.IsVisible, list.IsVisible) = (model.Empty, model.Rows.Count == 0, model.Rows.Count > 0);
        (more.IsVisible, name.IsVisible, trial.IsVisible) = (model.HasMore, model.IsNaming, model.IsTrying);
        (notice.Text, notice.IsVisible) = (model.Notice, model.Notice is not null);
        detail.IsVisible = model.Selected is not null;
        if (!isWide)
        {
            body.RowDefinitions[1].Height = detail.IsVisible ? new GridLength(1, GridUnitType.Star) : new GridLength(0);
        }
        if (list.SelectedIndex is >= 0 and var at && detail.IsVisible != wasOpen)
        {
            // The list has less room now.
            Avalonia.Threading.Dispatcher.UIThread.Post(() => list.ScrollIntoView(at), Avalonia.Threading.DispatcherPriority.Background);
        }
        wasOpen = detail.IsVisible;
        back.IsEnabled = model.Things is { Count: > 0 };
    }

    private void ShowThings()
    {
        things.Children.Clear();
        picture.IsVisible = false;
        if (model.Things is not { } all)
        {
            return;
        }
        things.Children.Add(new TextBlock
        {
            Text = Words.Get(all.Count == 0 ? "History.Same" : "History.Since"),
            Classes = { "quiet" },
            TextWrapping = TextWrapping.Wrap,
            Margin = new Thickness(4, 4, 4, 6),
        });
        foreach (var thing in all.Take(100))
        {
            things.Children.Add(ThingOf(thing));
            if (thing == model.Open)
            {
                things.Children.Add(Changes(thing));
            }
        }
    }

    private DockPanel ThingOf(ThingRow thing)
    {
        var state = new TextBlock { Text = thing.State, Classes = { "quiet" }, VerticalAlignment = VerticalAlignment.Center };
        DockPanel.SetDock(state, Dock.Right);
        var icon = new Icon { Kind = thing.Icon, Size = 13 };
        DockPanel.SetDock(icon, Dock.Left);
        var button = new Button
        {
            Classes = { "row" },
            Content = new DockPanel
            {
                HorizontalSpacing = 8,
                Children = { state, icon, new TextBlock { Text = thing.Name, TextTrimming = TextTrimming.CharacterEllipsis, VerticalAlignment = VerticalAlignment.Center } },
            },
        };
        AutomationProperties.SetName(button, $"{thing.Name}, {thing.State}");
        button.Click += (_, _) => _ = model.ShowAsync(model.Open == thing ? null : thing);
        var row = new DockPanel();
        if (thing.CanGoBack)
        {
            var only = Rows.Small("History", Words.Get("History.OnlyThis", thing.Name), () => _ = model.BackAsync(thing));
            only.Name = "OnlyThis";
            DockPanel.SetDock(only, Dock.Right);
            row.Children.Add(only);
        }
        row.Children.Add(button);
        return row;
    }

    private StackPanel Changes(ThingRow thing)
    {
        // It is in one place at a time.
        (picture.Parent as Panel)?.Children.Remove(picture);
        var all = new StackPanel { Spacing = 6, Margin = new Thickness(28, 2, 8, 10), Children = { picture } };
        foreach (var change in thing.Changes)
        {
            var one = new StackPanel { Children = { new TextBlock { Text = change.Where, Classes = { "quiet" }, TextWrapping = TextWrapping.Wrap } } };
            if (change.State == "order")
            {
                one.Children.Add(new TextBlock { Text = Words.Get("History.Order"), TextWrapping = TextWrapping.Wrap });
            }
            foreach (var (text, sign, color) in new[] { (change.Then, "−", "Rowl.Error"), (change.Now, "+", "Rowl.Success") })
            {
                if (text.Length > 0)
                {
                    var line = new TextBlock { Text = $"{sign} {text}", TextWrapping = TextWrapping.Wrap };
                    line[!TextBlock.ForegroundProperty] = new DynamicResourceExtension(color);
                    one.Children.Add(line);
                }
            }
            all.Children.Add(one);
        }
        if (thing.More > 0)
        {
            all.Children.Add(new TextBlock { Text = Words.Get("History.MoreChanges", thing.More), Classes = { "quiet" } });
        }
        return all;
    }

    private static StackPanel RowOf(MomentRow row)
    {
        var icon = new Icon { Kind = row.Icon, Size = 13, VerticalAlignment = VerticalAlignment.Center };
        if (row.IsNamed)
        {
            icon[!TextBlock.ForegroundProperty] = new DynamicResourceExtension("Rowl.AccentText");
        }
        DockPanel.SetDock(icon, Dock.Left);
        var time = new TextBlock { Text = row.Time, Classes = { "quiet" }, FontFeatures = [FontFeature.Parse("tnum")], VerticalAlignment = VerticalAlignment.Center };
        DockPanel.SetDock(time, Dock.Right);
        var text = new TextBlock { Text = row.Text, TextTrimming = TextTrimming.CharacterEllipsis, FontWeight = row.IsNamed ? FontWeight.SemiBold : FontWeight.Normal };
        DockPanel.SetDock(text, Dock.Left);
        var line = new DockPanel
        {
            HorizontalSpacing = 8,
            Background = Brushes.Transparent,
            Children = { icon, time, text, new TextBlock { Text = row.About, Classes = { "quiet" }, TextTrimming = TextTrimming.CharacterEllipsis } },
        };
        var all = new StackPanel { Spacing = 6 };
        if (row.Day is { } day)
        {
            all.Children.Add(new TextBlock { Text = day, Classes = { "quiet" }, FontWeight = FontWeight.SemiBold, Margin = new Thickness(0, 6, 0, 0) });
        }
        all.Children.Add(line);
        AutomationProperties.SetName(all, string.Join(", ", new[] { row.Text, row.About, row.Day, row.Time }.Where(one => !string.IsNullOrEmpty(one))));
        return all;
    }
}
