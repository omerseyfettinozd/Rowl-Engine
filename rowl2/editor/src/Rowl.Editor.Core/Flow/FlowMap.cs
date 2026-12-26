// SPDX-License-Identifier: FSL-1.1-MIT
using System.Text.Json.Nodes;
using Rowl.Editor.Core.Models;
using Rowl.Editor.Core.Panels;

namespace Rowl.Editor.Core.Flow;

/// <summary>A way out of a scene: an option that players choose, or how the scene goes on by itself.</summary>
/// <param name="Key">What <see cref="Script.SceneScript"/> knows it by.</param>
public sealed record FlowWay(string Key, bool IsOption, string Text, string? To, string? When);

/// <summary>A scene on the canvas. It is as high as it has ways out, so nobody has to measure texts.</summary>
public sealed class FlowCard(FlowScene scene, string chapter, IReadOnlyList<FlowWay> ways)
{
    public const double Width = 240;
    public const double Head = 92;
    public const double Row = 28;
    public const double Foot = 28;

    /// <summary>Where wires come in, from the top.</summary>
    public const double In = 20;

    public string Id => scene.Id;

    public string Title => scene.Title;

    public string Begins => scene.Begins ?? "";

    public int Lines => scene.Lines;

    public string ChapterId => scene.Chapter;

    public string Chapter { get; } = chapter;

    public IReadOnlyList<FlowWay> Ways { get; } = ways;

    public double X { get; set; }

    public double Y { get; set; }

    /// <summary>Whether the author has put it there. The others stand where there is room.</summary>
    public bool IsPlaced { get; init; }

    /// <summary>One of <see cref="FlowMap.Colors"/>, or what somebody wrote.</summary>
    public string? Color { get; init; }

    public bool IsStart { get; init; }

    /// <summary>Whether players can come here.</summary>
    public bool IsReached { get; internal set; }

    public double Height { get; } = Head + (ways.Count * Row) + Foot;

    public Area Area => new(X, Y, Width, Height);

    /// <summary>Where the wire of a way begins; the way after the last one is a new one.</summary>
    public (double X, double Y) Out(int way) => (X + Width, Y + Head + (way * Row) + ((way < Ways.Count ? Row : Foot) / 2));
}

/// <summary>A wire from a way out of a scene to another scene.</summary>
public readonly record struct FlowWire(FlowCard From, int Way, FlowCard To)
{
    public FlowWay Out => From.Ways[Way];
}

/// <summary>A frame around scenes that belong together. Whoever moves it moves what is in it.</summary>
/// <param name="Id">Null when somebody wrote it without one; then only its place in the list is known.</param>
public sealed record FlowGroup(string? Id, int At, string Title, string? Color, Area Area);

public sealed record FlowNote(string? Id, int At, string Text, string? Color, Area Area);

/// <summary>What is at a point of the canvas.</summary>
public abstract record FlowHit
{
    public sealed record OnCard(FlowCard Card) : FlowHit;

    /// <summary>Where a wire begins; with the number of ways of the card it is a new one.</summary>
    public sealed record OnOut(FlowCard Card, int Way) : FlowHit;

    public sealed record OnWire(FlowWire Wire) : FlowHit;

    public sealed record OnNote(FlowNote Note, bool IsCorner) : FlowHit;

    /// <summary>The title of a group or its corner; what is inside of it is the canvas.</summary>
    public sealed record OnGroup(FlowGroup Group, bool IsCorner) : FlowHit;
}

/// <param name="At">Its place in the list; the first engine gave some no id.</param>
/// <param name="What">The scenes as they were copied.</param>
public sealed record FlowTemplate(string? Id, int At, string Name, JsonObject What);

/// <summary>The whole story on a canvas: where everything is, and what leads where.</summary>
public sealed class FlowMap
{
    /// <summary>The names of the colors that a scene, a group or a note can have.</summary>
    public static IReadOnlyList<string> Colors { get; } = ["blue", "green", "yellow", "orange", "red", "purple", "pink", "gray"];

    public const double GroupTitle = 28;
    private const double Across = 90;
    private const double Down = 28;

    /// <summary>What is on the canvas is in this file of the project, and not in the game.</summary>
    public const string File = ".rowl-editor/layout.json";

    private readonly Dictionary<string, FlowCard> byId;

