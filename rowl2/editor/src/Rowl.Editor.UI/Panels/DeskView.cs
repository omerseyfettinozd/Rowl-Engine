// SPDX-License-Identifier: FSL-1.1-MIT
using Avalonia;
using Avalonia.Controls;
using Avalonia.Input;
using Avalonia.Interactivity;
using Avalonia.Layout;
using Avalonia.Media;
using Avalonia.Threading;
using Avalonia.VisualTree;
using Rowl.Editor.Core;
using Rowl.Editor.Core.Panels;
using Rowl.Editor.Core.ViewModels;
using Rowl.Editor.UI.Theme;

namespace Rowl.Editor.UI.Panels;

/// <summary>
/// Shows the panels of the workspace: boxes that share the room, with edges between them, and others
/// above. Everything can be taken with the pointer; what it means is decided by <see cref="Desk"/>.
/// </summary>
public sealed class DeskView : Panel
{
    private const double Gap = 6;
    private readonly ShellViewModel shell;
    private readonly PanelViews views;
    private readonly bool canSetApart;
    private readonly List<BoxView> boxes = [];
    private readonly List<EdgeView> edges = [];
    private readonly Dictionary<BoxView, Area> places = [];
    private readonly Border mark = new() { Classes = { "drop" }, IsVisible = false, IsHitTestVisible = false };
    private readonly Border hint = new() { Classes = { "hint" }, IsVisible = false, IsHitTestVisible = false, Child = new TextBlock() };
    private readonly WrapPanel empty = new() { ItemSpacing = 8, LineSpacing = 8, HorizontalAlignment = HorizontalAlignment.Center };
    private readonly Control nothing;
    private readonly Dictionary<string, WeakReference<Control>> focused = [];
    private readonly BoxMenus menus;
    private Desk? shown;
    private bool narrow;
    private Fold fold = new(null, null, [], []);

    public DeskView(ShellViewModel shell, PanelViews views, bool canSetApart)
    {
        (this.shell, this.views, this.canSetApart) = (shell, views, canSetApart);
        menus = new BoxMenus(
            (from, panel) => PanelMenu(from, id => shell.Arrange(desk => desk.OpenIn(id, panel))),
            ChooseMenu,
            MoreMenu,
            panel => shell.Arrange(desk => desk.ToggleFull(panel)),
            panel => shell.Arrange(desk => desk.Close(panel)));
        nothing = new StackPanel
        {
            Spacing = 12,
            VerticalAlignment = VerticalAlignment.Center,
            Children = { new TextBlock { Text = Words.Get("Workspace.Empty"), Classes = { "second" }, TextAlignment = TextAlignment.Center }, empty },
        };
        (mark.ZIndex, hint.ZIndex) = (3, 4);
        Background = Brushes.Transparent;
        _ = new DeskDrag(this, shell);
        AddHandler(TappedEvent, OnTapped);
        AddHandler(GotFocusEvent, OnFocus, RoutingStrategies.Bubble, handledEventsToo: true);
    }

    /// <summary>On a phone all panels are in one box; where they are on larger screens stays as it was.</summary>
    public bool Narrow
    {
        get => narrow;
        set
        {
            if (narrow != value)
            {
                narrow = value;
                Show(shell.Desk);
            }
        }
    }

    /// <summary>On a phone nothing takes room from a game that is played.</summary>
    public bool IsBare
    {
        get;
        set
        {
            field = value;
            boxes.ForEach(box => box.Head.IsVisible = !value);
        }
    }

    /// <summary>Some panels are not where the author put them; things cannot be carried around then.</summary>
    internal bool IsFolded => fold.Main is not null;

    private static Fold FoldOf(Workspace now, Area room) => Fold.Of(now.Tiles, BuiltInPanels.MainOf(now), room);

    internal IEnumerable<BoxView> Boxes => boxes;

    /// <summary>The panel that somebody uses now.</summary>
    internal string? Focused => shell.Desk.Now.Focus;

