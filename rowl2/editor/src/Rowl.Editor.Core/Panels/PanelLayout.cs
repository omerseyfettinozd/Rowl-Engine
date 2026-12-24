// SPDX-License-Identifier: FSL-1.1-MIT
using System.Text.Json;
using System.Text.Json.Serialization;

namespace Rowl.Editor.Core.Panels;

/// <summary>
/// Where the panels are: a box with tabs, or two halves that are the same again. Nothing overlaps, there
/// is never an empty box, and every panel can go everywhere. A layout is never changed; a new one is made.
/// </summary>
[JsonDerivedType(typeof(TabsLayout), "tabs")]
[JsonDerivedType(typeof(SplitLayout), "split")]
public abstract record PanelLayout
{
    /// <summary>All panels, from the left top to the right bottom.</summary>
    [JsonIgnore]
    public abstract IEnumerable<string> Panels { get; }

    public string Save() => JsonSerializer.Serialize(this, LayoutJson.Default.PanelLayout);

    /// <summary>
    /// What was saved, without panels that are not there any more or are there twice; null if nothing
    /// is left or it cannot be read.
    /// </summary>
    public static PanelLayout? Load(string text, Func<string, bool> known)
    {
        try
        {
            var seen = new HashSet<string>();
            var saved = JsonSerializer.Deserialize(text, LayoutJson.Default.PanelLayout);
            return saved?.Only(panel => known(panel) && seen.Add(panel));
        }
        catch (Exception error) when (error is JsonException or NotSupportedException)
        {
            return null;
        }
    }

    /// <summary>Without a panel; null if it was the last one.</summary>
    public PanelLayout? Without(string panel) => Only(other => other != panel);

    /// <summary>
    /// Takes a panel, wherever it is, to another one: into the same box, or into a new one beside it.
    /// </summary>
    public PanelLayout Move(string panel, string target, PanelSide side)
    {
        // In the box of the target alone: nothing would be left there to go to.
        if (Without(panel) is not { } rest || !rest.Panels.Contains(target))
        {
            return this;
        }
        return rest.Put(panel, target, side);
    }

    /// <summary>To one side of all others.</summary>
    public PanelLayout MoveToEdge(string panel, PanelSide side)
    {
        if (side == PanelSide.Inside || !Panels.Contains(panel) || Without(panel) is not { } rest)
        {
            return this;
        }
        return rest.Beside(new TabsLayout(panel), side, side is PanelSide.Left or PanelSide.Above ? 0.3 : 0.7);
    }

    /// <summary>Puts a new panel beside another one, or into its box.</summary>
    public PanelLayout Add(string panel, string target, PanelSide side) => Panels.Contains(panel) ? this : Put(panel, target, side);

    /// <summary>The boxes of two panels change their places.</summary>
    public PanelLayout Swap(string panel, string other)
    {
        var (one, two) = (BoxOf(panel), BoxOf(other));
        return one is null || two is null || ReferenceEquals(one, two)
            ? this
            : Map(box => ReferenceEquals(box, one) ? two : ReferenceEquals(box, two) ? one : box);
    }

    /// <summary>The box that a panel is in.</summary>
    public TabsLayout? BoxOf(string panel) => Boxes(new Area(0, 0, 1, 1)).Select(box => box.Box).FirstOrDefault(box => box.Tabs.Contains(panel));

    /// <summary>Where every box is when all of them have this room.</summary>
    public abstract IEnumerable<(TabsLayout Box, Area Area)> Boxes(Area room);

    /// <summary>Puts a panel before another one of its box, or behind all with null.</summary>
    public PanelLayout Order(string panel, string? before)
    {
        if (panel == before || BoxOf(panel) is not { } box || before is not null && !box.Tabs.Contains(before))
        {
            return this;
        }
        var tabs = box.Tabs.Where(tab => tab != panel).ToList();
        tabs.Insert(before is null ? tabs.Count : tabs.IndexOf(before), panel);
        return Map(one => ReferenceEquals(one, box) ? new TabsLayout(tabs, box.Front) : one);
    }

    /// <summary>The smallest room in which every panel can be used.</summary>
    [JsonIgnore]
    public abstract (double Width, double Height) Least { get; }

