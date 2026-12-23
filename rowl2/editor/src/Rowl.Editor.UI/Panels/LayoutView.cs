// SPDX-License-Identifier: FSL-1.1-MIT
using Avalonia;
using Avalonia.Controls;
using Avalonia.Controls.Primitives;
using Avalonia.Layout;
using Rowl.Editor.Core;
using Rowl.Editor.Core.Panels;

namespace Rowl.Editor.UI.Panels;

/// <summary>Which control shows which panel. Panels of plugins are added the same way.</summary>
public sealed class PanelViewRegistry
{
    private readonly Dictionary<string, Func<IPanelViewModel, Control>> makers = [];

    public void Add(string panel, Func<IPanelViewModel, Control> make) => makers.Add(panel, make);

    /// <summary>A panel nobody drew anything for is empty, not an error: its plugin may be old.</summary>
    internal Control Make(string panel, IPanelViewModel model) =>
        makers.TryGetValue(panel, out var make) ? make(model) : new Panel();
}

/// <summary>
/// The controls of the panels of one project. Each is made when it is first seen and then kept: where
/// one was scrolled to and what was written in it survive every change of the layout.
/// </summary>
public sealed class PanelViews(PanelViewRegistry registry, PanelSet panels)
{
    private readonly Dictionary<string, Control> made = [];

    public Control Get(string panel)
    {
        if (!made.TryGetValue(panel, out var view))
        {
            made[panel] = view = registry.Make(panel, panels.Get(panel));
        }
        return view;
    }
}

/// <summary>Shows a layout: boxes with tabs, and edges between them that can be moved.</summary>
public sealed class LayoutView(PanelViews views, IPanelRegistry registry, Action<PanelLayout> changed) : Decorator
{
    private const double Edge = 5;
    private readonly List<ContentControl> boxes = [];
    private PanelLayout? shown;

    public void Show(PanelLayout layout)
    {
        if (ReferenceEquals(layout, shown))
        {
            return;
        }
        shown = layout;
        // The controls stay, and a control can only be at one place.
        boxes.ForEach(box => box.Content = null);
        boxes.Clear();
        Child = Build(layout);
    }

    private Control Build(PanelLayout layout) => layout switch
    {
        TabsLayout tabs => Tabs(tabs),
        SplitLayout split => Split(split),
        _ => new Panel(),
    };

    private Control Tabs(TabsLayout tabs)
    {
        var strip = new StackPanel { Orientation = Orientation.Horizontal };
        foreach (var id in tabs.Tabs)
        {
            var tab = new ToggleButton
            {
                Content = Words.Get(registry.Find(id)?.TitleKey ?? id),
                IsChecked = id == tabs.Front,
                Tag = id,
                CornerRadius = default,
            };
            tab.Click += (_, _) =>
            {
                tab.IsChecked = true;
                changed(shown!.Show(id));
            };
            strip.Children.Add(tab);
        }
        var box = new ContentControl
        {
            Content = views.Get(tabs.Front),
            HorizontalContentAlignment = HorizontalAlignment.Stretch,
            VerticalContentAlignment = VerticalAlignment.Stretch,
        };
        boxes.Add(box);
        var both = new DockPanel();
        DockPanel.SetDock(strip, Dock.Top);
        both.Children.Add(strip);
        both.Children.Add(box);
        return both;
    }

    private Control Split(SplitLayout split)
    {
        var grid = new Grid();
        var (first, second) = (Build(split.First), Build(split.Second));
        var edge = new GridSplitter { ResizeDirection = split.Stacked ? GridResizeDirection.Rows : GridResizeDirection.Columns };
        var (before, after) = (new GridLength(split.Share, GridUnitType.Star), new GridLength(1 - split.Share, GridUnitType.Star));
        if (split.Stacked)
        {
            grid.RowDefinitions = [new(before), new(new GridLength(Edge)), new(after)];
            Grid.SetRow(edge, 1);
            Grid.SetRow(second, 2);
        }
        else
        {
            grid.ColumnDefinitions = [new(before), new(new GridLength(Edge)), new(after)];
            Grid.SetColumn(edge, 1);
            Grid.SetColumn(second, 2);
        }
        edge.DragCompleted += (_, _) =>
        {
            var (one, other) = split.Stacked
                ? (grid.RowDefinitions[0].ActualHeight, grid.RowDefinitions[2].ActualHeight)
                : (grid.ColumnDefinitions[0].ActualWidth, grid.ColumnDefinitions[2].ActualWidth);
            if (one + other > 0)
            {
                changed(shown!.Resize(split, one / (one + other)));
            }
        };
        grid.Children.AddRange([first, edge, second]);
        return grid;
    }
}
