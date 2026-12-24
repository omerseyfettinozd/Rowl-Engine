// SPDX-License-Identifier: FSL-1.1-MIT
using System.Globalization;
using System.Text.Json;
using System.Text.Json.Nodes;
using CommunityToolkit.Mvvm.ComponentModel;
using Rowl.Bridge;
using Rowl.Editor.Core.Commands;
using Rowl.Editor.Core.Flow;
using Rowl.Editor.Core.Models;
using Rowl.Editor.Core.Panels;
using Rowl.Editor.Core.Playing;
using Rowl.Editor.Core.Script;
using Rowl.Editor.Core.Services;

namespace Rowl.Editor.Core.ViewModels;

/// <summary>How several scenes are brought into line.</summary>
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

/// <summary>
/// The scenes of the story and the ways between them. What is moved is seen at once; the engine does it
/// afterwards, and only when nothing is left to do the canvas is read again.
/// </summary>
public sealed partial class FlowViewModel : PanelViewModel, IDoes
{
    private const string Canvas = $"file:{FlowMap.File}";
    private readonly HashSet<string> selected = [];
    private int working;
    private int changes;
    private bool reading;
    private bool stale;
    private string? arriving;
    private string? naming;

    public FlowViewModel(IEditorServices services)
        : base(services)
    {
        On<GameMoved>(_ => Changed?.Invoke());
        On<ProjectChanged>(_ => Later());
        On<SelectionChanged>(_ => Follow());
        stale = true;
        Read();
    }

    [ObservableProperty]
    public partial FlowMap? Map { get; private set; }

    [ObservableProperty]
    public partial string? Notice { get; private set; }

    /// <summary>Scenes without these words are seen less.</summary>
    [ObservableProperty]
    public partial string Query { get; set; } = "";

    /// <summary>Which part of the canvas is seen; it stays when the panel goes somewhere else.</summary>
    public (double X, double Y, double Zoom)? Looking { get; set; }

    /// <summary>Something is written on the canvas now, and keys are letters.</summary>
    public bool IsWriting { get; set; }

    /// <summary>Somebody moves something now, so that it must not jump.</summary>
    public bool IsHeld
    {
        get;
        set
        {
            field = value;
            Read();
        }
    }

    public IReadOnlySet<string> Selected => selected;

    /// <summary>Whether the game stands still when it comes to this scene.</summary>
    public bool Stops(FlowCard card) => Services.Game.StopsAt(card.Id);

    /// <summary>Whether the game is in this scene now.</summary>
    public bool IsPlayed(FlowCard card) => Services.Game.IsAt(card.Id);

    /// <summary>The way that somebody clicked.</summary>
    public (string Scene, string Way)? Wire { get; private set; }

    /// <summary>It has to be drawn again.</summary>
    public event Action? Changed;

    /// <summary>This scene should be seen.</summary>
    public event Action<FlowCard>? Revealed;

    /// <summary>What only the view can do: <c>fit</c>, <c>larger</c>, <c>smaller</c>, <c>copy</c>, <c>cut</c>, <c>paste</c>, <c>rename</c>, <c>menu</c>, <c>note</c>, <c>group</c>.</summary>
    public event Action<string>? Asked;

    public bool IsSettled => working == 0 && !reading && !stale;

    /// <summary>The scene that the arrow keys start at.</summary>
    public FlowCard? Current => Map?.Find(Services.Selection.Scene);

    public IEnumerable<FlowCard> Chosen => Map?.Cards.Where(card => selected.Contains(card.Id)) ?? [];

    /// <summary>The id of the only chapter that is seen fully; null for the whole story.</summary>
    [ObservableProperty]
    public partial string? Chapter { get; private set; }

    /// <summary>Some scenes are seen less than others.</summary>
    public bool IsSifted => Chapter is not null || !string.IsNullOrWhiteSpace(Query);

    public bool Fits(FlowCard card) =>
        (Chapter is null || card.ChapterId == Chapter) && (string.IsNullOrWhiteSpace(Query) || Fits(card, Words.Fold(Query.Trim())));

