// SPDX-License-Identifier: FSL-1.1-MIT
using System.Text.Json.Nodes;

namespace Rowl.Editor.Core.Motion;

/// <summary>What a row of the timeline is about.</summary>
public enum LaneKind
{
    /// <summary>The scene takes the place of the one before.</summary>
    Transition,
    Flash,
    Pan,
    Zoom,
    Shake,

    /// <summary>An object comes.</summary>
    Enter,

    /// <summary>Something of an object changes from key to key.</summary>
    Track,
}

/// <summary>A value at a moment.</summary>
/// <param name="At">Which one it is in the file.</param>
/// <param name="Time">In seconds, before the speed and the delay of the animation.</param>
/// <param name="Easing">How it is reached from the key before.</param>
public sealed record MotionKey(int At, double Time, double Value, string Easing);

/// <summary>A row of the timeline: a track with its keys, or something that goes on for some time.</summary>
/// <param name="Part">The component that it is written in.</param>
/// <param name="Path">Where in there.</param>
/// <param name="Channel">What a track changes, such as <c>x</c>.</param>
/// <param name="Keys">In the order of their times.</param>
/// <param name="Length">How long it goes on, if it is no track.</param>
public sealed record Lane(string Part, string Path, LaneKind Kind, string Channel, IReadOnlyList<MotionKey> Keys, double Length, string Easing)
{
    public string Id => Part + Path;

    public bool IsTrack => Kind == LaneKind.Track;

    /// <summary>Where the length of one that is no track is written.</summary>
    public string LengthPath => Kind switch { LaneKind.Pan or LaneKind.Zoom => Path, _ => $"{Path}/duration" };

    /// <summary>What a track leaves as it is.</summary>
    public static double Neutral(string channel) => channel is "scale" or "opacity" ? 1 : 0;

    /// <summary>The value at a time of the keys, as the engine has it.</summary>
    public double ValueAt(double time)
    {
        var next = Keys.TakeWhile(key => key.Time <= time).Count();
        if (Keys.Count == 0)
        {
            return Neutral(Channel);
        }
        if (next == 0 || next == Keys.Count)
        {
            return Keys[Math.Min(next, Keys.Count - 1)].Value;
        }
        var (from, to) = (Keys[next - 1], Keys[next]);
        return from.Value + ((to.Value - from.Value) * Curves.At(to.Easing, (time - from.Time) / (to.Time - from.Time)));
    }
}

/// <summary>What moves of one object, or of the scene itself.</summary>
/// <param name="Object">Null for the scene.</param>
/// <param name="Animation">Its component with the tracks.</param>
public sealed record MotionGroup(string? Object, string Name, string? Animation, double Delay, double Speed, string Repeat, IReadOnlyList<Lane> Lanes)
{
    private double Pace => Speed > 0 ? Speed : 1;

    /// <summary>When something of a lane is seen, in seconds since the scene began.</summary>
    public double Seen(Lane lane, double time) => lane.IsTrack ? Delay + (time / Pace) : time;

    /// <summary>The other way round.</summary>
    public double Inner(Lane lane, double seen) => Math.Max(lane.IsTrack ? (seen - Delay) * Pace : seen, 0);

    /// <summary>The value of a track that players see at a time, and whether it comes from its own keys and not from a repetition.</summary>
    public (double Value, bool IsOwn) ValueSeen(Lane lane, double seen)
    {
        var time = (seen - Delay) * Pace;
        // An animation repeats as a whole.
        var length = Lanes.Where(one => one is { IsTrack: true, Keys.Count: > 0 }).Select(one => one.Keys[^1].Time).DefaultIfEmpty(0).Max();
        var isOwn = time >= 0 && time <= length;
        if (length > 0 && time > length)
        {
            time = Repeat switch
            {
                "again" => time % length,
                "back_and_forth" => Math.Min(time % (2 * length), (2 * length) - (time % (2 * length))),
                _ => length,
            };
        }
        return (lane.ValueAt(time), isOwn);
    }

