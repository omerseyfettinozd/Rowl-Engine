// SPDX-License-Identifier: FSL-1.1-MIT
using Avalonia;
using Avalonia.Controls;
using Avalonia.Input;
using Avalonia.Interactivity;
using Avalonia.Threading;
using Avalonia.VisualTree;
using Rowl.Editor.Core;
using Rowl.Editor.Core.Panels;
using Rowl.Editor.Core.ViewModels;

namespace Rowl.Editor.UI.Panels;

/// <summary>
/// Moves panels and edges with the pointer. A panel is taken at its tab, or anywhere with Alt; the
/// nearest edges with Alt and the right button. With a finger a tab must be held first, because fingers
/// also scroll. Escape brings everything back.
/// </summary>
internal sealed class DeskDrag
{
    /// <summary>A hand shakes this much without meaning it.</summary>
    private const double Still = 6;
    private static readonly TimeSpan Hold = TimeSpan.FromMilliseconds(350);

    private readonly DeskView view;
    private readonly ShellViewModel shell;
    private readonly DispatcherTimer hold;
    private TopLevel? window;
    private IPointer? pointer;
    private Action<Point, KeyModifiers>? move;
    private Action? drop;
    private Desk before;
    private Point start;
    private (Point Place, KeyModifiers Keys) last;
    private bool moving;
    private bool waiting;

    public DeskDrag(DeskView view, ShellViewModel shell)
    {
        (this.view, this.shell, before) = (view, shell, shell.Desk);
        hold = new DispatcherTimer { Interval = Hold };
        hold.Tick += (_, _) =>
        {
            hold.Stop();
            waiting = false;
            Begin();
        };
        view.AddHandler(InputElement.PointerPressedEvent, OnPressed, RoutingStrategies.Tunnel);
        view.AddHandler(InputElement.PointerMovedEvent, OnMoved, RoutingStrategies.Tunnel);
        view.AddHandler(InputElement.PointerReleasedEvent, OnReleased, RoutingStrategies.Tunnel);
        view.AddHandler(InputElement.PointerCaptureLostEvent, OnLost, RoutingStrategies.Bubble, handledEventsToo: true);
        view.AddHandler(InputElement.PointerMovedEvent, (_, what) => ShowRim(what), RoutingStrategies.Bubble);
        view.DetachedFromVisualTree += (_, _) => End(back: true);
    }

    private void OnPressed(object? sender, PointerPressedEventArgs what)
    {
        if (pointer is not null || what.Source is not Visual source || !ReferenceEquals(TopLevel.GetTopLevel(source), TopLevel.GetTopLevel(view)))
        {
            return;
        }
        var (button, place) = (what.GetCurrentPoint(view).Properties, what.GetPosition(view));
        var alt = what.KeyModifiers.HasFlag(KeyModifiers.Alt);
        var box = BoxAt(source, place);
        if (box is not null && shell.Desk.Now.Focus != box.Front && !button.IsMiddleButtonPressed && source.FindAncestorOfType<PanelTab>(includeSelf: true) is null)
        {
            shell.Arrange(desk => desk.FocusOn(box.Front));
        }
        if (source.FindAncestorOfType<EdgeView>(includeSelf: true) is { } edge && button.IsLeftButtonPressed)
        {
            Take(what, place, (now, _) => edge.MoveTo(now), null);
            Begin();
            what.Handled = true;
            return;
        }
        if (box is null || view.Narrow || view.IsFolded)
        {
            return;
        }
        if (alt && button.IsRightButtonPressed)
        {
            Resize(what, box, place, Nearer(place, view.PlaceOf(box)));
            what.Handled = true;
        }
        else if (alt && button.IsLeftButtonPressed)
        {
            Carry(what, box, box.Front, place);
            what.Handled = true;
        }
        else if (button.IsLeftButtonPressed && box.IsLoose && RimAt(place, view.PlaceOf(box), what.Pointer.Type == PointerType.Touch) is var rim && rim != default)
        {
            Resize(what, box, place, rim);
            what.Handled = true;
        }
        else if (source.FindAncestorOfType<PanelTab>(includeSelf: true) is { } tab)
        {
            if (button.IsMiddleButtonPressed)
            {
                shell.Arrange(desk => desk.Close(tab.Panel));
                what.Handled = true;
            }
            else if (button.IsLeftButtonPressed)
            {
                Carry(what, box, tab.Panel, place);
            }
        }
        else if (button.IsLeftButtonPressed && box.Head.IsVisualAncestorOf(source) && source.FindAncestorOfType<Button>(includeSelf: true) is null)
        {
            if (what.ClickCount == 2)
            {
                shell.Arrange(desk => desk.ToggleFull(box.Front));
                return;
            }
            Carry(what, box, box.Front, place);
        }
    }

