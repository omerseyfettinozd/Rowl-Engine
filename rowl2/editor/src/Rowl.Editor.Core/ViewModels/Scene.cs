// SPDX-License-Identifier: FSL-1.1-MIT
using System.Text.Json;
using System.Text.Json.Nodes;
using CommunityToolkit.Mvvm.ComponentModel;
using Rowl.Bridge;
using Rowl.Editor.Core.Commands;
using Rowl.Editor.Core.Models;
using Rowl.Editor.Core.Panels;
using Rowl.Editor.Core.Script;
using Rowl.Editor.Core.Services;
using Rowl.Editor.Core.Stage;

namespace Rowl.Editor.Core.ViewModels;

/// <summary>Something that players see of a scene, one after the other: a line, or a menu.</summary>
/// <param name="Key">The id of the line, or of the component with the options.</param>
public sealed record SceneMoment(string Key, string Text, Teller Who, string Expression);

/// <summary>
/// The picture of the selected scene, and what somebody does in it. It is drawn when something has changed
/// and not otherwise; what changes while it is drawn is drawn once afterwards, however much it was. What is
/// moved is only tried in the picture until it is let go.
/// </summary>
public sealed partial class SceneViewModel : PanelViewModel, IDoes
{
    private const string Talk = "rowl.dialogue";
    private const string Place = "rowl.transform";
    private const string Sprite = "rowl.sprite";
    private const string Character = "rowl.character";
    private const int LongestSide = 4096;

    /// <summary>How long the small pictures wait until an author pauses.</summary>
    private static readonly TimeSpan Pause = TimeSpan.FromMilliseconds(250);

    private readonly List<Small> smalls = [];
    private readonly List<PictureTrial> trials = [];
    private byte[] pixels = [];
    private (int Width, int Height) size;
    private bool drawing;
    private bool old;
    private bool stale = true;
    private bool outlineStale = true;
    private bool drawingSmall;
    private int changes;
    private int working;
    private string? scene;
    private string? moment;
    private JsonObject written = [];
    private ProjectOutline? outline;
    private Hold? held;
    /// <summary>What was let go last, until the picture of the project has it.</summary>
    private Hold? left;
    private int holds;

    /// <summary>Somebody holds an object.</summary>
    private sealed record Hold(Thing Thing, JsonObject Object, Placement Before, Grip Grip, Spot From)
    {
        public Placement Now { get; set; } = Before;
    }

    private sealed record Small(string Key, int Width, int Height, Action<ReadOnlyMemory<byte>> Take);

    [ObservableProperty]
    public partial string? Notice { get; private set; } = Words.Get("Scene.Empty");

    public SceneViewModel(IEditorServices services)
        : base(services)
    {
        scene = services.Selection.Scene;
        moment = services.Selection.Line;
        On<ProjectChanged>(what =>
        {
            stale = true;
            outlineStale |= what.Id is not { } id || !IsHere(id);
            changes++;
            Redraw();
        });
        On<SelectionChanged>(selection =>
        {
            if (selection.Scene != scene)
            {
                (scene, stale, moment) = (selection.Scene, true, Services.Selection.Line);
                Cancel();
                (left, holds) = (null, holds + 1);
                trials.Clear();
                smalls.Clear();
                (Things, Moments, written) = ([], [], []);
                changes++;
                Redraw();
            }
            Changed?.Invoke();
        });
        On<LineChanged>(line =>
        {
            // A line that is only begun is not in the project yet, and what is seen stays.
            if (line.Line != moment && (line.Line is null || Moments.Any(one => one.Key == line.Line)))
            {
                moment = line.Line;
                Redraw();
                Changed?.Invoke();
            }
        });
        Redraw();
    }

    /// <summary>How large the game is.</summary>
    public (double Width, double Height) Game { get; private set; } = (1920, 1080);

    /// <summary>How much wider than high the game is.</summary>
    public double Shape => Game.Width / Game.Height;

    /// <summary>How many pictures were drawn.</summary>
    public int Drawn { get; private set; }

    public string? Title { get; private set; }

    /// <summary>What is in the picture, from back to front.</summary>
    public IReadOnlyList<Thing> Things { get; private set; } = [];

    /// <summary>Everything that players see here, in its order.</summary>
    public IReadOnlyList<SceneMoment> Moments { get; private set; } = [];

    /// <summary>Which of them is seen; -1 when the scene has none.</summary>
    public int Moment => Math.Max(IndexOf(moment), Moments.Count > 0 ? 0 : -1);

