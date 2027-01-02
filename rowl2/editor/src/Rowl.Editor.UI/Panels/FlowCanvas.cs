// SPDX-License-Identifier: FSL-1.1-MIT
using Avalonia;
using Avalonia.Automation;
using Avalonia.Controls;
using Avalonia.Controls.Documents;
using Avalonia.Input;
using Avalonia.Media;
using Avalonia.Media.TextFormatting;
using Avalonia.Threading;
using Rowl.Editor.Core;
using Rowl.Editor.Core.Flow;
using Rowl.Editor.Core.Panels;
using Rowl.Editor.Core.ViewModels;
using Rowl.Editor.UI.Theme;

namespace Rowl.Editor.UI.Panels;

/// <summary>
/// Draws the whole story by itself, because thousands of controls would be too many. The farther away
/// somebody looks from, the less is drawn of each scene.
/// </summary>
public sealed class FlowCanvas : Control
{
    private const double Least = 0.02;
    private const double Most = 2.5;

    /// <summary>Below these only the title of a scene, or nothing of it, could be read.</summary>
    private const double Titles = 0.45;
    private const double Shapes = 0.12;

    /// <summary>So many wires are drawn as one; fewer are drawn one by one, and only those that are seen.</summary>
    private const int Many = 300;
    private const double Snap = 10;

    private readonly FlowViewModel model;
    private readonly DispatcherTimer hold = new() { Interval = TimeSpan.FromMilliseconds(500) };
    private readonly Dictionary<IPointer, Point> touches = [];
    private readonly Dictionary<(string Text, Ink Ink, double Size, double Width, int Lines), TextLayout> texts = [];
    private readonly Dictionary<Ink, IBrush> brushes = [];
    private readonly Dictionary<Ink, IBrush> mixed = [];
    private FlowMap? drawn;
    private Dictionary<int, StreamGeometry> wires = [];
    private StreamGeometry? allWires;
    private HashSet<string>? fitting;
    private Drag? drag;
    private Point pointer;
    private FlowHit? over;
    private (double Distance, Point Middle)? pinch;
    private bool wasMoved;

    public FlowCanvas(FlowViewModel model)
    {
        this.model = model;
        (Focusable, ClipToBounds, FocusAdorner) = (true, true, null);
        // Stories go from the left to the right on every map, whatever language it is in.
        FlowDirection = FlowDirection.LeftToRight;
        AutomationProperties.SetLiveSetting(this, AutomationLiveSetting.Polite);
        hold.Tick += (_, _) =>
        {
            hold.Stop();
            if (drag is { IsMoving: false } waiting)
            {
                End(back: true);
                OpenMenu(waiting.From);
            }
        };
        ActualThemeVariantChanged += (_, _) => Repaint();
        ResourcesChanged += (_, _) => Repaint();
        GotFocus += (_, _) => InvalidateVisual();
        LostFocus += (_, _) => InvalidateVisual();
    }

    private enum Ink
    {
        Node, Dots, Text, TextSecond, TextQuiet, TextFaint, LineThin, Line, LineStrong, Accent, AccentInk, AccentSoft, Warning, WarningSoft, Canvas, Raised,
        Sky, Island, Sand, Earth, Danger, Lavender, Rose, Success, Error,
    }

    private enum Way
    {
        Look, Box, Cards, Wire, Note, Group,
    }

    /// <summary>What somebody does with the pointer until they let it go.</summary>
    private sealed class Drag(Way what, Point from, IPointer pointer)
    {
        public Way What { get; set; } = what;

        public Point From { get; } = from;

        public IPointer Pointer { get; } = pointer;

        public bool IsMoving { get; set; }

        public bool More { get; init; }

        public bool IsMenu { get; init; }

        public (double X, double Y) Looked { get; init; }

        /// <summary>The scene that was pressed; alone it is selected once it is clear that nothing is moved.</summary>
        public FlowCard? Card { get; init; }

        public int Way { get; init; }

        public IReadOnlyList<(FlowCard Card, double X, double Y)> Cards { get; set; } = [];

        public FlowNote? Note { get; init; }

        public FlowGroup? Group { get; init; }

        public bool IsCorner { get; init; }

        public Area? Area { get; set; }
    }

    /// <summary>Another part is seen, or it is seen from farther away.</summary>
    public event Action? Looked;

    /// <summary>Somebody wants to write here.</summary>
    public event Action<FlowHit>? Writing;

    public event Action<IReadOnlyList<Offer>, Point>? Offered;

    public double Zoom { get; private set; } = 1;

    public double OffsetX { get; private set; }

    public double OffsetY { get; private set; }

    /// <summary>The part of the canvas that is seen.</summary>
    public Area View => new(-OffsetX / Zoom, -OffsetY / Zoom, Bounds.Width / Zoom, Bounds.Height / Zoom);

    public Point OnScreen(double x, double y) => new((x * Zoom) + OffsetX, (y * Zoom) + OffsetY);

    private Point OnMap(Point at) => new((at.X - OffsetX) / Zoom, (at.Y - OffsetY) / Zoom);

