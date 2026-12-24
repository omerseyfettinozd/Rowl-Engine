// SPDX-License-Identifier: FSL-1.1-MIT
using Avalonia;
using Avalonia.Automation;
using Avalonia.Controls;
using Avalonia.Controls.Primitives;
using Avalonia.Input;
using Avalonia.Layout;
using Avalonia.Media;
using Avalonia.VisualTree;
using Rowl.Editor.Core;
using Rowl.Editor.Core.Panels;
using Rowl.Editor.UI.Theme;

namespace Rowl.Editor.UI.Panels;

/// <summary>A tab: its picture, and its name if there is room for it.</summary>
internal sealed class PanelTab : Button
{
    private readonly TextBlock name;

    public PanelTab(IPanelDescriptor? panel, string id)
    {
        Panel = id;
        Title = panel is null ? id : Words.Get(panel.TitleKey);
        name = new TextBlock { Text = Title };
        Content = new StackPanel
        {
            Orientation = Orientation.Horizontal,
            Spacing = 6,
            Children = { new Icon { Kind = panel?.Icon ?? "Puzzle", Size = 14 }, name },
        };
        Classes.Add("tab");
        AutomationProperties.SetName(this, Title);
    }

    public string Panel { get; }

    public string Title { get; }

    protected override Type StyleKeyOverride => typeof(Button);

    public bool IsFront
    {
        get => Classes.Contains("front");
        set
        {
            Classes.Set("front", value);
            AutomationProperties.SetItemStatus(this, value ? Words.Get("Panel.Front") : null);
        }
    }

    public bool IsNamed
    {
        get => name.IsVisible;
        set
        {
            if (name.IsVisible == value)
            {
                return;
            }
            name.IsVisible = value;
            // The strip asks for the new width at once, before the layout has told everybody.
            for (Visual? at = name; at is Layoutable part; at = at == this ? null : at.GetVisualParent())
            {
                part.InvalidateMeasure();
            }
            ToolTip.SetTip(this, value ? null : Title);
        }
    }
}

/// <summary>Tabs side by side. When there is too little room, only the one in front keeps its name.</summary>
internal sealed class TabStrip : Panel
{
    private const double Gap = 2;

    /// <summary>Some tabs cannot be seen.</summary>
    public bool IsCut { get; private set; }

    protected override Size MeasureOverride(Size availableSize)
    {
        double Measure(Func<PanelTab, bool> named)
        {
            var width = 0.0;
            foreach (var tab in Children.OfType<PanelTab>())
            {
                tab.IsNamed = named(tab);
                tab.Measure(Size.Infinity);
                width += tab.DesiredSize.Width + Gap;
            }
            return width;
        }
        var width = Measure(_ => true);
        if (width > availableSize.Width)
        {
            width = Measure(tab => tab.IsFront);
        }
        IsCut = width > availableSize.Width;
        return new Size(Math.Min(width, availableSize.Width), Children.Count == 0 ? 0 : Children.Max(tab => tab.DesiredSize.Height));
    }

    protected override Size ArrangeOverride(Size finalSize)
    {
        // The one in front is always seen, also when not all of them can be.
        var tabs = Children.OfType<PanelTab>().ToList();
        var (all, front) = (tabs.Sum(tab => tab.DesiredSize.Width + Gap), tabs.FindIndex(tab => tab.IsFront));
        var end = tabs.Take(front + 1).Sum(tab => tab.DesiredSize.Width + Gap);
        var x = all > finalSize.Width ? Math.Min(finalSize.Width - end, 0) : 0;
        foreach (var tab in tabs)
        {
            tab.Arrange(new Rect(x, 0, tab.DesiredSize.Width, finalSize.Height));
            x += tab.DesiredSize.Width + Gap;
        }
        return finalSize;
    }
}

/// <summary>A box with tabs above and the panel of the one in front below.</summary>
internal sealed class BoxView : Border
{
    /// <summary>Where a box that lies above the others can be taken to make it larger.</summary>
    public const double Rim = 5;

