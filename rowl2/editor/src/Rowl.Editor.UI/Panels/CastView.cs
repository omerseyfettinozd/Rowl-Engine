// SPDX-License-Identifier: FSL-1.1-MIT
using System.Diagnostics;
using Avalonia;
using Avalonia.Automation;
using Avalonia.Automation.Peers;
using Avalonia.Controls;
using Avalonia.Media;
using Avalonia.Threading;
using Rowl.Editor.Core.Cast;

namespace Rowl.Editor.UI.Panels;

/// <summary>
/// The layers of a character above each other, as the game shows them. A small one stands still; a large one
/// speaks, blinks and moves.
/// </summary>
internal sealed class CastView : Control
{
    /// <summary>More pictures of one sequence are not kept at the same time.</summary>
    private const int MostFrames = 120;

    private readonly Func<string, string> fileOf;
    private readonly bool isLarge;
    private readonly Stopwatch clock = Stopwatch.StartNew();
    private readonly DispatcherTimer timer = new() { Interval = TimeSpan.FromMilliseconds(33) };
    private Dictionary<string, Picture> pictures = [];
    private IReadOnlyList<Look> looks = [];
    private int turn;
    private bool isLoading;

    public CastView(Func<string, string> fileOf, bool isLarge)
    {
        (this.fileOf, this.isLarge) = (fileOf, isLarge);
        ClipToBounds = true;
        AutomationProperties.SetAccessibilityView(this, AccessibilityView.Raw);
        timer.Tick += (_, _) => InvalidateVisual();
    }

    public Manner Manner { get; private set; } = Manner.Plain;

    public bool Speaks { get; private set; }

    /// <summary>Whether all its pictures are there.</summary>
    public bool IsReady { get; private set; }

    public void Show(IReadOnlyList<Look> looks, Manner manner, bool speaks)
    {
        var isSame = this.looks.SequenceEqual(looks);
        (this.looks, Manner, Speaks) = (looks, manner, speaks);
        if (!isSame)
        {
            Refresh();
        }
        Run();
        InvalidateVisual();
    }

    /// <summary>Reads the pictures again; they may be other ones now.</summary>
    public async void Refresh()
    {
        var own = ++turn;
        (IsReady, isLoading) = (false, true);
        var wanted = looks.SelectMany(ImagesOf).Distinct().ToList();
        // Many of them have to be smaller, or they would not fit into a phone.
        var width = !isLarge ? Thumbs.Small : wanted.Count > 24 ? 320 : 1000;
        var next = new Dictionary<string, Picture>();
        foreach (var (asset, picture) in wanted.Zip(await Task.WhenAll(wanted.Select(asset => Thumbs.LoadAsync(fileOf(asset), () => own == turn, width)))))
        {
            if (picture is not null)
            {
                next[asset] = picture;
            }
        }
        if (own == turn)
        {
            (pictures, IsReady, isLoading) = (next, true, false);
            InvalidateVisual();
        }
    }

    private IEnumerable<string> ImagesOf(Look look)
    {
        if (!isLarge)
        {
            return [look.At(0, speaks: false).Image];
        }
        var frames = look.Book is { IsSheet: false } book
            ? Enumerable.Range(0, Math.Min(book.Frames, MostFrames)).Select(frame => Book.FileOf(look.Image, frame)) : [look.Image];
        return frames.Concat(look.Talk).Concat(look.Blink);
    }

    protected override void OnAttachedToVisualTree(VisualTreeAttachmentEventArgs e)
    {
        base.OnAttachedToVisualTree(e);
        Run();
        if (!IsReady && !isLoading && looks.Count > 0)
        {
            Refresh();
        }
    }

    protected override void OnDetachedFromVisualTree(VisualTreeAttachmentEventArgs e)
    {
        base.OnDetachedFromVisualTree(e);
        timer.Stop();
        (turn, isLoading) = (turn + 1, false);
    }