    /// <summary>Something else is shown now.</summary>
    internal void Update()
    {
        if (!ReferenceEquals(drawn, model.Map) || drag is null)
        {
            Forget();
        }
        drawn = model.Map;
        fitting = !model.IsSifted || model.Map is not { } map ? null : [.. map.Cards.Where(model.Fits).Select(card => card.Id)];
        AutomationProperties.SetName(this, model.Current is { } card ? model.InWords(card) : Words.Get("Panel.Flow"));
        InvalidateVisual();
    }

    private void Forget()
    {
        wires = [];
        allWires = null;
    }

    private void Repaint()
    {
        brushes.Clear();
        mixed.Clear();
        foreach (var text in texts.Values)
        {
            text.Dispose();
        }
        texts.Clear();
        InvalidateVisual();
    }

    public void Look(double x, double y, double zoom)
    {
        (OffsetX, OffsetY, Zoom) = (x, y, Math.Clamp(zoom, Least, Most));
        model.Looking = (OffsetX, OffsetY, Zoom);
        InvalidateVisual();
        Looked?.Invoke();
    }

    /// <summary>Makes everything larger or smaller around a point that stays where it is.</summary>
    public void ZoomBy(double factor, Point? around = null)
    {
        var at = around ?? new Point(Bounds.Width / 2, Bounds.Height / 2);
        var (there, zoom) = (OnMap(at), Math.Clamp(Zoom * factor, Least, Most));
        Look(at.X - (there.X * zoom), at.Y - (there.Y * zoom), zoom);
    }

    /// <summary>Shows everything that is there.</summary>
    public void Fit()
    {
        var chosen = model.IsSifted ? FlowMap.Around([.. model.Map?.Cards.Where(model.Fits).Select(card => card.Area) ?? []]) : null;
        if ((chosen ?? model.Map?.Bounds) is { } all && Bounds.Width > 0)
        {
            const double Room = 40;
            var zoom = Math.Clamp(Math.Min((Bounds.Width - (2 * Room)) / all.Width, (Bounds.Height - (2 * Room)) / all.Height), Least, 1);
            Look((Bounds.Width / 2) - ((all.X + (all.Width / 2)) * zoom), (Bounds.Height / 2) - ((all.Y + (all.Height / 2)) * zoom), zoom);
        }
    }

    /// <summary>What somebody sees first: everything, or in a long story the scene where they are.</summary>
    internal void Begin()
    {
        const double Clear = 0.5;
        if (model.Looking is var (x, y, zoom))
        {
            Look(x, y, zoom);
            return;
        }
        Fit();
        if (Zoom < Clear && (model.Current ?? model.Map?.Cards[0]) is { } card)
        {
            Middle(card.X + (FlowCard.Width / 2), card.Y + (card.Height / 2), 0.8);
        }
    }

    public void Middle(double x, double y, double? zoom = null)
    {
        var now = zoom ?? Zoom;
        Look((Bounds.Width / 2) - (x * now), (Bounds.Height / 2) - (y * now), now);
    }

    /// <summary>Moves the canvas only as far as it must so that all of a scene is seen. One that was not seen at all comes to the middle.</summary>
    public void Reveal(FlowCard card)
    {
        if (Bounds.Width <= 0)
        {
            return;
        }
        const double Room = 32;
        var (from, to) = (OnScreen(card.X, card.Y), OnScreen(card.X + FlowCard.Width, card.Y + card.Height));
        if (to.X < 0 || to.Y < 0 || from.X > Bounds.Width || from.Y > Bounds.Height)
        {
            Middle(card.X + (FlowCard.Width / 2), card.Y + (card.Height / 2));
            return;
        }
        double By(double low, double high, double size) =>
            low < Room || high - low > size - (2 * Room) ? Room - low : high > size - Room ? size - Room - high : 0;
        var (right, down) = (By(from.X, to.X, Bounds.Width), By(from.Y, to.Y, Bounds.Height));
        if (right != 0 || down != 0)
        {
            Look(OffsetX + right, OffsetY + down, Zoom);
        }
    }

    private IBrush Brush(Ink ink)
    {
        if (!brushes.TryGetValue(ink, out var brush))
        {
            brush = this.TryFindResource($"Rowl.{ink}", ActualThemeVariant, out var found) && found is IBrush there ? there : Brushes.Gray;
            brushes[ink] = brush;
        }
        return brush;
    }

    /// <summary>A color that is half as strong on a scene. One brush is drawn much faster than two or a see-through one.</summary>
    private IBrush Mixed(Ink ink)
    {
        if (!mixed.TryGetValue(ink, out var brush))
        {
            var (one, other) = ((Brush(ink) as ISolidColorBrush)?.Color ?? default, (Brush(Ink.Node) as ISolidColorBrush)?.Color ?? default);
            brush = new SolidColorBrush(new Color(255, (byte)((one.R + other.R) / 2), (byte)((one.G + other.G) / 2), (byte)((one.B + other.B) / 2))).ToImmutable();
            mixed[ink] = brush;
        }
        return brush;
    }

    private static Ink? InkOf(string? color) => color switch
    {
        "blue" => Ink.Sky,
        "green" => Ink.Island,
        "yellow" => Ink.Sand,
        "orange" => Ink.Earth,
        "red" => Ink.Danger,
        "purple" => Ink.Lavender,
        "pink" => Ink.Rose,
        "gray" => Ink.TextFaint,
        _ => null,
    };