    private static bool Fits(FlowCard card, string words) =>
        Words.Fold(card.Title).Contains(words, StringComparison.Ordinal) || Words.Fold(card.Begins).Contains(words, StringComparison.Ordinal)
        || card.Ways.Any(way => Words.Fold(way.Text).Contains(words, StringComparison.Ordinal))
        || Words.Fold(card.Chapter).Contains(words, StringComparison.Ordinal)
        || (card.Color is { } color && Words.Has($"Flow.Color.{color}") && Words.Fold(Words.Get($"Flow.Color.{color}")) == words);

    /// <summary>Brings a chapter forward, or shows the whole story again.</summary>
    public void Show(string? chapter)
    {
        Chapter = chapter;
        Changed?.Invoke();
        Asked?.Invoke("fit");
    }

    partial void OnQueryChanged(string value) => Changed?.Invoke();

    /// <summary>Goes to the next scene that fits what is looked for.</summary>
    public void FindNext()
    {
        if (Map is { } map && IsSifted)
        {
            var fitting = map.Cards.Where(Fits).ToList();
            var at = fitting.FindIndex(card => card.Id == Current?.Id);
            if (fitting.Count > 0)
            {
                Select(fitting[(at + 1) % fitting.Count].Id);
                Revealed?.Invoke(fitting[(at + 1) % fitting.Count]);
            }
        }
    }

    /// <summary>Every letter somewhere else is a change, and there may be thousands of scenes.</summary>
    private async void Later()
    {
        const int Pause = 80;
        stale = true;
        var change = ++changes;
        await Task.Delay(Pause);
        if (change == changes)
        {
            Read();
        }
    }

    private void Read()
    {
        if (!reading && stale && working == 0 && !IsHeld && !IsClosed)
        {
            reading = true;
            _ = ReadAsync();
        }
    }

    private async Task ReadAsync()
    {
        stale = false;
        FlowMap? map = null;
        try
        {
            var flow = await Services.Project.FlowAsync();
            map = await Task.Run(() => new FlowMap(flow));
        }
        catch (Exception error) when (error is BridgeException or ObjectDisposedException)
        {
            // What is shown stays; a new start of the engine shows everything anew.
        }
        reading = false;
        if (IsClosed || map is null)
        {
            return;
        }
        if (stale || working > 0 || IsHeld)
        {
            stale = true;
            Read();
            return;
        }
        Map = map;
        if (Chapter is not null && !map.Cards.Any(card => card.ChapterId == Chapter))
        {
            Chapter = null;
        }
        selected.RemoveWhere(id => map.Find(id) is null);
        if (Wire is var (scene, key) && map.Find(scene)?.Ways.Any(way => way.Key == key && way.To is not null) != true)
        {
            Wire = null;
        }
        if (selected.Count == 0 && map.Find(Services.Selection.Scene) is { } shown)
        {
            selected.Add(shown.Id);
        }
        if (Services.Selection.Scene is null && map.Cards is [var begin, ..])
        {
            Services.Selection.SelectScene(begin.Id);
        }
        Changed?.Invoke();
        if (arriving is { } id && map.Find(id) is { } card)
        {
            arriving = null;
            Revealed?.Invoke(card);
            if (naming == id && Services.Selection.Scene == id)
            {
                Asked?.Invoke("rename");
            }
            naming = null;
        }
    }

    private void Follow()
    {
        if (Services.Selection.Scene is { } scene && scene != arriving)
        {
            // Somebody went on already.
            (arriving, naming) = (null, null);
        }
        if (Services.Selection.Scene is { } shown && !selected.Contains(shown))
        {
            selected.Clear();
            selected.Add(shown);
            Changed?.Invoke();
            if (Map?.Find(shown) is { } card)
            {
                Revealed?.Invoke(card);
            }
            else
            {
                arriving = shown;
            }
        }
    }

    /// <summary>Selects one scene, or this one too.</summary>
    public void Select(string? scene, bool more = false)
    {
        Wire = null;
        if (scene is null)
        {
            if (!more)
            {
                selected.Clear();
            }
        }
        else if (more && selected.Remove(scene))
        {
            // It was the one that the other panels show, so they show another one.
            if (Services.Selection.Scene == scene && selected.FirstOrDefault() is { } other)
            {
                Services.Selection.SelectScene(other);
            }
        }
        else
        {
            if (!more)
            {
                selected.Clear();
            }
            selected.Add(scene);
            Services.Selection.SelectScene(scene);
        }
        Changed?.Invoke();
    }

