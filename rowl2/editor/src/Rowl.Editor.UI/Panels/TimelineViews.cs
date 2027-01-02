// SPDX-License-Identifier: FSL-1.1-MIT
using System.Globalization;
using Avalonia;
using Avalonia.Automation;
using Avalonia.Controls;
using Avalonia.Input;
using Avalonia.Media;
using Rowl.Editor.Core;
using Rowl.Editor.Core.Motion;
using Rowl.Editor.Core.ViewModels;

namespace Rowl.Editor.UI.Panels;

/// <summary>Which part of the time is seen, the same for all rows of a timeline.</summary>
internal sealed class TimeScale
{
    /// <summary>So much stays free on both sides, so that a key at the edge can be taken hold of.</summary>
    public const double Edge = 12;

    private const double Closest = 2000;
    private bool fits = true;
    private double length = 1;
    private double width = 100;

    /// <summary>The time at the left edge.</summary>
    public double Start { get; private set; }

    /// <summary>Pixels for a second.</summary>
    public double Large { get; private set; } = 100;

    public event Action? Changed;

    public double X(double time) => Edge + ((time - Start) * Large);

    public double Time(double x) => Math.Max(Start + ((x - Edge) / Large), 0);

    /// <summary>Times are rounded to this, so that authors get those they would write.</summary>
    public double Step => Large >= 400 ? 0.01 : Large >= 60 ? 0.05 : 0.1;

    private double Whole => Math.Max(width - (2 * Edge), 10) / (length * 1.04);

    public void Set(double newLength, double newWidth)
    {
        if (newLength != length || newWidth != width)
        {
            (length, width) = (newLength, newWidth);
            Settle();
        }
    }

    public void Fit()
    {
        fits = true;
        Settle();
    }

    /// <param name="at">What is there stays there.</param>
    public void Zoom(double by, double? at = null)
    {
        var x = at ?? width / 2;
        var time = Start + ((x - Edge) / Large);
        Large = Math.Clamp(Large * by, Whole, Math.Max(Whole, Closest));
        fits = Large <= Whole * 1.0001;
        Start = time - ((x - Edge) / Large);
        Settle();
    }

    public void Pan(double pixels)
    {
        Start += pixels / Large;
        Settle();
    }

    /// <summary>Follows the playhead when it leaves the part that is seen.</summary>
    public void Follow(double time)
    {
        if (!fits && (X(time) > width - Edge || time < Start))
        {
            Start = time;
            Settle();
        }
    }

    private void Settle()
    {
        Large = fits ? Whole : Math.Max(Large, Whole);
        Start = Math.Clamp(Start, 0, Math.Max((length * 1.04) - (Math.Max(width - (2 * Edge), 10) / Large), 0));
        Changed?.Invoke();
    }
}

/// <summary>What the parts of the timeline draw with.</summary>
internal abstract class TimeControl : Control
{
    protected TimeControl(TimeScale scale)
    {
        Scale = scale;
        // Time goes to the right, wherever the editor is read from.
        (FlowDirection, ClipToBounds) = (FlowDirection.LeftToRight, true);
        ActualThemeVariantChanged += (_, _) => InvalidateVisual();
    }

    protected TimeScale Scale { get; }

    protected IBrush Brush(string name) => this.TryFindResource($"Rowl.{name}", ActualThemeVariant, out var found) && found is IBrush brush ? brush : Brushes.Gray;

    protected override void OnAttachedToVisualTree(VisualTreeAttachmentEventArgs e)
    {
        base.OnAttachedToVisualTree(e);
        Scale.Changed += InvalidateVisual;
    }

    protected override void OnDetachedFromVisualTree(VisualTreeAttachmentEventArgs e)
    {
        base.OnDetachedFromVisualTree(e);
        Scale.Changed -= InvalidateVisual;
    }

    protected override void OnGotFocus(FocusChangedEventArgs e)
    {
        base.OnGotFocus(e);
        InvalidateVisual();
    }

    protected override void OnLostFocus(FocusChangedEventArgs e)
    {
        base.OnLostFocus(e);
        InvalidateVisual();
    }

