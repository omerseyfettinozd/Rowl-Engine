// SPDX-License-Identifier: FSL-1.1-MIT
using System.Globalization;
using Avalonia;
using Avalonia.Automation;
using Avalonia.Controls;
using Avalonia.Controls.Documents;
using Avalonia.Input;
using Avalonia.Media;
using Avalonia.Threading;
using Rowl.Editor.Core;
using Rowl.Editor.Core.Stage;
using Rowl.Editor.Core.ViewModels;

namespace Rowl.Editor.UI.Panels;

/// <summary>
/// What lies over the picture of a scene: the frame around the selected object and where it can be taken
/// hold of. All that somebody does in the picture comes here first.
/// </summary>
public sealed class SceneStage : Control
{
    /// <summary>How far above an object it is turned.</summary>
    private const double Above = 26;

    private readonly SceneViewModel model;
    private readonly ISceneView view;
    private readonly Dictionary<IPointer, Point> touches = [];
    private readonly DispatcherTimer hold = new() { Interval = TimeSpan.FromMilliseconds(500) };
    private Press? press;
    private (Point Middle, double Apart, double Angle)? pinch;

    /// <summary>What was seen when two fingers came that make the picture larger, and not an object.</summary>
    private (Rect Picture, double Zoom)? looked;
    private Point? box;
    private string? hovered;

    /// <summary>A button or a finger is down.</summary>
    /// <param name="Grip">Null if nothing can be moved from there.</param>
    /// <param name="Instead">What is selected if nothing is moved.</param>
    private sealed record Press(IPointer Pointer, Point From, Grip? Grip, string? Instead)
    {
        public bool IsMoving { get; set; }

        /// <summary>The picture goes with the mouse or the finger, or a box is drawn around what is to be selected.</summary>
        public Pull Pull { get; init; }

        /// <summary>What is selected as well, or not any more, if nothing is moved.</summary>
        public string? More { get; init; }

        /// <summary>Nothing is selected if there is nothing instead.</summary>
        public bool Selects { get; init; }

        /// <summary>What was selected stays so.</summary>
        public bool Adds { get; init; }

        /// <summary>Where the pointer was the last time, for what follows it step by step.</summary>
        public Point Last { get; set; } = From;
    }

    private enum Pull
    {
        Nothing,
        Look,
        Box,
    }

    public SceneStage(SceneViewModel model, ISceneView view)
    {
        (this.model, this.view) = (model, view);
        (Focusable, ClipToBounds, FlowDirection) = (true, true, FlowDirection.LeftToRight);
        AutomationProperties.SetControlTypeOverride(this, Avalonia.Automation.Peers.AutomationControlType.Custom);
        hold.Tick += (_, _) =>
        {
            hold.Stop();
            if (press is { IsMoving: false } waiting)
            {
                press = null;
                // The menu hears when the finger goes away, and this does not.
                touches.Clear();
                OpenMenu(waiting.From);
            }
        };
        ActualThemeVariantChanged += (_, _) => InvalidateVisual();
        ResourcesChanged += (_, _) => InvalidateVisual();
        GotFocus += (_, _) => InvalidateVisual();
        LostFocus += (_, _) => InvalidateVisual();
    }

    public event Action<IReadOnlyList<Offer>, Point>? Offered;

    /// <summary>Where the picture is on this control.</summary>
    public Rect Picture => view.Picture.Translate(view.Control.Bounds.Position - Bounds.Position);

    private double Scale => Picture.Width / model.Game.Width;

    /// <summary>How large it is seen; with 100 every pixel of the game is one of the screen.</summary>
    internal double Percent => Scale * 100;

    private Box Now => new(Picture.X, Picture.Y, Picture.Right, Picture.Bottom);

    /// <summary>Makes the picture larger or smaller around a place, or around what is selected if it is seen.</summary>
    internal void ZoomBy(double factor, Point? around = null)
    {
        var room = new Rect(Bounds.Size);
        var at = around ?? (Frame() is { } frame && room.Contains(frame.Center) ? frame.Center : room.Center);
        view.Lens.ZoomTo(view.Lens.Zoom * factor, Now, new(at.X, at.Y), Bounds.Width, Bounds.Height);
    }

    /// <summary>Whoever goes to an object with the keys sees it.</summary>
    private void Reveal()
    {
        var room = new Rect(Bounds.Size);
        if (Frame() is { } frame && !view.Lens.IsWhole && !room.Contains(frame.Center))
        {
            var way = room.Center - frame.Center;
            view.Lens.Move(new(way.X, way.Y), Now);
        }
    }