    /// <summary>The brush of a color that authors choose, for what is not drawn here.</summary>
    internal IBrush? BrushOf(string? color) => InkOf(color) is { } ink ? Brush(ink) : null;

    private TextLayout Text(string text, Ink ink, double size, double width, int lines = 1, bool isStrong = false)
    {
        var key = (isStrong ? $"\u0001{text}" : text, ink, size, width, lines);
        if (!texts.TryGetValue(key, out var layout))
        {
            const int Kept = 6000;
            if (texts.Count > Kept)
            {
                foreach (var old in texts.Values)
                {
                    old.Dispose();
                }
                texts.Clear();
            }
            var font = new Typeface(TextElement.GetFontFamily(this), FontStyle.Normal, isStrong ? FontWeight.SemiBold : FontWeight.Normal);
            layout = new TextLayout(
                lines == 1 ? text.ReplaceLineEndings(" ") : text, font, size, Brush(ink), TextAlignment.Start,
                lines == 1 ? TextWrapping.NoWrap : TextWrapping.Wrap, TextTrimming.CharacterEllipsis,
                flowDirection: FlowDirection.LeftToRight, maxWidth: width, maxLines: lines);
            texts[key] = layout;
        }
        return layout;
    }

    public override void Render(DrawingContext context)
    {
        context.FillRectangle(Brush(Ink.Canvas), new Rect(Bounds.Size));
        DrawDots(context);
        if (model.Map is not { } map)
        {
            return;
        }
        var view = View;
        using (context.PushTransform(Matrix.CreateScale(Zoom, Zoom) * Matrix.CreateTranslation(OffsetX, OffsetY)))
        {
            foreach (var group in map.Groups)
            {
                DrawGroup(context, group, drag is { IsMoving: true, Area: { } moved } && drag.Group == group ? moved : group.Area);
            }
            DrawWires(context, map, view);
            foreach (var card in map.Cards)
            {
                // The badge of the beginning is above it.
                if (Meet(view, card.X - 10, card.Y - 30, FlowCard.Width + 20, card.Height + 40))
                {
                    using var _ = fitting?.Contains(card.Id) == false ? context.PushOpacity(0.25) : default;
                    DrawCard(context, card);
                }
            }
            foreach (var note in map.Notes)
            {
                DrawNote(context, note, drag is { IsMoving: true, Area: { } moved } && drag.Note == note ? moved : note.Area);
            }
            if (drag is { What: Way.Wire, IsMoving: true, Card: { } from })
            {
                var (outX, outY) = from.Out(drag.Way);
                var end = OnMap(pointer);
                context.DrawGeometry(null, new Pen(Brush(Ink.Accent), 2 / Zoom, lineCap: PenLineCap.Round), Line(Curve.Of(outX, outY, end.X, end.Y)));
            }
        }
        if (drag is { What: Way.Box, IsMoving: true })
        {
            context.DrawRectangle(Brush(Ink.AccentSoft), new Pen(Brush(Ink.Accent)), new Rect(drag.From, pointer).Normalize());
        }
    }

    private static bool Meet(Area view, double x, double y, double width, double height) =>
        x < view.Right && x + width > view.X && y < view.Bottom && y + height > view.Y;

    private void DrawDots(DrawingContext context)
    {
        const double Size = 1.6;
        var step = 24 * Zoom;
        while (step < 16)
        {
            step *= 2;
        }
        // A line of dashes without a length: one thing to draw for each row.
        var pen = new Pen(Brush(Ink.Dots), Size, new DashStyle([0, step / Size], 0), PenLineCap.Round);
        static double Rest(double offset, double step) => ((offset % step) + step) % step;
        for (var y = Rest(OffsetY, step); y < Bounds.Height; y += step)
        {
            context.DrawLine(pen, new Point(Rest(OffsetX, step) - step, y), new Point(Bounds.Width + step, y));
        }
    }

    private void DrawGroup(DrawingContext context, FlowGroup group, Area area)
    {
        var ink = Brush(InkOf(group.Color) ?? Ink.TextFaint);
        var frame = new Rect(area.X, area.Y, area.Width, area.Height);
        using (context.PushOpacity(0.08))
        {
            context.DrawRectangle(ink, null, frame, 10, 10);
        }
        using (context.PushOpacity(0.6))
        {
            context.DrawRectangle(null, new Pen(ink, 1.2), frame, 10, 10);
        }
        if (Zoom >= Shapes)
        {
            var size = Zoom < Titles ? 24 : 13;
            Text(group.Title, Ink.TextSecond, size, Math.Max(area.Width - 24, 20), isStrong: true).Draw(context, new Point(area.X + 12, area.Y + 7));
        }
        if (over is FlowHit.OnGroup hit && hit.Group == group)
        {
            DrawCorner(context, area);
        }
    }