    private readonly IPanelRegistry registry;
    private readonly PanelViews views;
    private readonly TabStrip strip = new() { ClipToBounds = true };
    private readonly ContentControl body = new()
    {
        HorizontalContentAlignment = HorizontalAlignment.Stretch,
        VerticalContentAlignment = VerticalAlignment.Stretch,
    };

    private readonly Button add = Small("Plus", "Panel.Add");
    private readonly Icon chosenIcon = new() { Size = 16 };
    private readonly TextBlock chosenName = new() { TextTrimming = TextTrimming.CharacterEllipsis };
    private readonly Button restore = Small("Restore", "Action.full");
    private readonly Button close = Small("Close", "Action.close-panel");
    private TabsLayout tabs = new("");

    public BoxView(PanelViews views, IPanelRegistry registry, BoxMenus menus)
    {
        (this.views, this.registry) = (views, registry);
        var more = Small("More", "Panel.More");
        add.Click += (_, _) => menus.Add(add, Front);
        more.Click += (_, _) => menus.More(more, Front);
        restore.Click += (_, _) => menus.Full(Front);
        close.Click += (_, _) => menus.Close(Front);
        close.Classes.Replace(["close"]);
        More = more;
        Chooser = new Button
        {
            Name = "Chooser",
            Classes = { "tab", "front" },
            IsVisible = false,
            Content = new StackPanel
            {
                Orientation = Orientation.Horizontal,
                Spacing = 6,
                Children = { chosenIcon, chosenName, new Icon { Kind = "Down", Size = 12 } },
            },
        };
        Chooser.Click += (_, _) => menus.Choose(Chooser, Front);
        var end = new StackPanel { Orientation = Orientation.Horizontal, Children = { restore, more, close } };
        Head = new Border
        {
            Classes = { "head" },
            Child = new DockPanel { Children = { Docked(end, Dock.Right), Docked(Chooser, Dock.Left), Docked(strip, Dock.Left), Docked(add, Dock.Left), new Panel() } },
        };
        Child = new DockPanel { Children = { Docked(Head, Dock.Top), body } };
        Classes.Add("box");
        ClipToBounds = true;
    }

    protected override Type StyleKeyOverride => typeof(Border);

    public Border Head { get; }

    public Button More { get; }

    /// <summary>On a phone one button stands for all tabs: a list with names is easier than a row of pictures.</summary>
    public Button Chooser { get; }

    public bool IsPhone
    {
        get => Chooser.IsVisible;
        set => (Chooser.IsVisible, strip.IsVisible, add.IsVisible) = (value, !value, !value);
    }

    /// <summary>What has the keyboard when nothing in the panel does.</summary>
    public Control Handle => IsPhone ? Chooser : Tabs.First(tab => tab.IsFront);

    public string Front => tabs.Front;

    public IReadOnlyList<string> All => tabs.Tabs;

    /// <summary>The panels whose tabs may be out of sight.</summary>
    public IReadOnlyList<string> Behind => strip.IsCut && !IsPhone ? [.. tabs.Tabs.Where(tab => tab != Front)] : [];

    /// <summary>The control of the panel in front.</summary>
    public Control? Shown => body.Content as Control;

    public IEnumerable<PanelTab> Tabs => strip.Children.OfType<PanelTab>();

    public bool IsLoose
    {
        get => Classes.Contains("loose");
        set
        {
            Classes.Set("loose", value);
            Padding = new Thickness(value ? Rim : 0);
        }
    }

    public event Action<string>? Chosen;

    /// <summary>A control can only be at one place: everybody lets go before anybody takes.</summary>
    public void Release(string? unless = null)
    {
        if (tabs.Front != unless)
        {
            body.Content = null;
        }
    }