    protected override void OnPointerWheelChanged(PointerWheelEventArgs e)
    {
        base.OnPointerWheelChanged(e);
        if (e.KeyModifiers.HasFlag(KeyModifiers.Control))
        {
            e.Handled = true;
            Scale.Zoom(Math.Pow(1.25, e.Delta.Y), e.GetPosition(this).X);
        }
        else if (e.KeyModifiers.HasFlag(KeyModifiers.Shift) || Math.Abs(e.Delta.X) > Math.Abs(e.Delta.Y))
        {
            e.Handled = true;
            Scale.Pan(-(e.Delta.X != 0 ? e.Delta.X : e.Delta.Y) * 60);
        }
    }

    public static string Seconds(double time) => time.ToString("0.00", CultureInfo.CurrentCulture);
}

/// <summary>The seconds above the rows; whoever drags there moves the playhead.</summary>
internal sealed class RulerView : TimeControl
{
    private readonly MotionViewModel model;
    private bool isHeld;

    public RulerView(MotionViewModel model, TimeScale scale)
        : base(scale)
    {
        this.model = model;
        (Focusable, Height, Cursor) = (true, 28, new Cursor(StandardCursorType.Hand));
        AutomationProperties.SetName(this, Words.Get("Motion.Position"));
        DoubleTapped += (_, _) => scale.Fit();
    }

    public override void Render(DrawingContext context)
    {
        var (width, height) = (Bounds.Width, Bounds.Height);
        context.FillRectangle(Brush("Canvas"), new Rect(0, 0, width, height));
        // The closest marks that still leave room for a number.
        double[] steps = [0.05, 0.1, 0.25, 0.5, 1, 2, 5, 10, 30, 60, 300, 600];
        var step = steps.FirstOrDefault(one => one * Scale.Large >= 52, 3600);
        var (line, text) = (new Pen(Brush("Line")), Brush("TextQuiet"));
        for (var at = (long)(Scale.Start / step); Scale.X(at * step) <= width; at++)
        {
            var x = Math.Round(Scale.X(at * step)) + 0.5;
            context.DrawLine(line, new Point(x, height - 6), new Point(x, height));
            var half = Math.Round(Scale.X((at + 0.5) * step)) + 0.5;
            context.DrawLine(line, new Point(half, height - 3), new Point(half, height));
            var number = new FormattedText((at * step).ToString("0.##", CultureInfo.CurrentCulture), CultureInfo.CurrentCulture, FlowDirection.LeftToRight, Typeface.Default, 11, text);
            context.DrawText(number, new Point(x - (number.Width / 2), 4));
        }
        if (IsFocused)
        {
            context.DrawRectangle(new Pen(Brush("Accent")), new Rect(0.5, 0.5, width - 1, height - 1));
        }
    }

    protected override void OnPointerPressed(PointerPressedEventArgs e)
    {
        base.OnPointerPressed(e);
        if (e.Properties.IsLeftButtonPressed)
        {
            Focus();
            e.Pointer.Capture(this);
            isHeld = true;
            model.Pause();
            model.GoTo(Scale.Time(e.GetPosition(this).X));
        }
    }

    protected override void OnPointerMoved(PointerEventArgs e)
    {
        base.OnPointerMoved(e);
        if (isHeld)
        {
            model.GoTo(Scale.Time(e.GetPosition(this).X));
        }
    }

    protected override void OnPointerCaptureLost(PointerCaptureLostEventArgs e)
    {
        base.OnPointerCaptureLost(e);
        isHeld = false;
    }

    protected override void OnKeyDown(KeyEventArgs e)
    {
        base.OnKeyDown(e);
        double? there = e.KeyModifiers != KeyModifiers.None ? null : e.Key switch
        {
            Key.Left => model.Time - Scale.Step,
            Key.Right => model.Time + Scale.Step,
            Key.Home => 0,
            Key.End => model.Length,
            _ => null,
        };
        if (there is { } time)
        {
            e.Handled = true;
            model.GoTo(time);
        }
    }
}

/// <summary>The line at the moment that is seen, over all rows.</summary>
internal sealed class PlayheadView : TimeControl
{
    private readonly MotionViewModel model;