    public double End(Lane lane) => lane.IsTrack ? (lane.Keys.Count > 0 ? Seen(lane, lane.Keys[^1].Time) : 0) : lane.Length;
}

/// <summary>Everything that moves in a scene, as it is written there.</summary>
public static class Timeline
{
    /// <summary>What a track can change.</summary>
    public static IReadOnlyList<string> Channels { get; } = ["x", "y", "scale", "rotation", "opacity"];

    private const double Longest = 60;

    /// <param name="scene">The file of the scene.</param>
    /// <param name="selected">This object is there even if nothing of it moves.</param>
    /// <returns>The scene first, then its objects.</returns>
    public static IReadOnlyList<MotionGroup> Read(JsonObject scene, string? selected)
    {
        var (whole, objects) = (new List<Lane>(), new List<MotionGroup>());
        foreach (var item in Items(scene["objects"]))
        {
            var id = Text(item, "id", "");
            var lanes = new List<Lane>();
            JsonObject? animation = null;
            foreach (var part in Items(item["components"]).Where(part => part["enabled"] is not JsonValue on || !on.TryGetValue<bool>(out var known) || known))
            {
                var (own, data) = (Text(part, "id", ""), part["data"] as JsonObject ?? []);
                switch (Text(part, "type", ""))
                {
                    case "rowl.transition":
                        Add(whole, new Lane(own, "/data", LaneKind.Transition, "", [], Number(data["duration"], 1), Text(data, "easing", "linear")));
                        Add(whole, Bar(own, "flash", LaneKind.Flash, data, "intensity"));
                        break;
                    case "rowl.camera":
                        var easing = Text(data, "easing", "ease_in_out");
                        Add(whole, new Lane(own, "/data/pan_duration", LaneKind.Pan, "", [], Number(data["pan_duration"], 0), easing));
                        Add(whole, new Lane(own, "/data/zoom_duration", LaneKind.Zoom, "", [], Number(data["zoom_duration"], 0), easing));
                        Add(whole, Bar(own, "shake", LaneKind.Shake, data, "intensity"));
                        break;
                    case "rowl.transform" when data["enter"] is JsonObject enter && Text(enter, "effect", "none") != "none":
                        Add(lanes, Bar(own, "enter", LaneKind.Enter, data, null));
                        break;
                    case "rowl.animation":
                        animation = part;
                        // They are counted as in the file, also when something else is between them.
                        lanes.AddRange((data["tracks"] as JsonArray ?? []).Select((one, at) => one is JsonObject track ? new Lane(
                            own, $"/data/tracks/{at}", LaneKind.Track, Text(track, "channel", "y"), KeysOf(track["keys"] as JsonArray), 0, "") : null).OfType<Lane>());
                        break;
                }
            }
            if (lanes.Count > 0 || animation is not null || id == selected)
            {
                var data = animation?["data"] as JsonObject ?? [];
                objects.Add(new MotionGroup(
                    id, Text(item, "name", ""), animation is null ? null : Text(animation, "id", ""),
                    Math.Max(Number(data["delay"], 0), 0), Math.Max(Number(data["speed"], 1), 0), Text(data, "repeat", "once"), lanes));
            }
        }
        return [new MotionGroup(null, "", null, 0, 1, "once", whole), .. objects];
    }

    private static void Add(List<Lane> lanes, Lane lane)
    {
        if (lane.Length > 0)
        {
            lanes.Add(lane);
        }
    }

    private static Lane Bar(string part, string name, LaneKind kind, JsonObject data, string? strength)
    {
        var own = data[name] as JsonObject ?? [];
        var isSeen = strength is null || Number(own[strength], 0) > 0;
        return new Lane(part, $"/data/{name}", kind, "", [], isSeen ? Math.Min(Number(own["duration"], 0), Longest) : 0, Text(own, "easing", "linear"));
    }

    /// <summary>The keys of a track, in the order of their times.</summary>
    public static IReadOnlyList<MotionKey> KeysOf(JsonArray? keys) =>
        [.. (keys ?? []).Select((key, at) => key is JsonObject own
            ? new MotionKey(at, Math.Max(Number(own["at"], 0), 0), Number(own["value"], 0), Text(own, "easing", "linear")) : null)
            .OfType<MotionKey>().OrderBy(key => key.Time)];