    /// <summary>Selects all of these; the other panels show the first one unless they show one of them.</summary>
    public void Select(IEnumerable<FlowCard> cards, bool more = false)
    {
        Wire = null;
        if (!more)
        {
            selected.Clear();
        }
        selected.UnionWith(cards.Select(card => card.Id));
        if (selected.Count > 0 && (Services.Selection.Scene is not { } shown || !selected.Contains(shown)))
        {
            Services.Selection.SelectScene(Chosen.First().Id);
        }
        Changed?.Invoke();
    }

    public void SelectWire(FlowWire wire)
    {
        selected.Clear();
        Wire = (wire.From.Id, wire.Out.Key);
        Changed?.Invoke();
    }

    /// <summary>Goes to the nearest scene in a direction.</summary>
    public void Go(PanelSide side)
    {
        if (Map is { Cards.Count: > 0 } map && (Current is { } now ? map.Beside(now, side) : map.Cards[0]) is { } next)
        {
            Select(next.Id);
            Revealed?.Invoke(next);
        }
    }

    /// <summary>Does something in the project. Meanwhile what is seen stays as somebody made it.</summary>
    /// <param name="then">Done before the canvas is read again, if it was not refused.</param>
    private async Task RunAsync(IEditorCommand command, Action? then = null)
    {
        working++;
        try
        {
            await Services.Commands.DispatchAsync(command);
            Notice = null;
            then?.Invoke();
        }
        catch (BridgeException error)
        {
            Notice = Mistakes.InWords(error);
        }
        catch (ObjectDisposedException)
        {
            // The project was closed.
        }
        working--;
        stale = true;
        Read();
    }

    private void Run(JsonObject command) => _ = RunAsync(new EngineCommand(command));

    private void Edit(string scene, string label, Action<SceneScript> edit) => _ = RunAsync(new ScriptCommand(scene, label, edit));

    /// <summary>What was moved on the canvas is there now. Scenes that nobody has put anywhere stay where they are seen.</summary>
    public void Place(IEnumerable<FlowCard> moved)
    {
        if (Map is not { } map)
        {
            return;
        }
        var all = moved.ToHashSet();
        if (all.Count == 0)
        {
            return;
        }
        all.UnionWith(map.Cards.Where(card => !card.IsPlaced));
        Run(PlaceOf(all.Select(card => (card, card.X, card.Y))));
        Changed?.Invoke();
    }

    private static JsonObject PlaceOf(IEnumerable<(FlowCard Card, double X, double Y)> places)
    {
        var scenes = new JsonObject();
        foreach (var (card, x, y) in places)
        {
            scenes[card.Id] = new JsonArray(Math.Round(x), Math.Round(y));
        }
        return new JsonObject { ["do"] = "place", ["scenes"] = scenes };
    }

    /// <summary>Brings all scenes, or only those that are selected, into order.</summary>
    public void Tidy()
    {
        if (Map is not { Cards.Count: > 0 } map)
        {
            return;
        }
        foreach (var (card, x, y) in map.Tidy())
        {
            (card.X, card.Y) = (x, y);
        }
        Place(map.Cards);
        Asked?.Invoke("fit");
    }

    public void Line(LineUp how)
    {
        var cards = Chosen.ToList();
        if (cards.Count < 2 || FlowMap.Around([.. cards.Select(card => card.Area)]) is not { } around)
        {
            return;
        }
        if (how is LineUp.Across or LineUp.Down)
        {
            var across = how == LineUp.Across;
            double Size(FlowCard card) => across ? FlowCard.Width : card.Height;
            cards = [.. cards.OrderBy(card => across ? card.X : card.Y)];
            // They may not have enough room where they are.
            var room = Math.Max(((across ? around.Width : around.Height) - cards.Sum(Size)) / (cards.Count - 1), 24);
            var at = across ? around.X : around.Y;
            foreach (var card in cards)
            {
                (card.X, card.Y) = across ? (at, card.Y) : (card.X, at);
                at += Size(card) + room;
            }
        }
        else
        {
            foreach (var card in cards)
            {
                (card.X, card.Y) = how switch
                {
                    LineUp.Left => (around.X, card.Y),
                    LineUp.Middle => (around.X + ((around.Width - FlowCard.Width) / 2), card.Y),
                    LineUp.Right => (around.Right - FlowCard.Width, card.Y),
                    LineUp.Top => (card.X, around.Y),
                    LineUp.Center => (card.X, around.Y + ((around.Height - card.Height) / 2)),
                    _ => (card.X, around.Bottom - card.Height),
                };
            }
        }
        Place(cards);
    }