    private void OnMoved(object? sender, PointerEventArgs what)
    {
        if (what.Pointer != pointer)
        {
            return;
        }
        last = (what.GetPosition(view), what.KeyModifiers);
        if (!moving)
        {
            if (Point.Distance(last.Place, start) < Still)
            {
                return;
            }
            if (waiting)
            {
                // It scrolls.
                End(back: false);
                return;
            }
            Begin();
        }
        move?.Invoke(last.Place, last.Keys);
        what.Handled = true;
    }

    private void OnReleased(object? sender, PointerReleasedEventArgs what)
    {
        if (what.Pointer != pointer)
        {
            return;
        }
        var (was, done) = (moving, drop);
        End(back: false);
        if (was)
        {
            done?.Invoke();
            what.Handled = true;
        }
    }

    /// <summary>The system took the pointer away, or the control that had it is gone.</summary>
    private void OnLost(object? sender, PointerCaptureLostEventArgs what)
    {
        if (what.Pointer == pointer && moving && ReferenceEquals(what.Source, view))
        {
            End(back: true);
        }
    }

    private void OnKey(object? sender, KeyEventArgs what)
    {
        var down = what.RoutedEvent == InputElement.KeyDownEvent;
        if (down && what.Key == Key.Escape)
        {
            End(back: true);
            what.Handled = true;
        }
        else if (what.Key is Key.LeftShift or Key.RightShift)
        {
            last.Keys = down ? last.Keys | KeyModifiers.Shift : last.Keys & ~KeyModifiers.Shift;
            move?.Invoke(last.Place, last.Keys);
        }
    }

    private void Take(PointerPressedEventArgs what, Point place, Action<Point, KeyModifiers> how, Action? done)
    {
        (pointer, start, move, drop, before) = (what.Pointer, place, how, done, shell.Desk);
        last = (place, what.KeyModifiers);
        moving = false;
    }

    private void Begin()
    {
        if (pointer is null || moving)
        {
            return;
        }
        moving = true;
        pointer.Capture(view);
        window = TopLevel.GetTopLevel(view);
        window?.AddHandler(InputElement.KeyDownEvent, OnKey, RoutingStrategies.Tunnel);
        window?.AddHandler(InputElement.KeyUpEvent, OnKey, RoutingStrategies.Tunnel);
        move?.Invoke(last.Place, last.Keys);
    }

    private void End(bool back)
    {
        hold.Stop();
        waiting = false;
        window?.RemoveHandler(InputElement.KeyDownEvent, OnKey);
        window?.RemoveHandler(InputElement.KeyUpEvent, OnKey);
        window = null;
        var (held, was, old) = (pointer, moving, before);
        (pointer, moving, move, drop) = (null, false, null, null);
        if (was)
        {
            held?.Capture(null);
            view.Mark(null, null, default);
            WorkspaceBar.Mark(view, null);
            if (back && !ReferenceEquals(shell.Desk, old))
            {
                shell.Arrange(_ => old);
            }
        }
    }

    /// <summary>
    /// Takes a panel somewhere. One that lies above the others goes with the pointer, and into the room
    /// of the others with Shift; one of the others the other way round.
    /// </summary>
    private void Carry(PointerPressedEventArgs what, BoxView box, string panel, Point place)
    {
        if (shell.Desk.Now.Full is not null)
        {
            // Nobody sees where it would go.
            return;
        }
        var (area, loose, title) = (view.PlaceOf(box), box.IsLoose, box.Tabs.First(tab => tab.Panel == panel).Title);
        Func<Desk, Desk>? result = null;
        Take(what, place, Move, () =>
        {
            if (result is not null)
            {
                shell.Arrange(result);
            }
        });
        if (what.Pointer.Type == PointerType.Touch)
        {
            waiting = true;
            hold.Start();
        }

        void Move(Point now, KeyModifiers keys)
        {
            var shift = keys.HasFlag(KeyModifiers.Shift);
            var workspace = WorkspaceBar.At(view, now);
            WorkspaceBar.Mark(view, workspace);
            if (workspace is not null)
            {
                result = desk => desk.Send(panel, workspace, shell.Room);
                view.Mark(null, title, now);
                return;
            }
            if (loose != shift)
            {
                var there = loose
                    ? area with { X = area.X + now.X - start.X, Y = area.Y + now.Y - start.Y }
                    : new Area(now.X - 40, now.Y - (Strip / 2), Math.Min(area.Width, view.Bounds.Width / 2), Math.Min(area.Height, view.Bounds.Height / 2));
                there = there.Within(view.Room);
                if (loose)
                {
                    shell.Arrange(desk => desk.Place(panel, there));
                    result = null;
                    view.Mark(null, $"{title} · {Words.Get("Panel.DropFast")}", now);
                    return;
                }
                result = desk => desk.Loosen(panel, there);
                view.Mark(there, title, now);
                return;
            }
            var target = Target(panel, now);
            result = target is null ? null : desk => target.Do(desk, panel);
            view.Mark(target?.Mark, loose ? title : $"{title} · {Words.Get("Panel.DropLoose")}", now);
        }
    }