    private void DrawNote(DrawingContext context, FlowNote note, Area area)
    {
        var frame = new Rect(area.X, area.Y, area.Width, area.Height);
        context.DrawRectangle(Brush(Ink.Raised), new Pen(Brush(InkOf(note.Color) ?? Ink.LineStrong), 1.2), frame, 6, 6);
        if (Zoom >= Titles)
        {
            using (context.PushClip(frame.Deflate(6)))
            {
                var lines = Math.Max((int)((area.Height - 16) / 17), 1);
                Text(note.Text, Ink.Text, 12.5, Math.Max(area.Width - 20, 20), Math.Max(lines, 2)).Draw(context, new Point(area.X + 10, area.Y + 8));
            }
        }
        if (over is FlowHit.OnNote hit && hit.Note == note)
        {
            DrawCorner(context, area);
        }
    }

    private void DrawCorner(DrawingContext context, Area area)
    {
        var pen = new Pen(Brush(Ink.TextQuiet), 1.4, lineCap: PenLineCap.Round);
        context.DrawLine(pen, new Point(area.Right - 11, area.Bottom - 4), new Point(area.Right - 4, area.Bottom - 11));
        context.DrawLine(pen, new Point(area.Right - 7, area.Bottom - 4), new Point(area.Right - 4, area.Bottom - 7));
    }

    private static StreamGeometry Line(Curve curve)
    {
        var line = new StreamGeometry();
        using var to = line.Open();
        Add(to, curve);
        return line;
    }

    private static void Add(StreamGeometryContext to, Curve curve)
    {
        to.BeginFigure(new Point(curve.X, curve.Y), false);
        to.CubicBezierTo(new Point(curve.FirstX, curve.Y), new Point(curve.SecondX, curve.ToY), new Point(curve.ToX, curve.ToY));
        to.EndFigure(false);
    }

    private void DrawWires(DrawingContext context, FlowMap map, Area view)
    {
        // From far away a wire must not become thinner than what can be seen.
        var width = Math.Max(1.4, 0.9 / Zoom);
        var quiet = new Pen(Brush(Ink.TextFaint), width, lineCap: PenLineCap.Round);
        var maybe = new Pen(Brush(Ink.TextFaint), width, new DashStyle([4, 4], 0), PenLineCap.Flat);
        var strong = new Pen(Brush(Ink.Accent), width * 1.3, lineCap: PenLineCap.Round);
        var held = drag is { What: Way.Wire, IsMoving: true } ? drag : null;
        var seen = new List<int>();
        for (var at = 0; at < map.Wires.Count; at++)
        {
            var area = Curve.Of(map.Wires[at]).Area;
            if (Meet(view, area.X, area.Y, Math.Max(area.Width, 1), Math.Max(area.Height, 1)))
            {
                seen.Add(at);
            }
        }
        bool IsStrong(FlowWire wire) => model.Wire is var (scene, way) && wire.From.Id == scene && wire.Out.Key == way
            || model.Selected.Contains(wire.From.Id) || model.Selected.Contains(wire.To.Id);
        var together = seen.Count > Many;
        if (together && Zoom < Shapes)
        {
            // Nobody sees how they bend, and lines are drawn much faster.
            using var _ = fitting is null ? default : context.PushOpacity(0.3);
            foreach (var at in seen)
            {
                var line = Curve.Of(map.Wires[at]);
                context.DrawLine(quiet, new Point(line.X, line.Y), new Point(line.ToX, line.ToY));
            }
        }
        else if (together && drag is not { IsMoving: true, Cards.Count: > 0 })
        {
            if (allWires is null)
            {
                allWires = new StreamGeometry();
                using var to = allWires.Open();
                foreach (var wire in map.Wires)
                {
                    Add(to, Curve.Of(wire));
                }
            }
            using (fitting is null ? default : context.PushOpacity(0.3))
            {
                context.DrawGeometry(null, quiet, allWires);
            }
        }
        // Hundreds that lead to what is selected say no more than the others do.
        var marked = 0;
        foreach (var at in seen)
        {
            var wire = map.Wires[at];
            var isStrong = IsStrong(wire) && marked++ < Many;
            if ((together && !isStrong && (Zoom < Shapes || drag is not { IsMoving: true, Cards.Count: > 0 })) || (held?.Card == wire.From && held.Way == wire.Way))
            {
                continue;
            }
            if (!wires.TryGetValue(at, out var line))
            {
                wires[at] = line = Line(Curve.Of(wire));
            }
            using var _ = fitting is not null && !(fitting.Contains(wire.From.Id) && fitting.Contains(wire.To.Id)) ? context.PushOpacity(0.25) : default;
            context.DrawGeometry(null, isStrong ? strong : string.IsNullOrEmpty(wire.Out.When) ? quiet : maybe, line);
        }
    }

