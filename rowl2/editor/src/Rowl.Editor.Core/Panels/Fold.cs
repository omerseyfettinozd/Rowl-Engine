// SPDX-License-Identifier: FSL-1.1-MIT
namespace Rowl.Editor.Core.Panels;

/// <summary>
/// A layout as it is seen where there is too little width for all of its columns, as on a tablet that
/// stands: the outer ones become tabs of the panel that the workspace is there for. The layout itself
/// stays as it was.
/// </summary>
/// <param name="Rest">What is still side by side.</param>
/// <param name="Main">The panel whose box has the others too; null if nothing had to go.</param>
/// <param name="Before">Panels that were on its left.</param>
/// <param name="After">Panels that were on its right.</param>
public sealed record Fold(PanelLayout? Rest, string? Main, IReadOnlyList<string> Before, IReadOnlyList<string> After)
{
    /// <summary>With more than this every layout is as the author made it, however narrow its columns are.</summary>
    private const double Enough = 1000;

    /// <summary>Less is not enough to work in.</summary>
    private const double Least = 380;

    public static Fold Of(PanelLayout? tiles, string? main, Area room)
    {
        ArgumentNullException.ThrowIfNull(room);
        var (before, after) = (new List<string>(), new List<string>());
        // Before it is on the screen nobody knows how much room there will be.
        var tight = room.Width is > 0 and < Enough;
        while (tight && main is not null && tiles is SplitLayout { Stacked: false } split
            && split.Boxes(room).FirstOrDefault(one => one.Box.Tabs.Contains(main)) is { Area.Width: < Least })
        {
            var isFirst = split.First.Panels.Contains(main);
            var (inner, outer) = isFirst ? (split.First, split.Second) : (split.Second, split.First);
            // Two columns stay two: there is nothing to win from hiding what belongs to the main one.
            if (inner is not SplitLayout { Stacked: false })
            {
                break;
            }
            if (isFirst)
            {
                after.InsertRange(0, outer.Panels);
            }
            else
            {
                before.AddRange(outer.Panels);
            }
            tiles = inner;
        }
        return new Fold(tiles, before.Count + after.Count > 0 ? main : null, before, after);
    }

    /// <summary>The boxes and where they are.</summary>
    /// <param name="focus">Where the author is; a panel that had to go is seen as long as they are there.</param>
    public IEnumerable<(TabsLayout Box, Area Area)> Boxes(Area room, string? focus) => (Rest?.Boxes(room) ?? []).Select(one =>
        Main is null || !one.Box.Tabs.Contains(Main)
            ? one
            : (new TabsLayout([.. Before, .. one.Box.Tabs, .. After], focus is not null && (Before.Contains(focus) || After.Contains(focus)) ? focus : one.Box.Front), one.Area));

    /// <summary>Whether the same panels are where they are in another one.</summary>
    public bool IsLike(Fold other)
    {
        ArgumentNullException.ThrowIfNull(other);
        return Main == other.Main && Before.SequenceEqual(other.Before) && After.SequenceEqual(other.After);
    }
}
