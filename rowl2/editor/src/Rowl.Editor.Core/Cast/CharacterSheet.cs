// SPDX-License-Identifier: FSL-1.1-MIT
using System.Globalization;
using System.Text.Json;
using System.Text.Json.Nodes;

namespace Rowl.Editor.Core.Cast;

/// <summary>Pictures that follow each other: the cells of one image, or files with numbers. The game does it in the same way.</summary>
public sealed record Book(int Columns, int Rows, int Count, double Fps, string Repeat, int Start)
{
    private int Cells => (int)Math.Min((long)Math.Max(Columns, 1) * Math.Max(Rows, 1), int.MaxValue);

    public bool IsSheet => Cells > 1;

    public int Frames => Math.Max(1, Count <= 0 ? Cells : IsSheet ? Math.Min(Count, Cells) : Count);

    public int At(double seconds)
    {
        var turned = (long)((Math.Max(seconds, 0) * Math.Max(Fps, 0)) + 1e-4) + (Math.Max(Start, 0) % Frames);
        var last = Frames - 1;
        if (Repeat == "once")
        {
            return (int)Math.Min(turned, last);
        }
        if (Repeat != "back_and_forth")
        {
            return (int)(turned % Frames);
        }
        var there = turned % Math.Max(2 * (long)last, 1);
        return (int)Math.Min(there, (2 * (long)last) - there);
    }

    /// <summary>The file with a picture: <c>walk/0001.png</c> is followed by <c>walk/0002.png</c>.</summary>
    public static string FileOf(string first, int frame)
    {
        var folder = first.LastIndexOfAny(['/', ':']) + 1;
        var end = first.LastIndexOf('.') is var dot && dot >= folder ? dot : first.Length;
        var stop = end;
        while (stop > folder && !char.IsAsciiDigit(first[stop - 1]))
        {
            stop--;
        }
        var start = stop;
        while (start > folder && char.IsAsciiDigit(first[start - 1]))
        {
            start--;
        }
        return start < stop && ulong.TryParse(first[start..stop], CultureInfo.InvariantCulture, out var number) && number <= ulong.MaxValue - (ulong)frame
            ? first[..start] + (number + (ulong)frame).ToString($"D{stop - start}", CultureInfo.InvariantCulture) + first[stop..] : first;
    }
}

/// <summary>What a layer shows.</summary>
/// <param name="Talk">Shown in turn while the character speaks.</param>
/// <param name="Blink">Shown in turn now and then.</param>
public sealed record Look(
    string Image, double Opacity, double X, double Y, Book? Book, IReadOnlyList<string> Talk, double TalkFps, IReadOnlyList<string> Blink, double BlinkFps, double BlinkEvery)
{
    /// <summary>Whether something of it moves by itself.</summary>
    public bool Moves => Book is { Fps: > 0, Frames: > 1 } || Blink.Count > 0;

    /// <summary>The image that is seen after so many seconds, and which cell of it.</summary>
    public (string Image, int? Cell) At(double seconds, bool speaks)
    {
        if (speaks && Talk.Count > 0)
        {
            return (Talk[(int)((long)((seconds * TalkFps) + 1e-4) % Talk.Count)], null);
        }
        if (Blink.Count > 0)
        {
            // The game does it at times that nobody can foresee.
            var every = Math.Max(BlinkEvery, 0.5);
            var frame = (int)(((seconds % every) - (every / 2)) * BlinkFps);
            if (seconds % every >= every / 2 && frame < Blink.Count)
            {
                return (Blink[frame], null);
            }
        }
        return Book is not { } book ? (Image, null) : book.IsSheet ? (Image, book.At(seconds)) : (Book.FileOf(Image, book.At(seconds)), null);
    }

    /// <summary>An image, or everything about a layer; null if nothing is seen of it.</summary>
    public static Look? Read(JsonNode? value)
    {
        var fields = value as JsonObject;
        var image = Json.Text(fields is null ? value : fields["image"]);
        if (image.Length == 0)
        {
            return null;
        }
        IReadOnlyList<string> Images(string name) => fields?[name] is JsonArray all ? [.. all.Select(Json.Text).Where(one => one.Length > 0)] : [];
        var (x, y) = Json.Pair(fields?["shift"]);
        return new Look(image, Math.Clamp(Json.Number(fields?["opacity"], 1), 0, 1), x, y, BookOf(fields?["flipbook"]),
            Images("talk"), Math.Clamp(Json.Number(fields?["talk_fps"], 10), 0.1, 60),
            Images("blink"), Math.Clamp(Json.Number(fields?["blink_fps"], 15), 0.1, 60), Json.Number(fields?["blink_every"], 4));
    }

    private static Book? BookOf(JsonNode? value) => value is not JsonObject book ? null
        : new Book(Whole(book["columns"], 1), Whole(book["rows"], 1), Whole(book["count"], 0), Math.Clamp(Json.Number(book["fps"], 12), 0, 240), Json.Text(book["repeat"]), Whole(book["start"], 0));

    private static int Whole(JsonNode? value, int other) => (int)Math.Clamp(Json.Number(value, other), 0, 100_000);
}