    private void DrawCard(DrawingContext context, FlowCard card)
    {
        var (x, y) = (card.X, card.Y);
        var frame = new Rect(x, y, FlowCard.Width, card.Height);
        var isSelected = model.Selected.Contains(card.Id);
        var tag = InkOf(card.Color);
        var isTarget = drag is { What: Way.Wire, IsMoving: true } && drag.Card != card && OnMap(pointer) is var there && model.Map!.CardAt(there.X, there.Y, 12) == card;
        if (Zoom < Shapes && !isTarget)
        {
            var dot = isSelected ? Ink.Accent : tag ?? (card.IsReached ? Ink.TextFaint : Ink.Warning);
            context.FillRectangle(isSelected ? Brush(dot) : Mixed(dot), frame);
            return;
        }
        var thin = Math.Max(1, 0.8 / Zoom);
        var border = isSelected || isTarget ? new Pen(Brush(Ink.Accent), Math.Max(1.6, 1.6 / Zoom))
            : !card.IsReached ? new Pen(Brush(Ink.Warning), thin, new DashStyle([3, 3], 0))
            : new Pen(Brush(tag ?? Ink.LineStrong), thin);
        context.DrawRectangle(Brush(Ink.Node), border, frame, 8, 8);
        if (!card.IsReached)
        {
            context.DrawRectangle(Brush(Ink.WarningSoft), null, frame, 8, 8);
        }
        if (isSelected && IsFocused && card == model.Current)
        {
            context.DrawRectangle(null, new Pen(Brush(Ink.AccentSoft), 4 / Zoom), frame.Inflate(3 / Zoom), 10, 10);
        }
        const double Left = 12;
        const double Room = FlowCard.Width - (2 * Left);
        if (Zoom < Titles)
        {
            Text(card.Title, Ink.Text, 27, Room, 2, isStrong: true).Draw(context, new Point(x + Left, y + 12));
            return;
        }
        if (card.IsStart)
        {
            var begin = Text(Words.Get("Flow.Start"), Ink.Accent, 11, 160);
            context.DrawRectangle(Brush(Ink.AccentSoft), null, new Rect(x, y - 25, begin.Width + 32, 20), 5, 5);
            Icon.Draw(context, "Flag", Brush(Ink.Accent), new Point(x + 7, y - 21), 12);
            begin.Draw(context, new Point(x + 23, y - 22));
        }
        if (model.IsPlayed(card))
        {
            context.DrawRectangle(null, new Pen(Brush(Ink.Success), 2), frame.Inflate(2), 9, 9);
        }
        if (model.Stops(card))
        {
            context.DrawEllipse(Brush(Ink.Error), null, new Point(x, y), 6, 6);
        }
        Icon.Draw(context, card.IsReached ? "Image" : "Warn", Brush(card.IsReached ? Ink.TextQuiet : Ink.Warning), new Point(x + Left, y + 9), 12);
        Text(card.IsReached ? card.Chapter : Words.Get("Flow.Unreached"), card.IsReached ? Ink.TextQuiet : Ink.Warning, 11, Room - 34)
            .Draw(context, new Point(x + Left + 18, y + 8));
        if (tag is { } color)
        {
            context.DrawEllipse(Brush(color), null, new Point(x + FlowCard.Width - Left - 4, y + 15), 4.5, 4.5);
        }
        Text(card.Title, Ink.Text, 13.5, Room, isStrong: true).Draw(context, new Point(x + Left, y + 26));
        Text(card.Begins.Length > 0 ? card.Begins : Words.Get("Flow.NothingWritten"), card.Begins.Length > 0 ? Ink.TextSecond : Ink.TextQuiet, 11.5, Room, 2)
            .Draw(context, new Point(x + Left, y + 47));
        var line = new Pen(Brush(Ink.LineThin));
        for (var way = 0; way < card.Ways.Count; way++)
        {
            var (one, top) = (card.Ways[way], y + FlowCard.Head + (way * FlowCard.Row));
            context.DrawLine(line, new Point(x, top), new Point(x + FlowCard.Width, top));
            var to = model.Map!.Find(one.To);
            Icon.Draw(context, one.When is { Length: > 0 } ? "Cond" : one.IsOption ? "Choice" : "Jump", Brush(Ink.TextQuiet), new Point(x + Left, top + 8), 12);
            var said = one.IsOption ? one.Text.Length > 0 ? one.Text : Words.Get("Flow.NoText") : to?.Title ?? Words.Get("Flow.Then");
            Text(said, one.IsOption && one.Text.Length > 0 ? Ink.Text : Ink.TextQuiet, 12, Room - 24).Draw(context, new Point(x + Left + 18, top + 6));
            Dot(way, to is not null);
        }
        var foot = y + card.Height - FlowCard.Foot;
        context.DrawLine(line, new Point(x, foot), new Point(x + FlowCard.Width, foot));
        Text(Words.Get("Flow.LineCount", card.Lines), Ink.TextQuiet, 11, Room).Draw(context, new Point(x + Left, foot + 7));
        Dot(card.Ways.Count, false);
        context.DrawEllipse(Brush(Ink.Canvas), new Pen(Brush(Ink.TextQuiet), 1.5), new Point(x, y + FlowCard.In), 4, 4);

        void Dot(int way, bool isFull)
        {
            var (atX, atY) = card.Out(way);
            var isOver = over is FlowHit.OnOut hit && hit.Card == card && hit.Way == way;
            var isNew = way == card.Ways.Count;
            var size = isOver ? 6.5 : 4.5;
            context.DrawEllipse(Brush(isFull ? Ink.Accent : Ink.Canvas), new Pen(Brush(isOver || isFull ? Ink.Accent : Ink.TextQuiet), 1.5), new Point(atX, atY), size, size);
            if (isNew && isOver)
            {
                var plus = new Pen(Brush(Ink.Accent), 1.5);
                context.DrawLine(plus, new Point(atX - 3, atY), new Point(atX + 3, atY));
                context.DrawLine(plus, new Point(atX, atY - 3), new Point(atX, atY + 3));
            }
        }
    }