    /// <summary>The box next to that of a panel, on the way to one side; of several the one with the longest common edge.</summary>
    public TabsLayout? Neighbour(string panel, PanelSide side, Area room)
    {
        var all = Boxes(room).ToList();
        var from = all.FirstOrDefault(box => box.Box.Tabs.Contains(panel)).Area;
        if (from is null)
        {
            return null;
        }
        const double Near = 1e-6;
        bool Touches(Area to) => side switch
        {
            PanelSide.Left => Math.Abs(to.Right - from.X) < Near,
            PanelSide.Right => Math.Abs(to.X - from.Right) < Near,
            PanelSide.Above => Math.Abs(to.Bottom - from.Y) < Near,
            PanelSide.Below => Math.Abs(to.Y - from.Bottom) < Near,
            _ => false,
        };
        double Common(Area to) => side is PanelSide.Left or PanelSide.Right
            ? Math.Min(to.Bottom, from.Bottom) - Math.Max(to.Y, from.Y)
            : Math.Min(to.Right, from.Right) - Math.Max(to.X, from.X);
        return all.Where(box => Touches(box.Area) && Common(box.Area) > Near).OrderByDescending(box => Common(box.Area)).FirstOrDefault().Box;
    }

    /// <summary>The nearest halves around a panel change between side by side and one above the other.</summary>
    public PanelLayout Turn(string panel) => Around(panel, _ => true, (split, _) => split with { Stacked = !split.Stacked }, new Area(0, 0, 1, 1)) ?? this;

    /// <summary>Moves the nearest edge that can go to the left and right, or up and down.</summary>
    public PanelLayout MoveEdge(string panel, bool stacked, double by, Area room) => Around(
        panel,
        split => split.Stacked == stacked,
        (split, area) => split with { Share = split.ShareIn(area, split.ShareIn(area) + (by / Math.Max(stacked ? area.Height : area.Width, 1))) },
        room) ?? this;

    /// <summary>Shows a panel in front of the others in its box.</summary>
    public abstract PanelLayout Show(string panel);

    /// <summary>Gives the first half of the split with these two neighbours another share.</summary>
    public abstract PanelLayout Resize(PanelLayout split, double share);

    internal abstract PanelLayout? Only(Func<string, bool> keep);

    internal abstract PanelLayout Put(string panel, string target, PanelSide side);

    internal abstract PanelLayout Map(Func<TabsLayout, TabsLayout> change);

    /// <summary>Changes the innermost halves around a panel that fit; null if there are none.</summary>
    internal abstract PanelLayout? Around(string panel, Func<SplitLayout, bool> fits, Func<SplitLayout, Area, SplitLayout> change, Area room);

    internal PanelLayout Beside(PanelLayout other, PanelSide side, double share = 0.5) => side switch
    {
        PanelSide.Left => new SplitLayout(false, share, other, this),
        PanelSide.Right => new SplitLayout(false, share, this, other),
        PanelSide.Above => new SplitLayout(true, share, other, this),
        _ => new SplitLayout(true, share, this, other),
    };
}

/// <summary>A place on the screen, in the units of the interface.</summary>
public sealed record Area(double X, double Y, double Width, double Height)
{
    [JsonIgnore]
    public double Right => X + Width;

    [JsonIgnore]
    public double Bottom => Y + Height;

    public bool Has(double x, double y) => x >= X && y >= Y && x < Right && y < Bottom;

    /// <summary>Moved, and made smaller if it must be, so that all of it is in the room.</summary>
    public Area Within(Area room)
    {
        var (width, height) = (Math.Min(Width, room.Width), Math.Min(Height, room.Height));
        return new(Math.Max(Math.Min(X, room.Right - width), room.X), Math.Max(Math.Min(Y, room.Bottom - height), room.Y), width, height);
    }

    /// <summary>The two parts of this room.</summary>
    public (Area First, Area Second) Split(bool stacked, double share) => stacked
        ? (this with { Height = Height * share }, this with { Y = Y + (Height * share), Height = Height * (1 - share) })
        : (this with { Width = Width * share }, this with { X = X + (Width * share), Width = Width * (1 - share) });
}

/// <summary>Where a panel goes, seen from another one.</summary>
public enum PanelSide
{
    /// <summary>Into the same box, behind the others.</summary>
    Inside,
    Left,
    Right,
    Above,
    Below,
}

/// <param name="Tabs">At least one.</param>
/// <param name="Front">The one that is seen.</param>
[method: JsonConstructor]
public sealed record TabsLayout(IReadOnlyList<string> Tabs, string Front) : PanelLayout
{
    public TabsLayout(params string[] tabs)
        : this(tabs, tabs[0])
    {
    }

    public override IEnumerable<string> Panels => Tabs;

    public override PanelLayout Show(string panel) => panel != Front && Tabs.Contains(panel) ? this with { Front = panel } : this;

    public override PanelLayout Resize(PanelLayout split, double share) => this;

    internal override PanelLayout? Only(Func<string, bool> keep)
    {
        var left = (Tabs ?? []).Where(keep).ToArray();
        return left.Length == 0 ? null : new TabsLayout(left, left.Contains(Front) ? Front : left[0]);
    }