    private void Run()
    {
        var moves = isLarge && TopLevel.GetTopLevel(this) is not null
            && looks.Any(look => look.Moves || (Speaks && (look.Talk.Count > 1 || Manner.Bob != 0)));
        if (moves != timer.IsEnabled)
        {
            timer.IsEnabled = moves;
        }
    }

    private Size? SizeOf(Look look)
    {
        if (!pictures.TryGetValue(look.At(0, speaks: false).Image, out var picture))
        {
            return null;
        }
        var (columns, rows) = look.Book is { IsSheet: true } book ? (Math.Max(book.Columns, 1), Math.Max(book.Rows, 1)) : (1, 1);
        return new Size(picture.Size.Width / columns, picture.Size.Height / rows);
    }

    public override void Render(DrawingContext context)
    {
        // Every layer begins at the same corner.
        var whole = default(Rect);
        foreach (var look in looks)
        {
            if (SizeOf(look) is { } size)
            {
                whole = whole.Union(new Rect(new Point(look.X, look.Y), size));
            }
        }
        if (whole.Width <= 0 || whole.Height <= 0 || Bounds.Width <= 0 || Bounds.Height <= 0)
        {
            return;
        }
        var room = isLarge ? Bounds.Size * 0.92 : Bounds.Size;
        // A small picture is not blown up.
        var scale = Math.Min(Math.Min(room.Width / whole.Width, room.Height / whole.Height), isLarge ? 2 : double.MaxValue);
        var seconds = isLarge ? clock.Elapsed.TotalSeconds : 0;
        var up = Speaks ? Manner.Bob * Math.Abs(Math.Sin(seconds * Manner.BobSpeed * Math.PI)) : 0;
        var middle = new Point(Bounds.Width / 2, Bounds.Height / 2);
        var all = Matrix.CreateTranslation(-whole.Center.X, -whole.Center.Y) * Matrix.CreateScale(scale * Manner.Scale, scale * Manner.Scale)
            * Matrix.CreateTranslation(middle.X + (Manner.X * scale), middle.Y + ((Manner.Y - up) * scale));
        using var moved = context.PushTransform(all);
        using var faint = context.PushOpacity(Manner.Opacity);
        var tint = Core.Theme.Rgba.Parse(Manner.Tint) is { } color ? Avalonia.Media.Color.Parse(color.ToString()) : Colors.White;
        foreach (var look in looks)
        {
            var (image, cell) = look.At(seconds, Speaks);
            var still = pictures.GetValueOrDefault(look.Image);
            if ((pictures.GetValueOrDefault(image) ?? still) is not { } picture || SizeOf(look) is not { } size)
            {
                continue;
            }
            var source = new Rect(picture.Bitmap.Size);
            if (cell is { } at && look.Book is { } book)
            {
                var (columns, rows) = (Math.Max(book.Columns, 1), Math.Max(book.Rows, 1));
                var one = new Size(source.Width / columns, source.Height / rows);
                source = new Rect(at % columns * one.Width, at / columns % rows * one.Height, one.Width, one.Height);
            }
            else
            {
                size = new Size(picture.Size.Width, picture.Size.Height);
            }
            var area = new Rect(new Point(look.X, look.Y), size);
            using var solid = context.PushOpacity(look.Opacity);
            context.DrawImage(picture.Bitmap, source, area);
            if (tint != Colors.White)
            {
                // The game multiplies the colors; this comes near to it.
                var (most, least) = (Math.Max(tint.R, Math.Max(tint.G, tint.B)), Math.Min(tint.R, Math.Min(tint.G, tint.B)));
                using var only = context.PushOpacityMask(new ImageBrush(picture.Bitmap) { SourceRect = new RelativeRect(source, RelativeUnit.Absolute), Stretch = Stretch.Fill }, area);
                context.FillRectangle(new SolidColorBrush(Colors.Black, 1 - (most / 255.0)), area);
                context.FillRectangle(new SolidColorBrush(tint, (most - least) / 510.0), area);
            }
        }
    }
}