    internal Area Room => new(0, 0, Bounds.Width, Bounds.Height);

    internal Area PlaceOf(BoxView box) => places[box];

    /// <summary>The panels that are not to be found in this workspace, and those that are.</summary>
    public void PanelMenu(Control from, Action<string> open)
    {
        var menu = new MenuFlyout();
        foreach (var panel in shell.Registry.All.OrderBy(panel => shell.Desk.Now.Has(panel.Id) || shell.Desk.IsApart(panel.Id)))
        {
            var there = shell.Desk.Now.Has(panel.Id) || shell.Desk.IsApart(panel.Id);
            var item = Item(panel.Icon, panel.Title, "", () => open(panel.Id));
            item.Classes.Set("there", there);
            menu.Items.Add(item);
        }
        menu.ShowAt(from);
    }

    public void Show(Desk desk)
    {
        var before = shown;
        isBuilding = true;
        try
        {
            Build(desk);
        }
        finally
        {
            isBuilding = false;
        }
        // Who drags an edge does not wait until everything is drawn.
        Place(Room);
        InvalidateMeasure();
        InvalidateArrange();
        if (before is not null && before.Now.Focus != desk.Now.Focus)
        {
            Focus(desk.Now.Focus);
        }
    }

    /// <summary>Only some boxes are those of the new desk; a panel that goes or comes can ask where it is meanwhile.</summary>
    private bool isBuilding;

    private void Build(Desk desk)
    {
        shown = desk;
        var now = desk.Now;
        fold = FoldOf(now, Room);
        List<(TabsLayout Tabs, bool Loose)> wanted = narrow
            ? now.Panels.ToList() is { Count: > 0 } all ? [(new TabsLayout(all, now.Focus ?? BuiltInPanels.MainOf(now) ?? all[0]), false)] : []
            : now.Full is { } full
                ? [(now.Tiles?.BoxOf(full) is { } around ? around with { Front = full } : new TabsLayout(full), false)]
                : [
                    .. fold.Boxes(Room, now.Focus).Select(one => (one.Box, false)),
                    .. now.Loose.Select(one => (new TabsLayout(one.Panel), true)),
                ];

        // A box stays the one it is if it shows the same panel: who drags or writes in it is not disturbed.
        var free = boxes.ToList();
        BoxView? Take(Func<BoxView, bool> fits)
        {
            var found = free.Find(one => fits(one));
            _ = found is not null && free.Remove(found);
            return found;
        }
        var taken = wanted.Select(one => Take(old => old.Front == one.Tabs.Front)).ToList();
        for (var i = 0; i < wanted.Count; i++)
        {
            taken[i] ??= Take(old => old.Tabs.Any(tab => wanted[i].Tabs.Tabs.Contains(tab.Panel)));
        }
        foreach (var old in free)
        {
            old.Release();
            Children.Remove(old);
        }
        for (var i = 0; i < wanted.Count; i++)
        {
            taken[i]?.Release(unless: wanted[i].Tabs.Front);
        }
        boxes.Clear();
        for (var i = 0; i < wanted.Count; i++)
        {
            var box = taken[i];
            if (box is null)
            {
                box = new BoxView(views, shell.Registry, menus);
                box.Chosen += id => shell.Arrange(desk => desk.FocusOn(id));
                Children.Add(box);
            }
            var (tabs, loose) = wanted[i];
            (box.IsLoose, box.IsPhone, box.Head.IsVisible) = (loose, narrow, !IsBare);
            // Those above lie in the order in which they were used.
            box.ZIndex = loose ? 2 : 0;
            box.Show(tabs, desk.Now.Focus is { } focus && focus == tabs.Front && wanted.Count > 1, now.Full is not null && !narrow);
            boxes.Add(box);
        }
        foreach (var loose in boxes.Where(box => box.IsLoose).ToList())
        {
            var at = Children.IndexOf(loose);
            if (at != Children.Count - 1 && Children.Skip(at + 1).Any(other => other is BoxView { IsLoose: true } above && boxes.IndexOf(above) < boxes.IndexOf(loose)))
            {
                Children.Move(at, Children.Count - 1);
            }
        }
        ShowEdges(narrow || now.Full is not null ? null : fold.Rest as SplitLayout);
        ShowEmpty(boxes.Count == 0);
        foreach (var above in new[] { mark, hint }.Where(above => !Children.Contains(above)))
        {
            Children.Add(above);
        }
    }

