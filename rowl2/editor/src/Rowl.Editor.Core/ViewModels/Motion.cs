// SPDX-License-Identifier: FSL-1.1-MIT
using System.Collections.ObjectModel;
using System.Diagnostics;
using System.Globalization;
using System.Text.Json;
using System.Text.Json.Nodes;
using CommunityToolkit.Mvvm.ComponentModel;
using Rowl.Bridge;
using Rowl.Editor.Core.Commands;
using Rowl.Editor.Core.Models;
using Rowl.Editor.Core.Motion;
using Rowl.Editor.Core.Panels;
using Rowl.Editor.Core.Services;
using Rowl.Editor.Core.Sound;

namespace Rowl.Editor.Core.ViewModels;

/// <summary>
/// Everything that moves in the selected scene: how it takes the place of another one, the camera, and what its
/// objects do from key to key. The picture shows the moment at the playhead, as players see it.
/// </summary>
public sealed partial class MotionViewModel : PanelViewModel, IDoes, IPictures, IFieldHost
{
    /// <summary>A timeline is at least so many seconds long.</summary>
    private const double Shortest = 2;

    private const int LongestSide = 4096;

    /// <summary>More pictures than this in a second nobody sees.</summary>
    private static readonly TimeSpan Frame = TimeSpan.FromMilliseconds(16);

    /// <summary>What was opened and closed below the timeline, for as long as the editor runs.</summary>
    private static readonly Dictionary<string, bool> Opened = [];

    private readonly Stopwatch watch = new();
    private readonly List<PictureTrial> trials = [];
    private IReadOnlyList<ComponentKind> kinds = [];
    private JsonObject written = [];
    /// <summary><see cref="written"/> with what somebody drags just now.</summary>
    private JsonObject shown = [];
    private byte[] pixels = [];
    private (int Width, int Height) size;
    private double began;
    private string? scene;
    private bool stale = true;
    private bool old;
    private bool drawing;
    private int working;
    private int turn;

    /// <summary>Counts what was written here; whoever read before that has read something old.</summary>
    private int version;

    /// <summary>Why the last change was not made; it stays until the next one.</summary>
    private string? mistake;

    public MotionViewModel(IEditorServices services)
        : base(services)
    {
        scene = services.Selection.Scene;
        Reader = new FieldReader(null, (_, _) => false);
        On<ProjectChanged>(what =>
        {
            stale = true;
            Redraw();
        });
        On<SelectionChanged>(selection =>
        {
            if (selection.Scene != scene)
            {
                (scene, stale, Before, mistake) = (selection.Scene, true, null, null);
                version++;
                Cancel();
                Pause();
                (written, shown, Lane, Key, Time) = ([], [], null, null, 0);
                Show();
                FindBefore();
            }
            else if (GroupOf(Lane)?.Object is { } item && item != selection.Object)
            {
                (Lane, Key) = (null, null);
            }
            Show();
            Redraw();
        });
        FindBefore();
        Redraw();
    }

    /// <summary>How much wider than high the game is.</summary>
    [ObservableProperty]
    public partial double Shape { get; private set; } = 16.0 / 9;

    /// <summary>The scene, and every object that moves or is selected.</summary>
    [ObservableProperty]
    public partial IReadOnlyList<MotionGroup> Groups { get; private set; } = [];

    /// <summary>Until everything that has an end is over, in seconds.</summary>
    [ObservableProperty]
    public partial double Length { get; private set; } = Shortest;

    /// <summary>Where the playhead is, in seconds since the scene began.</summary>
    [ObservableProperty]
    public partial double Time { get; private set; }

    [ObservableProperty]
    public partial bool IsPlaying { get; private set; }

    /// <summary>It begins again at the end.</summary>
    [ObservableProperty]
    public partial bool Loops { get; set; } = true;

    /// <summary>The scene that this one takes the place of; null for an empty picture.</summary>
    [ObservableProperty]
    public partial string? Before { get; private set; }

    /// <summary>The scenes that lead here, with their names.</summary>
    [ObservableProperty]
    public partial IReadOnlyList<(string Id, string Name)> Ways { get; private set; } = [];