    /// <summary>How near is near enough: a finger covers more than the tip of an arrow does.</summary>
    private double Near(PointerType with) => (with == PointerType.Touch ? 20 : 9) / Math.Max(Zoom, 0.3);

    private FlowHit? HitAt(Point at, PointerType with) => OnMap(at) is var there ? model.Map?.At(there.X, there.Y, Near(with)) : null;

    protected override void OnPointerPressed(PointerPressedEventArgs e)
    {
        base.OnPointerPressed(e);
        Focus(e.Pointer.Type == PointerType.Mouse ? NavigationMethod.Pointer : NavigationMethod.Unspecified);
        var (at, button) = (e.GetPosition(this), e.GetCurrentPoint(this).Properties);
        pointer = at;
        e.Handled = true;
        if (e.Pointer.Type == PointerType.Touch)
        {
            touches[e.Pointer] = at;
            e.Pointer.Capture(this);
            if (touches.Count == 2)
            {
                End(back: true);
                pinch = Fingers();
                return;
            }
        }
        if (drag is not null || touches.Count > 1 || model.Map is null)
        {
            return;
        }
        var hit = HitAt(at, e.Pointer.Type);
        var more = e.KeyModifiers.HasFlag(KeyModifiers.Shift) || e.KeyModifiers.HasFlag(Keyboard.Command);
        // Whoever drags twice from the same place has not clicked twice.
        if (e.ClickCount == 2 && !wasMoved && button.IsLeftButtonPressed && !more && hit is not FlowHit.OnOut)
        {
            Twice(hit, OnMap(at));
            return;
        }
        e.Pointer.Capture(this);
        var look = button.IsMiddleButtonPressed || button.IsRightButtonPressed;
        drag = look ? new Drag(Way.Look, at, e.Pointer) { Looked = (OffsetX, OffsetY), IsMenu = button.IsRightButtonPressed } : Begin(hit, at, e, more);
        model.IsHeld = true;
        if (e.Pointer.Type == PointerType.Touch)
        {
            hold.Start();
        }
        InvalidateVisual();
    }

    private Drag Begin(FlowHit? hit, Point at, PointerPressedEventArgs what, bool more)
    {
        switch (hit)
        {
            case FlowHit.OnOut { Card: var card, Way: var way } when Zoom >= Titles:
                return new Drag(Way.Wire, at, what.Pointer) { Card = card, Way = way };
            case FlowHit.OnOut { Card: var card }:
                return OnCard(card);
            case FlowHit.OnCard { Card: var card }:
                return OnCard(card);
            case FlowHit.OnNote { Note: var note, IsCorner: var isCorner }:
                return new Drag(Way.Note, at, what.Pointer) { Note = note, IsCorner = isCorner };
            case FlowHit.OnGroup { Group: var group, IsCorner: var isCorner }:
                return new Drag(Way.Group, at, what.Pointer)
                {
                    Group = group,
                    IsCorner = isCorner,
                    Cards = isCorner ? [] : [.. model.Map!.In(group.Area).Select(card => (card, card.X, card.Y))],
                };
            case FlowHit.OnWire { Wire: var wire }:
                model.SelectWire(wire);
                break;
            default:
                if (more)
                {
                    return new Drag(Way.Box, at, what.Pointer) { More = true };
                }
                break;
        }
        return new Drag(Way.Look, at, what.Pointer) { Looked = (OffsetX, OffsetY), More = hit is not null };

        Drag OnCard(FlowCard card)
        {
            var was = model.Selected.Contains(card.Id);
            // With a finger the canvas is moved more often than a scene is, and there is little beside the scenes.
            if (what.Pointer.Type == PointerType.Touch && !was)
            {
                return new Drag(Way.Look, at, what.Pointer) { Looked = (OffsetX, OffsetY), Card = card };
            }
            if (more || !was)
            {
                model.Select(card.Id, more);
            }
            if (more && was)
            {
                // It does not belong to them any more, so there is nothing to move.
                return new Drag(Way.Look, at, what.Pointer) { Looked = (OffsetX, OffsetY), More = true };
            }
            return new Drag(Way.Cards, at, what.Pointer)
            {
                Card = card,
                More = more,
                Cards = [.. model.Chosen.Select(one => (one, one.X, one.Y))],
            };
        }
    }

    private void Twice(FlowHit? hit, Point there)
    {
        switch (hit)
        {
            case FlowHit.OnCard { Card: var card }:
                model.Open(card);
                break;
            case FlowHit.OnNote or FlowHit.OnGroup:
                Writing?.Invoke(hit);
                break;
            case null:
                model.AddScene(there.X, there.Y);
                break;
        }
    }

    private (double Distance, Point Middle) Fingers()
    {
        var (one, other) = (touches.Values.First(), touches.Values.Last());
        return (Math.Max(Point.Distance(one, other), 1), (one + other) / 2);
    }

