// SPDX-License-Identifier: FSL-1.1-MIT
using System.Text.Json;
using System.Text.Json.Serialization;

namespace Rowl.Editor.Core.Panels;

/// <summary>A panel that lies above the others, or has a window of its own.</summary>
public sealed record LoosePanel(string Panel, Area Area);

/// <summary>Panels for one kind of work. The author goes from one workspace to another with one key.</summary>
/// <param name="Id">Stays the same when the name changes.</param>
/// <param name="Name">What the author called it; null for those that come with the editor.</param>
/// <param name="Tiles">The panels that share the room; null if there are none.</param>
/// <param name="Loose">The panels above those, the highest last.</param>
[method: JsonConstructor]
public sealed record Workspace(string Id, string? Name, PanelLayout? Tiles, IReadOnlyList<LoosePanel> Loose)
{
    public Workspace(string id, PanelLayout? tiles)
        : this(id, null, tiles, []) => Focus = tiles?.Panels.First();

    /// <summary>The panel that has all the room for a while.</summary>
    public string? Full { get; init; }

    /// <summary>The panel that was used last.</summary>
    public string? Focus { get; init; }

    [JsonIgnore]
    public IEnumerable<string> Panels => (Tiles?.Panels ?? []).Concat(Loose.Select(loose => loose.Panel));

    public bool Has(string panel) => Panels.Contains(panel);

    internal Workspace Without(string panel)
    {
        if (!Has(panel))
        {
            return this;
        }
        // Whoever closes a panel goes on in the one that was beside it.
        var next = Focus != panel ? Focus : Tiles?.BoxOf(panel)?.Tabs.FirstOrDefault(tab => tab != panel);
        var rest = this with
        {
            Tiles = Tiles?.Without(panel),
            Loose = [.. Loose.Where(loose => loose.Panel != panel)],
            Full = Full == panel ? null : Full,
        };
        return rest with { Focus = next ?? rest.Panels.FirstOrDefault() };
    }
}

/// <summary>
/// Where all panels are in all workspaces. Like a layout it is never changed; a new one is made. Asking
/// for something that cannot be done gives the same one back.
/// </summary>
/// <param name="Workspaces">At least one.</param>
/// <param name="Current">The workspace that is seen.</param>
/// <param name="Apart">Panels with windows of their own. They are seen beside every workspace and are in none.</param>
[method: JsonConstructor]
public sealed record Desk(IReadOnlyList<Workspace> Workspaces, string Current, IReadOnlyList<LoosePanel> Apart)
{
    /// <summary>Panels are useful down to this size.</summary>
    public const double LeastWidth = 260;
    public const double LeastHeight = 180;

    public Desk(params Workspace[] workspaces)
        : this(workspaces, workspaces[0].Id, [])
    {
    }

    [JsonIgnore]
    public Workspace Now => Workspaces.First(one => one.Id == Current);

    public bool IsApart(string panel) => Apart.Any(loose => loose.Panel == panel);

    /// <summary>Whether somebody can see a panel now.</summary>
    public bool IsSeen(string panel) =>
        IsApart(panel)
        || (Now.Full ?? panel) == panel
        && (Now.Loose.Any(loose => loose.Panel == panel) || Now.Tiles?.BoxOf(panel)?.Front == panel);

    /// <summary>The panel after the one that the author is in, or before it, of those that are seen; null if there is no other.</summary>
    public string? After(int by)
    {
        // Loose ones come to the front when they are used, and the way has to stay the same.
        var seen = (Now.Tiles?.Boxes(new Area(0, 0, 1, 1)).Select(box => box.Box.Front) ?? [])
            .Concat(Now.Loose.Select(loose => loose.Panel).Order(StringComparer.Ordinal)).Where(IsSeen).ToList();
        var at = Now.Focus is { } focus ? seen.IndexOf(focus) : -1;
        return seen.Count == 0 || seen.Count == 1 && at == 0 ? null : seen[at < 0 ? 0 : (at + by + seen.Count) % seen.Count];
    }

    public Desk GoTo(string workspace) => Workspaces.Any(one => one.Id == workspace) ? this with { Current = workspace } : this;

    /// <summary>A new workspace, which is seen at once.</summary>
    public Desk AddWorkspace(string name)
    {
        var number = 1;
        while (Workspaces.Any(one => one.Id == $"own-{number}"))
        {
            number++;
        }
        var added = new Workspace($"own-{number}", name, null, []);
        return this with { Workspaces = [.. Workspaces, added], Current = added.Id };
    }

    /// <summary>The last one stays.</summary>
    public Desk RemoveWorkspace(string workspace)
    {
        var at = Workspaces.ToList().FindIndex(one => one.Id == workspace);
        if (at < 0 || Workspaces.Count == 1)
        {
            return this;
        }
        List<Workspace> left = [.. Workspaces.Where(one => one.Id != workspace)];
        return this with { Workspaces = left, Current = Current == workspace ? left[Math.Min(at, left.Count - 1)].Id : Current };
    }