    protected override Size MeasureOverride(Size availableSize)
    {
        var room = new Area(0, 0, Real(availableSize.Width), Real(availableSize.Height));
        Place(room);
        foreach (var child in Children)
        {
            child.Measure(child switch
            {
                BoxView box when places.TryGetValue(box, out var area) => new Size(area.Width, area.Height),
                EdgeView { Between: { Split: not null } between } => EdgeRect(between.Split, between.Area).Size,
                _ => new Size(room.Width, room.Height),
            });
        }
        return new Size(room.Width, room.Height);

        static double Real(double value) => double.IsFinite(value) ? value : 0;
    }

    protected override Size ArrangeOverride(Size finalSize)
    {
        var room = new Area(0, 0, finalSize.Width, finalSize.Height);
        shell.Room = room;
        if (!narrow && shown is { } desk && !fold.IsLike(FoldOf(desk.Now, room)))
        {
            Dispatcher.UIThread.Post(() => Show(shell.Desk));
        }
        Place(room);
        foreach (var child in Children)
        {
            child.Arrange(child switch
            {
                BoxView box when places.TryGetValue(box, out var area) => new Rect(area.X, area.Y, area.Width, area.Height),
                EdgeView { Between: { Split: not null } between } => EdgeRect(between.Split, between.Area),
                _ when child == mark => marked,
                _ when child == hint => new Rect(hinted, hint.DesiredSize),
                _ => new Rect(finalSize),
            });
        }
        return finalSize;
    }

    private Rect marked;
    private Point hinted;

    /// <summary>Shows where something would go; nothing with null.</summary>
    internal void Mark(Area? area, string? text, Point pointer)
    {
        mark.IsVisible = area is not null;
        if (area is not null)
        {
            marked = new Rect(area.X, area.Y, area.Width, area.Height);
        }
        hint.IsVisible = text is not null;
        ((TextBlock)hint.Child!).Text = text;
        hint.Measure(Size.Infinity);
        hinted = new Point(
            Math.Clamp(pointer.X + 14, 0, Math.Max(Bounds.Width - hint.DesiredSize.Width, 0)),
            Math.Clamp(pointer.Y + 18, 0, Math.Max(Bounds.Height - hint.DesiredSize.Height, 0)));
        InvalidateArrange();
    }

    /// <summary>The line lies in the gap. It can also be taken a little beside it, with fingers even more.</summary>
    private Rect EdgeRect(SplitLayout split, Area area)
    {
        var more = TopLevel.GetTopLevel(this)?.Classes.Contains("touch") == true ? 8 : 1;
        edges.ForEach(edge => edge.Padding = edge.Between.Split?.Stacked == true ? new Thickness(0, more) : new Thickness(more, 0));
        var (first, _) = area.Split(split.Stacked, split.ShareIn(area));
        return split.Stacked
            ? new Rect(area.X, first.Bottom - (Gap / 2) - more, area.Width, Gap + (2 * more))
            : new Rect(first.Right - (Gap / 2) - more, area.Y, Gap + (2 * more), area.Height);
    }