    // --- Other keys ---

    /// <summary>The keys with one more; where it is then.</summary>
    public static (JsonArray Keys, int At) With(JsonArray? keys, double time, double value, string easing = "linear")
    {
        var key = new JsonObject { ["at"] = Short(time), ["value"] = Short(value) };
        if (easing != "linear")
        {
            key["easing"] = easing;
        }
        return Sorted([.. (keys ?? []).Select(one => one?.DeepClone()), key], key);
    }

    /// <summary>The keys while one of them has another time and value; where it is then.</summary>
    public static (JsonArray Keys, int At) Moved(JsonArray keys, int at, double time, double value)
    {
        var all = keys.Select(one => one?.DeepClone()).ToList();
        var key = all[at] as JsonObject ?? [];
        (all[at], key["at"], key["value"]) = (key, Short(Math.Max(time, 0)), Short(value));
        return Sorted(all, key);
    }

    private static (JsonArray Keys, int At) Sorted(IReadOnlyList<JsonNode?> all, JsonNode moved)
    {
        var sorted = all.OrderBy(one => one is JsonObject own ? Number(own["at"], 0) : 0).ToList();
        return (new JsonArray([.. sorted]), sorted.IndexOf(moved));
    }

    private static double Short(double number) => Math.Round(number, 3);

    // --- What is written ---

    internal static IEnumerable<JsonObject> Items(JsonNode? list) => (list as JsonArray)?.OfType<JsonObject>() ?? [];

    internal static string Text(JsonObject json, string name, string none) => json[name] is JsonValue value && value.TryGetValue<string>(out var text) ? text : none;

    internal static double Number(JsonNode? json, double none) =>
        json is JsonValue value && value.GetValueKind() == System.Text.Json.JsonValueKind.Number && value.TryGetValue<double>(out var number) && double.IsFinite(number) ? number : none;
}

/// <summary>Animations that are ready, to begin with.</summary>
/// <param name="Id">What it is called, such as <c>float</c>.</param>
public sealed record MotionPreset(string Id, string Repeat, IReadOnlyList<(string Channel, IReadOnlyList<(double Time, double Value, string Easing)> Keys)> Tracks)
{
    private const string Soft = "ease_in_out";

    public static IReadOnlyList<MotionPreset> All { get; } =
    [
        new("float", "again", [("y", [(0, 0, "linear"), (1.5, -14, Soft), (3, 0, Soft)])]),
        new("breathe", "again", [("scale", [(0, 1, "linear"), (2, 1.015, Soft), (4, 1, Soft)])]),
        new("sway", "back_and_forth", [("rotation", [(0, -2, "linear"), (2, 2, Soft)])]),
        new("pulse", "again", [("scale", [(0, 1, "linear"), (0.2, 1.08, "ease_out"), (0.9, 1, Soft)])]),
        new("spin", "again", [("rotation", [(0, 0, "linear"), (4, 360, "linear")])]),
        new("blink", "again", [("opacity", [(0, 1, "linear"), (0.75, 0.25, Soft), (1.5, 1, Soft)])]),
        new("jump", "once", [("y", [(0, 0, "linear"), (0.2, -60, "ease_out"), (0.8, 0, "bounce")])]),
        new("shiver", "once", [("x", [(0, 0, "linear"), (0.06, -10, "linear"), (0.14, 10, "linear"), (0.22, -7, "linear"), (0.3, 7, "linear"), (0.4, 0, "linear")])]),
        new("arrive", "once", [("x", [(0, -300, "linear"), (0.7, 0, "ease_out")]), ("opacity", [(0, 0, "linear"), (0.4, 1, "linear")])]),
    ];

    public JsonArray Written() => new([.. Tracks.Select(track => new JsonObject
    {
        ["channel"] = track.Channel,
        ["keys"] = track.Keys.Aggregate(new JsonArray(), (keys, key) => Timeline.With(keys, key.Time, key.Value, key.Easing).Keys),
    })]);
}