    public PlayheadView(MotionViewModel model, TimeScale scale)
        : base(scale)
    {
        this.model = model;
        IsHitTestVisible = false;
        AutomationProperties.SetAccessibilityView(this, AccessibilityView.Raw);
    }

    public override void Render(DrawingContext context)
    {
        var x = Scale.X(model.Time);
        if (x < 0 || x > Bounds.Width)
        {
            return;
        }
        var accent = Brush("Accent");
        context.DrawLine(new Pen(accent, 1.5), new Point(x, 0), new Point(x, Bounds.Height));
        var head = new StreamGeometry();
        using (var draw = head.Open())
        {
            draw.BeginFigure(new Point(x - 6, 0), true);
            draw.LineTo(new Point(x + 6, 0));
            draw.LineTo(new Point(x, 9));
            draw.EndFigure(true);
        }
        context.DrawGeometry(accent, null, head);
    }
}

/// <summary>One row: the keys of a track on the curve of its values, or a bar that is as long as something takes.</summary>
internal sealed class LaneView : TimeControl
{
    private const double Diamond = 5.5;
    private const double Near = 9;
    private const double Nearby = 16;

    /// <summary>A click is no drag until it has gone so far.</summary>
    private const double Still = 3;

    private readonly MotionViewModel model;
    private MotionGroup group;
    private Lane lane;
    private bool isSelected;
    private int? key;
    private Press? press;

    /// <param name="Away">How far from the middle of the key it was taken.</param>
    private sealed record Press(Point From, double Away, double Value, double PerPixel)
    {
        public bool IsMoving { get; set; }
    }

    public LaneView(MotionViewModel model, TimeScale scale, MotionGroup group, Lane lane)
        : base(scale)
    {
        (this.model, this.group, this.lane) = (model, group, lane);
        (Focusable, Height) = (true, 40);
        DoubleTapped += (_, tapped) =>
        {
            if (this.lane.IsTrack && KeyAt(tapped.GetPosition(this), Near) is null)
            {
                model.AddKeyAt(this.lane.Id, Snapped(Scale.Time(tapped.GetPosition(this).X)));
            }
        };
        ContextRequested += (_, asked) =>
        {
            asked.Handled = true;
            var isPointed = asked.TryGetPosition(this, out var place);
            var at = isPointed ? place : new Point(Scale.X(model.Time), Bounds.Height / 2);
            if (KeyAt(at, Near) is { } there)
            {
                model.Select(this.lane.Id, there.At);
            }
            else if (model.Lane != this.lane.Id || isPointed)
            {
                model.Select(this.lane.Id);
            }
            OfferMenu.Show(this, Offers(at), model.KeysOf, at);
        };
    }

    public string Id => lane.Id;

    /// <summary>Where a time is on the row.</summary>
    public double At(double time) => Scale.X(time);

    public void Show(MotionGroup newGroup, Lane newLane)
    {
        (group, lane, isSelected, key) = (newGroup, newLane, model.Lane == newLane.Id, model.Lane == newLane.Id ? model.Key : null);
        AutomationProperties.SetName(this, $"{MotionViewModel.NameOf(group)}: {MotionViewModel.NameOf(lane)}");
        var chosen = lane.Keys.FirstOrDefault(one => one.At == key);
        AutomationProperties.SetItemStatus(this, !lane.IsTrack ? Words.Get("Motion.Length", Seconds(lane.Length))
            : chosen is null ? Words.Get("Motion.Keys", lane.Keys.Count) : Words.Get("Motion.Key", Seconds(group.Seen(lane, chosen.Time)), chosen.Value.ToString("0.###", CultureInfo.CurrentCulture)));
        InvalidateVisual();
    }

    private List<Offer> Offers(Point at)
    {
        var all = new List<Offer>();
        if (lane.IsTrack)
        {
            var time = Snapped(Scale.Time(at.X));
            all.Add(new Offer("Plus", Words.Get("Motion.AddKey"), "", () => model.AddKeyAt(lane.Id, time)));
        }
        if (model.Key is not null)
        {
            all.Add(new Offer("Trash", Words.Get("Motion.RemoveKey"), "remove", model.Remove, IsDanger: true));
        }
        all.Add(new Offer("Trash", Words.Get("Motion.RemoveTrack"), model.Key is null ? "remove" : "", () =>
        {
            model.Select(lane.Id);
            model.Remove();
        }, IsDanger: model.Key is null));
        return all;
    }