    private void Place(Area room)
    {
        if (isBuilding)
        {
            return;
        }
        places.Clear();
        if (shown?.Now is not { } now)
        {
            return;
        }
        if (narrow || now.Full is not null)
        {
            boxes.ForEach(box => places[box] = room);
            return;
        }
        var tiles = fold.Boxes(room, now.Focus).ToList();
        foreach (var box in boxes)
        {
            if (box.IsLoose)
            {
                places[box] = now.Loose.First(loose => loose.Panel == box.Front).Area.Within(room);
                continue;
            }
            var area = tiles.First(one => one.Box.Front == box.Front).Area;
            // Half of the gap comes from each side, and nothing is lost at the outer edges.
            var (left, top) = (area.X > room.X + 1 ? Gap / 2 : 0, area.Y > room.Y + 1 ? Gap / 2 : 0);
            var (right, bottom) = (area.Right < room.Right - 1 ? Gap / 2 : 0, area.Bottom < room.Bottom - 1 ? Gap / 2 : 0);
            places[box] = new Area(area.X + left, area.Y + top, Math.Max(area.Width - left - right, 0), Math.Max(area.Height - top - bottom, 0));
        }
        if (fold.Rest is SplitLayout split)
        {
            foreach (var (edge, (between, area)) in edges.Zip(split.Edges(room)))
            {
                edge.Show(between, area);
            }
        }
    }

    private void ShowEdges(SplitLayout? split)
    {
        var count = split?.Edges(Room).Count() ?? 0;
        while (edges.Count > count)
        {
            Children.Remove(edges[^1]);
            edges.RemoveAt(edges.Count - 1);
        }
        while (edges.Count < count)
        {
            var edge = new EdgeView { ZIndex = 1 };
            edge.Moved += (between, share) => shell.Arrange(desk => desk.Resize(between, share));
            edges.Add(edge);
            Children.Add(edge);
        }
    }

    private void ShowEmpty(bool isEmpty)
    {
        if (!isEmpty)
        {
            Children.Remove(nothing);
            return;
        }
        empty.Children.Clear();
        foreach (var panel in shell.Registry.All.Where(panel => !shell.Desk.IsApart(panel.Id)))
        {
            var button = new Button { Content = Labelled(panel.Icon, panel.Title) };
            button.Click += (_, _) => shell.Arrange(desk => desk.Open(panel.Id, shell.Room));
            empty.Children.Add(button);
        }
        if (!Children.Contains(nothing))
        {
            Children.Add(nothing);
        }
    }

    /// <summary>The panels of this workspace, and a way to all others.</summary>
    private void ChooseMenu(Control from, string front)
    {
        var menu = new MenuFlyout();
        foreach (var id in boxes.Find(box => box.Front == front)?.All ?? [])
        {
            var panel = shell.Registry.Find(id);
            var item = Item(panel?.Icon ?? "Puzzle", panel is null ? id : panel.Title, "", () => shell.Arrange(desk => desk.FocusOn(id)));
            item.Classes.Set("there", id == front);
            menu.Items.Add(item);
        }
        menu.Items.Add(new Separator());
        // The first list has to be gone before there can be another at the same place.
        menu.Items.Add(Item("Plus", Words.Get("Panel.Another"), "", () => Dispatcher.UIThread.Post(() => menus.Add(from, front))));
        menu.ShowAt(from);
    }

    private void MoreMenu(Control from, string panel)
    {
        var (desk, room) = (shell.Desk, shell.Room);
        var loose = desk.Now.Loose.Any(one => one.Panel == panel);
        var menu = new MenuFlyout();
        foreach (var behind in boxes.Find(box => box.Front == panel)?.Behind ?? [])
        {
            var tab = shell.Registry.Find(behind);
            menu.Items.Add(Item(tab?.Icon ?? "Puzzle", tab is null ? behind : tab.Title, "", () => shell.Arrange(now => now.FocusOn(behind))));
        }
        if (menu.Items.Count > 0)
        {
            menu.Items.Add(new Separator());
        }
        void Add(string icon, string action, Func<Desk, Desk> change, string? word = null) => menu.Items.Add(Item(
            icon, Words.Get(word ?? $"Action.{action}"), KeysOf(action), () => shell.Arrange(change)));
        if (!narrow)
        {
            Add(desk.Now.Full == panel ? "Restore" : "Maximize", "full", now => now.ToggleFull(panel));
            Add(loose ? "Layout" : "Float", "loose", now => loose ? now.Fasten(panel, room) : now.Loosen(panel, DeskActions.Middle(room)));
            if (canSetApart)
            {
                Add("Popout", "apart", now => now.SetApart(panel, new Area(0, 0, room.Width / 2, room.Height / 2)));
            }
            if (!loose)
            {
                Add("Rotate", "turn", now => now.Turn(panel));
            }
        }
        if (desk.Workspaces.Count > 1)
        {
            menu.Items.Add(new Separator());
            foreach (var (there, number) in desk.Workspaces.Select((one, at) => (one, at + 1)).Where(one => one.one.Id != desk.Current))
            {
                menu.Items.Add(Item(
                    "Jump", Words.Get("Panel.SendTo", WorkspaceBar.NameOf(there)), KeysOf($"send-{number}"),
                    () => shell.Arrange(now => now.Send(panel, there.Id, room))));
            }
        }
        menu.Items.Add(new Separator());
        Add("Close", "close-panel", now => now.Close(panel));
        ((MenuItem)menu.Items[^1]!).Classes.Add("danger");
        menu.ShowAt(from);
    }