    /// <summary>What the object stands at that is moved now.</summary>
    public IReadOnlyList<Guide> Guides { get; private set; } = [];

    public Thing? Selected => Services.Selection.Object is { } id ? Things.LastOrDefault(one => one.Id == id) : null;

    public bool IsHeld => held is not null;

    /// <summary>Whether everything is done and seen.</summary>
    public bool IsSettled => !drawing && !old && working == 0 && !IsHeld && trials.Count == 0;

    /// <summary>
    /// A new picture: its size and its pixels, as <see cref="IProject.DrawAsync"/> gives them. They may be
    /// used only until the listener returns; nothing at all when there is no picture.
    /// </summary>
    public event Action<int, int, ReadOnlyMemory<byte>>? PictureReady;

    /// <summary>Other things are there, something else is selected, or another line is seen.</summary>
    public event Action? Changed;

    /// <summary>The small pictures of the lines may look different now.</summary>
    public event Action? SmallsOld;

    /// <summary>Only the control can do this, because it needs a place on the screen or the clipboard.</summary>
    public event Action<string>? Asked;

    /// <summary>Tells how many pixels there is room for.</summary>
    public void Resize(int width, int height)
    {
        var wanted = (Math.Clamp(width, 0, LongestSide), Math.Clamp(height, 0, LongestSide));
        if (wanted != size)
        {
            size = wanted;
            Redraw();
        }
    }

    public void Tell(Exception error) => Notice = error.Message;

    // --- The picture ---

    private bool IsHere(string id) => id != scene && Objects.Any(item => Text(item, "id") == id || PartsOf(item).Any(part => Text(part, "id") == id));

    private int IndexOf(string? key) => key is null ? -1 : Moments.ToList().FindIndex(one => one.Key == key);

    private async void Redraw()
    {
        old = true;
        if (drawing)
        {
            return;
        }
        drawing = true;
        while (old && !IsClosed)
        {
            old = false;
            await Draw();
        }
        drawing = false;
        DrawSmalls();
    }

    private async Task Draw()
    {
        var asked = scene;
        try
        {
            if (asked is null)
            {
                Notice = Words.Get("Scene.Empty");
                (Things, Moments, Title) = ([], [], null);
                PictureReady?.Invoke(0, 0, default);
                Changed?.Invoke();
                return;
            }
            if (stale)
            {
                await ReadAsync(asked);
            }
            var (width, height) = size;
            if (width == 0 || height == 0 || asked != scene || IsClosed)
            {
                return;
            }
            // Everything until now is in this picture.
            old = stale;
            var bytes = width * height * 4;
            if (pixels.Length < bytes)
            {
                pixels = new byte[bytes];
            }
            var isTried = trials.Count > 0;
            var about = await Services.Project.DrawAsync(View(asked, moment, [.. trials]), width, height, pixels.AsMemory(0, bytes));
            if (IsClosed || asked != scene)
            {
                return;
            }
            Notice = about.Problems.Count == 0 ? null : string.Join('\n', about.Problems);
            Things = [.. about.Objects.Select(one => new Thing(one))];
            if (!isTried && trials.Count == 0)
            {
                left = null;
            }
            Drawn++;
            PictureReady?.Invoke(width, height, pixels.AsMemory(0, bytes));
            Changed?.Invoke();
        }
        catch (BridgeException error)
        {
            // Whatever was not read is read the next time.
            (stale, outlineStale) = (true, true);
            Notice = Mistakes.InWords(error);
        }
        catch (ObjectDisposedException)
        {
        }
    }

    private static PictureView View(string scene, string? line, IReadOnlyList<PictureTrial> trials) =>
        new(scene, Guid.TryParse(line, out _) ? line : null, trials);

    private async Task ReadAsync(string asked)
    {
        stale = false;
        if (outlineStale || outline is null)
        {
            outlineStale = false;
            outline = await Services.Project.OutlineAsync();
        }
        var json = await Services.Project.WrittenAsync(asked) as JsonObject ?? [];
        if (asked != scene)
        {
            return;
        }
        written = json;
        if (outline.Project?.Resolution is [> 0, > 0] shape && Game != (shape[0], shape[1]))
        {
            Game = (shape[0], shape[1]);
            OnPropertyChanged(nameof(Shape));
        }
        Title = Text(written, "title");
        var moments = new List<SceneMoment>();
        foreach (var part in new SceneScript(written).Parts().Where(part => !part.IsOff))
        {
            if (part.Kind == PartKind.Line)
            {
                moments.Add(new SceneMoment(part.Key, part.Text, part.Who, part.Expression));
            }
            else if (part.Kind == PartKind.Prompt)
            {
                moments.Add(new SceneMoment(part.Key.Split('/')[0], part.Text.Length > 0 ? part.Text : Words.Get("Scene.Menu"), Teller.Nobody, ""));
            }
        }
        var before = moment;
        Moments = moments;
        moment = Services.Selection.Line is { } wanted && IndexOf(wanted) >= 0 ? wanted : IndexOf(before) >= 0 ? before : null;
        SmallsOld?.Invoke();
    }