    public FlowMap(StoryFlow flow)
    {
        var chapters = flow.Chapters.ToDictionary(chapter => chapter.Id, chapter => chapter.Title);
        var canvas = flow.Canvas;
        var places = canvas?["scenes"] as JsonObject;
        Cards =
        [
            .. flow.Scenes.Select(scene =>
            {
                var place = places?[scene.Id] as JsonObject;
                var (x, y) = (Number(place, "x"), Number(place, "y"));
                return new FlowCard(scene, chapters.GetValueOrDefault(scene.Chapter) ?? "",
                [
                    .. scene.Options.Select(option => new FlowWay(option.Id, true, option.Text ?? "", option.To, option.When)),
                    .. scene.Next.Select(edge => new FlowWay(edge.Id, false, "", edge.To, edge.When)),
                ])
                {
                    X = x ?? 0, Y = y ?? 0, IsPlaced = x is not null && y is not null, Color = Text(place, "color"), IsStart = scene.Id == flow.Start,
                };
            }),
        ];
        byId = Cards.ToDictionary(card => card.Id);
        Wires =
        [
            .. from card in Cards
               from way in Enumerable.Range(0, card.Ways.Count)
               let to = card.Ways[way].To is { } id ? byId.GetValueOrDefault(id) : null
               where to is not null
               select new FlowWire(card, way, to),
        ];
        Reach();
        PlaceRest();
        Groups = Listed(canvas, "groups", (at, json) => new FlowGroup(IdOf(json), at, Text(json, "title") ?? "", Text(json, "color"), Around(json)));
        Notes = Listed(canvas, "notes", (at, json) => new FlowNote(IdOf(json), at, Text(json, "text") ?? "", Text(json, "color"), AreaOf(json, 200, 100)));
        Templates = Listed(canvas, "templates", (at, json) => new FlowTemplate(IdOf(json), at, Text(json, "name") ?? "", json["what"] as JsonObject ?? []));
    }

    /// <summary>In the order in which players come to them.</summary>
    public IReadOnlyList<FlowCard> Cards { get; }

    public IReadOnlyList<FlowWire> Wires { get; }

    public IReadOnlyList<FlowGroup> Groups { get; }

    public IReadOnlyList<FlowNote> Notes { get; }

    /// <summary>Scenes that the author keeps to begin others with.</summary>
    public IReadOnlyList<FlowTemplate> Templates { get; }

    public FlowCard? Find(string? id) => id is null ? null : byId.GetValueOrDefault(id);

    /// <summary>Everything that is on the canvas.</summary>
    public Area? Bounds => Around([.. Cards.Select(card => card.Area), .. Groups.Select(group => group.Area), .. Notes.Select(note => note.Area)]);

    public static Area? Around(IReadOnlyCollection<Area> areas)
    {
        if (areas.Count == 0)
        {
            return null;
        }
        var (left, top) = (areas.Min(area => area.X), areas.Min(area => area.Y));
        return new Area(left, top, areas.Max(area => area.Right) - left, areas.Max(area => area.Bottom) - top);
    }

    /// <summary>What is at a point.</summary>
    /// <param name="near">How far beside a small thing still counts; a finger needs more than a mouse.</param>
    public FlowHit? At(double x, double y, double near)
    {
        for (var at = Cards.Count - 1; at >= 0; at--)
        {
            var card = Cards[at];
            if (x < card.X - near || x > card.X + FlowCard.Width + near || y < card.Y - near || y > card.Y + card.Height + near)
            {
                continue;
            }
            for (var way = 0; way <= card.Ways.Count; way++)
            {
                var (outX, outY) = card.Out(way);
                if (Math.Abs(outX - x) <= near && Math.Abs(outY - y) <= Math.Min(near, FlowCard.Row / 2))
                {
                    return new FlowHit.OnOut(card, way);
                }
            }
            if (card.Area.Has(x, y))
            {
                return new FlowHit.OnCard(card);
            }
        }
        if (Notes.LastOrDefault(note => note.Area.Has(x, y)) is { } note)
        {
            return new FlowHit.OnNote(note, IsCorner(note.Area));
        }
        foreach (var wire in Wires)
        {
            if (Curve.Of(wire).IsNear(x, y, near / 2))
            {
                return new FlowHit.OnWire(wire);
            }
        }
        return Groups.LastOrDefault(group => IsCorner(group.Area) || (group.Area.Has(x, y) && y < group.Area.Y + GroupTitle)) is { } group
            ? new FlowHit.OnGroup(group, IsCorner(group.Area))
            : null;

        bool IsCorner(Area area) => Math.Abs(area.Right - x) <= near && Math.Abs(area.Bottom - y) <= near;
    }

    /// <summary>The scene at a point, or right beside it.</summary>
    public FlowCard? CardAt(double x, double y, double near = 0) => Cards.LastOrDefault(card =>
        x >= card.X - near && x <= card.X + FlowCard.Width + near && y >= card.Y - near && y <= card.Y + card.Height + near);