    private Point OnScreen(Spot at) => new((at.X * Scale) + Picture.X, (at.Y * Scale) + Picture.Y);

    internal Spot InGame(Point at) => Picture.Width > 0 ? new((at.X - Picture.X) / Scale, (at.Y - Picture.Y) / Scale) : default;

    /// <summary>Something else is to be seen.</summary>
    internal void Update()
    {
        var name = model.Title ?? Words.Get("Panel.Scene");
        if (model.Moment is >= 0 and var at)
        {
            name += $", {Words.Get("Scene.Line", at + 1, model.Moments.Count)}: {model.InWords(model.Moments[at])}";
        }
        if (model.Chosen is { Count: > 1 } several)
        {
            name += $", {Words.Get("Scene.Many", several.Count)}: {string.Join(", ", several.Select(one => model.NameOf(one.Id)))}";
        }
        else if (model.Selected is { } thing)
        {
            name += $", {Words.Get("Scene.Selected", model.NameOf(thing.Id))}";
        }
        AutomationProperties.SetName(this, name);
        InvalidateVisual();
    }

    /// <summary>The frame around the selected objects on the screen.</summary>
    internal Rect? Frame()
    {
        if (model.Chosen is not { Count: > 0 } chosen || Picture.Width <= 0)
        {
            return null;
        }
        var around = Box.Around(chosen);
        return new Rect(OnScreen(new(around.Left, around.Top)), OnScreen(new(around.Right, around.Bottom)));
    }

    /// <summary>Where a grip of the selected object is.</summary>
    internal Point PlaceOf(Thing thing, Grip grip) => PlaceOf(thing.Corners, grip);

    /// <param name="box">The corners of what is taken hold of, in the picture of the game.</param>
    internal Point PlaceOf(IReadOnlyList<Spot> box, Grip grip)
    {
        Point[] corners = [.. box.Select(OnScreen)];
        var middle = (corners[0] + corners[2]) / 2;
        var (across, down) = ((corners[1] - corners[0]) / 2, (corners[3] - corners[0]) / 2);
        if (grip.Kind != GripKind.Turn)
        {
            return middle + (across * grip.X) + (down * grip.Y);
        }
        var length = Math.Sqrt((down.X * down.X) + (down.Y * down.Y));
        var up = length > 0 ? down / length : new Point(0, 1);
        var place = middle - down - (up * Above);
        // Above the top of the panel nobody could reach it, so it goes inside of the object.
        return new Rect(Bounds.Size).Deflate(6).Contains(place) ? place : middle - down + (up * Above);
    }

    public override void Render(DrawingContext context)
    {
        IBrush Brush(string name) => this.TryFindResource($"Rowl.{name}", ActualThemeVariant, out var found) && found is IBrush brush ? brush : Brushes.Gray;
        // Everything here can be pressed.
        context.FillRectangle(Brushes.Transparent, new Rect(Bounds.Size));
        if (Picture.Width <= 0)
        {
            return;
        }
        var accent = Brush("Accent");
        // The frame around the picture, if it does not fill the room; then around the room.
        if (IsKeyboardFocusWithin && model.Selected is null)
        {
            context.DrawRectangle(new Pen(accent), Picture.Inflate(2).Intersect(new Rect(Bounds.Size).Deflate(1)));
        }
        foreach (var spot in model.Spots)
        {
            Outline(context, spot, new Pen(accent, 1, DashStyle.Dash));
            NameSpot(context, spot, accent, Brush("Canvas"));
        }
        if (hovered is { } id && press is null && !model.Selection.Contains(id) && model.Things.LastOrDefault(one => one.Id == id) is { } under)
        {
            Outline(context, under, new Pen(accent, 1));
        }
        foreach (var guide in model.Guides)
        {
            var at = OnScreen(new(guide.At, guide.At));
            context.DrawLine(
                new Pen(Brush("Rose")),
                guide.IsUpright ? new(at.X, Picture.Top) : new(Picture.Left, at.Y),
                guide.IsUpright ? new(at.X, Picture.Bottom) : new(Picture.Right, at.Y));
        }
        if (box is { } to && press is { } from)
        {
            var area = new Rect(from.From, to).Normalize();
            using (context.PushOpacity(0.15))
            {
                context.FillRectangle(accent, area);
            }
            context.DrawRectangle(new Pen(accent), area);
        }
        var chosen = model.Chosen;
        if (chosen.Count == 0 || model.Corners is not { } corners)
        {
            return;
        }
        foreach (var thing in chosen)
        {
            Outline(context, thing, new Pen(accent, 1.5, thing.IsVisible ? null : DashStyle.Dash));
        }
        if (chosen.Count > 1)
        {
            Outline(context, corners, new Pen(accent));
        }
        if (model.IsHeld)
        {
            return;
        }
        var (fill, edge) = (Brush("Canvas"), new Pen(accent, 1.5));
        foreach (var grip in model.Grips)
        {
            var at = PlaceOf(corners, grip);
            if (grip.Kind == GripKind.Turn)
            {
                context.DrawLine(new Pen(accent), PlaceOf(corners, new Grip(GripKind.Size, 0, -1)), at);
                context.DrawEllipse(fill, edge, at, 5.5, 5.5);
            }
            else
            {
                var half = grip.IsCorner ? 5 : 3.5;
                context.DrawRectangle(fill, edge, new Rect(at.X - half, at.Y - half, half * 2, half * 2), 2, 2);
            }
        }
    }