    /// <summary>Asks for a small picture of a moment; it comes when nothing else is to be done.</summary>
    public void WantSmall(string key, int width, int height, Action<ReadOnlyMemory<byte>> take)
    {
        smalls.RemoveAll(one => one.Key == key);
        smalls.Add(new Small(key, width, height, take));
        DrawSmalls();
    }

    public void ForgetSmall(string key) => smalls.RemoveAll(one => one.Key == key);

    private async void DrawSmalls()
    {
        if (drawingSmall)
        {
            return;
        }
        drawingSmall = true;
        var seen = -1;
        while (smalls.Count > 0 && !IsClosed)
        {
            if (seen != changes || drawing || IsHeld)
            {
                // Somebody writes or moves something just now.
                seen = changes;
                await Task.Delay(Pause);
                continue;
            }
            var next = smalls[0];
            smalls.RemoveAt(0);
            if (scene is not { } asked)
            {
                continue;
            }
            try
            {
                var small = new byte[next.Width * next.Height * 4];
                await Services.Project.DrawAsync(View(asked, next.Key, []), next.Width, next.Height, small);
                if (asked == scene && !IsClosed)
                {
                    next.Take(small);
                }
            }
            catch (Exception error) when (error is BridgeException or ObjectDisposedException)
            {
                // The large picture tells what is wrong.
            }
        }
        drawingSmall = false;
    }

    /// <summary>Shows another line; other panels go there too.</summary>
    public void GoTo(int at)
    {
        if (at >= 0 && at < Moments.Count)
        {
            Services.Selection.SelectLine(Moments[at].Key);
        }
    }

    public string InWords(SceneMoment one) => NameOf(one.Who) is { Length: > 0 } name ? $"{name}: {one.Text}" : one.Text;

    private string NameOf(Teller who) => who.Name.Length > 0 ? who.Name : outline?.Characters.FirstOrDefault(one => one.Id == who.Character)?.Name ?? "";

    // --- Objects ---

    private IEnumerable<JsonObject> Objects => (written["objects"] as JsonArray)?.OfType<JsonObject>() ?? [];

    private static IEnumerable<JsonObject> PartsOf(JsonObject item) => (item["components"] as JsonArray)?.OfType<JsonObject>() ?? [];

    private static JsonObject? PartOf(JsonObject item, string type) => PartsOf(item).FirstOrDefault(part => Text(part, "type") == type);

    private static string Text(JsonObject json, string name) => json[name] is JsonValue value && value.TryGetValue<string>(out var text) ? text : "";

    private static double Number(JsonNode? json, double none) => json is JsonValue value && value.TryGetValue<double>(out var number) ? number : none;

    private JsonObject? ObjectOf(string id) => Objects.FirstOrDefault(item => Text(item, "id") == id);

    public string NameOf(string id) => ObjectOf(id) is { } item ? Text(item, "name") : "";

    /// <summary>The boxes of texts have no scale that images have, and cannot be turned.</summary>
    private static bool IsTalk(JsonObject item) => PartOf(item, Talk) is not null && PartOf(item, Sprite) is null;

    /// <summary>Whether its size follows from its image, so that only the scale can be another one.</summary>
    private static bool Scales(JsonObject item) => !IsTalk(item)
        && !(PartOf(item, Place)?["data"]?["size"] is JsonArray { Count: 2 } sides && Number(sides[0], 0) > 0 && Number(sides[1], 0) > 0);

    /// <summary>Where the selected object can be taken hold of.</summary>
    public IReadOnlyList<Grip> Grips
    {
        get
        {
            if (Selected is not { } thing || ObjectOf(thing.Id) is not { } item)
            {
                return [];
            }
            var grips = new List<Grip>();
            var corners = Scales(item) || PartOf(item, Character) is not null;
            for (var y = -1; y <= 1; y++)
            {
                for (var x = -1; x <= 1; x++)
                {
                    if ((x != 0 && y != 0) || (!corners && (x != 0 || y != 0)))
                    {
                        grips.Add(new Grip(GripKind.Size, x, y));
                    }
                }
            }
            if (!IsTalk(item))
            {
                grips.Add(Grip.Turn);
            }
            return grips;
        }
    }