    /// <summary>The nearest scene in a direction, for the arrow keys.</summary>
    public FlowCard? Beside(FlowCard from, PanelSide side)
    {
        var (x, y) = Middle(from);
        return Cards.Where(card => card != from).Select(card =>
        {
            var (otherX, otherY) = Middle(card);
            var (right, down) = (otherX - x, otherY - y);
            var (ahead, aside) = side switch
            {
                PanelSide.Left => (-right, down),
                PanelSide.Right => (right, down),
                PanelSide.Above => (-down, right),
                _ => (down, right),
            };
            return (Card: card, Ahead: ahead, Far: ahead + (2 * Math.Abs(aside)));
        }).Where(one => one.Ahead > 1).OrderBy(one => one.Far).Select(one => one.Card).FirstOrDefault();

        static (double X, double Y) Middle(FlowCard card) => (card.X + (FlowCard.Width / 2), card.Y + (card.Height / 2));
    }

    /// <summary>The scenes whose middle is in a frame.</summary>
    public IEnumerable<FlowCard> In(Area area) => Cards.Where(card => area.Has(card.X + (FlowCard.Width / 2), card.Y + (card.Height / 2)));

    /// <summary>A free place for something of this height: this one, or the next one below.</summary>
    public (double X, double Y) Free(double x, double y, double height) => (x, FreeAmong(Cards, x, y, height));

    private static double FreeAmong(IEnumerable<FlowCard> cards, double x, double y, double height)
    {
        foreach (var card in cards.Where(card => card.X < x + FlowCard.Width + Down && card.X + FlowCard.Width + Down > x).OrderBy(card => card.Y))
        {
            if (card.Y < y + height + Down && card.Y + card.Height + Down > y)
            {
                y = card.Y + card.Height + Down;
            }
        }
        return y;
    }

    /// <summary>Which scenes players can come to.</summary>
    private void Reach()
    {
        var open = new Stack<FlowCard>(Cards.Where(card => card.IsStart));
        while (open.TryPop(out var card))
        {
            if (!card.IsReached)
            {
                card.IsReached = true;
                foreach (var way in card.Ways)
                {
                    if (Find(way.To) is { IsReached: false } next)
                    {
                        open.Push(next);
                    }
                }
            }
        }
    }

    /// <summary>What the author has not put anywhere stands behind the scene that leads to it, or else below everything.</summary>
    private void PlaceRest()
    {
        var there = Cards.Where(card => card.IsPlaced).ToList();
        if (there.Count == 0)
        {
            foreach (var (card, x, y) in Tidy())
            {
                (card.X, card.Y) = (x, y);
            }
            return;
        }
        if (there.Count == Cards.Count)
        {
            return;
        }
        var before = Wires.ToLookup(wire => wire.To, wire => wire.From);
        var known = there.ToHashSet();
        var bottom = there.Max(card => card.Y + card.Height);
        foreach (var card in Cards.Where(card => !card.IsPlaced))
        {
            var from = before[card].FirstOrDefault(known.Contains);
            var (x, y) = from is not null
                ? (from.X + FlowCard.Width + Across, from.Y)
                : (there.Min(other => other.X), bottom + (2 * Down));
            (card.X, card.Y) = (x, FreeAmong(there, x, y, card.Height));
            there.Add(card);
            known.Add(card);
            bottom = Math.Max(bottom, card.Y + card.Height);
        }
    }

    /// <summary>
    /// Where the scenes would stand if everything went from the left to the right: each one behind all that
    /// lead to it, and beside those. A long story goes on in the next line, as a text does.
    /// </summary>
    public IReadOnlyList<(FlowCard Card, double X, double Y)> Tidy()
    {
        var next = Wires.Where(wire => wire.From != wire.To).ToLookup(wire => wire.From, wire => wire.To);
        var (back, order) = InOrder(next);
        var before = Wires.Where(wire => wire.From != wire.To && !back.Contains((wire.From, wire.To))).ToLookup(wire => wire.To);
        var layer = new Dictionary<FlowCard, int>();
        foreach (var card in order)
        {
            layer[card] = before[card].Select(wire => layer[wire.From] + 1).DefaultIfEmpty(0).Max();
        }
        var all = new List<(FlowCard, double, double)>(Cards.Count);
        var top = 0.0;
        foreach (var part in Parts())
        {
            top = PlacePart(part, layer, before, top, all) + (3 * Down);
        }
        return all;
    }