    /// <summary>Lets a way lead to a scene; the way after the last one is a new one. No scene leads to itself.</summary>
    public void Connect(FlowCard from, int way, FlowCard to)
    {
        if (from.Id == to.Id)
        {
            return;
        }
        if (way < from.Ways.Count)
        {
            var key = from.Ways[way].Key;
            Edit(from.Id, "link", script => script.Lead(key, to.Id));
        }
        else if (!from.Ways.Any(one => !one.IsOption && one.To == to.Id && string.IsNullOrEmpty(one.When)))
        {
            var id = SceneScript.NewId();
            Edit(from.Id, "link", script => script.AddExit(to.Id, id));
        }
    }

    /// <summary>Lets somebody who does not draw wires choose where the scene goes on.</summary>
    public void Connect(FlowCard from) => Services.Events.Publish(new PickAsked(new ChoiceList(Words.Get("Script.Target"), query =>
    {
        var words = Words.Fold(query.Trim());
        return (Map?.Cards ?? []).Where(card => card.Id != from.Id && Words.Fold(card.Title).Contains(words, StringComparison.Ordinal))
            .Select(card => new PaletteItem("Image", card.Title, card.Chapter, "", () => Connect(from, from.Ways.Count, card)));
    }, () => { })));

    /// <summary>A new scene, to which a way of another one leads if that is given.</summary>
    public void AddScene(double x, double y, FlowCard? from = null, int way = 0)
    {
        if (Map is not { } map)
        {
            return;
        }
        var (id, title, link) = (SceneScript.NewId(), Words.Get("Flow.NewScene"), SceneScript.NewId());
        (x, y) = map.Free(Math.Round(x), Math.Round(y), FlowCard.Head + FlowCard.Foot);
        var chapter = (from ?? Current)?.ChapterId;
        JsonObject Add() => new()
        {
            ["do"] = "add_scene",
            ["id"] = id,
            ["title"] = title,
            ["chapter"] = chapter,
            ["place"] = new JsonArray(x, y),
        };
        var rest = map.Cards.Where(card => !card.IsPlaced).ToList();
        if (from is not null)
        {
            var key = way < from.Ways.Count ? from.Ways[way].Key : null;
            _ = Added(new ScriptCommand(from.Id, "add_scene", script =>
            {
                Keep(script.Also);
                script.Also(Add());
                if (key is null)
                {
                    script.AddExit(id, link);
                }
                else
                {
                    script.Lead(key, id);
                }
            }));
        }
        else
        {
            var all = new JsonArray();
            Keep(all.Add);
            all.Add(Add());
            _ = Added(new EngineCommand(new JsonObject { ["do"] = "many", ["label"] = "add_scene", ["commands"] = all }));
        }

        // The others must not go somewhere else because there is one more.
        void Keep(Action<JsonObject> add)
        {
            if (rest.Count > 0)
            {
                add(PlaceOf(rest.Select(card => (card, card.X, card.Y))));
            }
        }

        // The first thing that somebody wants to give a new scene is its name.
        Task Added(IEditorCommand command) => RunAsync(command, () => Arrive([id], isNew: true));
    }

    /// <summary>A way does not lead there any more. How a scene goes on by itself is gone then; an option stays.</summary>
    public void Cut(string scene, string way)
    {
        if (Map?.Find(scene)?.Ways.FirstOrDefault(one => one.Key == way) is { } gone)
        {
            Edit(scene, "remove", script =>
            {
                if (gone.IsOption)
                {
                    script.Lead(way, null);
                }
                else
                {
                    script.Remove(way);
                }
            });
        }
    }

    /// <summary>Takes away the way that is selected, or the scenes.</summary>
    public void Remove()
    {
        if (Wire is var (scene, way))
        {
            Cut(scene, way);
        }
        else if (selected.Count > 0)
        {
            Remove([.. Chosen.Select(card => card.Id)]);
        }
    }