    // --- How it looks ---

    /// <summary>The lowest and the highest value that is seen.</summary>
    private (double Low, double High) Range()
    {
        if (lane.Keys.Count == 0)
        {
            return (0, 0);
        }
        var (low, high) = (lane.Keys.Min(one => one.Value), lane.Keys.Max(one => one.Value));
        return (low, high);
    }

    private double Y(double value, (double Low, double High) range)
    {
        const double Margin = 10;
        var part = range.High > range.Low ? (value - range.Low) / (range.High - range.Low) : 0.5;
        // On the screen a larger place across is further down; everything else grows to the top.
        part = lane.Channel == "y" ? part : 1 - part;
        return Margin + (part * (Bounds.Height - (2 * Margin)));
    }

    public override void Render(DrawingContext context)
    {
        var (width, height) = (Bounds.Width, Bounds.Height);
        context.FillRectangle(Brush(isSelected ? "Raised" : "Canvas"), new Rect(0, 0, width, height));
        context.DrawLine(new Pen(Brush("LineThin")), new Point(0, height - 0.5), new Point(width, height - 0.5));
        if (lane.IsTrack)
        {
            RenderTrack(context, width);
        }
        else
        {
            RenderBar(context, height);
        }
        if (IsFocused)
        {
            context.DrawRectangle(new Pen(Brush("Accent")), new Rect(0.5, 0.5, width - 1, height - 1));
        }
    }

    private void RenderTrack(DrawingContext context, double width)
    {
        var range = Range();
        var (own, beyond) = (new StreamGeometry(), new StreamGeometry());
        if (lane.Keys.Count > 0)
        {
            using var one = own.Open();
            using var other = beyond.Open();
            var (oneIs, otherIs) = (false, false);
            Point? last = null;
            for (var x = 0.0; x <= width; x += 2)
            {
                var seen = Scale.Start + ((x - TimeScale.Edge) / Scale.Large);
                var (value, isOwn) = group.ValueSeen(lane, seen);
                var at = new Point(x, Math.Clamp(Y(value, range), 2, Bounds.Height - 2));
                var (line, isOpen) = isOwn ? (one, oneIs) : (other, otherIs);
                if (!isOpen)
                {
                    line.BeginFigure(last ?? at, false);
                }
                line.LineTo(at);
                (oneIs, otherIs, last) = (isOwn, !isOwn, at);
            }
        }
        context.DrawGeometry(null, new Pen(Brush("TextFaint"), 1, DashStyle.Dash), beyond);
        context.DrawGeometry(null, new Pen(Brush("TextQuiet"), 1.5), own);
        foreach (var one in lane.Keys)
        {
            var isChosen = one.At == key;
            var (x, y, size) = (Scale.X(group.Seen(lane, one.Time)), Y(one.Value, range), isChosen ? Diamond + 1.5 : Diamond);
            var shape = new StreamGeometry();
            using (var draw = shape.Open())
            {
                draw.BeginFigure(new Point(x, y - size), true);
                draw.LineTo(new Point(x + size, y));
                draw.LineTo(new Point(x, y + size));
                draw.LineTo(new Point(x - size, y));
                draw.EndFigure(true);
            }
            context.DrawGeometry(Brush(isChosen ? "Text" : "Accent"), new Pen(Brush(isChosen ? "Accent" : "Canvas"), 1.5), shape);
        }
    }

