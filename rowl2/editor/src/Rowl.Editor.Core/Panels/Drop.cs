// SPDX-License-Identifier: FSL-1.1-MIT
namespace Rowl.Editor.Core.Panels;

/// <summary>Where a panel goes that somebody lets go of here.</summary>
/// <param name="Target">The panel it goes to; null for one side of all of them.</param>
/// <param name="Mark">The room it will have.</param>
public sealed record Drop(string? Target, PanelSide Side, Area Mark)
{
    /// <summary>The tab that it goes before.</summary>
    public string? Before { get; init; }

    private const double Edge = 14;

    /// <summary>
    /// At the outermost edge a panel goes beside all others; near an edge of a box beside that; in the
    /// middle, or on the tabs, into the box. Null if it would stay where it is.
    /// </summary>
    /// <param name="strip">How high the tabs are.</param>
    public static Drop? At(Desk desk, string panel, Area room, double x, double y, double strip)
    {
        if (x < room.X || y < room.Y || x >= room.Right || y >= room.Bottom)
        {
            return null;
        }
        if (desk.Now.Tiles is not { } tiles)
        {
            return new Drop(null, PanelSide.Right, room);
        }
        if (Nearest((x - room.X) / Edge, (room.Right - x) / Edge, (y - room.Y) / Edge, (room.Bottom - y) / Edge, 1) is { } outer
            && tiles.Panels.Any(other => other != panel))
        {
            return new Drop(null, outer, Part(room, outer, 0.3));
        }
        var (box, area) = tiles.Boxes(room).First(one => x < one.Area.Right && y < one.Area.Bottom);
        var (top, height) = (area.Y + strip, Math.Max(area.Height - strip, 1));
        var side = y < top
            ? PanelSide.Inside
            : Nearest((x - area.X) / area.Width, (area.Right - x) / area.Width, (y - top) / height, (area.Bottom - y) / height, 0.25)
                ?? PanelSide.Inside;
        var own = box.Tabs.Contains(panel);
        return own && (y >= top && side == PanelSide.Inside || box.Tabs.Count == 1)
            ? null
            : new Drop(own ? box.Tabs.First(tab => tab != panel) : box.Front, side, Part(area, side, 0.5));
    }

    /// <summary>Does it.</summary>
    public Desk Do(Desk desk, string panel) => Target is null ? desk.MoveToEdge(panel, Side)
        : Side == PanelSide.Inside ? desk.MoveToTab(panel, Target, Before)
        : desk.Move(panel, Target, Side);

    private static PanelSide? Nearest(double left, double right, double above, double below, double limit)
    {
        var (side, least) = new[] { (PanelSide.Left, left), (PanelSide.Right, right), (PanelSide.Above, above), (PanelSide.Below, below) }
            .MinBy(one => one.Item2);
        return least < limit ? side : null;
    }

    private static Area Part(Area area, PanelSide side, double share) => side switch
    {
        PanelSide.Left => area.Split(false, share).First,
        PanelSide.Right => area.Split(false, 1 - share).Second,
        PanelSide.Above => area.Split(true, share).First,
        PanelSide.Below => area.Split(true, 1 - share).Second,
        _ => area,
    };
}