    /// <summary>Several places look the same; their names tell them apart. A selected one is named in the inspector.</summary>
    private void NameSpot(DrawingContext context, Thing spot, IBrush text, IBrush back)
    {
        var corners = spot.Corners.Select(OnScreen).ToList();
        var (left, top) = (corners.Min(one => one.X), corners.Min(one => one.Y));
        var room = corners.Max(one => one.X) - left - 16;
        if (model.Selection.Contains(spot.Id) || room < 24 || model.NameOfSpot(spot.Id) is not { Length: > 0 } name)
        {
            return;
        }
        var words = new FormattedText(name, CultureInfo.CurrentCulture, FlowDirection.LeftToRight, new Typeface(TextElement.GetFontFamily(this)), TextElement.GetFontSize(this), text) { MaxTextWidth = room, MaxLineCount = 1, Trimming = TextTrimming.CharacterEllipsis };
        context.DrawRectangle(back, null, new Rect(left + 4, top + 4, words.Width + 8, words.Height + 4), 4, 4);
        context.DrawText(words, new Point(left + 8, top + 6));
    }

    private void Outline(DrawingContext context, Thing thing, Pen pen) => Outline(context, thing.Corners, pen);

    private void Outline(DrawingContext context, IReadOnlyList<Spot> corners, Pen pen)
    {
        for (var corner = 0; corner < 4; corner++)
        {
            context.DrawLine(pen, OnScreen(corners[corner]), OnScreen(corners[(corner + 1) % 4]));
        }
    }

    // --- Hands ---

    private Grip? GripAt(Point at, PointerType type)
    {
        if (model.Corners is not { } corners || Frame() is not { } frame)
        {
            return null;
        }
        var reach = type == PointerType.Touch ? 22 : 9;
        // On a small object nothing would be left to move it with.
        reach = (int)Math.Min(reach, Math.Max(7, Math.Min(frame.Width, frame.Height) / 3));
        var near = model.Grips
            .Select(grip => (Grip: grip, Far: Far(PlaceOf(corners, grip), at)))
            .Where(one => one.Far <= (one.Grip.Kind == GripKind.Turn && type == PointerType.Touch ? 22 : reach))
            // Where two of them meet, corners are wanted more often.
            .OrderBy(one => one.Far + (one.Grip.IsCorner ? 0 : 3)).ToList();
        return near.Count > 0 ? near[0].Grip : null;
    }

    private static double Far(Point one, Point other) => Math.Sqrt(((one.X - other.X) * (one.X - other.X)) + ((one.Y - other.Y) * (one.Y - other.Y)));

    protected override void OnPointerPressed(PointerPressedEventArgs e)
    {
        base.OnPointerPressed(e);
        Focus(e.Pointer.Type == PointerType.Mouse ? NavigationMethod.Pointer : NavigationMethod.Unspecified);
        var (at, button) = (e.GetPosition(this), e.GetCurrentPoint(this).Properties);
        e.Handled = true;
        e.Pointer.Capture(this);
        if (e.Pointer.Type == PointerType.Touch)
        {
            touches[e.Pointer] = at;
            if (touches.Count == 2)
            {
                BeginPinch();
                return;
            }
        }
        if (press is not null || touches.Count > 1)
        {
            return;
        }
        if (button.IsRightButtonPressed || button.IsMiddleButtonPressed)
        {
            press = new Press(e.Pointer, at, null, null) { Pull = Pull.Look };
            return;
        }
        if (!button.IsLeftButtonPressed)
        {
            return;
        }
        press = PressAt(at, e);
        if (e.ClickCount == 2 && press.Grip == Grip.Move && model.Selected is { } twice && model.Write(twice.Id))
        {
            press = null;
            return;
        }
        if (e.Pointer.Type == PointerType.Touch)
        {
            hold.Start();
        }
        InvalidateVisual();
    }