/// <summary>How a character looks because of who speaks.</summary>
/// <param name="Bob">So many pixels up and down, <paramref name="BobSpeed"/> times in a second.</param>
public sealed record Manner(double Scale, double X, double Y, double Bob, double BobSpeed, double Opacity, string Tint)
{
    public static readonly Manner Plain = new(1, 0, 0, 0, 4, 1, "#ffffff");

    internal static Manner Read(JsonNode? value)
    {
        if (value is not JsonObject manner)
        {
            return Plain;
        }
        var (x, y) = Json.Pair(manner["shift"]);
        return new Manner(Math.Max(Json.Number(manner["scale"], 1), 0), x, y, Json.Number(manner["bob"], 0), Math.Clamp(Json.Number(manner["bob_speed"], 4), 0, 60),
            Math.Clamp(Json.Number(manner["opacity"], 1), 0, 1), Json.Text(manner["tint"]) is { Length: > 0 } tint ? tint : "#ffffff");
    }
}

/// <summary>What an expression says about a layer.</summary>
public enum LayerState
{
    /// <summary>It is as it always is.</summary>
    Same,

    /// <summary>It is another one in this expression.</summary>
    Own,

    /// <summary>It is not seen.</summary>
    Hidden,
}

/// <summary>A layer of a character as it is in an expression.</summary>
public sealed record CastLayer(int At, string Name, LayerState State, Look? Look);

/// <summary>The file of a character, read in the way the game does it.</summary>
public sealed class CharacterSheet(string id, JsonObject written)
{
    public string Id { get; } = id;

    public string Name { get; } = Json.Text(written["name"]);

    public string Color { get; } = Json.Text(written["color"]);

    public Manner Speaking { get; } = Manner.Read(written["speaking"]);

    public Manner Quiet { get; } = Manner.Read(written["quiet"]);

    /// <summary>In the order in which they are written.</summary>
    public IReadOnlyList<string> Expressions { get; } = written["expressions"] is JsonObject all
        ? [.. all.Select(one => one.Key).Order(StringComparer.CurrentCultureIgnoreCase)] : [];

    public IReadOnlyList<string> LayerNames { get; } = written["layers"] is JsonArray all ? [.. all.Select(one => Json.Text((one as JsonObject)?["name"]))] : [];

    /// <summary>What is written about a layer, for all expressions or only for one.</summary>
    public JsonNode? Written(int layer, string expression = "")
    {
        if (layer < 0 || layer >= LayerNames.Count)
        {
            return null;
        }
        return expression.Length == 0 ? written["layers"]![layer] : WrittenOf(expression)?[LayerNames[layer]];
    }

    /// <summary>All that is written about an expression.</summary>
    public JsonObject? WrittenOf(string expression) => (written["expressions"] as JsonObject)?[expression] as JsonObject;

    /// <summary>All layers from the back to the front, as they are in an expression; empty for none.</summary>
    public IReadOnlyList<CastLayer> Layers(string expression = "")
    {
        var own = expression.Length == 0 ? null : WrittenOf(expression);
        return
        [
            .. LayerNames.Select((name, at) =>
            {
                var isOwn = own?.ContainsKey(name) == true;
                var look = Look.Read(isOwn ? own![name] : written["layers"]![at] as JsonObject);
                return new CastLayer(at, name, !isOwn ? LayerState.Same : look is null ? LayerState.Hidden : LayerState.Own, look);
            }),
        ];
    }

    /// <summary>What is seen of the character.</summary>
    public IReadOnlyList<Look> Looks(string expression = "") => [.. Layers(expression).Select(layer => layer.Look).OfType<Look>()];

    /// <summary>A name that is not taken yet: that one, or that one with a number.</summary>
    public static string Free(string name, IEnumerable<string> taken)
    {
        var all = taken.ToHashSet();
        var next = name;
        for (var number = 2; all.Contains(next); number++)
        {
            next = $"{name} {number}";
        }
        return next;
    }
}

/// <summary>Values as they stand in the files, with something to fall back on.</summary>
internal static class Json
{
    public static string Text(JsonNode? value) => value is JsonValue one && one.TryGetValue(out string? text) ? text : "";

    public static double Number(JsonNode? value, double other) =>
        // One that was made here and not read may be a whole number, and that is no fraction for it.
        value is JsonValue one && one.GetValueKind() == JsonValueKind.Number
            && double.TryParse(one.ToJsonString(), NumberStyles.Float, CultureInfo.InvariantCulture, out var number) && double.IsFinite(number) ? number : other;

    public static (double X, double Y) Pair(JsonNode? value) => value is JsonArray { Count: 2 } pair ? (Number(pair[0], 0), Number(pair[1], 0)) : (0, 0);

    /// <summary>A step of a path, as RFC 6901 wants it.</summary>
    public static string Step(string name) => name.Replace("~", "~0", StringComparison.Ordinal).Replace("/", "~1", StringComparison.Ordinal);
}