    public void Show(TabsLayout next, bool focused, bool full)
    {
        if (!tabs.Tabs.SequenceEqual(next.Tabs))
        {
            var old = Tabs.ToDictionary(tab => tab.Panel);
            strip.Children.Clear();
            foreach (var id in next.Tabs)
            {
                if (!old.TryGetValue(id, out var tab))
                {
                    tab = new PanelTab(registry.Find(id), id);
                    tab.Click += (_, _) => Chosen?.Invoke(id);
                }
                strip.Children.Add(tab);
            }
        }
        tabs = next;
        foreach (var tab in Tabs)
        {
            tab.IsFront = tab.Panel == next.Front;
        }
        strip.InvalidateMeasure();
        var front = registry.Find(next.Front);
        (chosenIcon.Kind, chosenName.Text) = (front?.Icon ?? "Puzzle", front is null ? next.Front : Words.Get(front.TitleKey));
        AutomationProperties.SetName(Chooser, Words.Get("Panel.Choose", chosenName.Text));
        restore.IsVisible = full;
        close.IsVisible = IsLoose;
        Classes.Set("focused", focused);
        var view = views.Get(next.Front);
        if (!ReferenceEquals(body.Content, view))
        {
            body.Content = view;
        }
    }

    /// <summary>The tab that something let go of here would go before; null behind all of them.</summary>
    public (string? Before, double X) TabAt(double x, Visual seenFrom)
    {
        var end = 0.0;
        foreach (var tab in Tabs)
        {
            var left = tab.TranslatePoint(default, seenFrom)?.X ?? 0;
            if (x < left + (tab.Bounds.Width / 2))
            {
                return (tab.Panel, left);
            }
            end = left + tab.Bounds.Width;
        }
        return (null, end);
    }

    private static Control Docked(Control control, Dock side)
    {
        DockPanel.SetDock(control, side);
        return control;
    }

    private static Button Small(string icon, string word)
    {
        var button = new Button { Classes = { "icon", "small" }, Content = new Icon { Kind = icon, Size = 14 } };
        ToolTip.SetTip(button, Words.Get(word));
        AutomationProperties.SetName(button, Words.Get(word));
        return button;
    }
}

/// <summary>What the buttons of a box do.</summary>
internal sealed record BoxMenus(Action<Control, string> Add, Action<Control, string> Choose, Action<Control, string> More, Action<string> Full, Action<string> Close);

/// <summary>The line between two boxes; it can be taken and moved.</summary>
internal sealed class EdgeView : Border
{
    public EdgeView()
    {
        Classes.Add("edge");
        Child = new Border();
        Focusable = true;
        AutomationProperties.SetName(this, Words.Get("Panel.Edge"));
    }

    protected override Type StyleKeyOverride => typeof(Border);

    /// <summary>The halves on its two sides, and the room of both.</summary>
    public (SplitLayout Split, Area Area) Between { get; private set; }

    /// <summary>Moved to this share.</summary>
    public event Action<SplitLayout, double>? Moved;

    public void Show(SplitLayout split, Area area)
    {
        Between = (split, area);
        Classes.Set("stacked", split.Stacked);
        Cursor = Cursors.Of(split.Stacked ? StandardCursorType.SizeNorthSouth : StandardCursorType.SizeWestEast);
    }

    /// <summary>To this place in the room of all panels.</summary>
    public void MoveTo(Point place)
    {
        var (split, area) = Between;
        Moved?.Invoke(split, split.ShareIn(area, split.Stacked ? (place.Y - area.Y) / area.Height : (place.X - area.X) / area.Width));
    }

    protected override void OnKeyDown(KeyEventArgs e)
    {
        base.OnKeyDown(e);
        const double Step = 32;
        var by = (Between.Split.Stacked, e.Key) switch
        {
            (false, Key.Left) or (true, Key.Up) => -Step,
            (false, Key.Right) or (true, Key.Down) => Step,
            _ => 0,
        };
        if (by != 0 && e.KeyModifiers == KeyModifiers.None)
        {
            by = FlowDirection == FlowDirection.RightToLeft && !Between.Split.Stacked ? -by : by;
            var (split, area) = Between;
            var share = split.ShareIn(area);
            e.Handled = true;
            MoveTo(new Point(area.X + (area.Width * share) + by, area.Y + (area.Height * share) + by));
        }
    }
}

/// <summary>Each is made once; the system has only a few.</summary>
internal static class Cursors
{
    private static readonly Dictionary<StandardCursorType, Cursor> Made = [];

    public static Cursor Of(StandardCursorType kind) => Made.TryGetValue(kind, out var made) ? made : Made[kind] = new Cursor(kind);
}