    /// <summary>How high the tabs are; higher for fingers.</summary>
    private double Strip => view.Boxes.FirstOrDefault()?.Head.Bounds.Height ?? 0;

    private Drop? Target(string panel, Point now)
    {
        if (Drop.At(shell.Desk, panel, view.Room, now.X, now.Y, Strip) is not { } target)
        {
            return null;
        }
        if (target is { Side: PanelSide.Inside, Target: { } other }
            && view.Boxes.FirstOrDefault(box => !box.IsLoose && box.Tabs.Any(tab => tab.Panel == other)) is { } box
            && now.Y < view.PlaceOf(box).Y + Strip)
        {
            var (tab, x) = box.TabAt(now.X, view);
            if (tab == panel)
            {
                return null;
            }
            return target with { Before = tab, Mark = new Area(x - 1, view.PlaceOf(box).Y + 5, 2, Strip - 10) };
        }
        return target;
    }

    /// <summary>Makes a panel above the others larger at the taken sides, or moves the nearest edges.</summary>
    private void Resize(PointerPressedEventArgs what, BoxView box, Point place, (int X, int Y) sides)
    {
        var (area, panel, room, desk) = (view.PlaceOf(box), box.Front, view.Room, shell.Desk);
        Take(what, place, (now, _) =>
        {
            var (x, y) = (now.X - start.X, now.Y - start.Y);
            if (!box.IsLoose)
            {
                shell.Arrange(_ => desk.MoveEdge(panel, false, x, room).MoveEdge(panel, true, y, room));
                return;
            }
            var width = sides.X == 0 ? area.Width : Math.Max(area.Width + (sides.X * x), Desk.LeastWidth);
            var height = sides.Y == 0 ? area.Height : Math.Max(area.Height + (sides.Y * y), Desk.LeastHeight);
            var next = new Area(sides.X < 0 ? area.Right - width : area.X, sides.Y < 0 ? area.Bottom - height : area.Y, width, height);
            shell.Arrange(old => old.Place(panel, next));
        }, null);
        if (sides != default && what.Pointer.Type != PointerType.Touch)
        {
            box.Cursor = CursorOf(sides);
        }
    }

    /// <summary>The box here. Those above the others are round at the corners, but are taken there all the same.</summary>
    private BoxView? BoxAt(Visual source, Point place) =>
        view.Boxes.LastOrDefault(box => box.IsLoose && view.PlaceOf(box).Has(place.X, place.Y))
        ?? source.FindAncestorOfType<BoxView>(includeSelf: true);

    /// <summary>The sides that a panel above the others is taken at here.</summary>
    private static (int X, int Y) RimAt(Point place, Area area, bool finger)
    {
        const double Finger = 28;
        if (finger)
        {
            // The lower corners are enough, and leave the rest to what is in the panel.
            return area.Bottom - place.Y > Finger ? default
                : place.X - area.X < Finger ? (-1, 1)
                : area.Right - place.X < Finger ? (1, 1)
                : default;
        }
        const double Corner = 14;
        var (left, top) = (place.X - area.X, place.Y - area.Y);
        var (right, bottom) = (area.Right - place.X, area.Bottom - place.Y);
        if (Math.Min(Math.Min(left, right), Math.Min(top, bottom)) > BoxView.Rim)
        {
            return default;
        }
        return (left < Corner ? -1 : right < Corner ? 1 : 0, top < Corner ? -1 : bottom < Corner ? 1 : 0);
    }

    private static (int X, int Y) Nearer(Point place, Area area) =>
        (place.X < area.X + (area.Width / 2) ? -1 : 1, place.Y < area.Y + (area.Height / 2) ? -1 : 1);

    private static Cursor? CursorOf((int X, int Y) sides) => sides switch
    {
        (0, 0) => null,
        (0, _) => Cursors.Of(StandardCursorType.SizeNorthSouth),
        (_, 0) => Cursors.Of(StandardCursorType.SizeWestEast),
        (-1, -1) or (1, 1) => Cursors.Of(StandardCursorType.TopLeftCorner),
        _ => Cursors.Of(StandardCursorType.TopRightCorner),
    };

    private void ShowRim(PointerEventArgs what)
    {
        if (pointer is null && what.Source is Visual source && BoxAt(source, what.GetPosition(view)) is { IsLoose: true } box)
        {
            box.Cursor = CursorOf(RimAt(what.GetPosition(view), view.PlaceOf(box), false));
        }
    }
}