    [ObservableProperty]
    public partial string? Notice { get; private set; } = Words.Get("Scene.Empty");

    /// <summary>What <see cref="Fields"/> belong to.</summary>
    [ObservableProperty]
    public partial string Title { get; private set; } = "";

    /// <summary>The <see cref="Motion.Lane.Id"/> of the row that is selected.</summary>
    public string? Lane { get; private set; }

    /// <summary>Which key of it, as in the file.</summary>
    public int? Key { get; private set; }

    /// <summary>All values of what is selected.</summary>
    public ObservableCollection<FieldViewModel> Fields { get; } = [];

    public bool HasScene => scene is not null;

    /// <summary>How many pictures were drawn.</summary>
    public int Drawn { get; private set; }

    public bool IsHeld => trials.Count > 0;

    /// <summary>Whether everything is done and seen.</summary>
    public bool IsSettled => !drawing && !old && working == 0 && !IsHeld;

    public event Action<int, int, ReadOnlyMemory<byte>>? PictureReady;

    /// <summary>Other rows are there, or something else is selected.</summary>
    public event Action? Changed;

    public override void Dispose()
    {
        Pause();
        base.Dispose();
    }

    // --- What is there ---

    public Lane? Find(string? id) => id is null ? null : Groups.SelectMany(group => group.Lanes).FirstOrDefault(lane => lane.Id == id);

    public MotionGroup? GroupOf(string? id) => id is null ? null : Groups.FirstOrDefault(group => group.Lanes.Any(lane => lane.Id == id));

    public static string NameOf(MotionGroup group) => group.Object is null ? Words.Get("Motion.Scene") : group.Name;

    public static string NameOf(Lane lane) => Words.Get(lane.IsTrack ? $"Value.{lane.Channel}" : $"Motion.{lane.Kind}");

    private void Show()
    {
        Groups = scene is null ? [] : Timeline.Read(shown, Services.Selection.Object);
        Length = Math.Max(Groups.SelectMany(group => group.Lanes.Select(group.End)).DefaultIfEmpty(0).Max(), Shortest);
        if (Find(Lane) is not { } lane)
        {
            (Lane, Key) = (null, null);
        }
        else if (lane.Keys.All(key => key.At != Key))
        {
            Key = null;
        }
        Fill();
        Changed?.Invoke();
    }

    private async void FindBefore()
    {
        var (own, asked) = (++turn, scene);
        Ways = [];
        if (asked is null)
        {
            return;
        }
        try
        {
            var flow = await Services.Project.FlowAsync();
            if (own == turn && !IsClosed)
            {
                Ways = [.. flow.Scenes.Where(one => one.Id != asked && (one.Next.Any(way => way.To == asked) || one.Options.Any(way => way.To == asked))).Select(one => (one.Id, one.Title))];
                ComeFrom(Ways.Count > 0 ? Ways[0].Id : null);
            }
        }
        catch (Exception error) when (error is BridgeException or ObjectDisposedException)
        {
            // Then it comes out of nothing.
        }
    }

    public void ComeFrom(string? other)
    {
        // An answer that is still on its way does not count any more.
        turn++;
        Before = other;
        Redraw();
    }

    // --- The picture ---

    /// <summary>Tells how many pixels there is room for; nothing is drawn while there is none.</summary>
    public void Resize(int width, int height)
    {
        var wanted = (Math.Clamp(width, 0, LongestSide), Math.Clamp(height, 0, LongestSide));
        if (wanted != size)
        {
            size = wanted;
            Redraw();
        }
    }

    private async void Redraw()
    {
        old = true;
        if (drawing)
        {
            return;
        }
        drawing = true;
        while ((old || IsPlaying) && !IsClosed)
        {
            old = false;
            var since = Stopwatch.GetTimestamp();
            Advance();
            await Draw();
            if (IsPlaying && Stopwatch.GetElapsedTime(since) is var spent && spent < Frame)
            {
                await Task.Delay(Frame - spent);
            }
        }
        drawing = false;
    }