    private static double PlacePart(
        List<FlowCard> part, Dictionary<FlowCard, int> layer, ILookup<FlowCard, FlowWire> before, double top,
        List<(FlowCard Card, double X, double Y)> all)
    {
        const int Least = 12;
        var layers = part.GroupBy(card => layer[card]).OrderBy(group => group.Key).ToList();
        var columns = Math.Max(Least, (int)Math.Ceiling(Math.Sqrt(part.Count * 1.5)));
        var where = new Dictionary<FlowCard, double>();
        for (var first = 0; first < layers.Count; first += columns)
        {
            var band = layers.Skip(first).Take(columns).ToList();
            var (least, most) = (double.MaxValue, 0.0);
            var here = new List<(FlowCard Card, double X, double Y)>();
            for (var column = 0; column < band.Count; column++)
            {
                // Beside the scenes that lead here and in the order of their ways, so that few wires cross and
                // what follows one after the other stands on one line.
                double Wanted(FlowCard card) => before[card].Where(wire => where.ContainsKey(wire.From))
                    .Select(wire => where[wire.From] + ((wire.Way - ((wire.From.Ways.Count - 1) / 2.0)) * FlowCard.Row)).DefaultIfEmpty(0).Average();
                var bottom = double.MinValue;
                foreach (var (card, wanted) in band[column].Select(card => (card, Wanted(card))).OrderBy(one => one.Item2).ToList())
                {
                    var y = Math.Max(wanted, bottom);
                    where[card] = y;
                    here.Add((card, column * (FlowCard.Width + Across), y));
                    bottom = y + card.Height + Down;
                    (least, most) = (Math.Min(least, y), Math.Max(most, y + card.Height));
                }
            }
            all.AddRange(here.Select(one => (one.Card, one.X, one.Y - least + top)));
            top += most - least + (2 * Down);
            // What stands in the next line does not follow the height of this one.
            where.Clear();
        }
        return top;
    }

    /// <summary>The ways that lead back to where players were already, and the scenes so that each follows all that lead to it.</summary>
    private (HashSet<(FlowCard, FlowCard)> Back, List<FlowCard> Order) InOrder(ILookup<FlowCard, FlowCard> next)
    {
        var back = new HashSet<(FlowCard, FlowCard)>();
        var (open, done, order) = (new HashSet<FlowCard>(), new HashSet<FlowCard>(), new List<FlowCard>(Cards.Count));
        foreach (var first in Cards)
        {
            if (done.Contains(first))
            {
                continue;
            }
            var way = new Stack<(FlowCard Card, IEnumerator<FlowCard> Next)>();
            Enter(first);
            while (way.TryPeek(out var here))
            {
                if (!here.Next.MoveNext())
                {
                    way.Pop();
                    open.Remove(here.Card);
                    done.Add(here.Card);
                    order.Add(here.Card);
                }
                else if (open.Contains(here.Next.Current))
                {
                    back.Add((here.Card, here.Next.Current));
                }
                else if (!done.Contains(here.Next.Current))
                {
                    Enter(here.Next.Current);
                }
            }

            void Enter(FlowCard card)
            {
                open.Add(card);
                way.Push((card, next[card].GetEnumerator()));
            }
        }
        order.Reverse();
        return (back, order);
    }

    /// <summary>The scenes that belong together because something leads from one to the other.</summary>
    private IEnumerable<List<FlowCard>> Parts()
    {
        var near = Wires.SelectMany(wire => new[] { (wire.From, wire.To), (From: wire.To, To: wire.From) }).ToLookup(one => one.Item1, one => one.Item2);
        var seen = new HashSet<FlowCard>();
        foreach (var first in Cards.Where(card => !seen.Contains(card)))
        {
            var (part, open) = (new List<FlowCard>(), new Stack<FlowCard>([first]));
            while (open.TryPop(out var card))
            {
                if (seen.Add(card))
                {
                    part.Add(card);
                    foreach (var other in near[card])
                    {
                        open.Push(other);
                    }
                }
            }
            yield return part;
        }
    }

    /// <summary>The frame of a group; one that came from the first engine only knows its scenes.</summary>
    private Area Around(JsonObject json)
    {
        if (Number(json, "x") is not null && Number(json, "width") is not null)
        {
            return AreaOf(json, 400, 300);
        }
        const double Room = 24;
        var inside = (json["scenes"] as JsonArray)?.Select(id => Find(id is JsonValue value && value.TryGetValue<string>(out var text) ? text : null)).OfType<FlowCard>().ToList() ?? [];
        return Around([.. inside.Select(card => card.Area)]) is { } area
            ? new Area(area.X - Room, area.Y - Room - GroupTitle, area.Width + (2 * Room), area.Height + (2 * Room) + GroupTitle)
            : AreaOf(json, 400, 300);
    }