    private Press PressAt(Point at, PointerPressedEventArgs what)
    {
        var isTouch = what.Pointer.Type == PointerType.Touch;
        var more = model.IsSeveral || what.KeyModifiers.HasFlag(KeyModifiers.Shift) || what.KeyModifiers.HasFlag(Keyboard.Command);
        if (GripAt(at, what.Pointer.Type) is { } grip)
        {
            return new Press(what.Pointer, at, grip, null);
        }
        var place = InGame(at);
        var under = model.At(place).ToList();
        var front = under.FirstOrDefault();
        if (what.KeyModifiers.HasFlag(KeyModifiers.Alt) && under.Count > 0)
        {
            // What is behind the selected one.
            model.Select(under[(under.FindIndex(one => one.Id == model.Selected?.Id) + 1) % under.Count].Id);
            return new Press(what.Pointer, at, Grip.Move, null);
        }
        // Nobody wants to pull the background away by accident; with Alt it goes too.
        var isIn = model.Chosen.Any(one => one.Has(place) && !IsBackground(one));
        // A finger has no other way to look around; a mouse has its other buttons.
        var pull = isTouch && !model.IsSeveral ? Pull.Look : Pull.Box;
        Grip? move = isIn || (front is not null && !IsBackground(front)) ? Grip.Move : null;
        if (more)
        {
            return new Press(what.Pointer, at, move, null) { More = front?.Id, Adds = true, Pull = pull };
        }
        if (isIn)
        {
            // Maybe it is moved, and only if not, what is in front of it is selected.
            return new Press(what.Pointer, at, move, front?.Id);
        }
        if (move is null && pull == Pull.Look)
        {
            // A second finger may come, and then what is selected stays so.
            return new Press(what.Pointer, at, null, front?.Id) { Pull = pull, Selects = true };
        }
        model.Select(front?.Id);
        return new Press(what.Pointer, at, move, null) { Pull = pull };
    }

    private bool IsBackground(Thing thing) => thing.Covers(model.Game.Width, model.Game.Height);

    protected override void OnPointerMoved(PointerEventArgs e)
    {
        base.OnPointerMoved(e);
        var at = e.GetPosition(this);
        if (touches.ContainsKey(e.Pointer))
        {
            touches[e.Pointer] = at;
        }
        if (pinch is var (middle, apart, angle))
        {
            if (Picture.Width > 0 && Fingers() is var (now, nowApart, nowAngle))
            {
                if (looked is var (picture, zoom))
                {
                    // From where it was, or small mistakes would add up.
                    var was = new Box(picture.X, picture.Y, picture.Right, picture.Bottom);
                    var by = zoom * (apart > 1 ? nowApart / apart : 1);
                    view.Lens.ZoomTo(by, Now, new(middle.X, middle.Y), Bounds.Width, Bounds.Height);
                    var part = Picture.Width / was.Width;
                    var there = new Point(now.X - ((middle.X - was.Left) * part), now.Y - ((middle.Y - was.Top) * part));
                    view.Lens.Move(new(there.X - Picture.X, there.Y - Picture.Y), Now);
                    return;
                }
                var way = InGame(now) - InGame(middle);
                model.Pinch(way, apart > 1 ? nowApart / apart : 1, nowAngle - angle);
            }
            return;
        }
        if (press is not { } held)
        {
            Hover(at, e.Pointer.Type);
            return;
        }
        if (held.Pointer != e.Pointer || Picture.Width <= 0
            || (!held.IsMoving && Far(held.From, at) < (e.Pointer.Type == PointerType.Touch ? 8 : 4)))
        {
            return;
        }
        if (held.Grip is not { } grip)
        {
            // A finger that slips does not pull the whole picture out of its place.
            if (held.Pull == Pull.Nothing || (held.Pull == Pull.Look && view.Lens.Zoom == 1))
            {
                return;
            }
            held.IsMoving = true;
            hold.Stop();
            if (held.Pull == Pull.Look)
            {
                view.Lens.Move(new(at.X - held.Last.X, at.Y - held.Last.Y), Now);
                held.Last = at;
            }
            else
            {
                box = at;
                InvalidateVisual();
            }
            return;
        }
        if (!held.IsMoving)
        {
            if (held.More is { } other && !model.Selection.Contains(other))
            {
                // Whoever holds a key and pulls something means only that.
                model.Select(other);
            }
            if (!model.Begin(grip, InGame(held.From)))
            {
                if (held.More is not null)
                {
                    // It is locked. Letting go of it is no click.
                    hold.Stop();
                    press = null;
                }
                return;
            }
            held.IsMoving = true;
            hold.Stop();
        }
        var reach = e.KeyModifiers.HasFlag(Keyboard.Command) ? 0 : 6 / Scale;
        model.Drag(InGame(at), reach, e.KeyModifiers.HasFlag(KeyModifiers.Shift));
    }