    public Desk Rename(string workspace, string name) => string.IsNullOrWhiteSpace(name)
        ? this
        : this with { Workspaces = [.. Workspaces.Select(one => one.Id == workspace ? one with { Name = name.Trim() } : one)] };

    /// <summary>The author does something in this panel.</summary>
    public Desk FocusOn(string panel)
    {
        if (!Now.Has(panel) || Now.Focus == panel && IsSeen(panel) && (Now.Loose.Count == 0 || Now.Loose[^1].Panel == panel || Now.Loose.All(one => one.Panel != panel)))
        {
            return this;
        }
        return With(Now with
        {
            Focus = panel,
            Full = Now.Full is null || Now.Full == panel ? Now.Full : null,
            Tiles = Now.Tiles?.Show(panel),
            // The one that is used lies above the others.
            Loose = [.. Now.Loose.OrderBy(loose => loose.Panel == panel)],
        });
    }

    /// <summary>
    /// Shows a panel. One that is not there yet shares the room of the one that was used last, on its
    /// longer side; without enough room for both it goes into the same box.
    /// </summary>
    public Desk Open(string panel, Area room)
    {
        if (IsApart(panel))
        {
            return this;
        }
        return Now.Has(panel) ? FocusOn(panel) : With(Tile(Now, panel, room));
    }

    /// <summary>Shows a panel in the box of another one.</summary>
    public Desk OpenIn(string panel, string target) => Now.Has(panel) || IsApart(panel)
        ? Move(panel, target, PanelSide.Inside)
        : WithTiles(tiles => tiles.Add(panel, target, PanelSide.Inside)).FocusOn(panel);

    /// <summary>Takes a panel away here, or closes its window.</summary>
    public Desk Close(string panel) =>
        (this with { Apart = [.. Apart.Where(loose => loose.Panel != panel)] }).With(Now.Without(panel));

    /// <summary>Takes a panel to another one, from wherever it is.</summary>
    public Desk Move(string panel, string target, PanelSide side)
    {
        if (panel == target && Now.Tiles?.BoxOf(panel) is { Tabs.Count: > 1 } && side != PanelSide.Inside)
        {
            // Out of its box, beside those that stay there.
            target = Now.Tiles.BoxOf(panel)!.Tabs.First(tab => tab != panel);
        }
        if (panel == target || Now.Tiles?.Panels.Contains(target) != true)
        {
            return this;
        }
        return Fetch(panel, now => now with { Tiles = now.Tiles!.Add(panel, target, side) });
    }

    /// <summary>Among the tabs of a box, before one of them or behind all.</summary>
    public Desk MoveToTab(string panel, string target, string? before)
    {
        if (Now.Tiles?.BoxOf(target) is not { } box || before is not null && !box.Tabs.Contains(before))
        {
            return this;
        }
        var desk = box.Tabs.Contains(panel) ? this : Move(panel, target, PanelSide.Inside);
        return desk.WithTiles(tiles => tiles.Order(panel, before)).FocusOn(panel);
    }

    /// <summary>To one side of all others.</summary>
    public Desk MoveToEdge(string panel, PanelSide side)
    {
        if (side == PanelSide.Inside)
        {
            return this;
        }
        return Fetch(panel, now => now with
        {
            Tiles = now.Tiles?.Beside(new TabsLayout(panel), side, side is PanelSide.Left or PanelSide.Above ? 0.3 : 0.7) ?? new TabsLayout(panel),
        });
    }

    /// <summary>The boxes of two panels change their places.</summary>
    public Desk Swap(string panel, string other) => WithTiles(tiles => tiles.Swap(panel, other));

    /// <summary>Takes a panel to another workspace. The author stays where they are.</summary>
    public Desk Send(string panel, string workspace, Area room)
    {
        if (workspace == Current || !Now.Has(panel) || Workspaces.FirstOrDefault(one => one.Id == workspace) is not { } there)
        {
            return this;
        }
        return (there.Has(panel) ? this : With(Tile(there, panel, room))).With(Now.Without(panel));
    }

    /// <summary>Above the others, at this place.</summary>
    public Desk Loosen(string panel, Area area) => Fetch(panel, now => now with { Loose = [.. now.Loose, new LoosePanel(panel, Sized(area))] });

    /// <summary>Back among the others.</summary>
    public Desk Fasten(string panel, Area room)
    {
        if (Now.Loose.All(loose => loose.Panel != panel) && !IsApart(panel))
        {
            return this;
        }
        var desk = Close(panel);
        return desk.With(Tile(desk.Now, panel, room));
    }

    /// <summary>Into a window of its own. It is in no workspace then, because it cannot be at two places.</summary>
    public Desk SetApart(string panel, Area area) => this with
    {
        Workspaces = [.. Workspaces.Select(one => one.Without(panel))],
        Apart = [.. Apart.Where(loose => loose.Panel != panel), new LoosePanel(panel, Sized(area))],
    };