    protected override void OnPointerMoved(PointerEventArgs e)
    {
        base.OnPointerMoved(e);
        var at = e.GetPosition(this);
        if (touches.ContainsKey(e.Pointer))
        {
            touches[e.Pointer] = at;
            if (pinch is { } before && touches.Count == 2)
            {
                var now = Fingers();
                var there = OnMap(before.Middle);
                var zoom = Math.Clamp(Zoom * now.Distance / before.Distance, Least, Most);
                Look(now.Middle.X - (there.X * zoom), now.Middle.Y - (there.Y * zoom), zoom);
                pinch = now;
                return;
            }
        }
        pointer = at;
        if (drag is null)
        {
            var hit = HitAt(at, e.Pointer.Type);
            if (hit != over)
            {
                over = hit;
                Cursor = CursorOf(hit);
                InvalidateVisual();
            }
            return;
        }
        if (drag.Pointer != e.Pointer)
        {
            return;
        }
        var far = e.Pointer.Type == PointerType.Touch ? 10 : 4;
        if (!drag.IsMoving && Point.Distance(at, drag.From) < far)
        {
            return;
        }
        hold.Stop();
        drag.IsMoving = true;
        Move(at, !e.KeyModifiers.HasFlag(KeyModifiers.Alt));
    }

    private static Cursor? CursorOf(FlowHit? hit) => hit switch
    {
        FlowHit.OnOut => new Cursor(StandardCursorType.Cross),
        FlowHit.OnNote { IsCorner: true } or FlowHit.OnGroup { IsCorner: true } => new Cursor(StandardCursorType.BottomRightCorner),
        FlowHit.OnWire => new Cursor(StandardCursorType.Hand),
        _ => null,
    };

    private void Move(Point at, bool snap)
    {
        var (right, down) = ((at.X - drag!.From.X) / Zoom, (at.Y - drag.From.Y) / Zoom);
        double To(double from, double by) => snap ? Math.Round((from + by) / Snap) * Snap : from + by;
        switch (drag.What)
        {
            case Way.Look:
                Look(drag.Looked.X + at.X - drag.From.X, drag.Looked.Y + at.Y - drag.From.Y, Zoom);
                return;
            case Way.Cards:
                var held = drag.Cards.FirstOrDefault(one => one.Card == drag.Card);
                if (held.Card is not null)
                {
                    MoveCards(To(held.X, right) - held.X, To(held.Y, down) - held.Y);
                }
                break;
            case Way.Note or Way.Group:
                var area = drag.Note?.Area ?? drag.Group!.Area;
                if (drag.IsCorner)
                {
                    drag.Area = area with { Width = Math.Max(To(area.Width, right), 80), Height = Math.Max(To(area.Height, down), 40) };
                }
                else
                {
                    drag.Area = area with { X = To(area.X, right), Y = To(area.Y, down) };
                    MoveCards(drag.Area.X - area.X, drag.Area.Y - area.Y);
                }
                break;
        }
        InvalidateVisual();
    }

    private void MoveCards(double right, double down)
    {
        if (drag!.Cards.Count > 0)
        {
            foreach (var (card, x, y) in drag.Cards)
            {
                (card.X, card.Y) = (x + right, y + down);
            }
            Forget();
        }
    }

    protected override void OnPointerReleased(PointerReleasedEventArgs e)
    {
        base.OnPointerReleased(e);
        if (touches.Remove(e.Pointer) && pinch is not null)
        {
            pinch = null;
            return;
        }
        if (drag is null || drag.Pointer != e.Pointer)
        {
            return;
        }
        pointer = e.GetPosition(this);
        var (done, there) = (drag, OnMap(pointer));
        wasMoved = done.IsMoving;
        if (!done.IsMoving)
        {
            End(back: true);
            Clicked(done);
            return;
        }
        switch (done.What)
        {
            case Way.Cards:
                model.Place(done.Cards.Select(one => one.Card));
                break;
            case Way.Box:
                var (from, to) = (OnMap(done.From), there);
                var box = new Area(Math.Min(from.X, to.X), Math.Min(from.Y, to.Y), Math.Abs(to.X - from.X), Math.Abs(to.Y - from.Y));
                model.Select(model.Map!.Cards.Where(card => Meet(box, card.X, card.Y, FlowCard.Width, card.Height)), more: true);
                break;
            case Way.Note:
                model.Frame(done.Note!, done.Area!);
                break;
            case Way.Group:
                model.Frame(done.Group!, done.Area!, [.. done.Cards.Select(one => one.Card)]);
                break;
            case Way.Wire:
                Connect(done.Card!, done.Way, there);
                break;
        }
        End(back: false);
    }

    /// <summary>A wire was let go: over a scene it leads there. Over nothing a new scene is made, or a wire that led somewhere is gone.</summary>
    private void Connect(FlowCard from, int way, Point there)
    {
        if (model.Map!.CardAt(there.X, there.Y, 12) is { } to)
        {
            model.Connect(from, way, to);
        }
        else if (way < from.Ways.Count && from.Ways[way].To is not null)
        {
            model.Cut(from.Id, from.Ways[way].Key);
        }
        else
        {
            model.AddScene(there.X, there.Y - FlowCard.In, from, way);
        }
    }

    private void Clicked(Drag what)
    {
        if (what.IsMenu)
        {
            OpenMenu(what.From);
        }
        else if (what.What == Way.Wire)
        {
            model.Select(what.Card!.Id);
        }
        else if (what is { Card: { } card, More: false })
        {
            model.Select(card.Id);
        }
        else if (what is { What: Way.Look, More: false })
        {
            model.Select((string?)null);
        }
    }