    public void Remove(IReadOnlyList<string> scenes) =>
        Run(new JsonObject { ["do"] = "remove", ["ids"] = new JsonArray([.. scenes.Select(id => (JsonNode)id)]) });

    private JsonArray Ids() => new([.. Chosen.Select(card => (JsonNode)card.Id)]);

    public void Duplicate()
    {
        if (selected.Count > 0)
        {
            _ = Copies(new JsonObject { ["do"] = "duplicate", ["ids"] = Ids() });
        }
    }

    /// <summary>The clipboard belongs to the system, and sometimes it does not answer.</summary>
    public void Tell(Exception error) => Notice = error.Message;

    /// <summary>The selected scenes as a text for the clipboard; null if there are none.</summary>
    public async Task<string?> CopyAsync()
    {
        try
        {
            return selected.Count > 0 ? await Services.Project.CopyAsync(Chosen.Select(card => card.Id)) : null;
        }
        catch (Exception error) when (error is BridgeException or ObjectDisposedException)
        {
            Notice = error is BridgeException told ? Mistakes.InWords(told) : null;
            return null;
        }
    }

    public Task PasteAsync(string? text, double x, double y)
    {
        JsonNode? what = null;
        try
        {
            what = string.IsNullOrWhiteSpace(text) ? null : JsonNode.Parse(text);
        }
        catch (JsonException)
        {
            // Somebody copied something else.
        }
        if (what is not JsonObject { Count: > 0 } clip || clip["scenes"] is not JsonArray { Count: > 0 })
        {
            Notice = Words.Get("Flow.NothingToPaste");
            return Task.CompletedTask;
        }
        return Copies(new JsonObject { ["do"] = "paste", ["what"] = clip, ["into"] = Current?.Id, ["at"] = new JsonArray(Math.Round(x), Math.Round(y)) });
    }

    // --- Templates ---

    /// <summary>Keeps the selected scenes to begin others with. They are in the project, and a step back takes them away.</summary>
    public async Task KeepAsync()
    {
        var name = Chosen.FirstOrDefault()?.Title ?? "";
        if (await CopyAsync() is { } text && JsonNode.Parse(text) is JsonObject what && !IsClosed)
        {
            Change("templates", list => list.Add(new JsonObject { ["id"] = SceneScript.NewId(), ["name"] = name, ["what"] = what.DeepClone() }));
            Services.Events.Publish(new Noticed(Words.Get("Flow.Kept", name)));
        }
    }

    public Task AddAsync(FlowTemplate template, double x, double y) => PasteAsync(template.What.ToJsonString(), x, y);

    public void Remove(FlowTemplate template) => Change("templates", list => list.Remove(In(list, template.Id, template.At)));

    /// <summary>What is new is selected.</summary>
    private async Task Copies(JsonObject command)
    {
        var copy = new EngineCommand(command);
        await RunAsync(copy, () => Arrive(copy.Made, isNew: false));
    }

    /// <summary>These are new; they will be seen as soon as the canvas is read again.</summary>
    private void Arrive(IReadOnlyList<string> scenes, bool isNew)
    {
        if (scenes.Count > 0 && !IsClosed)
        {
            (Wire, arriving, naming) = (null, scenes[0], isNew ? scenes[0] : null);
            selected.Clear();
            selected.UnionWith(scenes);
            Services.Selection.SelectScene(scenes[0]);
        }
    }

    public void Rename(FlowCard card, string title)
    {
        if (title.Trim() is { Length: > 0 } name && name != card.Title)
        {
            _ = RunAsync(new SetFieldCommand(card.Id, "/title", Json(name)));
        }
    }

    public void SetStart(FlowCard card) => _ = StartAsync(card);

    private async Task StartAsync(FlowCard card)
    {
        try
        {
            if ((await Services.Project.OutlineAsync()).Project is { } project)
            {
                await RunAsync(new SetFieldCommand(project.Id, "/start_scene", Json(card.Id)));
            }
        }
        catch (Exception error) when (error is BridgeException or ObjectDisposedException)
        {
            Notice = error is BridgeException told ? Mistakes.InWords(told) : null;
        }
    }