    /// <summary>What is at a place of the picture, the front first.</summary>
    public IEnumerable<Thing> At(Spot at) => Things.Reverse().Where(one => one.IsVisible && one.Has(at));

    public void Select(string? id) => Services.Selection.SelectObject(id);

    /// <summary>The next one in the picture, or the one before.</summary>
    public void Step(int by)
    {
        var seen = Things.Where(one => one.IsVisible).ToList();
        if (seen.Count > 0)
        {
            var now = seen.FindIndex(one => one.Id == Services.Selection.Object);
            Select(seen[now < 0 ? (by > 0 ? 0 : seen.Count - 1) : (now + by + seen.Count) % seen.Count].Id);
        }
    }

    private static Placement PlacementOf(Thing thing, JsonObject item)
    {
        var data = PartOf(item, Place)?["data"];
        return thing.Area with { Scale = Number(data?["scale"], 1), Rotation = Number(data?["rotation"], 0) };
    }

    /// <summary>Takes hold of the selected object.</summary>
    /// <param name="at">Where, in the picture of the game.</param>
    public bool Begin(Grip grip, Spot at)
    {
        Cancel();
        if (Selected is not { } thing || ObjectOf(thing.Id) is not { } item)
        {
            return false;
        }
        holds++;
        var before = left is { } last && last.Thing.Id == thing.Id ? last.Now : PlacementOf(thing, item);
        held = new Hold(thing, item, before, grip, at);
        return true;
    }

    /// <param name="at">Where the finger or the mouse is now.</param>
    /// <param name="reach">How far away things still attract each other; nothing with 0.</param>
    /// <param name="other">Keeps the shape where it would change, or changes it where it would stay; turns in steps.</param>
    public void Drag(Spot at, double reach, bool other)
    {
        if (held is not { } now)
        {
            return;
        }
        var (thing, way) = (now.Thing, at - now.From);
        Guides = [];
        switch (now.Grip.Kind)
        {
            case GripKind.Turn:
                var turned = (at - thing.Middle).Angle - (now.From - thing.Middle).Angle;
                now.Now = now.Before.Turned(turned, other);
                break;
            case GripKind.Size:
                var keeps = now.Grip.IsCorner && (IsTalk(now.Object) == other || PartOf(now.Object, Character) is not null);
                now.Now = now.Before.Sized(now.Grip, thing.Camera.Back(way), keeps, Scales(now.Object));
                break;
            default:
                if (other)
                {
                    // Only across or only up and down.
                    way = Math.Abs(way.X) > Math.Abs(way.Y) ? new(way.X, 0) : new(0, way.Y);
                }
                if (reach > 0)
                {
                    var (there, guides) = Snap.To(thing, way, Things, Game.Width, Game.Height, reach);
                    // What may only go one way does not leave it for that.
                    way = other ? new(way.X == 0 ? 0 : there.X, way.Y == 0 ? 0 : there.Y) : there;
                    Guides = other ? [] : guides;
                }
                now.Now = now.Before.Moved(thing.Camera.Back(way));
                break;
        }
        Try();
    }

    /// <summary>Two fingers on the selected object.</summary>
    public void Pinch(Spot way, double part, double turned)
    {
        if (held is { } now)
        {
            Guides = [];
            now.Now = now.Before.Pinched(now.Thing.Camera.Back(way), part, turned, Scales(now.Object), !IsTalk(now.Object));
            Try();
        }
    }

    private void Try()
    {
        trials.Clear();
        trials.AddRange(Written(held!).Tried);
        Redraw();
        Changed?.Invoke();
    }

