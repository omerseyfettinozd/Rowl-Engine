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

/// <summary>Something that draws pictures of the game, as large as they are seen.</summary>
public interface IPictures : System.ComponentModel.INotifyPropertyChanged
{
    /// <summary>How much wider than high they are.</summary>
    double Shape { get; }

    /// <summary>
    /// A new one: its size and its pixels, as <see cref="IProject.DrawAsync"/> gives them. They may be used only
    /// until the listener returns; nothing at all when there is no picture.
    /// </summary>
    event Action<int, int, ReadOnlyMemory<byte>>? PictureReady;

    /// <summary>Tells how many pixels there is room for.</summary>
    void Resize(int width, int height);
}

/// <summary>
/// The picture of the selected scene, and what somebody does in it. It is drawn when something has changed
/// and not otherwise; what changes while it is drawn is drawn once afterwards, however much it was. What is
/// moved is only tried in the picture until it is let go.
/// </summary>
public sealed partial class SceneViewModel : PanelViewModel, IDoes, IPictures
{
    private const string Talk = "rowl.dialogue";
    private const string Place = "rowl.transform";
    private const string Sprite = "rowl.sprite";
    private const string Character = "rowl.character";
    private const int LongestSide = 4096;

    /// <summary>How long the small pictures wait until an author pauses.</summary>
    private static readonly TimeSpan Pause = TimeSpan.FromMilliseconds(250);

    private readonly NewObjects maker;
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

    /// <summary>The objects that were moved with the keys the last time, and nothing was done since.</summary>
    private string? nudged;

    /// <summary>One of the objects that somebody holds.</summary>
    private sealed record Part(Thing Thing, JsonObject Object, Placement Before)
    {
        public Placement Now { get; set; } = Before;
    }

    /// <summary>Somebody holds objects.</summary>
    /// <param name="Around">The box around all of them, as it was then.</param>
    private sealed record Hold(IReadOnlyList<Part> Parts, Box Around, Grip Grip, Spot From);

    private sealed record Small(string Key, int Width, int Height, Action<ReadOnlyMemory<byte>> Take);

    [ObservableProperty]
    public partial string? Notice { get; private set; } = Words.Get("Scene.Empty");