    /// <summary>Gives the selected scenes a color, or takes it away.</summary>
    public void Paint(string? color)
    {
        var cards = Chosen.ToList();
        var commands = new JsonArray();
        if (cards.Any(card => !card.IsPlaced))
        {
            // A scene without a place has nothing that could have a color.
            commands.Add(PlaceOf(Map!.Cards.Where(card => !card.IsPlaced).Select(card => (card, card.X, card.Y))));
        }
        foreach (var card in cards.Where(card => card.Color != color))
        {
            commands.Add(Set($"/scenes/{card.Id}/color", color));
        }
        if (commands.Count > 0)
        {
            Run(new JsonObject { ["do"] = "many", ["label"] = "color", ["commands"] = commands });
        }
    }

    private static JsonObject Set(string path, JsonNode? value) => value is null
        ? new JsonObject { ["do"] = "unset", ["target"] = Canvas, ["path"] = path }
        : new JsonObject { ["do"] = "set", ["target"] = Canvas, ["path"] = path, ["value"] = value };

    private static string Json(string text) => JsonValue.Create(text).ToJsonString();

    /// <summary>Changes the notes or the groups as they are when its turn comes.</summary>
    /// <param name="More">What is moved with it.</param>
    private sealed record CanvasCommand(string Name, Action<JsonArray> Edit, JsonObject? More = null) : IEditorCommand
    {
        public void Run(IProjectWriter project)
        {
            JsonNode? canvas = null;
            try
            {
                canvas = project.Written(Canvas);
            }
            catch (BridgeException error) when (error.Code == BridgeError.NotFound)
            {
                // Nothing was put anywhere yet.
            }
            var list = canvas?[Name]?.DeepClone() as JsonArray ?? [];
            Edit(list);
            var commands = new JsonArray(Set($"/{Name}", list));
            if (More is not null)
            {
                commands.Add(More.DeepClone());
            }
            project.Run(new JsonObject { ["do"] = "many", ["label"] = Name, ["commands"] = commands });
        }
    }

    private void Change(string name, Action<JsonArray> change, JsonObject? more = null) => _ = RunAsync(new CanvasCommand(name, change, more));

    private static JsonObject? In(JsonArray list, string? id, int at) => id is null
        ? list.ElementAtOrDefault(at) as JsonObject
        : list.OfType<JsonObject>().FirstOrDefault(item => FlowMap.IdOf(item) == id);

    private static JsonObject Framed(Area area) => new()
    {
        ["id"] = SceneScript.NewId(),
        ["x"] = Math.Round(area.X),
        ["y"] = Math.Round(area.Y),
        ["width"] = Math.Round(area.Width),
        ["height"] = Math.Round(area.Height),
    };

    public void AddNote(double x, double y) => Change("notes", list =>
    {
        var note = Framed(new Area(x, y, 200, 100));
        note["text"] = Words.Get("Flow.NoteText");
        list.Add(note);
    });

    /// <summary>A frame around the selected scenes, or an empty one at a place.</summary>
    public void AddGroup(double x, double y) => Change("groups", list =>
    {
        const double Room = 24;
        var around = selected.Count > 0 ? FlowMap.Around([.. Chosen.Select(card => card.Area)]) : null;
        var group = Framed(around is null
            ? new Area(x, y, 400, 300)
            : new Area(around.X - Room, around.Y - Room - FlowMap.GroupTitle, around.Width + (2 * Room), around.Height + (2 * Room) + FlowMap.GroupTitle));
        group["title"] = Words.Get("Flow.GroupTitle");
        list.Add(group);
    });

    public void Write(FlowNote note, string text) => Item("notes", note.Id, note.At, "text", text);

    public void Write(FlowGroup group, string title) => Item("groups", group.Id, group.At, "title", title);

    public void Paint(FlowNote note, string? color) => Item("notes", note.Id, note.At, "color", color);

    public void Paint(FlowGroup group, string? color) => Item("groups", group.Id, group.At, "color", color);

    public void Remove(FlowNote note) => Change("notes", list => list.Remove(In(list, note.Id, note.At)));

    /// <summary>The scenes in it stay.</summary>
    public void Remove(FlowGroup group) => Change("groups", list => list.Remove(In(list, group.Id, group.At)));

    private void Item(string name, string? id, int at, string field, string? value) => Change(name, list =>
    {
        if (In(list, id, at) is { } item)
        {
            item.Remove(field);
            if (value is not null)
            {
                item[field] = value;
            }
        }
    });