    /// <summary>
    /// What is written for the place where it is now; nothing if it is where it was. Only what is different
    /// is written, so that nothing is lost that somebody else changes meanwhile.
    /// </summary>
    private static (IReadOnlyList<PictureTrial> Tried, JsonArray Commands) Written(Hold hold)
    {
        static double Rounded(double value, int digits) => Math.Round(value, digits) + 0.0;
        var (before, now) = (hold.Before, hold.Now);
        var place = PartOf(hold.Object, Place);
        var data = new JsonObject();
        if (now != before)
        {
            data["position"] = new JsonArray(Rounded(now.X, 0), Rounded(now.Y, 0));
        }
        if (now.Scale != before.Scale)
        {
            data["scale"] = Rounded(now.Scale, 4);
        }
        if (now != before && (!hold.Thing.IsSized || place is null) || now.Width != before.Width || now.Height != before.Height)
        {
            data["size"] = new JsonArray(Rounded(now.Width, 0), Rounded(now.Height, 0));
        }
        if (now.Rotation != before.Rotation)
        {
            data["rotation"] = Rounded(now.Rotation, 1);
        }
        if (data.Count == 0)
        {
            return ([], []);
        }
        if (place is null)
        {
            var parts = hold.Object["components"]?.DeepClone() as JsonArray ?? [];
            parts.Add(new JsonObject { ["id"] = SceneScript.NewId(), ["type"] = Place, ["enabled"] = true, ["data"] = data.DeepClone() });
            var id = Text(hold.Object, "id");
            return ([new PictureTrial(id, "/components", parts)], [Placed(id, data)]);
        }
        var target = Text(place, "id");
        return (
            [.. data.Select(one => new PictureTrial(target, $"/data/{one.Key}", one.Value!.DeepClone()))],
            [.. data.Select(one => new JsonObject { ["do"] = "set", ["target"] = target, ["path"] = $"/data/{one.Key}", ["value"] = one.Value!.DeepClone() })]);
    }

    /// <summary>Gives an object a place that has none.</summary>
    private static JsonObject Placed(string id, JsonObject data) =>
        new() { ["do"] = "add_component", ["object"] = id, ["component"] = new JsonObject { ["type"] = Place, ["data"] = data } };

    /// <summary>Lets go; it stays where it is now.</summary>
    /// <param name="join">One step with the change before, if that was the same.</param>
    public async void End(bool join = false)
    {
        if (held is not { } done)
        {
            return;
        }
        (held, Guides) = (null, []);
        var (own, commands) = (holds, Written(done).Commands);
        if (commands.Count > 0)
        {
            left = done;
            if (commands is [JsonObject one])
            {
                if (join)
                {
                    one["join"] = true;
                }
                commands.Clear();
                await RunAsync(one);
            }
            else
            {
                await RunAsync(new JsonObject { ["do"] = "many", ["label"] = "set", ["commands"] = commands });
            }
        }
        if (own == holds)
        {
            // Until now it was still only tried, so that it did not jump back in between.
            trials.Clear();
        }
        Redraw();
        Changed?.Invoke();
    }

    /// <summary>Puts it back where it was.</summary>
    public void Cancel()
    {
        if (held is not null)
        {
            (held, Guides) = (null, []);
            trials.Clear();
            Redraw();
            Changed?.Invoke();
        }
    }

    /// <summary>Moves the selected object by so many pixels of the game.</summary>
    public void Nudge(double x, double y)
    {
        if (!IsHeld && Begin(Grip.Move, default))
        {
            // The way that somebody sees, but whole pixels, however near the camera is.
            var (seen, way) = (new Spot(x, y), held!.Thing.Camera.Back(new(x, y)));
            held.Now = held.Before.Moved(way.Length > 0 ? way * (seen.Length / way.Length) : seen);
            Try();
            End(join: true);
        }
    }

    /// <summary>To the left edge of the picture (-1), its middle (0) or its right edge (1).</summary>
    public void Align(int side)
    {
        if (Selected is { } thing && !IsHeld && Begin(Grip.Move, default))
        {
            var (left, right) = (thing.Left, thing.Right);
            var way = side < 0 ? -left : side > 0 ? Game.Width - right : (Game.Width - left - right) / 2;
            held!.Now = held.Before.Moved(thing.Camera.Back(new(way, 0)));
            Try();
            End();
        }
    }

    /// <summary>Where it stands: at the left edge (-1), in the middle (0), at the right edge (1) or somewhere else.</summary>
    public int? Side => Selected is not { } thing ? null
        : Math.Abs(thing.Left + thing.Right - Game.Width) < 3 ? 0
        : Math.Abs(thing.Left) < 1.5 ? -1
        : Math.Abs(thing.Right - Game.Width) < 1.5 ? 1 : null;