    protected override void OnPointerReleased(PointerReleasedEventArgs e)
    {
        base.OnPointerReleased(e);
        hold.Stop();
        var isFinger = touches.Remove(e.Pointer);
        if (pinch is not null && isFinger)
        {
            if (looked is not null && view.Lens.Zoom == 1)
            {
                view.Lens.Fit();
            }
            (pinch, looked) = (null, null);
            model.End();
            return;
        }
        if (press is not { } done || done.Pointer != e.Pointer)
        {
            return;
        }
        press = null;
        if (box is { } to)
        {
            box = null;
            var (one, other) = (InGame(done.From), InGame(to));
            model.SelectIn(new(Math.Min(one.X, other.X), Math.Min(one.Y, other.Y), Math.Max(one.X, other.X), Math.Max(one.Y, other.Y)), done.Adds);
        }
        else if (done.IsMoving)
        {
            model.End();
        }
        else if (e.InitialPressMouseButton == MouseButton.Right)
        {
            OpenMenu(done.From);
        }
        else if (done.More is { } more)
        {
            model.Toggle(more);
        }
        else if (done.Selects || done.Instead is not null)
        {
            model.Select(done.Instead);
        }
        InvalidateVisual();
    }

    protected override void OnPointerCaptureLost(PointerCaptureLostEventArgs e)
    {
        base.OnPointerCaptureLost(e);
        var isFinger = touches.Remove(e.Pointer);
        if (press?.Pointer == e.Pointer || (pinch is not null && isFinger))
        {
            Leave();
        }
    }

    protected override void OnPointerExited(PointerEventArgs e)
    {
        base.OnPointerExited(e);
        hovered = null;
        InvalidateVisual();
    }

    protected override void OnDetachedFromVisualTree(VisualTreeAttachmentEventArgs e)
    {
        touches.Clear();
        Leave();
        base.OnDetachedFromVisualTree(e);
    }

    /// <summary>What was begun is not done.</summary>
    private void Leave()
    {
        hold.Stop();
        (press, pinch, looked, box) = (null, null, null, null);
        model.Cancel();
        InvalidateVisual();
    }

    private void Hover(Point at, PointerType type)
    {
        if (type == PointerType.Touch)
        {
            return;
        }
        var grip = GripAt(at, type);
        var place = InGame(at);
        var next = grip is null ? model.At(place).FirstOrDefault()?.Id : null;
        Cursor = grip is { } here ? CursorOf(here) : model.Chosen.Any(one => one.Has(place)) ? Cursors.Of(StandardCursorType.SizeAll) : null;
        if (next != hovered)
        {
            hovered = next;
            InvalidateVisual();
        }
    }

    private Cursor CursorOf(Grip grip)
    {
        if (grip.Kind == GripKind.Turn || model.Corners is not { } corners)
        {
            return Cursors.Of(StandardCursorType.Hand);
        }
        var way = PlaceOf(corners, grip) - ((OnScreen(corners[0]) + OnScreen(corners[2])) / 2);
        // An arrow is the same from both sides.
        var angle = ((Math.Atan2(way.Y, way.X) * 180 / Math.PI) + 360) % 180;
        return Cursors.Of(angle switch
        {
            < 22.5 or >= 157.5 => StandardCursorType.SizeWestEast,
            < 67.5 => StandardCursorType.TopLeftCorner,
            < 112.5 => StandardCursorType.SizeNorthSouth,
            _ => StandardCursorType.TopRightCorner,
        });
    }

