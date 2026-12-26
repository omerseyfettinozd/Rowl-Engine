// SPDX-License-Identifier: FSL-1.1-MIT
namespace Rowl.Editor.Core.Stage;

/// <summary>How several things are brought into line.</summary>
public enum LineUp
{
    Left,
    Middle,
    Right,
    Top,
    Center,
    Bottom,
    Across,
    Down,
}

public static class LineUps
{
    /// <summary>All of them with their words, in the order in which they are offered.</summary>
    public static IReadOnlyList<(LineUp How, string Name)> All { get; } =
    [
        (LineUp.Left, "Flow.LineLeft"), (LineUp.Middle, "Flow.LineMiddle"), (LineUp.Right, "Flow.LineRight"), (LineUp.Top, "Flow.LineTop"),
        (LineUp.Center, "Flow.LineCenter"), (LineUp.Bottom, "Flow.LineBottom"), (LineUp.Across, "Flow.SpreadAcross"), (LineUp.Down, "Flow.SpreadDown"),
    ];

    /// <summary>The way that each of them goes.</summary>
    /// <param name="least">The smallest room between two that are spread; less than nothing if they may cover each other.</param>
    public static IReadOnlyList<Spot> Ways(LineUp how, IReadOnlyList<Box> boxes, double least)
    {
        if (boxes.Count < 2)
        {
            return [.. boxes.Select(_ => default(Spot))];
        }
        var (left, top) = (boxes.Min(one => one.Left), boxes.Min(one => one.Top));
        var (right, bottom) = (boxes.Max(one => one.Right), boxes.Max(one => one.Bottom));
        if (how is not (LineUp.Across or LineUp.Down))
        {
            return
            [
                .. boxes.Select(one => how switch
                {
                    LineUp.Left => new Spot(left - one.Left, 0),
                    LineUp.Middle => new Spot(((left + right) / 2) - one.Middle.X, 0),
                    LineUp.Right => new Spot(right - one.Right, 0),
                    LineUp.Top => new Spot(0, top - one.Top),
                    LineUp.Center => new Spot(0, ((top + bottom) / 2) - one.Middle.Y),
                    _ => new Spot(0, bottom - one.Bottom),
                }),
            ];
        }
        var across = how == LineUp.Across;
        double Size(Box one) => across ? one.Width : one.Height;
        double From(Box one) => across ? one.Left : one.Top;
        var room = Math.Max(((across ? right - left : bottom - top) - boxes.Sum(Size)) / (boxes.Count - 1), least);
        var ways = new Spot[boxes.Count];
        var at = across ? left : top;
        // By their middles, so that a wide one that begins further left does not jump over a narrow one.
        foreach (var (one, index) in boxes.Select((one, index) => (one, index)).OrderBy(one => across ? one.one.Middle.X : one.one.Middle.Y))
        {
            var by = at - From(one);
            ways[index] = across ? new(by, 0) : new(0, by);
            at += Size(one) + room;
        }
        return ways;
    }
}