    private void RenderBar(DrawingContext context, double height)
    {
        var (from, to) = (Scale.X(0), Scale.X(lane.Length));
        var bar = new Rect(from, 7, Math.Max(to - from, 3), height - 14);
        context.DrawRectangle(Brush("AccentSoft"), new Pen(Brush(isSelected ? "Accent" : "Line")), bar, 5, 5);
        if (lane.Easing.Length > 0 && bar.Width > 12)
        {
            var curve = new StreamGeometry();
            using (var draw = curve.Open())
            {
                var (first, last) = (Math.Max(-bar.X, 0), Math.Min(bar.Width, Bounds.Width - bar.X));
                for (var x = first; x <= last; x += 2)
                {
                    var at = new Point(bar.X + x, Math.Clamp(bar.Bottom - 4 - (Curves.At(lane.Easing, x / bar.Width) * (bar.Height - 8)), bar.Y, bar.Bottom));
                    if (x == first)
                    {
                        draw.BeginFigure(at, false);
                    }
                    draw.LineTo(at);
                }
            }
            context.DrawGeometry(null, new Pen(Brush("TextQuiet"), 1.5), curve);
        }
        // Here it can be taken hold of.
        context.DrawRectangle(Brush("Accent"), null, new Rect(bar.Right - 4, bar.Y + 5, 3, Math.Max(bar.Height - 10, 1)), 1.5, 1.5);
    }

    // --- What somebody does with it ---

    private MotionKey? KeyAt(Point at, double near) => lane.Keys
        .Select(one => (Key: one, Far: Math.Abs(Scale.X(group.Seen(lane, one.Time)) - at.X)))
        .Where(one => one.Far <= near).OrderBy(one => one.Far).ThenBy(one => one.Key.At == key ? 0 : 1).Select(one => one.Key).FirstOrDefault();

    /// <summary>What is near counts: the playhead, other keys, and otherwise a round number.</summary>
    private double Snapped(double time, bool isFree = false)
    {
        if (isFree)
        {
            return time;
        }
        var others = model.Groups.SelectMany(one => one.Lanes.Where(row => row.Id != lane.Id)
            .SelectMany(row => row.IsTrack ? row.Keys.Select(known => one.Seen(row, known.Time)) : [one.End(row)])).Append(0);
        if (press is null || !lane.IsTrack)
        {
            // It goes with a key that is dragged.
            others = others.Append(model.Time);
        }
        var near = others.OrderBy(one => Math.Abs(one - time)).First();
        return Math.Abs(near - time) * Scale.Large <= 6 ? near : Math.Round(Math.Round(time / Scale.Step) * Scale.Step, 3);
    }

    protected override void OnPointerPressed(PointerPressedEventArgs e)
    {
        base.OnPointerPressed(e);
        if (!e.Properties.IsLeftButtonPressed)
        {
            return;
        }
        Focus();
        e.Handled = true;
        var at = e.GetPosition(this);
        var near = e.Pointer.Type == PointerType.Mouse ? Near : Nearby;
        model.Pause();
        if (KeyAt(at, near) is { } there)
        {
            var seen = group.Seen(lane, there.Time);
            var range = Range();
            // The whole height is the range that is there; one that is always the same moves by its size.
            var tall = range.High > range.Low ? range.High - range.Low : Rough;
            // It is held before it is selected, or the rows would be made anew under the pointer.
            press = new Press(at, at.X - Scale.X(seen), there.Value, tall / Math.Max(Bounds.Height - 20, 1) * (lane.Channel == "y" ? 1 : -1));
            model.Select(lane.Id, there.At);
            model.GoTo(seen);
            e.Pointer.Capture(this);
        }
        else if (!lane.IsTrack && Math.Abs(at.X - Scale.X(lane.Length)) <= near)
        {
            // It is held before it is selected, or the rows would be made anew under the pointer.
            press = new Press(at, at.X - Scale.X(lane.Length), 0, 0);
            model.Select(lane.Id);
            e.Pointer.Capture(this);
        }
        else
        {
            model.Select(lane.Id);
            model.GoTo(Snapped(Scale.Time(at.X)));
        }
    }

    /// <summary>Somebody holds a key or an end of it.</summary>
    public bool IsPressed => press is not null;

    public event Action? Released;

    private double Rough => lane.Channel is "scale" or "opacity" ? 1 : 100;