    /// <summary>A panel above the others, or its window, is somewhere else or has another size.</summary>
    public Desk Place(string panel, Area area)
    {
        LoosePanel One(LoosePanel loose) => loose.Panel == panel ? loose with { Area = Sized(area) } : loose;
        return IsApart(panel)
            ? this with { Apart = [.. Apart.Select(One)] }
            : With(Now with { Loose = [.. Now.Loose.Select(One)] });
    }

    /// <summary>Gives a panel all the room, or takes it back.</summary>
    public Desk ToggleFull(string panel) => Now.Has(panel)
        ? FocusOn(panel).With(FocusOn(panel).Now with { Full = Now.Full == panel ? null : panel })
        : this;

    public Desk LeaveFull() => Now.Full is null ? this : With(Now with { Full = null });

    public Desk Turn(string panel) => WithTiles(tiles => tiles.Turn(panel));

    public Desk MoveEdge(string panel, bool stacked, double by, Area room) => WithTiles(tiles => tiles.MoveEdge(panel, stacked, by, room));

    public Desk Resize(PanelLayout split, double share) => WithTiles(tiles => tiles.Resize(split, share));

    /// <summary>The panel that is seen next to this one.</summary>
    public string? Neighbour(string panel, PanelSide side, Area room) => Now.Tiles?.Neighbour(panel, side, room)?.Front;

    public string Save() => JsonSerializer.Serialize(this, LayoutJson.Default.Desk);

    /// <summary>
    /// What was saved, without panels that are not there any more or are there twice; null if it cannot
    /// be read.
    /// </summary>
    public static Desk? Load(string text, Func<string, bool> known)
    {
        Desk? saved;
        try
        {
            saved = JsonSerializer.Deserialize(text, LayoutJson.Default.Desk);
        }
        catch (Exception error) when (error is JsonException or NotSupportedException)
        {
            return null;
        }
        var ids = new HashSet<string>();
        var apart = new HashSet<string>();
        List<LoosePanel> Loose(IEnumerable<LoosePanel?>? all, HashSet<string> seen) =>
            [.. (all ?? []).Where(loose => loose is { Panel: not null, Area: not null } && known(loose.Panel) && seen.Add(loose.Panel))
                .Select(loose => loose! with { Area = Sized(loose.Area) })];
        var own = Loose(saved?.Apart, apart);
        List<Workspace> workspaces = [.. (saved?.Workspaces ?? []).Where(one => one is { Id: not null } && ids.Add(one.Id)).Select(one =>
        {
            var seen = new HashSet<string>(apart);
            var read = one with { Tiles = one.Tiles?.Only(panel => known(panel) && seen.Add(panel)), Loose = Loose(one.Loose, seen) };
            return read with
            {
                Full = read.Full is { } full && read.Has(full) ? full : null,
                Focus = read.Focus is { } focus && read.Has(focus) ? focus : read.Panels.FirstOrDefault(),
            };
        })];
        return workspaces.Count == 0
            ? null
            : new Desk(workspaces, ids.Contains(saved!.Current ?? "") ? saved.Current! : workspaces[0].Id, own);
    }

    /// <summary>Takes a panel away, wherever it is, and puts it into this workspace in another way.</summary>
    private Desk Fetch(string panel, Func<Workspace, Workspace> put)
    {
        if (!Now.Has(panel) && !IsApart(panel))
        {
            return this;
        }
        var desk = Close(panel);
        return desk.With(put(desk.Now) with { Focus = panel, Full = null });
    }

    private static Workspace Tile(Workspace there, string panel, Area room)
    {
        if (there.Tiles is not { } tiles)
        {
            return there with { Tiles = new TabsLayout(panel), Focus = panel, Full = null };
        }
        var beside = there.Focus is { } focus && tiles.BoxOf(focus) is not null ? focus : tiles.Panels.First();
        var area = tiles.Boxes(room).First(box => box.Box.Tabs.Contains(beside)).Area;
        var (across, down) = (area.Width >= 2 * LeastWidth, area.Height >= 2 * LeastHeight);
        var side = across && (area.Width >= area.Height || !down) ? PanelSide.Right : down ? PanelSide.Below : PanelSide.Inside;
        return there with { Tiles = tiles.Add(panel, beside, side), Focus = panel, Full = null };
    }

    private static Area Sized(Area area)
    {
        static double Real(double value) => double.IsFinite(value) ? value : 0;
        return new(Real(area.X), Real(area.Y), Math.Max(Real(area.Width), LeastWidth), Math.Max(Real(area.Height), LeastHeight));
    }

    private Desk With(Workspace workspace) =>
        this with { Workspaces = [.. Workspaces.Select(one => one.Id == workspace.Id ? workspace : one)] };

    private Desk WithTiles(Func<PanelLayout, PanelLayout> change) =>
        Now.Tiles is { } tiles && change(tiles) is var next && !ReferenceEquals(next, tiles) ? With(Now with { Tiles = next }) : this;
}
