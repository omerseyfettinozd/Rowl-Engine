// SPDX-License-Identifier: FSL-1.1-MIT
using Avalonia;
using Avalonia.Controls;
using Avalonia.Input;
using Avalonia.Interactivity;
using Avalonia.Layout;
using Avalonia.Markup.Xaml.MarkupExtensions;
using Avalonia.Threading;
using Avalonia.VisualTree;
using Rowl.Editor.Core.ViewModels;
using Rowl.Editor.UI.Theme;

namespace Rowl.Editor.UI.Panels;

/// <summary>
/// Drags the rows of a list with a mouse or a finger, and shows where one would come to. A finger that
/// moves at once scrolls; one that rests on a row can drag it, or gets the menu when it goes.
/// </summary>
internal sealed class RowDrag<T>
    where T : class
{
    /// <summary>How far a mouse goes until it drags, and a finger until it scrolls.</summary>
    private const double Slack = 5;

    /// <summary>How near to the end of the list it scrolls while something is dragged.</summary>
    private const double Edge = 24;

    private static readonly TimeSpan Hold = TimeSpan.FromMilliseconds(450);

    private readonly ListBox list;
    private readonly IReadOnlyList<T> rows;
    private readonly Border mark = new() { IsVisible = false, IsHitTestVisible = false, CornerRadius = new CornerRadius(5) };
    private readonly DispatcherTimer hold;
    private readonly DispatcherTimer scroll;
    private Press? press;

    /// <summary>A row that a mouse or a finger is on.</summary>
    private sealed class Press(T row, Point from, IPointer pointer, bool isTouch)
    {
        public T Row { get; } = row;

        public Point From { get; } = from;

        public IPointer Pointer { get; } = pointer;

        public bool IsTouch { get; } = isTouch;

        public Point Now { get; set; } = from;

        /// <summary>A finger has rested on it, so it is not to scroll any more.</summary>
        public bool IsHeld { get; set; }

        public bool IsDragged { get; set; }

        public (T On, DropPlace Place)? Goal { get; set; }
    }

    /// <param name="above">Lies above the list.</param>
    public RowDrag(ListBox list, IReadOnlyList<T> rows, Canvas above)
    {
        (this.list, this.rows, Above) = (list, rows, above);
        hold = new DispatcherTimer(Hold, DispatcherPriority.Input, (_, _) => Held());
        scroll = new DispatcherTimer(TimeSpan.FromMilliseconds(30), DispatcherPriority.Input, (_, _) => ScrollOn());
        hold.Stop();
        scroll.Stop();
        above.Children.Add(mark);
        mark[!Border.BorderBrushProperty] = new DynamicResourceExtension("Rowl.Accent");
        list.AddHandler(InputElement.PointerPressedEvent, OnPressed, RoutingStrategies.Tunnel);
        list.AddHandler(InputElement.PointerMovedEvent, OnMoved, RoutingStrategies.Tunnel);
        list.AddHandler(InputElement.PointerReleasedEvent, OnReleased, RoutingStrategies.Tunnel);
        list.AddHandler(InputElement.PointerCaptureLostEvent, OnLost, RoutingStrategies.Bubble | RoutingStrategies.Direct, handledEventsToo: true);
    }

    public Canvas Above { get; }

    public bool IsDragging => press is { IsDragged: true };

    /// <summary>Whether a row can be dragged at all.</summary>
    public Func<T, bool> CanDrag { get; init; } = _ => true;

    public required Func<T, T, DropPlace, bool> CanDrop { get; init; }

    public required Action<T, T, DropPlace> Drop { get; init; }

    /// <summary>What the lower end of a row means: below an open row its first one follows, so there is no place behind it.</summary>
    public required Func<T, DropPlace> Below { get; init; }

    /// <summary>How far in a row begins.</summary>
    public required Func<T, double> Indent { get; init; }

    /// <summary>
    /// Behind the last row of a part it can also be behind the whole part: which one is meant tells how far
    /// in somebody is.
    /// </summary>
    public Func<T, double, T> Climb { get; init; } = (row, _) => row;

    public required Action<T> Select { get; init; }

    public required Action<Point> Menu { get; init; }

    /// <summary>What is on a row and does something of its own.</summary>
    public required Func<object?, bool> IsOwn { get; init; }

    public static T? RowOf(object? source) => (source as Visual)?.FindAncestorOfType<ListBoxItem>(includeSelf: true)?.DataContext as T;

    public Rect? AreaOf(T row)
    {
        for (var at = 0; at < rows.Count; at++)
        {
            if (ReferenceEquals(rows[at], row))
            {
                return list.ContainerFromIndex(at) is { } item && item.TranslatePoint(default, Above) is { } corner ? new Rect(corner, item.Bounds.Size) : null;
            }
        }
        return null;
    }

    private void OnPressed(object? sender, PointerPressedEventArgs e)
    {
        End();
        var isTouch = e.Pointer.Type == PointerType.Touch;
        if ((!isTouch && !e.GetCurrentPoint(list).Properties.IsLeftButtonPressed) || IsOwn(e.Source)
            || RowOf(e.Source) is not { } row)
        {
            return;
        }
        press = new Press(row, e.GetPosition(Above), e.Pointer, isTouch);
        if (isTouch)
        {
            hold.Start();
        }
    }

    /// <summary>A finger rests on a row: it can be dragged now, or the menu comes when the finger goes.</summary>
    private void Held()
    {
        hold.Stop();
        if (press is { } now)
        {
            now.IsHeld = true;
            Select(now.Row);
        }
    }

    private void OnMoved(object? sender, PointerEventArgs e)
    {
        if (press is not { } now || now.Pointer != e.Pointer)
        {
            return;
        }
        if (!now.IsTouch && !e.GetCurrentPoint(list).Properties.IsLeftButtonPressed)
        {
            // It was let go of where nobody could tell.
            End();
            return;
        }
        now.Now = e.GetPosition(Above);
        var far = Math.Abs(now.Now.X - now.From.X) > Slack || Math.Abs(now.Now.Y - now.From.Y) > Slack;
        if (now is { IsTouch: true, IsHeld: false })
        {
            if (far)
            {
                // This scrolls.
                End();
            }
            return;
        }
        if (now.IsHeld)
        {
            e.PreventGestureRecognition();
        }
        if (far && !now.IsDragged && CanDrag(now.Row))
        {
            now.IsDragged = true;
            e.Pointer.Capture(list);
            list.Cursor = Cursors.Of(StandardCursorType.DragMove);
            scroll.Start();
        }
        if (now.IsDragged)
        {
            e.Handled = true;
            Aim(now);
        }
    }

    private void OnReleased(object? sender, PointerReleasedEventArgs e)
    {
        if (press is not { } now || now.Pointer != e.Pointer)
        {
            return;
        }
        End();
        if (now.IsDragged)
        {
            e.Handled = true;
            // Either may have gone meanwhile.
            if (now.Goal is var (on, place) && rows.Contains(now.Row) && rows.Contains(on))
            {
                Drop(now.Row, on, place);
            }
        }
        else if (now.IsHeld)
        {
            e.Handled = true;
            Menu(now.Now);
        }
    }

    private void OnLost(object? sender, PointerCaptureLostEventArgs e)
    {
        if (press is { } now && now.Pointer == e.Pointer && e.Pointer.Captured != list)
        {
            End();
        }
    }

    /// <summary>Whatever is dragged stays where it is.</summary>
    public void End()
    {
        hold.Stop();
        scroll.Stop();
        var before = press;
        press = null;
        mark.IsVisible = false;
        list.Cursor = null;
        if (before is { IsDragged: true })
        {
            before.Pointer.Capture(null);
        }
    }

    private void ScrollOn()
    {
        if (press is not { IsDragged: true } now || list.FindDescendantOfType<ScrollViewer>() is not { } view)
        {
            return;
        }
        var by = now.Now.Y < Edge ? -10 : now.Now.Y > Above.Bounds.Height - Edge ? 10 : 0;
        if (by != 0)
        {
            view.Offset = view.Offset.WithY(Math.Clamp(view.Offset.Y + by, 0, Math.Max(0, view.Extent.Height - view.Viewport.Height)));
            Aim(now);
        }
    }

    /// <summary>Shows where the row would come to.</summary>
    private void Aim(Press now)
    {
        now.Goal = null;
        mark.IsVisible = false;
        foreach (var row in rows)
        {
            if (AreaOf(row) is not { } area || now.Now.Y < area.Y || now.Now.Y >= area.Bottom)
            {
                continue;
            }
            var part = (now.Now.Y - area.Y) / area.Height;
            var below = Below(row);
            var wanted = part < 0.28 ? new[] { DropPlace.Before } : part > 0.72 ? [below] : [DropPlace.Inside, part < 0.5 ? DropPlace.Before : below];
            foreach (var (on, place) in wanted.Select(place => (place == DropPlace.After ? Climb(row, now.Now.X - area.X) : row, place)).Where(one => CanDrop(now.Row, one.Item1, one.place)).Take(1))
            {
                now.Goal = (on, place);
                var left = area.X + 6 + Indent(on);
                var inside = place == DropPlace.Inside;
                Canvas.SetLeft(mark, inside ? area.X : left);
                Canvas.SetTop(mark, inside ? area.Y : (place == DropPlace.Before ? area.Y : area.Bottom) - 1);
                (mark.Width, mark.Height) = (inside ? area.Width : Math.Max(area.Right - left, 0), inside ? area.Height : 2);
                mark.BorderThickness = new Thickness(inside ? 1.5 : 1);
                mark.IsVisible = true;
            }
            return;
        }
    }
}