    /// <summary>One step closer to the players (1) or farther away from them (-1).</summary>
    private void Bring(int by)
    {
        // Texts are in front of everything.
        var images = Things.Where(one => ObjectOf(one.Id) is { } item && !IsTalk(item)).ToList();
        var from = images.FindIndex(one => one.Id == Services.Selection.Object);
        if (from < 0 || from + by < 0 || from + by >= images.Count)
        {
            return;
        }
        var all = Objects.ToList();
        var (own, other) = (ObjectOf(images[from].Id)!, ObjectOf(images[from + by].Id)!);
        double Layer(JsonObject item) => Number(PartOf(item, Place)?["data"]?["layer"], 0);
        var commands = new JsonArray();
        if (Layer(own) != Layer(other))
        {
            commands.Add(PartOf(own, Place) is { } place
                ? new JsonObject { ["do"] = "set", ["target"] = Text(place, "id"), ["path"] = "/data/layer", ["value"] = (long)Layer(other) }
                : Placed(Text(own, "id"), new JsonObject { ["layer"] = (long)Layer(other) }));
        }
        var (at, beside) = (all.IndexOf(own), all.IndexOf(other));
        if (by > 0 ? at < beside : at > beside)
        {
            commands.Add(new JsonObject { ["do"] = "move", ["id"] = Text(own, "id"), ["at"] = beside });
        }
        if (commands.Count > 0)
        {
            Run(new JsonObject { ["do"] = "many", ["label"] = "order", ["commands"] = commands });
        }
    }

    // --- Expressions ---

    private JsonObject? CharacterPart => Selected is { } thing && ObjectOf(thing.Id) is { } item ? PartOf(item, Character) : null;

    private string? Definition => CharacterPart?["data"] is JsonObject data ? Text(data, "definition") : null;

    /// <summary>What the selected character can look like.</summary>
    public IReadOnlyList<string> Expressions => outline?.Characters.FirstOrDefault(one => one.Id == Definition)?.Expressions ?? [];

    /// <summary>The line that the selected character says now.</summary>
    private SceneMoment? Said => Moment >= 0 && Definition is { } who && Moments[Moment].Who.Character == who ? Moments[Moment] : null;

    /// <summary>What the selected character looks like at this line.</summary>
    public string Expression =>
        // It stays until another one is asked for.
        Moments.Take(Moment + 1).LastOrDefault(one => one.Who.Character == Definition && one.Expression.Length > 0) is { } said && Definition is not null ? said.Expression
        : CharacterPart?["data"] is JsonObject data ? Text(data, "expression") : "";

    /// <summary>At the line that they say; if they do not speak now, in the whole scene.</summary>
    public void Express(string expression)
    {
        if (Said is { } said && scene is { } here)
        {
            _ = RunAsync(new ScriptCommand(here, "expression", script => script.Express(said.Key, expression)));
        }
        else if (CharacterPart is { } part)
        {
            Run(new JsonObject { ["do"] = "set", ["target"] = Text(part, "id"), ["path"] = "/data/expression", ["value"] = expression });
        }
    }

    // --- New objects ---

    /// <summary>Everything that can be put into the scene.</summary>
    public IReadOnlyList<Offer> New() =>
    [
        new Offer("Image", Words.Get("Scene.NewImage"), "", PickImage),
        .. (outline?.Characters ?? []).Select(one => new Offer("Person", Words.Get("Scene.NewCharacter", one.Name), "", () => AddCharacter(one))),
        .. Objects.Any(item => PartOf(item, Talk) is not null) ? Array.Empty<Offer>() :
            [new Offer("Talk", Words.Get("Scene.NewTalk"), "", () => Add(Words.Get("Template.Dialogue"), [Part(Talk)], [Game.Width * 0.05, Game.Height * 0.76, Game.Width * 0.9, Game.Height * 0.19]))],
        new Offer("Grid", Words.Get("Scene.NewEmpty"), "", () => Add(Words.Get("Scene.Object"), [], null)),
    ];

    private static JsonObject Part(string type, params (string Name, JsonNode? Value)[] data)
    {
        var fields = new JsonObject();
        foreach (var (name, value) in data)
        {
            fields[name] = value;
        }
        return new JsonObject { ["type"] = type, ["data"] = fields };
    }

    private async void PickImage()
    {
        var here = scene;
        IReadOnlyList<AssetEntry> assets;
        try
        {
            assets = await Services.Project.AssetsAsync();
        }
        catch (Exception error) when (error is BridgeException or ObjectDisposedException)
        {
            return;
        }
        if (IsClosed || scene != here)
        {
            return;
        }
        var images = assets.Where(one => one.Kind == "image").ToList();
        if (images.Count == 0)
        {
            Notice = Words.Get("Scene.NoImages");
            return;
        }
        Services.Events.Publish(new PickAsked(new ChoiceList(
            Words.Get("Scene.PickImage"),
            query => images.Where(one => one.Asset.Contains(query, StringComparison.CurrentCultureIgnoreCase))
                .Select(one => new PaletteItem("Image", one.Name, one.Folder, "", () => AddImage(one))),
            () => { })));
    }

