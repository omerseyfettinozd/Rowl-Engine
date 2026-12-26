// SPDX-License-Identifier: FSL-1.1-MIT
using Rowl.Editor.Core.Models;

namespace Rowl.Editor.Core.Stage;

/// <summary>A place in the picture of the game or in the scene, or a way from one to another.</summary>
public readonly record struct Spot(double X, double Y)
{
    public double Length => Math.Sqrt((X * X) + (Y * Y));

    public static Spot operator +(Spot one, Spot other) => new(one.X + other.X, one.Y + other.Y);

    public static Spot operator -(Spot one, Spot other) => new(one.X - other.X, one.Y - other.Y);

    public static Spot operator *(Spot one, double by) => new(one.X * by, one.Y * by);

    /// <summary>Turned clockwise around the beginning.</summary>
    public Spot Turned(double degrees)
    {
        var (sin, cos) = Math.SinCos(degrees * Math.PI / 180);
        return new((X * cos) - (Y * sin), (X * sin) + (Y * cos));
    }

    /// <summary>Its direction, in degrees.</summary>
    public double Angle => Math.Atan2(Y, X) * 180 / Math.PI;
}

/// <summary>Moves places: the six numbers that the engine gives.</summary>
public readonly record struct Shift(double A, double B, double C, double D, double E, double F)
{
    public static Shift Of(IReadOnlyList<double> numbers) =>
        numbers is [var a, var b, var c, var d, var e, var f] ? new(a, b, c, d, e, f) : new(1, 0, 0, 1, 0, 0);

    public Spot Of(Spot at) => new((A * at.X) + (C * at.Y) + E, (B * at.X) + (D * at.Y) + F);

    /// <summary>What way in the beginning leads to this one; none if everything is seen as one point.</summary>
    public Spot Back(Spot way)
    {
        var all = (A * D) - (B * C);
        return Math.Abs(all) < 1e-9 ? default : new(((D * way.X) - (C * way.Y)) / all, ((A * way.Y) - (B * way.X)) / all);
    }
}

/// <summary>An object in the picture.</summary>
public sealed class Thing
{
    public Thing(PlacedObject placed)
    {
        Id = placed.Id;
        Area = placed.Area is [var x, var y, var width, var height] ? new Placement(x, y, width, height) : new Placement(0, 0, 0, 0);
        (Shown, Camera) = (Shift.Of(placed.Shown), Shift.Of(placed.Camera));
        (IsVisible, IsSized) = (placed.Visible, placed.Sized);
        var (right, bottom) = (Area.X + Area.Width, Area.Y + Area.Height);
        Corners = [Shown.Of(new(Area.X, Area.Y)), Shown.Of(new(right, Area.Y)), Shown.Of(new(right, bottom)), Shown.Of(new(Area.X, bottom))];
    }

    public string Id { get; }

    /// <summary>Its box as it is written.</summary>
    public Placement Area { get; }

    public Shift Shown { get; }

    public Shift Camera { get; }

    public bool IsVisible { get; }

    public bool IsSized { get; }

    /// <summary>In the picture: left top, right top, right bottom and left bottom, before it was turned.</summary>
    public IReadOnlyList<Spot> Corners { get; }

    public Spot Middle => (Corners[0] + Corners[2]) * 0.5;

    public double Left => Corners.Min(at => at.X);

    public double Top => Corners.Min(at => at.Y);

    public double Right => Corners.Max(at => at.X);

    public double Bottom => Corners.Max(at => at.Y);

    /// <summary>Whether a place is on it.</summary>
    public bool Has(Spot at)
    {
        // It is on the same side of every edge.
        var (left, right) = (false, false);
        for (var corner = 0; corner < 4; corner++)
        {
            var (from, to) = (Corners[corner], Corners[(corner + 1) % 4]);
            var side = ((to.X - from.X) * (at.Y - from.Y)) - ((to.Y - from.Y) * (at.X - from.X));
            (left, right) = (left || side < 0, right || side > 0);
        }
        // Something without any size is nowhere.
        return left != right;
    }

    /// <summary>Whether nothing of a picture is seen beside it: a background.</summary>
    public bool Covers(double width, double height) =>
        Has(new(1, 1)) && Has(new(width - 1, 1)) && Has(new(width - 1, height - 1)) && Has(new(1, height - 1));
}

/// <summary>A box in the picture that stands upright.</summary>
public readonly record struct Box(double Left, double Top, double Right, double Bottom)
{
    public double Width => Right - Left;

    public double Height => Bottom - Top;

    public Spot Middle => new((Left + Right) / 2, (Top + Bottom) / 2);

    public IReadOnlyList<Spot> Corners => [new(Left, Top), new(Right, Top), new(Right, Bottom), new(Left, Bottom)];

    public static Box Of(Thing thing) => new(thing.Left, thing.Top, thing.Right, thing.Bottom);

    /// <summary>The one around all of them; there has to be one at least.</summary>
    public static Box Around(IReadOnlyCollection<Thing> things) =>
        new(things.Min(one => one.Left), things.Min(one => one.Top), things.Max(one => one.Right), things.Max(one => one.Bottom));

    public bool Meets(Box other) => Left < other.Right && other.Left < Right && Top < other.Bottom && other.Top < Bottom;
}

/// <summary>Where somebody has taken hold of something.</summary>
/// <param name="X">-1 at the left edge, 1 at the right one, 0 between them.</param>
/// <param name="Y">-1 at the upper edge, 1 at the lower one, 0 between them.</param>
public readonly record struct Grip(GripKind Kind, int X = 0, int Y = 0)
{
    public static Grip Move { get; } = new(GripKind.Move);

    public static Grip Turn { get; } = new(GripKind.Turn);

    public bool IsCorner => X != 0 && Y != 0;
}