    protected override void OnPointerMoved(PointerEventArgs e)
    {
        base.OnPointerMoved(e);
        var at = e.GetPosition(this);
        if (press is not { } held)
        {
            Cursor = !lane.IsTrack && Math.Abs(at.X - Scale.X(lane.Length)) <= Near ? new Cursor(StandardCursorType.SizeWestEast)
                : KeyAt(at, Near) is not null ? new Cursor(StandardCursorType.Hand) : Cursor.Default;
            return;
        }
        var way = at - held.From;
        if (!held.IsMoving && Math.Abs(way.X) < Still && Math.Abs(way.Y) < Still)
        {
            return;
        }
        held.IsMoving = true;
        var isFree = e.KeyModifiers.HasFlag(KeyModifiers.Alt);
        if (!lane.IsTrack)
        {
            model.Stretch(Snapped(Scale.Time(at.X - held.Away), isFree));
        }
        else if (e.KeyModifiers.HasFlag(KeyModifiers.Shift))
        {
            // Up and down is its value, and the time stays.
            model.Move(Scale.Time(held.From.X - held.Away), Math.Round(held.Value + (way.Y * held.PerPixel), Rough > 1 ? 0 : 2));
        }
        else
        {
            var time = Snapped(Scale.Time(at.X - held.Away), isFree);
            model.Move(time);
            model.GoTo(time);
        }
    }

    protected override void OnPointerReleased(PointerReleasedEventArgs e)
    {
        base.OnPointerReleased(e);
        if (e.InitialPressMouseButton == MouseButton.Left)
        {
            End(keep: true);
        }
    }

    protected override void OnPointerCaptureLost(PointerCaptureLostEventArgs e)
    {
        base.OnPointerCaptureLost(e);
        End(keep: false);
    }

    private void End(bool keep)
    {
        var was = press;
        press = null;
        if (was is { IsMoving: true })
        {
            model.Leave(keep);
        }
        if (was is not null)
        {
            Released?.Invoke();
        }
    }

    protected override void OnKeyDown(KeyEventArgs e)
    {
        base.OnKeyDown(e);
        var by = e.Key switch { Key.Left => -1, Key.Right => 1, _ => 0 };
        var up = e.Key switch { Key.Down => -1, Key.Up => 1, _ => 0 };
        var chosen = lane.Keys.FirstOrDefault(one => one.At == key);
        switch (e.KeyModifiers)
        {
            case KeyModifiers.None when e.Key == Key.Escape && press is not null:
                End(keep: false);
                break;
            case KeyModifiers.None when e.Key == Key.Enter && lane.IsTrack:
                model.AddKey(lane.Id);
                break;
            case KeyModifiers.None when e.Key is Key.Delete or Key.Back:
                if (model.Lane != lane.Id)
                {
                    model.Select(lane.Id);
                }
                model.Remove();
                break;
            case KeyModifiers.None when by != 0 && lane.IsTrack && lane.Keys.Count > 0:
                var keys = lane.Keys.ToList();
                var now = chosen is null ? by > 0 ? -1 : keys.Count : keys.IndexOf(chosen);
                var next = keys[Math.Clamp(now + by, 0, keys.Count - 1)];
                model.Pause();
                model.Select(lane.Id, next.At);
                model.GoTo(group.Seen(lane, next.Time));
                break;
            case KeyModifiers.Control when by != 0 && chosen is not null:
                var time = Math.Max(group.Seen(lane, chosen.Time) + (by * Scale.Step), 0);
                model.Move(time);
                model.Leave(keep: true);
                model.GoTo(time);
                break;
            case KeyModifiers.Control when by != 0 && !lane.IsTrack:
                model.Select(lane.Id);
                model.Stretch(lane.Length + (by * Scale.Step));
                model.Leave(keep: true);
                break;
            case KeyModifiers.Control when up != 0 && chosen is not null:
                model.Move(group.Seen(lane, chosen.Time), chosen.Value + (up * Rough / 100 * (Rough > 1 ? 1 : 5)));
                model.Leave(keep: true);
                break;
            default:
                return;
        }
        e.Handled = true;
    }
}

/// <summary>How fast it is when: the way from 0 to 1. The two handles of an own curve can be dragged.</summary>
internal sealed class CurveView : Control
{
    private const double Low = -0.35;
    private const double High = 1.35;
    private readonly MotionViewModel model;
    private int held;
    private string curve = "linear";