    internal override PanelLayout Put(string panel, string target, PanelSide side)
    {
        if (!Tabs.Contains(target))
        {
            return this;
        }
        return side == PanelSide.Inside ? new TabsLayout([.. Tabs, panel], panel) : Beside(new TabsLayout(panel), side);
    }

    [JsonIgnore]
    public override (double Width, double Height) Least => (Desk.LeastWidth, Desk.LeastHeight);

    public override IEnumerable<(TabsLayout Box, Area Area)> Boxes(Area room) => [(this, room)];

    internal override PanelLayout Map(Func<TabsLayout, TabsLayout> change) => change(this);

    internal override PanelLayout? Around(
        string panel, Func<SplitLayout, bool> fits, Func<SplitLayout, Area, SplitLayout> change, Area room) => null;
}

/// <param name="Stacked">One above the other, not side by side.</param>
/// <param name="Share">How much of the room the first one has.</param>
public sealed record SplitLayout(bool Stacked, double Share, PanelLayout First, PanelLayout Second) : PanelLayout
{
    private const double Smallest = 0.1;

    [JsonIgnore]
    public override (double Width, double Height) Least
    {
        get
        {
            var (one, other) = (First.Least, Second.Least);
            return Stacked
                ? (Math.Max(one.Width, other.Width), one.Height + other.Height)
                : (one.Width + other.Width, Math.Max(one.Height, other.Height));
        }
    }

    /// <summary>How much the first one really gets: neither becomes too small as long as there is room for both.</summary>
    public double ShareIn(Area room) => ShareIn(room, Share);

    public double ShareIn(Area room, double wanted)
    {
        var (all, first, second) = Stacked
            ? (room.Height, First.Least.Height, Second.Least.Height)
            : (room.Width, First.Least.Width, Second.Least.Width);
        return first + second <= all ? Math.Max(Math.Min(Fit(wanted), 1 - (second / all)), first / all) : Fit(wanted);
    }

    /// <summary>All edges between boxes.</summary>
    public IEnumerable<(SplitLayout Split, Area Area)> Edges(Area room)
    {
        var (first, second) = room.Split(Stacked, ShareIn(room));
        return [(this, room), .. (First as SplitLayout)?.Edges(first) ?? [], .. (Second as SplitLayout)?.Edges(second) ?? []];
    }

    public override IEnumerable<string> Panels => First.Panels.Concat(Second.Panels);

    public override PanelLayout Show(string panel) =>
        (First.Show(panel), Second.Show(panel)) is var (first, second) && ReferenceEquals(first, First) && ReferenceEquals(second, Second)
            ? this
            : this with { First = first, Second = second };

    public override PanelLayout Resize(PanelLayout split, double share) => ReferenceEquals(split, this)
        ? this with { Share = Fit(share) }
        : this with { First = First.Resize(split, share), Second = Second.Resize(split, share) };

    internal override PanelLayout? Only(Func<string, bool> keep)
    {
        var (first, second) = (First?.Only(keep), Second?.Only(keep));
        return first is null ? second
            : second is null ? first
            : new SplitLayout(Stacked, Fit(Share), first, second);
    }

    internal override PanelLayout Put(string panel, string target, PanelSide side) =>
        this with { First = First.Put(panel, target, side), Second = Second.Put(panel, target, side) };

    public override IEnumerable<(TabsLayout Box, Area Area)> Boxes(Area room)
    {
        var (first, second) = room.Split(Stacked, ShareIn(room));
        return First.Boxes(first).Concat(Second.Boxes(second));
    }

    internal override PanelLayout Map(Func<TabsLayout, TabsLayout> change) =>
        this with { First = First.Map(change), Second = Second.Map(change) };

    internal override PanelLayout? Around(
        string panel, Func<SplitLayout, bool> fits, Func<SplitLayout, Area, SplitLayout> change, Area room)
    {
        var (first, second) = room.Split(Stacked, ShareIn(room));
        if (First.Panels.Contains(panel) && First.Around(panel, fits, change, first) is { } one)
        {
            return this with { First = one };
        }
        if (Second.Panels.Contains(panel) && Second.Around(panel, fits, change, second) is { } two)
        {
            return this with { Second = two };
        }
        return Panels.Contains(panel) && fits(this) ? change(this, room) : null;
    }

    internal static double Fit(double share) => double.IsNaN(share) ? 0.5 : Math.Clamp(share, Smallest, 1 - Smallest);
}

[JsonSourceGenerationOptions(PropertyNamingPolicy = JsonKnownNamingPolicy.SnakeCaseLower, WriteIndented = true)]
[JsonSerializable(typeof(PanelLayout))]
[JsonSerializable(typeof(Desk))]
internal sealed partial class LayoutJson : JsonSerializerContext;