    /// <summary>Puts an image into the middle of the picture; one that is too large is made smaller.</summary>
    public void AddImage(AssetEntry image) => AddSeen(Path.GetFileNameWithoutExtension(image.Name), [Part(Sprite, ("image", image.Asset), ("fit", "contain"))], stands: false);

    /// <summary>Lets a character stand in the middle of the picture.</summary>
    public void AddCharacter(CharacterEntry who) =>
        AddSeen(who.Name, [Part(Sprite, ("fit", "contain")), Part(Character, ("definition", who.Id), ("expression", who.Expressions.Count > 0 ? who.Expressions[0] : "neutral"))], stands: true);

    /// <summary>How large it is only the engine knows, so that is asked first.</summary>
    private async void AddSeen(string name, IReadOnlyList<JsonObject> parts, bool stands)
    {
        if (scene is not { } here)
        {
            return;
        }
        var id = SceneScript.NewId();
        var tried = written["objects"]?.DeepClone() as JsonArray ?? [];
        var place = Part(Place);
        tried.Add(new JsonObject
        {
            ["id"] = id,
            ["name"] = name,
            ["components"] = new JsonArray([.. parts.Prepend(place).Select(part =>
            {
                var copy = (JsonObject)part.DeepClone();
                copy["id"] = SceneScript.NewId();
                return (JsonNode)copy;
            })]),
        });
        Placement? area = null;
        try
        {
            var about = await Services.Project.DrawAsync(new PictureView(here, null, [new PictureTrial(here, "/objects", tried)]), 8, 8, new byte[256]);
            area = about.Objects.Select(one => new Thing(one)).FirstOrDefault(one => one.Id == id)?.Area;
        }
        catch (Exception error) when (error is BridgeException or ObjectDisposedException)
        {
            // Then it gets some size.
        }
        if (IsClosed || scene != here)
        {
            // Somebody has gone to another scene meanwhile.
            return;
        }
        var (wide, high) = area is { Width: > 0, Height: > 0 } ? (area.Width, area.Height) : (Game.Width / 3, Game.Height / 2);
        var part = Math.Min(1, Math.Min(Game.Width / wide, Game.Height * (stands ? 0.9 : 1) / high));
        (wide, high) = (wide * part, high * part);
        Add(name, parts, [(Game.Width - wide) / 2, stands ? Game.Height - high : (Game.Height - high) / 2, wide, high]);
    }

    private async void Add(string name, IReadOnlyList<JsonObject> parts, double[]? area)
    {
        if (scene is not { } here)
        {
            return;
        }
        // In front of all other images.
        var layer = Objects.Select(item => PartOf(item, Place) is { } place && !IsTalk(item) ? Number(place["data"]?["layer"], 0) : 0).DefaultIfEmpty(0).Max();
        var all = new JsonArray([.. parts.Select(part => part.DeepClone())]);
        if (area is not null)
        {
            var place = Part(
                Place,
                ("position", new JsonArray(Math.Round(area[0]), Math.Round(area[1]))),
                ("size", new JsonArray(Math.Round(area[2]), Math.Round(area[3]))));
            if (layer != 0)
            {
                place["data"]!["layer"] = (long)layer;
            }
            all.Insert(0, place);
        }
        await RunNewAsync(new JsonObject { ["do"] = "add_object", ["scene"] = here, ["name"] = name, ["components"] = all });
    }

    // --- What can be done ---

    private Task<bool> RunAsync(JsonObject command) => RunAsync(new EngineCommand(command));

    private void Run(JsonObject command) => _ = RunAsync(command);

    private async Task<bool> RunAsync(IEditorCommand command)
    {
        working++;
        try
        {
            await Services.Commands.DispatchAsync(command);
            return true;
        }
        catch (BridgeException error)
        {
            Notice = Mistakes.InWords(error);
            return false;
        }
        catch (ObjectDisposedException)
        {
            return false;
        }
        finally
        {
            working--;
        }
    }

    private async Task RunNewAsync(JsonObject command)
    {
        var done = new EngineCommand(command);
        var here = scene;
        if (await RunAsync(done) && done.Made is [var first, ..] && here == scene && !IsClosed)
        {
            Select(first);
        }
    }

    public bool Can(string what) => scene is not null && what switch
    {
        "menu" or "paste" => true,
        "scene-next" or "scene-before" => outline is { Scenes.Count: > 1 },
        "move-up" or "move-down" or "duplicate" or "remove" or "copy" or "cut" => Services.Selection.Object is not null && !IsHeld,
        _ => false,
    };