public enum GripKind
{
    Move,
    Size,
    Turn,
}

/// <summary>Where an object is, as it is written: its box is scaled and turned around the middle.</summary>
public sealed record Placement(double X, double Y, double Width, double Height, double Scale = 1, double Rotation = 0)
{
    /// <summary>Nothing may become smaller; nobody could take hold of it again.</summary>
    private const double Smallest = 8;

    public Placement Moved(Spot way) => this with { X = X + way.X, Y = Y + way.Y };

    /// <summary>Turned by so many degrees; close to a quarter it stays there.</summary>
    /// <param name="steps">Only every 15 degrees.</param>
    public Placement Turned(double by, bool steps)
    {
        var angle = Rotation + by;
        var quarter = Math.Round(angle / 90) * 90;
        return TurnedTo(steps ? Math.Round(angle / 15) * 15 : Math.Abs(angle - quarter) < 3 ? quarter : angle);
    }

    /// <summary>From -180 to 180, but what somebody wrote by hand is not changed for that.</summary>
    private Placement TurnedTo(double angle) => this with { Rotation = angle - (Math.Round(angle / 360) * 360) };

    /// <summary>How much smaller it can still become.</summary>
    public double Least => Math.Min(Smallest / Math.Max(Math.Min(Width, Height) * Scale, 1e-3), 1);

    /// <summary>One of several that are moved, sized and turned as if they were one picture.</summary>
    public Placement Together(Spot way, double part, double turned, bool scales)
    {
        var sized = part == 1 ? this : Pinched(default, part, 0, scales, turns: false);
        return (turned == 0 ? sized : sized.TurnedTo(sized.Rotation + turned)).Moved(way);
    }

    /// <summary>An edge or a corner is somewhere else now; the one across from it stays where it is.</summary>
    /// <param name="way">How far, in the scene.</param>
    /// <param name="keeps">Whether its shape stays.</param>
    /// <param name="scales">Whether it is the scale that changes and not the size.</param>
    public Placement Sized(Grip grip, Spot way, bool keeps, bool scales)
    {
        var (wide, high) = (Width * Scale, Height * Scale);
        if (wide <= 0 || high <= 0)
        {
            return this;
        }
        // As if it was not turned.
        var local = way.Turned(-Rotation);
        var (newWide, newHigh) = (wide + (grip.X * local.X), high + (grip.Y * local.Y));
        if (keeps || scales)
        {
            var (across, down) = (grip.X * wide, grip.Y * high);
            var part = 1 + (((local.X * across) + (local.Y * down)) / ((across * across) + (down * down)));
            part = Math.Max(part, Smallest / Math.Min(wide, high));
            (newWide, newHigh) = (wide * part, high * part);
        }
        (newWide, newHigh) = (Math.Max(newWide, Smallest), Math.Max(newHigh, Smallest));
        var middle = new Spot(X + (Width / 2), Y + (Height / 2))
            + new Spot(grip.X * (newWide - wide) / 2, grip.Y * (newHigh - high) / 2).Turned(Rotation);
        var sized = scales
            ? this with { Scale = Scale * newWide / wide }
            : this with { Width = newWide / Scale, Height = newHigh / Scale };
        return sized with { X = middle.X - (sized.Width / 2), Y = middle.Y - (sized.Height / 2) };
    }

    /// <summary>Two fingers: farther apart, turned and somewhere else.</summary>
    public Placement Pinched(Spot way, double part, double turned, bool scales, bool turns)
    {
        part = Math.Max(part, Least);
        var sized = scales
            ? this with { Scale = Scale * part }
            : this with { Width = Width * part, Height = Height * part, X = X + (Width * (1 - part) / 2), Y = Y + (Height * (1 - part) / 2) };
        return (turns ? sized.Turned(turned, steps: false) : sized).Moved(way);
    }
}

/// <summary>A line that something stands at exactly.</summary>
public readonly record struct Guide(bool IsUpright, double At);

/// <summary>Things that are moved stop where others end or have their middle.</summary>
public static class Snap
{
    /// <summary>The way that something goes, and the lines it stands at then.</summary>
    /// <param name="moved">What is moved, as one box.</param>
    /// <param name="reach">How far away a line is still felt.</param>
    public static (Spot Way, IReadOnlyList<Guide> Guides) To(Box moved, Spot way, IEnumerable<Thing> others, double width, double height, double reach)
    {
        List<double> upright = [0, width / 2, width];
        List<double> level = [0, height / 2, height];
        foreach (var other in others.Where(other => other.IsVisible))
        {
            upright.AddRange([other.Left, (other.Left + other.Right) / 2, other.Right]);
            level.AddRange([other.Top, (other.Top + other.Bottom) / 2, other.Bottom]);
        }
        var (right, across) = Nearest(moved.Left + way.X, moved.Right + way.X, upright, reach);
        var (down, along) = Nearest(moved.Top + way.Y, moved.Bottom + way.Y, level, reach);
        return (way + new Spot(right, down), [.. across.Select(at => new Guide(true, at)), .. along.Select(at => new Guide(false, at))]);
    }

    private static (double By, IEnumerable<double> At) Nearest(double low, double high, List<double> lines, double reach)
    {
        double[] own = [low, (low + high) / 2, high];
        var by = own.SelectMany(at => lines.Select(line => line - at)).MinBy(Math.Abs);
        return Math.Abs(by) > reach ? (0, []) : (by, lines.Where(line => own.Any(at => Math.Abs(line - at - by) < 0.01)).Distinct());
    }
}