    /// <summary>A note is somewhere else, or has another size.</summary>
    public void Frame(FlowNote note, Area area) => Frame("notes", note.Id, note.At, area, []);

    /// <summary>A group is somewhere else, and with it what is in it.</summary>
    public void Frame(FlowGroup group, Area area, IReadOnlyCollection<FlowCard> inside) => Frame("groups", group.Id, group.At, area, inside);

    private void Frame(string name, string? id, int at, Area area, IReadOnlyCollection<FlowCard> inside) => Change(
        name,
        list =>
        {
            foreach (var (key, value) in new[] { ("x", area.X), ("y", area.Y), ("width", area.Width), ("height", area.Height) })
            {
                if (In(list, id, at) is { } item)
                {
                    item[key] = Math.Round(value);
                }
            }
        },
        inside.Count > 0 ? PlaceOf(inside.Union(Map!.Cards.Where(card => !card.IsPlaced)).Select(card => (card, card.X, card.Y))) : null);

    /// <summary>Goes on in the panel where the scene is written.</summary>
    public void Open(FlowCard card)
    {
        Select(card.Id);
        Services.Events.Publish(new PanelAsked(BuiltInPanels.Script));
    }

    public bool Can(string what) => !IsWriting && Map is not null && what switch
    {
        "menu" or "scene-new" or "paste" or "select-all" or "select-others" or "tidy" or "note" or "group" or "fit" or "larger" or "smaller" => true,
        "duplicate" or "copy" or "cut" => selected.Count > 0,
        "remove" => selected.Count > 0 || Wire is not null,
        "follow" or "rename" => Current is not null,
        "scene-next" or "scene-before" => Map.Cards.Count > 0,
        _ => false,
    };

    public void Do(string what)
    {
        switch (what)
        {
            case "duplicate":
                Duplicate();
                break;
            case "remove":
                Remove();
                break;
            case "tidy":
                Tidy();
                break;
            case "follow" when Current is { } card:
                Open(card);
                break;
            case "select-all":
                Select(Map?.Cards ?? []);
                break;
            case "select-others":
                Select([.. Map?.Cards.Where(card => !selected.Contains(card.Id)) ?? []]);
                break;
            case "scene-next" or "scene-before":
                var by = what == "scene-next" ? 1 : -1;
                if (Map?.Cards.ToList() is { Count: > 0 } all && all.ElementAtOrDefault(Current is { } now ? all.IndexOf(now) + by : 0) is { } next)
                {
                    Select(next.Id);
                    Revealed?.Invoke(next);
                }
                break;
            default:
                Asked?.Invoke(what);
                break;
        }
    }

    public string KeysOf(string action) => Services.KeysOf(action);