    protected override void OnDetachedFromVisualTree(VisualTreeAttachmentEventArgs e)
    {
        End(back: true);
        touches.Clear();
        (pinch, over) = (null, null);
        Repaint();
        base.OnDetachedFromVisualTree(e);
    }

    protected override void OnPointerCaptureLost(PointerCaptureLostEventArgs e)
    {
        base.OnPointerCaptureLost(e);
        if (touches.Remove(e.Pointer))
        {
            pinch = null;
        }
        if (drag?.Pointer == e.Pointer)
        {
            End(back: true);
        }
    }

    protected override void OnPointerExited(PointerEventArgs e)
    {
        base.OnPointerExited(e);
        if (over is not null && drag is null)
        {
            over = null;
            InvalidateVisual();
        }
    }

    /// <param name="back">Whether what was moved goes back to where it was.</param>
    private void End(bool back)
    {
        hold.Stop();
        if (drag is not { } done)
        {
            return;
        }
        if (back && done.IsMoving)
        {
            MoveCards(0, 0);
        }
        drag = null;
        done.Pointer.Capture(touches.ContainsKey(done.Pointer) ? this : null);
        Forget();
        InvalidateVisual();
        // Not before it is over: the canvas may be read at once.
        model.IsHeld = false;
    }

    protected override void OnPointerWheelChanged(PointerWheelEventArgs e)
    {
        base.OnPointerWheelChanged(e);
        const double Step = 60;
        if (e.KeyModifiers.HasFlag(KeyModifiers.Shift) || Math.Abs(e.Delta.X) > Math.Abs(e.Delta.Y))
        {
            var by = Math.Abs(e.Delta.X) > Math.Abs(e.Delta.Y) ? e.Delta.X : e.Delta.Y;
            Look(OffsetX + (by * Step), OffsetY, Zoom);
        }
        else
        {
            ZoomBy(Math.Pow(1.15, e.Delta.Y), e.GetPosition(this));
        }
        e.Handled = true;
    }

    /// <summary>Opens the menu for what is at a point.</summary>
    private void OpenMenu(Point at)
    {
        var hit = HitAt(at, PointerType.Mouse);
        if ((hit switch { FlowHit.OnCard one => one.Card, FlowHit.OnOut one => one.Card, _ => null }) is { } card && !model.Selected.Contains(card.Id))
        {
            model.Select(card.Id);
        }
        if (hit is FlowHit.OnOut { Card: var from, Way: var way } && (way == from.Ways.Count || from.Ways[way].To is null))
        {
            hit = new FlowHit.OnCard(from);
        }
        var there = OnMap(at);
        Offered?.Invoke(model.Offers(hit, there.X, there.Y), at);
    }

    /// <summary>Opens the menu for the scene that the keyboard is at, or for the canvas.</summary>
    internal void OpenMenu()
    {
        if (model.Current is { } card && model.Selected.Contains(card.Id))
        {
            Reveal(card);
            Offered?.Invoke(model.Offers(new FlowHit.OnCard(card), card.X, card.Y), OnScreen(card.X + 24, card.Y + 40));
        }
        else
        {
            var (middle, there) = (new Point(Bounds.Width / 2, Bounds.Height / 2), OnMap(new Point(Bounds.Width / 2, Bounds.Height / 2)));
            Offered?.Invoke(model.Offers(null, there.X, there.Y), middle);
        }
    }

    protected override void OnKeyDown(KeyEventArgs e)
    {
        base.OnKeyDown(e);
        if (e.Handled || (drag is { IsMoving: true } && e.Key != Key.Escape))
        {
            return;
        }
        var side = e.Key switch
        {
            Key.Left => PanelSide.Left,
            Key.Right => PanelSide.Right,
            Key.Up => PanelSide.Above,
            Key.Down => PanelSide.Below,
            _ => PanelSide.Inside,
        };
        e.Handled = true;
        switch (e.Key, e.KeyModifiers)
        {
            case (_, KeyModifiers.None) when side != PanelSide.Inside:
                model.Go(side);
                break;
            case (_, KeyModifiers.Shift) when side != PanelSide.Inside:
                var moved = model.Chosen.ToList();
                foreach (var card in moved)
                {
                    card.X += side == PanelSide.Left ? -Snap : side == PanelSide.Right ? Snap : 0;
                    card.Y += side == PanelSide.Above ? -Snap : side == PanelSide.Below ? Snap : 0;
                }
                model.Place(moved);
                break;
            case (Key.Enter, KeyModifiers.None) when model.Current is { } card:
                model.Open(card);
                break;
            case (Key.Delete or Key.Back, KeyModifiers.None):
                model.Remove();
                break;
            case (Key.Apps, _) or (Key.F10, KeyModifiers.Shift):
                OpenMenu();
                break;
            case (Key.Escape, KeyModifiers.None) when drag is not null:
                End(back: true);
                break;
            case (Key.Escape, KeyModifiers.None) when model.Selected.Count > 1 || model.Wire is not null:
                model.Select(model.Current?.Id);
                break;
            default:
                e.Handled = false;
                break;
        }
    }
}
