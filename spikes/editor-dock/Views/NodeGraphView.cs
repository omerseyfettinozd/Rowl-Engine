using System;
using System.Collections.Generic;
using Avalonia;
using Avalonia.Controls;
using Avalonia.Input;
using Avalonia.Media;
using EditorDockSpike.Bench;

namespace EditorDockSpike.Views;

/// <summary>
/// NodeGraphView'un sade kopyası: ızgara üstünde 160 düğüm ve eğri bağlantılar, sürükleyerek kaydırma.
/// Sürükleme ölçümünde her karede yeniden çizilir; çizim yükü gerçekçi olsun diye bilerek dolu.
/// </summary>
public sealed class NodeGraphView : Control
{
    private readonly List<Rect> _nodes = new();
    private readonly List<(int From, int To)> _links = new();
    private Vector _pan;
    private Point? _dragFrom;

    private static readonly IBrush Bg = new SolidColorBrush(Color.Parse("#1B1D22"));
    private static readonly IPen Grid = new Pen(new SolidColorBrush(Color.Parse("#2A2D34")), 1);
    private static readonly IBrush NodeFill = new SolidColorBrush(Color.Parse("#2E3440"));
    private static readonly IBrush NodeHead = new SolidColorBrush(Color.Parse("#4F8CFF"));
    private static readonly IPen NodeBorder = new Pen(new SolidColorBrush(Color.Parse("#5A6272")), 1);
    private static readonly IPen Link = new Pen(new SolidColorBrush(Color.Parse("#9AA5B8")), 2);
    private static readonly Typeface Face = new("Inter");

    public NodeGraphView()
    {
        ViewCounters.RecordConstructed("graph");
        ClipToBounds = true;
        Focusable = true;
        var rng = new Random(7);
        for (int i = 0; i < 160; i++)
            _nodes.Add(new Rect(40 + (i % 16) * 190 + rng.Next(30), 40 + (i / 16) * 130 + rng.Next(30), 150, 80));
        for (int i = 1; i < _nodes.Count; i++)
            _links.Add((rng.Next(Math.Max(0, i - 20), i), i));
    }

    protected override void OnPointerPressed(PointerPressedEventArgs e) { _dragFrom = e.GetPosition(this); e.Pointer.Capture(this); }
    protected override void OnPointerReleased(PointerReleasedEventArgs e) { _dragFrom = null; e.Pointer.Capture(null); }

    protected override void OnPointerMoved(PointerEventArgs e)
    {
        if (_dragFrom is not { } from) return;
        var p = e.GetPosition(this);
        _pan += p - from;
        _dragFrom = p;
        InvalidateVisual();
    }

    public override void Render(DrawingContext ctx)
    {
        var b = new Rect(Bounds.Size);
        ctx.FillRectangle(Bg, b);
        double ox = _pan.X % 24, oy = _pan.Y % 24;
        for (double x = ox; x < b.Width; x += 24) ctx.DrawLine(Grid, new Point(x, 0), new Point(x, b.Height));
        for (double y = oy; y < b.Height; y += 24) ctx.DrawLine(Grid, new Point(0, y), new Point(b.Width, y));

        using (ctx.PushTransform(Matrix.CreateTranslation(_pan)))
        {
            foreach (var (from, to) in _links)
            {
                var a = _nodes[from]; var c = _nodes[to];
                var s = new Point(a.Right, a.Center.Y); var t = new Point(c.Left, c.Center.Y);
                var geo = new StreamGeometry();
                using (var g = geo.Open())
                {
                    g.BeginFigure(s, false);
                    g.CubicBezierTo(s + new Vector(60, 0), t - new Vector(60, 0), t);
                }
                ctx.DrawGeometry(null, Link, geo);
            }
            for (int i = 0; i < _nodes.Count; i++)
            {
                var r = _nodes[i];
                ctx.DrawRectangle(NodeFill, NodeBorder, r, 6, 6);
                ctx.DrawRectangle(NodeHead, null, new Rect(r.X, r.Y, r.Width, 22), 6, 6);
                var text = new FormattedText($"Düğüm {i}", System.Globalization.CultureInfo.CurrentCulture, FlowDirection.LeftToRight, Face, 12, Brushes.White);
                ctx.DrawText(text, new Point(r.X + 8, r.Y + 4));
            }
        }
    }
}
