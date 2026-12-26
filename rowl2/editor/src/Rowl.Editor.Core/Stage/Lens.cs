// SPDX-License-Identifier: FSL-1.1-MIT
namespace Rowl.Editor.Core.Stage;

/// <summary>Which part of a picture is seen, and how large. Without a zoom it is all of it, in the middle.</summary>
public sealed class Lens
{
    public const double Least = 0.25;
    public const double Most = 16;

    /// <summary>What of the picture is in the middle of the room, from 0 to 1.</summary>
    private Spot middle = new(0.5, 0.5);

    /// <summary>How many times larger than when all of it is seen.</summary>
    public double Zoom { get; private set; } = 1;

    public bool IsWhole => Zoom == 1 && middle == new Spot(0.5, 0.5);

    /// <summary>Something else is seen.</summary>
    public event Action? Changed;

    /// <summary>Where all of the picture is.</summary>
    /// <param name="edge">How much of the room stays free around a picture that is seen as a whole.</param>
    public Box Place(double width, double height, double shape, double edge)
    {
        var wide = Math.Max(Math.Min(width - (2 * edge), (height - (2 * edge)) * shape), 0) * Zoom;
        var high = wide / shape;
        var (left, top) = ((width / 2) - (middle.X * wide), (height / 2) - (middle.Y * high));
        return new(left, top, left + wide, top + high);
    }

    public void Fit() => Look(1, new(0.5, 0.5));

    /// <summary>Larger or smaller; what is at a place of the room stays there.</summary>
    /// <param name="now">Where the picture is now, as <see cref="Place"/> says.</param>
    public void ZoomTo(double zoom, Box now, Spot at, double width, double height)
    {
        zoom = Math.Clamp(zoom, Least, Most);
        // Whoever comes back to the whole picture by steps comes back exactly.
        if (Math.Abs(zoom - 1) < 0.02)
        {
            zoom = 1;
        }
        if (now.Width <= 0 || now.Height <= 0 || zoom == Zoom)
        {
            return;
        }
        if (zoom == 1)
        {
            Fit();
            return;
        }
        var part = zoom / Zoom;
        var (wide, high) = (now.Width * part, now.Height * part);
        var (left, top) = (at.X - ((at.X - now.Left) * part), at.Y - ((at.Y - now.Top) * part));
        Look(zoom, new(((width / 2) - left) / wide, ((height / 2) - top) / high));
    }

    /// <summary>The picture goes a way in the room.</summary>
    public void Move(Spot way, Box now)
    {
        if (now.Width > 0 && now.Height > 0)
        {
            Look(Zoom, middle - new Spot(way.X / now.Width, way.Y / now.Height));
        }
    }

    private void Look(double zoom, Spot at)
    {
        // Something of the picture is always in the middle, so that nobody loses it.
        at = new(Math.Clamp(at.X, 0, 1), Math.Clamp(at.Y, 0, 1));
        if ((zoom, at) != (Zoom, middle))
        {
            (Zoom, middle) = (zoom, at);
            Changed?.Invoke();
        }
    }
}
