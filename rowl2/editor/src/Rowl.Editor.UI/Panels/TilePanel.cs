// SPDX-License-Identifier: FSL-1.1-MIT
using System.Collections.Specialized;
using Avalonia;
using Avalonia.Controls;
using Avalonia.Input;
using Avalonia.Layout;
using Avalonia.Media;

namespace Rowl.Editor.UI.Panels;

/// <summary>Tiles of one size beside and below each other. Only those that are seen exist, so there can be thousands.</summary>
internal sealed class TilePanel : VirtualizingPanel
{
    private readonly SortedDictionary<int, Control> made = [];
    private readonly Stack<Control> spare = [];
    private Rect seen;
    private int columns = 1;
    private Size one;
    /// <summary>One that is about to be scrolled to.</summary>
    private int coming = -1;

    public TilePanel() => EffectiveViewportChanged += (_, what) =>
    {
        if (seen != what.EffectiveViewport)
        {
            seen = what.EffectiveViewport;
            coming = -1;
            InvalidateMeasure();
        }
    };

    /// <summary>How large a tile is at least; one that is as wide as the panel has no width.</summary>
    public Size Tile
    {
        get;
        set
        {
            field = value;
            InvalidateMeasure();
        }
    }

    protected override Size MeasureOverride(Size availableSize)
    {
        var width = double.IsFinite(availableSize.Width) ? availableSize.Width : Math.Max(seen.Width, Tile.Width);
        columns = Tile.Width > 0 ? Math.Max(1, (int)(width / Tile.Width)) : 1;
        one = new Size(Math.Floor(width / columns), Tile.Height);
        var (top, bottom) = seen.Height > 0 ? (seen.Top, seen.Bottom) : (0, 600);
        // A row more on both sides, so that nothing is empty while it is scrolled.
        var first = Math.Max(0, ((int)(top / one.Height) - 1) * columns);
        var last = Math.Min(Items.Count, ((int)Math.Ceiling(bottom / one.Height) + 1) * columns) - 1;
        foreach (var (at, old) in made.ToList())
        {
            // What has the keyboard stays, or the keys would go nowhere.
            if ((at < first || at > last) && at != coming && !old.IsKeyboardFocusWithin)
            {
                Release(at);
            }
        }
        for (var at = first; at <= last; at++)
        {
            Make(at);
        }
        foreach (var tile in made.Values)
        {
            tile.Measure(one);
        }
        return new Size(width, (Items.Count + columns - 1) / columns * one.Height);
    }

    protected override Size ArrangeOverride(Size finalSize)
    {
        foreach (var (at, tile) in made)
        {
            tile.Arrange(Place(at));
        }
        return finalSize;
    }

    private Rect Place(int at) => new(new Point(at % columns * one.Width, at / columns * one.Height), one);

    private Control Make(int at)
    {
        if (made.TryGetValue(at, out var there))
        {
            return there;
        }
        var (item, generator) = (Items[at], ItemContainerGenerator!);
        generator.NeedsContainer(item, at, out var key);
        if (spare.TryPop(out var tile))
        {
            tile.IsVisible = true;
        }
        else
        {
            tile = generator.CreateContainer(item, at, key);
            AddInternalChild(tile);
        }
        generator.PrepareItemContainer(tile, item, at);
        made[at] = tile;
        generator.ItemContainerPrepared(tile, item, at);
        return tile;
    }

    private void Release(int at)
    {
        if (made.Remove(at, out var tile))
        {
            ItemContainerGenerator!.ClearItemContainer(tile);
            tile.IsVisible = false;
            spare.Push(tile);
        }
    }

    protected override void OnItemsChanged(IReadOnlyList<object?> items, NotifyCollectionChangedEventArgs e)
    {
        base.OnItemsChanged(items, e);
        coming = -1;
        switch (e.Action)
        {
            case NotifyCollectionChangedAction.Add:
                Shift(e.NewStartingIndex, e.NewItems!.Count);
                break;
            case NotifyCollectionChangedAction.Remove:
                for (var at = 0; at < e.OldItems!.Count; at++)
                {
                    Release(e.OldStartingIndex + at);
                }
                Shift(e.OldStartingIndex, -e.OldItems.Count);
                break;
            case NotifyCollectionChangedAction.Replace:
                for (var at = 0; at < e.OldItems!.Count; at++)
                {
                    Release(e.OldStartingIndex + at);
                }
                break;
            default:
                made.Keys.ToList().ForEach(Release);
                break;
        }
        InvalidateMeasure();
    }

    /// <summary>Those from there on have other numbers now.</summary>
    private void Shift(int from, int by)
    {
        var later = made.Where(tile => tile.Key >= from).ToList();
        later.ForEach(tile => made.Remove(tile.Key));
        foreach (var (at, tile) in later)
        {
            made[at + by] = tile;
            ItemContainerGenerator!.ItemContainerIndexChanged(tile, at, at + by);
        }
    }

    protected override Control? ContainerFromIndex(int index) => made.GetValueOrDefault(index);

    protected override int IndexFromContainer(Control container) =>
        made.Where(tile => tile.Value == container).Select(tile => tile.Key).DefaultIfEmpty(-1).First();

    protected override IEnumerable<Control> GetRealizedContainers() => made.Values;

    protected override Control? ScrollIntoView(int index)
    {
        if (index < 0 || index >= Items.Count || one.Height <= 0 || !IsEffectivelyVisible)
        {
            return null;
        }
        coming = index;
        var tile = Make(index);
        tile.Measure(one);
        tile.Arrange(Place(index));
        tile.BringIntoView();
        return tile;
    }

    protected override IInputElement? GetControl(NavigationDirection direction, IInputElement? from, bool wrap)
    {
        var at = from is Control tile ? IndexFromContainer(tile) : -1;
        var page = Math.Max(1, (int)(seen.Height / Math.Max(one.Height, 1)) - 1) * columns;
        var side = FlowDirection == FlowDirection.RightToLeft ? -1 : 1;
        if (Items.Count == 0 || (columns == 1 && direction is NavigationDirection.Left or NavigationDirection.Right))
        {
            return null;
        }
        if (at < 0)
        {
            return ScrollIntoView(direction == NavigationDirection.Last ? Items.Count - 1 : 0);
        }
        var to = direction switch
        {
            NavigationDirection.First => 0,
            NavigationDirection.Last => Items.Count - 1,
            NavigationDirection.Next => at + 1,
            NavigationDirection.Previous => at - 1,
            NavigationDirection.Left => at - side,
            NavigationDirection.Right => at + side,
            NavigationDirection.Up => at - columns,
            // The last row may be shorter.
            NavigationDirection.Down => at + columns >= Items.Count && at / columns < (Items.Count - 1) / columns ? Items.Count - 1 : at + columns,
            NavigationDirection.PageUp => Math.Max(at - page, at % columns),
            NavigationDirection.PageDown => Math.Min(at + page, Items.Count - 1),
            _ => -1,
        };
        return to >= 0 && to < Items.Count ? ScrollIntoView(to) : null;
    }
}