    private string KeysOf(string action) =>
        shell.Actions.All.FirstOrDefault(one => one.Id == action) is { } found ? shell.Actions.KeysOf(found) : "";

    internal static MenuItem Item(string icon, string text, string keys, Action run)
    {
        var item = new MenuItem { Header = text, Icon = new Icon { Kind = icon }, InputGesture = Keyboard.Read(keys).FirstOrDefault() };
        item.Click += (_, _) => run();
        return item;
    }

    internal static Control Labelled(string icon, string text) => new StackPanel
    {
        Orientation = Orientation.Horizontal,
        Spacing = 6,
        Children = { new Icon { Kind = icon }, new TextBlock { Text = text } },
    };

    /// <summary>On a phone the list of scenes covers what is done with them; who took one wants to see it.</summary>
    private void OnTapped(object? sender, TappedEventArgs what)
    {
        if ((narrow || IsFolded) && what.Source is Visual on && on.FindAncestorOfType<Button>(includeSelf: true) is null && on.FindAncestorOfType<TextBox>(includeSelf: true) is null
            && on.FindAncestorOfType<TreePanel>() is { DataContext: ScenesViewModel }
            && on.FindAncestorOfType<ListBoxItem>(includeSelf: true)?.DataContext is TreeRow row && row.Id == shell.Services?.Selection.Scene
            && BuiltInPanels.MainOf(shell.Desk.Now) is { } main)
        {
            shell.Arrange(desk => desk.FocusOn(main));
        }
    }

    /// <summary>Whoever does something in a panel wants to go on there.</summary>
    private void OnFocus(object? sender, RoutedEventArgs what)
    {
        if (what.Source is not Control control || control.FindAncestorOfType<BoxView>(includeSelf: true) is not { } box)
        {
            return;
        }
        if (box.Shown is { } panel && panel.IsVisualAncestorOf(control))
        {
            focused[box.Front] = new WeakReference<Control>(control);
        }
        // A tab only gets its panel when it is clicked.
        if (control is not PanelTab && control != box.Chooser && shell.Desk.Now.Has(box.Front))
        {
            shell.Arrange(desk => desk.FocusOn(box.Front));
        }
    }

    /// <summary>The author goes on with the panel that they are at.</summary>
    internal void TakeFocus() => Focus(shell.Desk.Now.Focus);

    /// <summary>The keyboard goes where the author went: to the same place as last time.</summary>
    private void Focus(string? panel)
    {
        if (panel is null || boxes.Find(box => box.Front == panel) is not { } box
            || TopLevel.GetTopLevel(this)?.FocusManager?.GetFocusedElement() is Visual now && box.IsVisualAncestorOf(now))
        {
            return;
        }
        UpdateLayout();
        var last = focused.TryGetValue(panel, out var known) && known.TryGetTarget(out var control) && box.IsVisualAncestorOf(control) ? control : null;
        if (last?.Focus() != true)
        {
            box.Handle.Focus();
        }
    }
}