    private static Area AreaOf(JsonObject json, double width, double height) =>
        new(Number(json, "x") ?? 0, Number(json, "y") ?? 0, Math.Max(Number(json, "width") ?? width, 40), Math.Max(Number(json, "height") ?? height, 40));

    private static List<T> Listed<T>(JsonObject? canvas, string name, Func<int, JsonObject, T> read) =>
        canvas?[name] is JsonArray list ? [.. list.Select((json, at) => (json, at)).Where(one => one.json is JsonObject).Select(one => read(one.at, (JsonObject)one.json!))] : [];

    /// <summary>The first engine counted them, so their ids are numbers.</summary>
    internal static string? IdOf(JsonObject json) => json["id"]?.ToJsonString();

    private static double? Number(JsonObject? json, string name) =>
        json?[name] is JsonValue value && value.TryGetValue<double>(out var number) && double.IsFinite(number) ? number : null;

    private static string? Text(JsonObject? json, string name) =>
        json?[name] is JsonValue value && value.TryGetValue<string>(out var text) ? text : null;
}

/// <summary>The line of a wire: it leaves to the right and comes in from the left.</summary>
public readonly record struct Curve(double X, double Y, double FirstX, double SecondX, double ToX, double ToY)
{
    public static Curve Of(FlowWire wire)
    {
        var (x, y) = wire.From.Out(wire.Way);
        return Of(x, y, wire.To.X, wire.To.Y + FlowCard.In);
    }

    public static Curve Of(double x, double y, double toX, double toY)
    {
        var bend = Math.Clamp(Math.Abs(toX - x) / 2, 40, 200);
        return new Curve(x, y, x + bend, toX - bend, toX, toY);
    }

    public Area Area
    {
        get
        {
            var (left, right) = (Math.Min(Math.Min(X, ToX), SecondX), Math.Max(Math.Max(X, ToX), FirstX));
            return new Area(left, Math.Min(Y, ToY), right - left, Math.Abs(ToY - Y));
        }
    }

    public (double X, double Y) At(double part)
    {
        var rest = 1 - part;
        var (a, b, c, d) = (rest * rest * rest, 3 * rest * rest * part, 3 * rest * part * part, part * part * part);
        return ((a * X) + (b * FirstX) + (c * SecondX) + (d * ToX), ((a + b) * Y) + ((c + d) * ToY));
    }

    public bool IsNear(double x, double y, double near)
    {
        // There are thousands of them, and most are somewhere else.
        if (y < Math.Min(Y, ToY) - near || y > Math.Max(Y, ToY) + near
            || x < Math.Min(Math.Min(X, ToX), SecondX) - near || x > Math.Max(Math.Max(X, ToX), FirstX) + near)
        {
            return false;
        }
        const int Parts = 24;
        // It goes only up or only down, so just the parts at this height can be near.
        var (one, other) = (PartAt(y - near), PartAt(y + near));
        var first = Y == ToY ? 0 : (int)(Math.Min(one, other) * Parts);
        var last = Y == ToY ? Parts : Math.Min(Parts, (int)(Math.Max(one, other) * Parts) + 1);
        var before = At((double)first / Parts);
        for (var part = first + 1; part <= last; part++)
        {
            var next = At((double)part / Parts);
            if (y >= Math.Min(before.Y, next.Y) - near && y <= Math.Max(before.Y, next.Y) + near && Away(x, y, before, next) <= near * near)
            {
                return true;
            }
            before = next;
        }
        return false;
    }

    /// <summary>How far along it is at a height, from 0 to 1: the other way round of <see cref="At"/>.</summary>
    private double PartAt(double y) => 0.5 - Math.Sin(Math.Asin(1 - (2 * Math.Clamp((y - Y) / (ToY - Y), 0, 1))) / 3);

    /// <summary>The square of how far a point is from a line.</summary>
    private static double Away(double x, double y, (double X, double Y) from, (double X, double Y) to)
    {
        var (right, down) = (to.X - from.X, to.Y - from.Y);
        var length = (right * right) + (down * down);
        var part = length > 0 ? Math.Clamp((((x - from.X) * right) + ((y - from.Y) * down)) / length, 0, 1) : 0;
        var (besideX, besideY) = (from.X + (part * right) - x, from.Y + (part * down) - y);
        return (besideX * besideX) + (besideY * besideY);
    }
}