    /// <summary>What can be done with what is at a place.</summary>
    public IReadOnlyList<Offer> Offers(FlowHit? at, double x, double y)
    {
        var all = new List<Offer>();
        Offer Same(string icon, string action, bool isDanger = false) => new(icon, Words.Get($"Action.{action}"), action, () => Do(action), IsDanger: isDanger);
        Offer Colors(string? now, Action<string?> paint) => new("Tag", Words.Get("Flow.Color"), "", null,
        [
            new Offer(now is null ? "Check" : "", Words.Get("Flow.NoColor"), "", () => paint(null)),
            .. FlowMap.Colors.Select(color => new Offer(now == color ? "Check" : "", Words.Get($"Flow.Color.{color}"), "", () => paint(color), Color: color)),
        ]);
        switch (at)
        {
            case FlowHit.OnCard { Card: var card }:
                all.Add(new Offer("Book", Words.Get("Flow.Write"), "follow", () => Open(card)));
                all.AddRange(GameViewModel.OffersFor(Services, card.Id));
                all.Add(Same("Edit", "rename"));
                all.Add(new Offer("Jump", Words.Get("Flow.Connect"), "", () => Connect(card)));
                all.Add(Colors(card.Color, Paint));
                if (selected.Count > 1)
                {
                    all.Add(new Offer("Grid", Words.Get("Flow.Line"), "", null,
                    [
                        .. new[]
                        {
                            (LineUp.Left, "LineLeft"), (LineUp.Middle, "LineMiddle"), (LineUp.Right, "LineRight"), (LineUp.Top, "LineTop"),
                            (LineUp.Center, "LineCenter"), (LineUp.Bottom, "LineBottom"), (LineUp.Across, "SpreadAcross"), (LineUp.Down, "SpreadDown"),
                        }.Select(one => new Offer("", Words.Get($"Flow.{one.Item2}"), "", () => Line(one.Item1))),
                    ]));
                }
                if (!card.IsStart)
                {
                    all.Add(new Offer("Flag", Words.Get("Flow.SetStart"), "", () => SetStart(card)));
                }
                all.Add(new Offer("Save", Words.Get("Flow.Keep"), "", () => _ = KeepAsync()));
                all.AddRange(Chapters());
                all.AddRange([Same("Layers", "group"), Same("Plus", "duplicate"), Same("Save", "copy"), Same("Close", "cut"), Same("Trash", "remove", isDanger: true)]);
                break;
            case FlowHit.OnOut { Card: var card, Way: var way } when way < card.Ways.Count && card.Ways[way].To is not null:
                all.Add(new Offer("Trash", Words.Get("Flow.CutWire"), "", () => Cut(card.Id, card.Ways[way].Key), IsDanger: true));
                break;
            case FlowHit.OnWire { Wire: var wire }:
                all.Add(new Offer("Trash", Words.Get("Flow.CutWire"), "", () => Cut(wire.From.Id, wire.Out.Key), IsDanger: true));
                break;
            case FlowHit.OnNote { Note: var note }:
                all.Add(Colors(note.Color, color => Paint(note, color)));
                all.Add(new Offer("Trash", Words.Get("Action.remove"), "", () => Remove(note), IsDanger: true));
                break;
            case FlowHit.OnGroup { Group: var group }:
                all.Add(Colors(group.Color, color => Paint(group, color)));
                all.Add(new Offer("Trash", Words.Get("Action.remove"), "", () => Remove(group), IsDanger: true));
                break;
            default:
                all.Add(new Offer("Plus", Words.Get("Action.scene-new"), "scene-new", () => AddScene(x, y)));
                if (Map?.Templates is { Count: > 0 } templates)
                {
                    all.Add(new Offer("Book", Words.Get("Flow.FromTemplate"), "", null, [.. templates.Select(one => new Offer("Image", one.Name, "", () => _ = AddAsync(one, x, y)))]));
                    all.Add(new Offer("Trash", Words.Get("Flow.DropTemplate"), "", null, [.. templates.Select(one => new Offer("Trash", one.Name, "", () => Remove(one), IsDanger: true))]));
                }
                all.AddRange(Chapters());
                all.Add(new Offer("Talk", Words.Get("Action.note"), "note", () => AddNote(x, y)));
                all.Add(new Offer("Layers", Words.Get("Action.group"), "group", () => AddGroup(x, y)));
                all.AddRange([Same("Save", "paste"), Same("Check", "select-all"), Same("Nodes", "tidy"), Same("Fit", "fit")]);
                break;
        }
        return all;
    }

    /// <summary>In a story with one chapter there is nothing to choose.</summary>
    private IEnumerable<Offer> Chapters()
    {
        var chapters = (Map?.Cards ?? []).Select(card => (card.ChapterId, card.Chapter)).Distinct().ToList();
        return chapters.Count < 2 ? [] :
        [
            new Offer("Folder", Words.Get("Flow.Chapter"), "", null,
            [
                new Offer(Chapter is null ? "Check" : "", Words.Get("Flow.AllChapters"), "", () => Show(null)),
                .. chapters.Select(one => new Offer(Chapter == one.ChapterId ? "Check" : "", one.Chapter, "", () => Show(one.ChapterId))),
            ]),
        ];
    }

    /// <summary>What somebody hears who does not see the canvas.</summary>
    public string InWords(FlowCard card)
    {
        static string Number(int number) => number.ToString(CultureInfo.CurrentCulture);
        var into = Map?.Wires.Count(wire => wire.To == card) ?? 0;
        var text = Words.Get("Flow.Card", card.Title, Number(card.Lines), Number(card.Ways.Count(way => way.To is not null)), Number(into));
        return card.IsStart ? $"{Words.Get("Flow.Start")}, {text}" : card.IsReached ? text : $"{text}, {Words.Get("Flow.Unreached")}";
    }
}