    public SceneViewModel(IEditorServices services)
        : base(services)
    {
        maker = new NewObjects(services, told => Notice = told, command => _ = RunNewAsync(command), () => IsClosed);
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
                (left, holds, IsSeveral) = (null, holds + 1, false);
                trials.Clear();
                smalls.Clear();
                (Things, Moments, written) = ([], [], []);
                changes++;
                Redraw();
            }
            Changed?.Invoke();
        });
        On<LanguageChosen>(_ =>
        {
            SmallsOld?.Invoke();
            Redraw();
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

    /// <summary>All that is selected and seen here, from back to front.</summary>
    public IReadOnlyList<Thing> Chosen => [.. Things.Where(one => Services.Selection.Objects.Contains(one.Id))];

    /// <summary>The ids of all that is selected, also of what is not seen.</summary>
    public IReadOnlyList<string> Selection => Services.Selection.Objects;

    /// <summary>The corners of the selected object, or of the box around several.</summary>
    public IReadOnlyList<Spot>? Corners => Chosen switch
    {
        [] => null,
        [var only] => only.Corners,
        var several => Box.Around(several).Corners,
    };

    /// <summary>With a finger nobody can hold a key, so while this is on every touch selects one more.</summary>
    [ObservableProperty]
    public partial bool IsSeveral { get; set; }

    public bool IsHeld => held is not null;

    /// <summary>Whether everything is done and seen.</summary>
    public bool IsSettled => !drawing && !old && working == 0 && !IsHeld && trials.Count == 0;

    public event Action<int, int, ReadOnlyMemory<byte>>? PictureReady;

    /// <summary>Other things are there, something else is selected, or another line is seen.</summary>
    public event Action? Changed;

    /// <summary>The small pictures of the lines may look different now.</summary>
    public event Action? SmallsOld;

    /// <summary>Only the control can do this, because it needs a place on the screen or the clipboard.</summary>
    public event Action<string>? Asked;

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

    private PictureView View(string scene, string? line, IReadOnlyList<PictureTrial> trials) =>
        new(scene, Guid.TryParse(line, out _) ? line : null, trials) { Language = Services.Selection.Language };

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

    /// <summary>The places that can be chosen; nothing else shows where they are.</summary>
    public IEnumerable<Thing> Spots => Things.Where(one => ObjectOf(one.Id) is { } item && PartOf(item, "rowl.hotspot") is not null);

    /// <summary>What players read of a place; without it what the author calls it.</summary>
    public string NameOfSpot(string id) => ObjectOf(id) is { } item && PartOf(item, "rowl.hotspot")?["data"] is JsonObject data && Text(data, "text") is { Length: > 0 } text ? text : NameOf(id);

    /// <summary>It can only be selected where all objects are listed, and it stays where it is.</summary>
    public bool IsLocked(string id) => ObjectOf(id)?["locked"] is JsonValue value && value.TryGetValue<bool>(out var locked) && locked;

    public string NameOf(string id) => ObjectOf(id) is { } item ? Text(item, "name") : "";

    /// <summary>The boxes of texts have no scale that images have, and cannot be turned.</summary>
    private static bool IsTalk(JsonObject item) => PartOf(item, Talk) is not null && PartOf(item, Sprite) is null;

    /// <summary>Whether its size follows from its image, so that only the scale can be another one.</summary>
    private static bool Scales(JsonObject item) => !IsTalk(item)
        && !(PartOf(item, Place)?["data"]?["size"] is JsonArray { Count: 2 } sides && Number(sides[0], 0) > 0 && Number(sides[1], 0) > 0);

    /// <summary>Those of the selected objects that can be changed in the picture.</summary>
    private List<(Thing Thing, JsonObject Object)> Free =>
        [.. Chosen.Where(one => !IsLocked(one.Id)).Select(one => (one, ObjectOf(one.Id)!)).Where(one => one.Item2 is not null)];

    /// <summary>Where the selected objects can be taken hold of.</summary>
    public IReadOnlyList<Grip> Grips
    {
        get
        {
            var free = Free;
            if (free.Count == 0 || free.Count < Chosen.Count)
            {
                // The box would not be around what is changed.
                return [];
            }
            var grips = new List<Grip>();
            // Several keep their shapes, or they would not fit to each other any more.
            var corners = free.Count > 1 || Scales(free[0].Object) || PartOf(free[0].Object, Character) is not null;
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
            if (!free.Any(one => IsTalk(one.Object)))
            {
                grips.Add(Grip.Turn);
            }
            return grips;
        }
    }

    /// <summary>What is at a place of the picture, the front first.</summary>
    public IEnumerable<Thing> At(Spot at) => Things.Reverse().Where(one => one.IsVisible && !IsLocked(one.Id) && one.Has(at));

    public void Select(string? id)
    {
        IsSeveral &= id is not null;
        Services.Selection.SelectObject(id);
    }

    /// <summary>Selects one more, or one less.</summary>
    public void Toggle(string id) => Services.Selection.ToggleObject(id);

    /// <summary>Selects what is in a box of the picture. Backgrounds are in every box, so they are never meant.</summary>
    /// <param name="more">Whether what was selected stays so.</param>
    public void SelectIn(Box box, bool more)
    {
        var inside = Steps.Where(one => !one.Covers(Game.Width, Game.Height) && Box.Of(one).Meets(box)).Select(one => one.Id).ToList();
        if (inside.Count > 0)
        {
            Services.Selection.SelectObjects(more ? Services.Selection.Objects.Concat(inside) : inside);
        }
    }

    private List<Thing> Steps => [.. Things.Where(one => one.IsVisible && !IsLocked(one.Id))];

    /// <summary>Whether there is another one in the picture on the way there.</summary>
    public bool HasNext(int by) => Services.Selection.Object is { } now && (by > 0 ? Steps.LastOrDefault() : Steps.FirstOrDefault()) is { } end && end.Id != now;

    /// <summary>The next one in the picture, or the one before.</summary>
    public void Step(int by)
    {
        var seen = Steps;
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

    /// <summary>Takes hold of the selected objects; those that are locked stay where they are.</summary>
    /// <param name="at">Where, in the picture of the game.</param>
    public bool Begin(Grip grip, Spot at)
    {
        Cancel();
        var free = Free;
        if (free.Count == 0)
        {
            return false;
        }
        holds++;
        Placement Before(Thing thing, JsonObject item) => left?.Parts.FirstOrDefault(one => one.Thing.Id == thing.Id)?.Now ?? PlacementOf(thing, item);
        held = new Hold([.. free.Select(one => new Part(one.Thing, one.Object, Before(one.Thing, one.Object)))], Box.Around([.. free.Select(one => one.Thing)]), grip, at);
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
        var way = at - now.From;
        Guides = [];
        switch (now.Grip.Kind)
        {
            case GripKind.Move:
                Move(now, way, reach, other);
                break;
            case GripKind.Turn when now.Parts is [var one]:
                one.Now = one.Before.Turned((at - one.Thing.Middle).Angle - (now.From - one.Thing.Middle).Angle, other);
                break;
            case GripKind.Turn:
                var by = new Placement(0, 0, 1, 1).Turned((at - now.Around.Middle).Angle - (now.From - now.Around.Middle).Angle, other).Rotation;
                Together(now, now.Around.Middle, default, 1, by);
                break;
            case GripKind.Size when now.Parts is [var one]:
                var keeps = now.Grip.IsCorner && (IsTalk(one.Object) == other || PartOf(one.Object, Character) is not null);
                one.Now = one.Before.Sized(now.Grip, one.Thing.Camera.Back(way), keeps, Scales(one.Object));
                break;
            default:
                var (across, down) = (now.Grip.X * now.Around.Width, now.Grip.Y * now.Around.Height);
                var all = (across * across) + (down * down);
                var opposite = now.Around.Middle - new Spot(across / 2, down / 2);
                Together(now, opposite, default, all > 0 ? 1 + (((way.X * across) + (way.Y * down)) / all) : 1, 0);
                break;
        }
        Try();
    }

    private void Move(Hold now, Spot way, double reach, bool straight)
    {
        if (straight)
        {
            // Only across or only up and down.
            way = Math.Abs(way.X) > Math.Abs(way.Y) ? new(way.X, 0) : new(0, way.Y);
        }
        if (reach > 0)
        {
            var others = Things.Where(one => now.Parts.All(part => part.Thing.Id != one.Id));
            var (there, guides) = Snap.To(now.Around, way, others, Game.Width, Game.Height, reach);
            // What may only go one way does not leave it for that.
            way = straight ? new(way.X == 0 ? 0 : there.X, way.Y == 0 ? 0 : there.Y) : there;
            Guides = straight ? [] : guides;
        }
        foreach (var part in now.Parts)
        {
            part.Now = part.Before.Moved(part.Thing.Camera.Back(way));
        }
    }

    /// <summary>Sizes and turns all of them around one place, as if they were one picture.</summary>
    private static void Together(Hold now, Spot around, Spot way, double size, double turned)
    {
        // As soon as one of them can become no smaller, none does, or they would not fit to each other.
        size = Math.Max(size, now.Parts.Max(part => part.Before.Least));
        foreach (var part in now.Parts)
        {
            var from = part.Thing.Middle;
            var goes = around + ((from - around) * size).Turned(turned) + way - from;
            part.Now = part.Before.Together(part.Thing.Camera.Back(goes), size, turned, Scales(part.Object));
        }
    }

    /// <summary>Two fingers on the selected objects.</summary>
    public void Pinch(Spot way, double part, double turned)
    {
        if (held is not { } now)
        {
            return;
        }
        Guides = [];
        if (now.Parts is [var one])
        {
            one.Now = one.Before.Pinched(one.Thing.Camera.Back(way), part, turned, Scales(one.Object), !IsTalk(one.Object));
        }
        else
        {
            Together(now, now.Around.Middle, way, part, now.Parts.Any(own => IsTalk(own.Object)) ? 0 : turned);
        }
        Try();
    }

    private void Try()
    {
        trials.Clear();
        trials.AddRange(held!.Parts.SelectMany(part => Written(part).Tried));
        Redraw();
        Changed?.Invoke();
    }

    /// <summary>
    /// What is written for the place where it is now; nothing if it is where it was. Only what is different
    /// is written, so that nothing is lost that somebody else changes meanwhile.
    /// </summary>
    private static (IReadOnlyList<PictureTrial> Tried, IReadOnlyList<JsonObject> Commands) Written(Part hold)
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
        var (own, commands) = (holds, done.Parts.SelectMany(part => Written(part).Commands).ToList());
        if (commands.Count > 0)
        {
            left = done;
            var which = join ? string.Join(' ', done.Parts.Select(part => part.Thing.Id)) : null;
            var command = commands is [var only] ? only
                : new JsonObject { ["do"] = "many", ["label"] = "set", ["commands"] = new JsonArray([.. commands]) };
            if (which is not null && which == nudged)
            {
                command["join"] = true;
            }
            nudged = which;
            await RunAsync(command);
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

    /// <summary>Changes the selected objects at once.</summary>
    /// <param name="change">Where each of them is afterwards.</param>
    private void Change(Func<Part, int, Placement> change, bool join = false)
    {
        if (!IsHeld && Begin(Grip.Move, default))
        {
            foreach (var (part, at) in held!.Parts.Select((part, at) => (part, at)))
            {
                part.Now = change(part, at);
            }
            Try();
            End(join);
        }
    }

    /// <summary>Moves the selected objects by so many pixels of the game.</summary>
    public void Nudge(double x, double y) => Change(
        (part, _) =>
        {
            // The way that somebody sees, but whole pixels, however near the camera is.
            var (seen, way) = (new Spot(x, y), part.Thing.Camera.Back(new(x, y)));
            return part.Before.Moved(way.Length > 0 ? way * (seen.Length / way.Length) : seen);
        },
        join: true);

    /// <summary>To the left edge of the picture (-1), its middle (0) or its right edge (1). Several stay together.</summary>
    public void Align(int side)
    {
        if (Free is { Count: > 0 } free)
        {
            var box = Box.Around([.. free.Select(one => one.Thing)]);
            var way = side < 0 ? -box.Left : side > 0 ? Game.Width - box.Right : (Game.Width / 2) - box.Middle.X;
            Change((part, _) => part.Before.Moved(part.Thing.Camera.Back(new(way, 0))));
        }
    }

    /// <summary>Brings the selected objects into line with each other.</summary>
    public void Line(LineUp how)
    {
        if (Free is { Count: > 1 } free)
        {
            // They may cover each other: people stand in front of people.
            var ways = LineUps.Ways(how, [.. free.Select(one => Box.Of(one.Thing))], double.NegativeInfinity);
            Change((part, at) => part.Before.Moved(part.Thing.Camera.Back(ways[at])));
        }
    }

    /// <summary>Makes it as large as the picture of the game, as a background is.</summary>
    public void Fill() => Change((part, _) => part.Before with { X = 0, Y = 0, Width = Game.Width, Height = Game.Height, Scale = 1, Rotation = 0 });

    /// <summary>Where it stands: at the left edge (-1), in the middle (0), at the right edge (1) or somewhere else.</summary>
    public int? Side => (Free is { Count: > 0 } free ? Box.Around([.. free.Select(one => one.Thing)]) : (Box?)null) is not { } thing ? null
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

    private JsonObject? CharacterPart => Chosen is [var thing] && ObjectOf(thing.Id) is { } item ? PartOf(item, Character) : null;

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

    /// <summary>What can be added to the scene.</summary>
    public IReadOnlyList<Offer> New() => maker.Offers(outline, Objects.Any(item => PartOf(item, Talk) is not null));

    /// <summary>Puts an image into the middle of the picture; one that is too large is made smaller.</summary>
    /// <summary>Takes files into the project; a single image also comes into the scene.</summary>
    public async Task DropAsync(IReadOnlyList<string> paths, Spot at)
    {
        try
        {
            var scene = Services.Selection.Scene;
            var done = await AssetImport.RunAsync(Services.Commands, paths, "", text => Notice = text);
            Notice = AssetsViewModel.InWords(done);
            if (done.Assets is [var only] && !IsClosed && scene is not null && scene == Services.Selection.Scene
                && (await Services.Project.AssetsAsync()).FirstOrDefault(one => one.Asset == only) is { Kind: "image" or "video" } image
                && !IsClosed && scene == Services.Selection.Scene)
            {
                AddImage(image, at);
            }
        }
        catch (Exception error) when (error is BridgeException or ObjectDisposedException)
        {
            Notice = error is BridgeException told ? Mistakes.InWords(told) : null;
        }
    }

    public void AddImage(AssetEntry image, Spot? middle = null) => maker.AddImage(image, middle);

    /// <summary>Lets a character stand in the middle of the picture.</summary>
    public void AddCharacter(CharacterEntry who) => maker.AddCharacter(who);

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
        if (await RunAsync(done) && done.Made is { Count: > 0 } made && here == scene && !IsClosed)
        {
            Services.Selection.SelectObjects(made.Skip(1).Append(made[0]));
        }
    }

    public bool Can(string what) => scene is not null && what switch
    {
        "menu" or "paste" or "fit" or "larger" or "smaller" => true,
        "select-all" => Steps.Count > 0 && !IsHeld,
        "scene-next" or "scene-before" => outline is { Scenes.Count: > 1 },
        "move-up" or "move-down" => Services.Selection.Objects.Count == 1 && !IsHeld,
        "duplicate" or "remove" or "copy" or "cut" => Services.Selection.Object is not null && !IsHeld,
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
                _ = RunNewAsync(new JsonObject { ["do"] = "duplicate", ["ids"] = Ids(Services.Selection.Objects) });
                break;
            case "select-all":
                Services.Selection.SelectObjects(Steps.Select(one => one.Id));
                break;
            case "remove":
                Remove(Services.Selection.Objects);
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

    private static JsonArray Ids(IEnumerable<string> ids) => new([.. ids.Select(id => (JsonNode)id)]);

    /// <summary>Locks all of them, or if they all were, none.</summary>
    private void Lock(IReadOnlyList<string> ids)
    {
        var all = ids.All(IsLocked);
        var commands = ids.Where(id => IsLocked(id) == all).Select(id => all
            ? new JsonObject { ["do"] = "unset", ["target"] = id, ["path"] = "/locked" }
            : new JsonObject { ["do"] = "set", ["target"] = id, ["path"] = "/locked", ["value"] = true }).ToList();
        Run(commands is [var only] ? only : new JsonObject { ["do"] = "many", ["label"] = "set", ["commands"] = new JsonArray([.. commands]) });
    }

    public void Remove(IReadOnlyList<string> ids)
    {
        if (Services.Selection.Objects.Intersect(ids).Any())
        {
            Services.Selection.SelectObjects(Services.Selection.Objects.Except(ids));
        }
        Run(new JsonObject { ["do"] = "remove", ["ids"] = Ids(ids) });
    }

    /// <summary>The selected objects as a text for the clipboard.</summary>
    public async Task<string?> CopyAsync()
    {
        try
        {
            return Services.Selection.Objects is { Count: > 0 } ids ? await Services.Project.CopyAsync(ids) : null;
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

    /// <summary>How several can be brought into line.</summary>
    public IReadOnlyList<Offer> Lines => [.. LineUps.All.Select(one => new Offer("", Words.Get(one.Name), "", () => Line(one.How)))];

    /// <param name="at">Where the menu was asked for; without it, for the selected object.</param>
    public IReadOnlyList<Offer> Offers(Spot? at)
    {
        Offer Same(string icon, string action, string? name = null, bool isDanger = false) =>
            new(icon, name ?? Words.Get($"Action.{action}"), action, () => Do(action), IsDanger: isDanger);
        var all = new List<Offer>();
        if (Chosen is { Count: > 1 } several)
        {
            all.Add(new Offer("Grid", Words.Get("Scene.Place"), "", null,
                [.. new[] { (-1, "Left"), (0, "Middle"), (1, "Right") }.Select(one =>
                    new Offer(Side == one.Item1 ? "Check" : "", Words.Get($"Scene.{one.Item2}"), "", () => Align(one.Item1)))]));
            all.Add(new Offer("Layers", Words.Get("Flow.Line"), "", null, Lines));
            var ids = several.Select(one => one.Id).ToList();
            all.Add(new Offer("Lock", Words.Get(ids.All(IsLocked) ? "Objects.Unlock" : "Objects.Lock"), "", () => Lock(ids)));
            all.AddRange([Same("Plus", "duplicate"), Same("Save", "copy"), Same("Close", "cut")]);
        }
        else if (Selected is { } thing && ObjectOf(thing.Id) is { } item)
        {
            all.Add(new Offer("Grid", Words.Get("Scene.Place"), "", null,
            [
                .. new[] { (-1, "Left"), (0, "Middle"), (1, "Right") }.Select(one =>
                    new Offer(Side == one.Item1 ? "Check" : "", Words.Get($"Scene.{one.Item2}"), "", () => Align(one.Item1))),
                .. IsTalk(item) || PartOf(item, Character) is not null ? Array.Empty<Offer>() : [new Offer("Fit", Words.Get("Scene.Fill"), "", Fill)],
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
            all.Add(new Offer("Lock", Words.Get(IsLocked(thing.Id) ? "Objects.Unlock" : "Objects.Lock"), "", () => Lock([thing.Id])));
            all.AddRange([Same("Plus", "duplicate"), Same("Save", "copy"), Same("Close", "cut")]);
        }
        all.Add(Same("Save", "paste"));
        all.Add(new Offer(IsSeveral ? "Check" : "", Words.Get("Scene.Several"), "", () => IsSeveral = !IsSeveral));
        all.Add(Same("", "select-all"));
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