    public void Do(string what)
    {
        if (!Can(what))
        {
            return;
        }
        switch (what)
        {
            case "move-up":
                Bring(1);
                break;
            case "move-down":
                Bring(-1);
                break;
            case "duplicate":
                _ = RunNewAsync(new JsonObject { ["do"] = "duplicate", ["ids"] = new JsonArray(Services.Selection.Object!) });
                break;
            case "remove":
                Remove(Services.Selection.Object!);
                break;
            case "scene-next" or "scene-before":
                var scenes = outline!.Scenes.ToList();
                var next = scenes.FindIndex(one => one.Id == scene) + (what == "scene-next" ? 1 : -1);
                if (next >= 0 && next < scenes.Count)
                {
                    Services.Selection.SelectScene(scenes[next].Id);
                }
                break;
            default:
                Asked?.Invoke(what);
                break;
        }
    }

    public void Remove(string id)
    {
        if (Services.Selection.Object == id)
        {
            Select(null);
        }
        Run(new JsonObject { ["do"] = "remove", ["ids"] = new JsonArray(id) });
    }

    /// <summary>The selected object as a text for the clipboard.</summary>
    public async Task<string?> CopyAsync()
    {
        try
        {
            return Services.Selection.Object is { } id ? await Services.Project.CopyAsync([id]) : null;
        }
        catch (Exception error) when (error is BridgeException or ObjectDisposedException)
        {
            Notice = error is BridgeException told ? Mistakes.InWords(told) : null;
            return null;
        }
    }

    /// <summary>Goes to where the text of a box is written; nothing happens with other objects.</summary>
    public bool Write(string id)
    {
        if (ObjectOf(id) is not { } item || !IsTalk(item))
        {
            return false;
        }
        Services.Events.Publish(new PanelAsked(BuiltInPanels.Script));
        return true;
    }

    public Task PasteAsync(string? text)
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
        if (what is not JsonObject clip || clip["objects"] is not JsonArray { Count: > 0 } || scene is not { } here)
        {
            Notice = Words.Get("Scene.NothingToPaste");
            return Task.CompletedTask;
        }
        return RunNewAsync(new JsonObject { ["do"] = "paste", ["what"] = clip, ["into"] = here });
    }

    public Func<string, string> KeysOf => Services.KeysOf;

    /// <param name="at">Where the menu was asked for; without it, for the selected object.</param>
    public IReadOnlyList<Offer> Offers(Spot? at)
    {
        Offer Same(string icon, string action, string? name = null, bool isDanger = false) =>
            new(icon, name ?? Words.Get($"Action.{action}"), action, () => Do(action), IsDanger: isDanger);
        var all = new List<Offer>();
        if (Selected is { } thing && ObjectOf(thing.Id) is { } item)
        {
            all.Add(new Offer("Grid", Words.Get("Scene.Place"), "", null,
            [
                .. new[] { (-1, "Left"), (0, "Middle"), (1, "Right") }.Select(one =>
                    new Offer(Side == one.Item1 ? "Check" : "", Words.Get($"Scene.{one.Item2}"), "", () => Align(one.Item1))),
            ]));
            if (Expressions is { Count: > 0 } faces)
            {
                all.Add(new Offer("Person", Words.Get("Scene.Expression"), "", null,
                    [.. faces.Select(face => new Offer(face == Expression ? "Check" : "", face, "", () => Express(face)))]));
            }
            if (!IsTalk(item))
            {
                all.AddRange([Same("Up", "move-up", Words.Get("Scene.Forward")), Same("Down", "move-down", Words.Get("Scene.Back"))]);
            }
            all.AddRange([Same("Plus", "duplicate"), Same("Save", "copy"), Same("Close", "cut")]);
        }
        all.Add(Same("Save", "paste"));
        all.Add(new Offer("Plus", Words.Get("Scene.New"), "", null, New()));
        if (at is { } place && At(place).ToList() is { Count: > 1 } under)
        {
            // What is behind something else could not be taken hold of otherwise.
            all.Add(new Offer("Layers", Words.Get("Scene.Under"), "", null,
                [.. under.Select(one => new Offer(one.Id == Services.Selection.Object ? "Check" : "", NameOf(one.Id), "", () => Select(one.Id)))]));
        }
        if (Selected is not null)
        {
            all.Add(Same("Trash", "remove", isDanger: true));
        }
        return all;
    }
}