    private (Point Middle, double Apart, double Angle)? Fingers()
    {
        if (touches.Count != 2)
        {
            return null;
        }
        var (one, other) = (touches.Values.First(), touches.Values.Last());
        var way = other - one;
        return ((one + other) / 2, Far(one, other), Math.Atan2(way.Y, way.X) * 180 / Math.PI);
    }

    private void BeginPinch()
    {
        hold.Stop();
        (press, box) = (null, null);
        model.Cancel();
        var fingers = Fingers()!.Value;
        // Both fingers on what is selected change it; everywhere else they change what is seen.
        var isOn = model.Chosen.Any(one => !IsBackground(one) && one.Has(InGame(fingers.Middle)) && touches.Values.All(at => one.Has(InGame(at))));
        if (isOn && model.Begin(Grip.Move, InGame(fingers.Middle)))
        {
            pinch = fingers;
        }
        else if (Picture.Width > 0)
        {
            (pinch, looked) = (fingers, (Picture, view.Lens.Zoom));
        }
    }

    protected override void OnPointerWheelChanged(PointerWheelEventArgs e)
    {
        base.OnPointerWheelChanged(e);
        if (Picture.Width <= 0)
        {
            return;
        }
        // As on the canvas of the story.
        const double Step = 60;
        var isAcross = Math.Abs(e.Delta.X) > Math.Abs(e.Delta.Y);
        if (isAcross || e.KeyModifiers.HasFlag(KeyModifiers.Shift))
        {
            view.Lens.Move(new((isAcross ? e.Delta.X : e.Delta.Y) * Step, 0), Now);
        }
        else
        {
            ZoomBy(Math.Pow(1.15, e.Delta.Y), e.GetPosition(this));
        }
        e.Handled = true;
    }

    // --- Keys ---

    internal void OpenMenu() => OpenMenu(null);

    private void OpenMenu(Point? at)
    {
        if (at is { } place)
        {
            var spot = InGame(place);
            if (!model.Chosen.Any(one => one.Has(spot)))
            {
                model.Select(model.At(spot).FirstOrDefault()?.Id);
            }
            Offered?.Invoke(model.Offers(spot), place);
        }
        else
        {
            Offered?.Invoke(model.Offers(null), Frame() is { } frame ? new Rect(Bounds.Size).Deflate(8).Intersect(frame).Center : Bounds.Center - Bounds.Position);
        }
    }

    protected override void OnKeyDown(KeyEventArgs e)
    {
        base.OnKeyDown(e);
        if (e.Handled || (model.IsHeld && e.Key != Key.Escape))
        {
            return;
        }
        var far = e.KeyModifiers == KeyModifiers.Shift ? 10 : 1;
        var isPlain = e.KeyModifiers is KeyModifiers.None or KeyModifiers.Shift;
        var isArrow = e.Key is Key.Left or Key.Right or Key.Up or Key.Down;
        e.Handled = true;
        switch (e.Key)
        {
            case Key.Escape when model.IsHeld || press is { IsMoving: true }:
                Leave();
                break;
            case Key.Escape when model.Selected is not null:
                model.Select(null);
                break;
            case var _ when isPlain && isArrow && model.Selected is null:
                model.Step(e.Key is Key.Right or Key.Down ? 1 : -1);
                Reveal();
                break;
            case var _ when isPlain && isArrow:
                model.Nudge(e.Key == Key.Left ? -far : e.Key == Key.Right ? far : 0, e.Key == Key.Up ? -far : e.Key == Key.Down ? far : 0);
                break;
            // Behind the last object, and when none is selected, it leads out of here.
            case Key.Tab when isPlain && model.Selected is not null && model.HasNext(far == 1 ? 1 : -1):
                model.Step(far == 1 ? 1 : -1);
                Reveal();
                break;
            case Key.PageDown when isPlain:
                model.GoTo(model.Moment + 1);
                break;
            case Key.PageUp when isPlain:
                model.GoTo(model.Moment - 1);
                break;
            case Key.Delete or Key.Back when isPlain:
                model.Do("remove");
                break;
            case Key.Enter when isPlain && model.Selected is { } thing:
                if (!model.Write(thing.Id))
                {
                    OpenMenu(null);
                }
                break;
            case Key.Apps:
                OpenMenu(null);
                break;
            default:
                e.Handled = false;
                break;
        }
    }
}