    public CurveView(MotionViewModel model)
    {
        this.model = model;
        (Height, ClipToBounds, FlowDirection) = (130, true, FlowDirection.LeftToRight);
        // Whoever does not see it writes the same into the field above.
        AutomationProperties.SetAccessibilityView(this, AccessibilityView.Raw);
        ToolTip.SetTip(this, Words.Get("Motion.Curve"));
        ActualThemeVariantChanged += (_, _) => InvalidateVisual();
    }

    public void Show(string? now)
    {
        IsVisible = now is not null;
        if (now is not null && now != curve)
        {
            curve = now;
            InvalidateVisual();
        }
    }

    private Rect Room => new Rect(Bounds.Size).Deflate(new Thickness(10, 0));

    private Point Place(double x, double y) => new(Room.X + (x * Room.Width), (High - y) / (High - Low) * Room.Height);

    public override void Render(DrawingContext context)
    {
        IBrush Brush(string name) => this.TryFindResource($"Rowl.{name}", ActualThemeVariant, out var found) && found is IBrush brush ? brush : Brushes.Gray;
        context.DrawRectangle(Brush("Canvas"), new Pen(Brush("LineThin")), new Rect(Bounds.Size).Deflate(0.5), 6, 6);
        var thin = new Pen(Brush("Line"), 1, DashStyle.Dash);
        context.DrawLine(thin, Place(0, 0), Place(1, 0));
        context.DrawLine(thin, Place(0, 1), Place(1, 1));
        var line = new StreamGeometry();
        using (var draw = line.Open())
        {
            draw.BeginFigure(Place(0, 0), false);
            for (var at = 1; at <= 80; at++)
            {
                draw.LineTo(Place(at / 80.0, Curves.At(curve, at / 80.0)));
            }
        }
        context.DrawGeometry(null, new Pen(Brush("Accent"), 2), line);
        if (Curves.Bezier(curve) is var (x1, y1, x2, y2))
        {
            foreach (var (from, to) in new[] { (Place(0, 0), Place(x1, y1)), (Place(1, 1), Place(x2, y2)) })
            {
                context.DrawLine(new Pen(Brush("TextQuiet")), from, to);
                context.DrawEllipse(Brush("Text"), new Pen(Brush("Accent"), 1.5), to, 5, 5);
            }
        }
    }

    protected override void OnPointerPressed(PointerPressedEventArgs e)
    {
        base.OnPointerPressed(e);
        if (Curves.Bezier(curve) is var (x1, y1, x2, y2) && e.Properties.IsLeftButtonPressed)
        {
            var at = e.GetPosition(this);
            double Far(double x, double y) => Point.Distance(at, Place(x, y));
            e.Handled = true;
            held = Far(x1, y1) <= Far(x2, y2) ? 1 : 2;
            e.Pointer.Capture(this);
            Bend(at);
        }
    }

    protected override void OnPointerMoved(PointerEventArgs e)
    {
        base.OnPointerMoved(e);
        if (held != 0)
        {
            Bend(e.GetPosition(this));
        }
    }

    protected override void OnPointerReleased(PointerReleasedEventArgs e)
    {
        base.OnPointerReleased(e);
        if (e.InitialPressMouseButton == MouseButton.Left)
        {
            End(keep: true);
        }
    }

    protected override void OnPointerCaptureLost(PointerCaptureLostEventArgs e)
    {
        base.OnPointerCaptureLost(e);
        End(keep: false);
    }

    private void End(bool keep)
    {
        if (held != 0)
        {
            held = 0;
            model.Leave(keep);
        }
    }

    private void Bend(Point at)
    {
        if (Curves.Bezier(curve) is not var (x1, y1, x2, y2) || Room is not { Width: > 0, Height: > 0 } room)
        {
            return;
        }
        var (x, y) = ((at.X - room.X) / room.Width, Math.Clamp(High - (at.Y / room.Height * (High - Low)), Low, High));
        model.Bend(held == 1 ? Curves.Bezier(x, y, x2, y2) : Curves.Bezier(x1, y1, x, y));
    }
}
