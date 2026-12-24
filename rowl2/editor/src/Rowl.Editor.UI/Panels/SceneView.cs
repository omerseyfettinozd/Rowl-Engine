// SPDX-License-Identifier: FSL-1.1-MIT
using Avalonia;
using Avalonia.Controls;
using Avalonia.Media;
using Avalonia.Media.Imaging;
using Avalonia.Platform;
using Rowl.Editor.Core.ViewModels;

namespace Rowl.Editor.UI.Panels;

/// <summary>
/// Where a scene is seen. On Android the engine will draw into a surface of its own; everywhere else the
/// picture is copied (ADR 0008).
/// </summary>
public interface ISceneView
{
    Control Control { get; }

    /// <summary>A new picture will be on the screen with the next frame.</summary>
    event Action? Shown;
}

/// <summary>Shows a copy of the picture of the engine, as large as there is room, in the shape of the game.</summary>
[System.Diagnostics.CodeAnalysis.SuppressMessage(
    "Design", "CA1001", Justification = "A control has no end; the last picture goes away with it.")]
public sealed class CopySceneView : Control, ISceneView
{
    private readonly SceneViewModel model;
    private WriteableBitmap? picture;

    public CopySceneView(SceneViewModel model)
    {
        this.model = model;
        ClipToBounds = true;
        // The game looks the same wherever the editor is read from.
        FlowDirection = FlowDirection.LeftToRight;
        model.PictureReady += Take;
        model.PropertyChanged += (_, what) =>
        {
            if (what.PropertyName == nameof(SceneViewModel.Shape))
            {
                Measure();
            }
        };
    }

    public event Action? Shown;

    public Control Control => this;

    public override void Render(DrawingContext context)
    {
        if (picture is not null)
        {
            context.DrawImage(picture, Place(Bounds.Size));
        }
    }

    protected override void OnSizeChanged(SizeChangedEventArgs e)
    {
        base.OnSizeChanged(e);
        Measure();
    }

    protected override void OnAttachedToVisualTree(VisualTreeAttachmentEventArgs e)
    {
        base.OnAttachedToVisualTree(e);
        Measure();
    }

    /// <summary>The largest place in the middle that has the shape of the game.</summary>
    private Rect Place(Size room)
    {
        var width = Math.Min(room.Width, room.Height * model.Shape);
        return new Rect(room).CenterRect(new Rect(0, 0, width, width / model.Shape));
    }

    private void Measure()
    {
        // Behind another panel nothing has to be drawn.
        if (TopLevel.GetTopLevel(this) is { } window)
        {
            var place = Place(Bounds.Size).Size * window.RenderScaling;
            model.Resize((int)Math.Round(place.Width), (int)Math.Round(place.Height));
        }
    }

    private unsafe void Take(int width, int height, ReadOnlyMemory<byte> pixels)
    {
        if (width == 0 || height == 0)
        {
            picture?.Dispose();
            picture = null;
        }
        else
        {
            var size = new PixelSize(width, height);
            if (picture?.PixelSize != size)
            {
                picture?.Dispose();
                picture = new WriteableBitmap(size, new Vector(96, 96), PixelFormat.Rgba8888, AlphaFormat.Opaque);
            }
            using var target = picture.Lock();
            var row = width * 4;
            for (var line = 0; line < height; line++)
            {
                var to = new Span<byte>((byte*)target.Address + ((long)line * target.RowBytes), row);
                pixels.Span.Slice(line * row, row).CopyTo(to);
            }
        }
        InvalidateVisual();
        Shown?.Invoke();
    }
}

/// <summary>The picture of the scene, or why there is none.</summary>
internal sealed class ScenePanel : Panel
{
    public ScenePanel(SceneViewModel model, ISceneView view)
    {
        var notice = new TextBlock
        {
            Text = model.Notice,
            Margin = new Thickness(8),
            TextWrapping = TextWrapping.Wrap,
            VerticalAlignment = Avalonia.Layout.VerticalAlignment.Bottom,
        };
        model.PropertyChanged += (_, what) =>
        {
            if (what.PropertyName == nameof(SceneViewModel.Notice))
            {
                notice.Text = model.Notice;
            }
        };
        Children.AddRange([view.Control, notice]);
    }
}