    private async Task Draw()
    {
        var asked = scene;
        try
        {
            if (asked is null)
            {
                Notice = Words.Get("Scene.Empty");
                PictureReady?.Invoke(0, 0, default);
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
            var bytes = width * height * 4;
            if (pixels.Length < bytes)
            {
                pixels = new byte[bytes];
            }
            var before = Before;
            var view = new PictureView(asked, null, [.. trials]) { At = Time, Before = before };
            try
            {
                var about = await Services.Project.DrawAsync(view, width, height, pixels.AsMemory(0, bytes));
                if (!IsClosed && asked == scene)
                {
                    Notice = mistake ?? (about.Problems.Count == 0 ? null : string.Join('\n', about.Problems));
                    Drawn++;
                    PictureReady?.Invoke(width, height, pixels.AsMemory(0, bytes));
                }
            }
            catch (BridgeException error) when (error.Code == BridgeError.NotFound && before is not null && before == Before)
            {
                // That scene was taken away.
                (Before, old) = (null, true);
            }
        }
        catch (BridgeException error)
        {
            // Whatever was not read is read the next time.
            stale = true;
            Pause();
            Notice = Mistakes.InWords(error);
        }
        catch (ObjectDisposedException)
        {
            Pause();
        }
    }

    private async Task ReadAsync(string asked)
    {
        stale = false;
        var own = version;
        if (kinds.Count == 0)
        {
            kinds = await Services.Project.TypesAsync();
        }
        if ((await Services.Project.OutlineAsync()).Project?.Resolution is [> 0 and var wide, > 0 and var high])
        {
            Shape = (double)wide / high;
        }
        var json = await Services.Project.WrittenAsync(asked) as JsonObject ?? [];
        if (asked != scene || IsClosed)
        {
            return;
        }
        if (own != version)
        {
            // Something was written meanwhile.
            stale = true;
        }
        else if (held is null)
        {
            // Whoever drags goes on with what was there; it is read again when they let go.
            (written, shown) = (json, json);
            Show();
        }
    }

    // --- Time ---

    public void Play()
    {
        if (scene is not null && !IsPlaying)
        {
            Time = Time >= Length - 0.001 ? 0 : Time;
            (began, IsPlaying) = (Time, true);
            watch.Restart();
            Redraw();
        }
    }

    public void Pause()
    {
        IsPlaying = false;
        watch.Reset();
    }

    public void Toggle()
    {
        if (IsPlaying)
        {
            Pause();
        }
        else
        {
            Play();
        }
    }

    private void Advance()
    {
        if (!IsPlaying)
        {
            return;
        }
        var time = began + watch.Elapsed.TotalSeconds;
        if (time < Length)
        {
            Time = time;
        }
        else if (Loops)
        {
            (Time, began) = (0, 0);
            watch.Restart();
        }
        else
        {
            Time = Length;
            Pause();
            old = true;
        }
    }

    /// <summary>Shows another moment.</summary>
    public void GoTo(double time)
    {
        Time = Math.Max(Math.Round(time, 3), 0);
        if (IsPlaying)
        {
            began = Time;
            watch.Restart();
        }
        Redraw();
    }

    /// <summary>Goes to the next key or end of anything, or to the one before.</summary>
    public void Step(int by)
    {
        Pause();
        var times = Groups.SelectMany(group => group.Lanes.SelectMany(lane => lane.IsTrack ? lane.Keys.Select(key => group.Seen(lane, key.Time)) : [group.End(lane)]))
            .Append(0).Append(Length).Select(time => Math.Round(time, 3)).Distinct().Order().ToList();
        var next = by > 0 ? times.Where(time => time > Time + 0.0005).Take(1) : times.Where(time => time < Time - 0.0005).TakeLast(1);
        GoTo(next.DefaultIfEmpty(Time).First());
    }

    // --- What is selected ---

    public void Select(string? lane, int? key = null)
    {
        (Lane, Key) = (lane, key);
        var item = GroupOf(lane)?.Object;
        if (item is not null && item != Services.Selection.Object)
        {
            // The rows are read again when this has arrived.
            Services.Selection.SelectObject(item);
        }
        Show();
    }

    public void SelectGroup(MotionGroup group)
    {
        (Lane, Key) = (null, null);
        if (group.Object is { } item && item != Services.Selection.Object)
        {
            Services.Selection.SelectObject(item);
        }
        Show();
    }

    // --- Changes ---

    /// <summary>What a drag has made of it so far; it is only written when somebody lets go.</summary>
    private (string Part, string Path, JsonNode Value)? held;

    private void Try(string part, string path, JsonNode value)
    {
        held = (part, path, value);
        trials.Clear();
        trials.Add(new PictureTrial(part, path, value.DeepClone()));
        shown = (JsonObject)written.DeepClone();
        Put(shown, part, path, value.DeepClone());
        Show();
        Redraw();
    }

    /// <summary>Everything is as it was before the drag.</summary>
    public void Cancel()
    {
        from = null;
        if (IsHeld)
        {
            (held, shown, stale) = (null, written, true);
            trials.Clear();
            Show();
            Redraw();
        }
    }

    public async void Drop()
    {
        if (held is not var (part, path, value))
        {
            return;
        }
        held = null;
        // Whatever comes next begins with this already.
        written = shown;
        var own = ++version;
        await RunAsync(Set(part, path, value));
        if (own == version && held is null && !IsClosed)
        {
            trials.Clear();
            stale = true;
            Redraw();
        }
    }

    private static JsonObject Set(string part, string path, JsonNode? value) =>
        new() { ["do"] = "set", ["target"] = part, ["path"] = path, ["value"] = value?.DeepClone() };

    private static void Put(JsonObject scene, string part, string path, JsonNode value)
    {
        JsonNode? at = Timeline.Items(scene["objects"]).SelectMany(item => Timeline.Items(item["components"])).FirstOrDefault(one => Timeline.Text(one, "id", "") == part);
        var steps = path.Split('/')[1..];
        foreach (var step in steps[..^1])
        {
            at = at is JsonArray list ? list[int.Parse(step, CultureInfo.InvariantCulture)] : at is JsonObject own ? own[step] ??= new JsonObject() : null;
        }
        if (at is JsonArray items)
        {
            items[int.Parse(steps[^1], CultureInfo.InvariantCulture)] = value;
        }
        else if (at is JsonObject last)
        {
            last[steps[^1]] = value;
        }
    }

    private JsonNode? At(string part, string path)
    {
        JsonNode? at = Timeline.Items(written["objects"]).SelectMany(item => Timeline.Items(item["components"])).FirstOrDefault(one => Timeline.Text(one, "id", "") == part);
        foreach (var step in path.Split('/')[1..])
        {
            at = at is JsonArray list ? list[int.Parse(step, CultureInfo.InvariantCulture)] : at is JsonObject own ? own[step] : null;
        }
        return at;
    }

    /// <returns>Whether it was done.</returns>
    private async Task<bool> RunAsync(params JsonObject[] commands)
    {
        working++;
        try
        {
            Notice = mistake = null;
            await Services.Commands.DispatchAsync(new EngineCommand(commands is [var only] ? only : new JsonObject
            {
                ["do"] = "many",
                ["label"] = "animate",
                ["commands"] = new JsonArray([.. commands]),
            }));
            return true;
        }
        catch (BridgeException error)
        {
            Notice = mistake = Mistakes.InWords(error);
            stale = true;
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

    private async void Run(params JsonObject[] commands) => await RunAsync(commands);

    /// <summary>Drags the selected key to another time of the scene and to another value.</summary>
    /// <param name="value">Null leaves it.</param>
    public void Move(double seen, double? value = null)
    {
        if (Find(Lane) is not { IsTrack: true } lane || Key is not { } at || GroupOf(Lane) is not { } group)
        {
            return;
        }
        // The key that is held may be at another place among the others by now, so everything begins at what is written.
        if (from?.Lane != lane.Id)
        {
            from = (lane.Id, at);
        }
        if (At(lane.Part, $"{lane.Path}/keys") is JsonArray keys && from is var (_, first) && first < keys.Count)
        {
            var usual = Timeline.KeysOf(keys).FirstOrDefault(key => key.At == first)?.Value ?? 0;
            var (moved, now) = Timeline.Moved(keys, first, group.Inner(lane, seen), value ?? usual);
            Key = now;
            Try(lane.Part, $"{lane.Path}/keys", moved);
        }
    }

    /// <summary>The key that is dragged, where it is in the file.</summary>
    private (string Lane, int At)? from;

    /// <summary>Drags the end of something that goes on for some time.</summary>
    public void Stretch(double end)
    {
        if (Find(Lane) is { IsTrack: false } lane)
        {
            Try(lane.Part, lane.LengthPath, Math.Round(Math.Clamp(end, 0.05, 60), 3));
        }
    }

    /// <summary>Somebody lets go, or gives up.</summary>
    public void Leave(bool keep)
    {
        var start = from;
        from = null;
        if (keep)
        {
            Drop();
        }
        else
        {
            Key = start is var (_, at) ? at : Key;
            Cancel();
        }
    }

    /// <summary>One more key at the playhead, with the value that is there already.</summary>
    public void AddKey(string? where = null)
    {
        if (Find(where ?? Lane) is not { IsTrack: true } lane || GroupOf(lane.Id) is not { } group)
        {
            return;
        }
        AddKey(lane, group.Inner(lane, Time));
    }

    public void AddKeyAt(string where, double seen)
    {
        if (Find(where) is { IsTrack: true } lane && GroupOf(where) is { } group)
        {
            AddKey(lane, group.Inner(lane, seen));
        }
    }

    private void AddKey(Lane lane, double time)
    {
        if (lane.Keys.FirstOrDefault(key => Math.Abs(key.Time - time) < 0.0015) is { } there)
        {
            Select(lane.Id, there.At);
            return;
        }
        var next = lane.Keys.FirstOrDefault(key => key.Time > time) ?? (lane.Keys is [.., var last] ? last : null);
        var easing = next is null || Curves.Bezier(next.Easing) is not null ? "linear" : next.Easing;
        var (keys, at) = Timeline.With(At(lane.Part, $"{lane.Path}/keys") as JsonArray, time, lane.ValueAt(time), easing);
        Commit(lane.Id, at, Set(lane.Part, $"{lane.Path}/keys", keys));
    }

    /// <summary>Selects what is there once it is written.</summary>
    private async void Commit(string? lane, int? key, params JsonObject[] commands) => await CommitAsync(lane, key, commands);

    private async Task CommitAsync(string? lane, int? key, params JsonObject[] commands)
    {
        var asked = scene;
        version++;
        var isDone = await RunAsync(commands);
        if (!isDone)
        {
            Redraw();
        }
        else if (asked is not null && asked == scene && !IsClosed)
        {
            try
            {
                (Lane, Key) = (lane, key);
                await ReadAsync(asked);
            }
            catch (Exception error) when (error is BridgeException or ObjectDisposedException)
            {
                stale = true;
            }
            Redraw();
        }
    }

    /// <summary>Takes away the selected key, or the row when no key is selected.</summary>
    public void Remove()
    {
        if (Find(Lane) is not { } lane)
        {
            return;
        }
        if (!lane.IsTrack)
        {
            Commit(null, null, Set(lane.Part, lane.LengthPath, 0));
        }
        else
        {
            var path = Key is { } at ? $"{lane.Path}/keys/{at}" : lane.Path;
            Commit(Key is null ? null : Lane, null, new JsonObject { ["do"] = "unset", ["target"] = lane.Part, ["path"] = path });
        }
    }

    public bool Can(string what) => what is "remove" && Find(Lane) is not null || what is "follow" && scene is not null;

    public void Do(string what)
    {
        if (what == "remove")
        {
            Remove();
        }
        else if (what == "follow" && Can(what))
        {
            Toggle();
        }
    }

    // --- What can be added ---

    public IReadOnlyList<Offer> Offers(MotionGroup group) => group.Object is null ? SceneOffers() : ObjectOffers(group);

    private List<Offer> SceneOffers()
    {
        var there = Groups.Where(group => group.Object is null).SelectMany(group => group.Lanes).Select(lane => lane.Kind).ToHashSet();
        var all = new List<Offer>();
        void Add(LaneKind kind, string icon, string type, params (string Path, JsonNode Value)[] values)
        {
            if (!there.Contains(kind))
            {
                all.Add(new Offer(icon, Words.Get($"Motion.{kind}"), "", () => Begin(type, values)));
            }
        }
        Add(LaneKind.Transition, "Sparkle", "rowl.transition", ("effect", "dissolve"), ("duration", 1.0));
        Add(LaneKind.Flash, "Bolt", "rowl.transition", ("flash", new JsonObject { ["color"] = "#ffffff", ["duration"] = 0.5, ["intensity"] = 1.0 }));
        Add(LaneKind.Pan, "Move", "rowl.camera", ("pan_duration", 1.5));
        Add(LaneKind.Zoom, "Search", "rowl.camera", ("zoom_duration", 1.5));
        Add(LaneKind.Shake, "Stage", "rowl.camera", ("shake", new JsonObject { ["intensity"] = 12.0, ["duration"] = 0.5, ["frequency"] = 25.0, ["damping"] = 1.0 }));
        return all;
    }

    /// <summary>Writes something into the component of the scene that is there for it, or into a new one.</summary>
    private void Begin(string type, (string Path, JsonNode Value)[] values)
    {
        if (scene is not { } here)
        {
            return;
        }
        var part = Timeline.Items(written["objects"]).SelectMany(item => Timeline.Items(item["components"])).LastOrDefault(one => Timeline.Text(one, "type", "") == type);
        if (part is not null)
        {
            var own = Timeline.Text(part, "id", "");
            Arrive(here, type, [Set(own, "/enabled", true), .. values.Select(one => Set(own, $"/data/{one.Path}", one.Value))]);
            return;
        }
        var data = new JsonObject();
        if (type == "rowl.transition" && values.All(one => one.Path != "duration"))
        {
            // Only the light, and not the usual change.
            data["duration"] = 0;
        }
        foreach (var (path, value) in values)
        {
            data[path] = value.DeepClone();
        }
        Arrive(here, type, new JsonObject
        {
            ["do"] = "add_object",
            ["scene"] = here,
            ["name"] = Words.Get(type == "rowl.camera" ? "Schema.Camera" : "Schema.Transition"),
            ["components"] = new JsonArray(new JsonObject { ["type"] = type, ["data"] = data }),
        });
    }

    /// <summary>How far and how long is in the inspector, so what has been added is selected.</summary>
    private async void Arrive(string here, string type, params JsonObject[] commands)
    {
        if (!await RunAsync(commands))
        {
            return;
        }
        try
        {
            var item = Timeline.Items((await Services.Project.WrittenAsync(here))?["objects"])
                .LastOrDefault(one => Timeline.Items(one["components"]).Any(part => Timeline.Text(part, "type", "") == type));
            if (item is not null && Services.Selection.Scene == here && !IsClosed)
            {
                Services.Selection.SelectObject(Timeline.Text(item, "id", ""));
            }
        }
        catch (Exception error) when (error is BridgeException or ObjectDisposedException)
        {
            // It has been added; somebody can still select it.
        }
    }

    private List<Offer> ObjectOffers(MotionGroup group)
    {
        var there = group.Lanes.Where(lane => lane.IsTrack).Select(lane => lane.Channel).ToHashSet();
        var all = Timeline.Channels.Where(channel => !there.Contains(channel))
            .Select(channel => new Offer("Plus", Words.Get($"Value.{channel}"), "", () => AddTrack(group, channel))).ToList();
        if (group.Lanes.All(lane => lane.Kind != LaneKind.Enter) && PlaceOf(group) is { } place)
        {
            all.Add(new Offer("Sparkle", Words.Get("Motion.Enter"), "", () => Run(
                Set(place, "/data/enter/effect", "fade"), Set(place, "/data/enter/duration", 0.6))));
        }
        all.Add(new Offer("Speed", Words.Get("Motion.Ready"), "", null, [.. MotionPreset.All.Select(one => new Offer("", Words.Get($"Motion.Ready.{one.Id}"), "", () => Use(group, one)))]));
        if (group.Animation is { } animation)
        {
            all.Add(new Offer("Trash", Words.Get("Motion.RemoveAll"), "", () => Commit(null, null, new JsonObject { ["do"] = "remove", ["ids"] = new JsonArray(animation) }), IsDanger: true));
        }
        return all;
    }

    private JsonObject? PartOf(string item, string type) => Timeline.Items(written["objects"]).Where(one => Timeline.Text(one, "id", "") == item)
        .SelectMany(one => Timeline.Items(one["components"])).FirstOrDefault(one => Timeline.Text(one, "type", "") == type);

    private string? PlaceOf(MotionGroup group) => group.Object is { } item && PartOf(item, "rowl.transform") is { } part ? Timeline.Text(part, "id", "") : null;

    public void AddTrack(MotionGroup group, string channel)
    {
        var usual = Motion.Lane.Neutral(channel);
        var track = new JsonObject
        {
            ["channel"] = channel,
            ["keys"] = Timeline.With(Timeline.With(null, 0, usual).Keys, 1, usual, "ease_in_out").Keys,
        };
        if (group.Animation is { } animation)
        {
            var count = (At(animation, "/data/tracks") as JsonArray)?.Count ?? 0;
            Commit($"{animation}/data/tracks/{count}", 1, count > 0
                ? new JsonObject { ["do"] = "insert", ["target"] = animation, ["path"] = "/data/tracks", ["value"] = track }
                : Set(animation, "/data/tracks", new JsonArray(track)));
        }
        else
        {
            Begin(group, new JsonArray(track), "once", 1);
        }
    }

    /// <summary>Takes a ready animation; what was there before it is gone, until somebody takes that back.</summary>
    public void Use(MotionGroup group, MotionPreset preset)
    {
        if (group.Animation is { } animation)
        {
            Commit(null, null, Set(animation, "/data/tracks", preset.Written()), Set(animation, "/data/repeat", preset.Repeat));
        }
        else
        {
            Begin(group, preset.Written(), preset.Repeat, null);
        }
    }

    /// <param name="key">This one of the first track is selected then.</param>
    private async void Begin(MotionGroup group, JsonArray tracks, string repeat, int? key)
    {
        if (group.Object is not { } item)
        {
            return;
        }
        // One that is only turned off is used again.
        if (PartOf(item, "rowl.animation") is { } off)
        {
            var own = Timeline.Text(off, "id", "");
            Commit(key is null ? null : $"{own}/data/tracks/0", key, Set(own, "/enabled", true), Set(own, "/data/tracks", tracks), Set(own, "/data/repeat", repeat));
            return;
        }
        await CommitAsync(null, null, new JsonObject
        {
            ["do"] = "add_component",
            ["object"] = item,
            ["component"] = new JsonObject { ["type"] = "rowl.animation", ["data"] = new JsonObject { ["tracks"] = tracks, ["repeat"] = repeat } },
        });
        if (key is not null && Groups.FirstOrDefault(one => one.Object == item) is { Animation: { } made })
        {
            Select($"{made}/data/tracks/0", key);
        }
    }

    // --- The values of what is selected ---

    /// <summary>The curve that leads to the selected key, or that of the row; null if it has none.</summary>
    public string? Easing => Find(Lane) is not { } lane || lane.Kind is LaneKind.Flash or LaneKind.Shake ? null
        : !lane.IsTrack ? lane.Easing : lane.Keys.FirstOrDefault(key => key.At == Key)?.Easing;

    private string EasingPath(Lane lane) => lane.Kind switch
    {
        LaneKind.Pan or LaneKind.Zoom => "/data/easing",
        LaneKind.Track => $"{lane.Path}/keys/{Key}/easing",
        _ => $"{lane.Path}/easing",
    };

    /// <summary>Tries another curve; <see cref="Leave"/> keeps it.</summary>
    public void Bend(string curve)
    {
        if (Easing is not null && Find(Lane) is { } lane)
        {
            Try(lane.Part, EasingPath(lane), curve);
        }
    }

    private void Fill()
    {
        var (title, target, rows) = Rows();
        Title = title;
        if (rows.Count == Fields.Count && Fields.Zip(rows).All(pair => pair.First.Fits(pair.Second)) && filled == target)
        {
            foreach (var (field, row) in Fields.Zip(rows))
            {
                field.Take(row);
            }
            return;
        }
        filled = target;
        foreach (var field in Fields)
        {
            field.Cancel();
        }
        Fields.Clear();
        foreach (var row in rows)
        {
            Fields.Add(new FieldViewModel(target, target, row, this));
        }
    }

    private string filled = "";

    private (string Title, string Target, List<FieldValue> Rows) Rows()
    {
        var item = Services.Selection.Object;
        var lane = Find(Lane);
        var group = lane is null ? Groups.FirstOrDefault(one => one.Object is not null && one.Object == item) : GroupOf(Lane);
        if (group is null || (lane is null && group.Animation is null))
        {
            return ("", "", []);
        }
        var part = lane?.Part ?? group.Animation!;
        var json = Timeline.Items(shown["objects"]).SelectMany(one => Timeline.Items(one["components"])).FirstOrDefault(one => Timeline.Text(one, "id", "") == part);
        var fields = kinds.FirstOrDefault(kind => json is not null && kind.Type == Timeline.Text(json, "type", ""))?.Fields;
        if (json is null || fields is null)
        {
            return ("", "", []);
        }
        Reader = new FieldReader(null, (path, byDefault) => Opened.GetValueOrDefault(path, byDefault));
        var data = json["data"] as JsonObject ?? [];
        List<FieldValue> Read(IEnumerable<FieldSchema>? wanted, JsonNode? of, string way) =>
            [.. Reader.Read([.. wanted ?? []], JsonSerializer.SerializeToElement(of as JsonObject ?? [], EngineJson.Default.JsonObject), way)];
        IEnumerable<FieldSchema> Named(params string[] names) => fields.Where(field => names.Contains(field.Name));
        List<FieldValue> Inside(string name) => Read(fields.FirstOrDefault(field => field.Name == name)?.Fields, data[name], $"/data/{name}");
        var title = lane is null ? NameOf(group) : $"{NameOf(group)} · {NameOf(lane)}";
        return (title, part, lane switch
        {
            null => Read(Named("repeat", "delay", "speed"), data, "/data"),
            { Kind: LaneKind.Transition } => Read(Named("effect", "duration", "direction", "easing", "color"), data, "/data"),
            { Kind: LaneKind.Flash } => Inside("flash"),
            { Kind: LaneKind.Shake } => Inside("shake"),
            { Kind: LaneKind.Enter } => Inside("enter"),
            { Kind: LaneKind.Pan or LaneKind.Zoom } => Read(Named("position", "zoom", "rotation", "pan_duration", "zoom_duration", "easing"), data, "/data"),
            _ when Key is { } at => Read(
                fields.FirstOrDefault(field => field.Name == "tracks")?.Fields?.FirstOrDefault(field => field.Name == "keys")?.Fields,
                ((data["tracks"] as JsonArray)?[int.Parse(lane.Path.Split('/')[^1], CultureInfo.InvariantCulture)]?["keys"] as JsonArray)?[at], $"{lane.Path}/keys/{at}"),
            _ => Read(Named("repeat", "delay", "speed"), data, "/data"),
        });
    }

    internal FieldReader Reader { get; private set; }

    public Func<string, string> KeysOf => Services.KeysOf;

    IEditorServices IFieldHost.Services => Services;

    ICommandBus IFieldHost.Commands => Services.Commands;

    SoundRoom IFieldHost.Sounds => Services.Sounds;

    FieldReader IFieldHost.Reader => Reader;

    void IFieldHost.Pick(FieldViewModel field, Action<string> take)
    {
        // Nothing here is chosen from a list of the project.
    }

    Task<string?> IFieldHost.ImportAsync(string path, string type) => Task.FromResult<string?>(null);

    string IFieldHost.FileOf(string asset) => AssetEntry.FileOf(Services.Project.Folder, asset);

    void IFieldHost.Open(string owner, string path, bool open)
    {
        Opened[path] = open;
        Fill();
    }

    void IFieldHost.Read()
    {
        stale = true;
        Redraw();
    }

    void IFieldHost.Run(JsonObject command) => Run(command);
}
