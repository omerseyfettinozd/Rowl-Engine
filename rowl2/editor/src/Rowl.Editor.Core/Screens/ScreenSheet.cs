// SPDX-License-Identifier: FSL-1.1-MIT
using System.Globalization;
using System.Text.Json;
using System.Text.Json.Nodes;
using System.Text.RegularExpressions;
using Rowl.Editor.Core.Cast;

namespace Rowl.Editor.Core.Screens;

/// <summary>A part of a screen: a box, a text, a button.</summary>
/// <param name="Parent">The part that it is in; empty for the one that holds all others.</param>
/// <param name="At">Its place among those beside it.</param>
public sealed record ScreenPart(string Id, string Type, JsonObject Written, string Parent, int At, int Depth)
{
    /// <summary>What players use.</summary>
    public bool IsUsed => Type is "button" or "slider" or "check";

    /// <summary>Whether it shows a text of its own.</summary>
    public bool HasText => Type is "text" or "button" or "check";

    public int Inside => (Written["children"] as JsonArray)?.Count ?? 0;

    /// <summary>It stands where it is told to, and not behind the one before it.</summary>
    public bool IsFree => ScreenSheet.Edges.Any(edge => Layout(edge) is not null);

    public JsonNode? Layout(string name) => Written["layout"] is JsonObject layout ? layout[name] : null;
}

/// <summary>What is written in a screen, as a list of its parts in the order of the file.</summary>
public sealed partial class ScreenSheet
{
    public const string Format = "rowl.screen/1";

    public static IReadOnlyList<string> Edges { get; } = ["left", "top", "right", "bottom"];

    private readonly Dictionary<string, ScreenPart> known = [];

    public ScreenSheet(JsonObject written)
    {
        Written = written;
        var all = new List<ScreenPart>();
        void Add(JsonObject node, string parent, int at, int depth)
        {
            var part = new ScreenPart(Json.Text(node["id"]), Json.Text(node["type"]), node, parent, at, depth);
            // Two with one id cannot be told from each other.
            if (part.Id.Length == 0 || !known.TryAdd(part.Id, part))
            {
                return;
            }
            all.Add(part);
            var next = 0;
            foreach (var child in node["children"] as JsonArray ?? [])
            {
                if (child is JsonObject own)
                {
                    Add(own, part.Id, next, depth + 1);
                }
                next++;
            }
        }
        if (written["root"] is JsonObject root)
        {
            Add(root, "", 0, 0);
        }
        Parts = all;
    }

    public JsonObject Written { get; }

    public IReadOnlyList<ScreenPart> Parts { get; }

    public ScreenPart? Root => Parts.Count > 0 ? Parts[0] : null;

    public string Name => Json.Text(Written["name"]);

    /// <summary>In how many steps the height of every window is measured.</summary>
    public double Height => Json.Number(Written["height"], 1080) is > 0 and var height ? height : 1080;

    public ScreenPart? Find(string? id) => id is null ? null : known.GetValueOrDefault(id);

    /// <summary>Whether a part is another one or somewhere in it.</summary>
    public bool IsIn(string id, string other)
    {
        for (var at = Find(id); at is not null; at = Find(at.Parent))
        {
            if (at.Id == other)
            {
                return true;
            }
        }
        return false;
    }

    /// <summary>All conditions in it.</summary>
    private IEnumerable<string> Conditions => Parts.SelectMany(part => new[] { Json.Text(part.Written["when"]), Json.Text(part.Written["enabled"]) }).Where(one => one.Length > 0);

    /// <summary>
    /// What this screen looks different for: values that are true or not, and texts with those that it asks for.
    /// </summary>
    /// <param name="values">All that the screen can use now.</param>
    public IReadOnlyList<(string Name, IReadOnlyList<string> Texts)> States(JsonObject values)
    {
        var (names, texts) = (new List<string>(), new Dictionary<string, List<string>>());
        foreach (var condition in Conditions)
        {
            foreach (Match asked in Asked().Matches(condition))
            {
                var all = texts.TryGetValue(asked.Groups[1].Value, out var before) ? before : texts[asked.Groups[1].Value] = [];
                if (!all.Contains(asked.Groups[2].Value))
                {
                    all.Add(asked.Groups[2].Value);
                }
            }
            names.AddRange(Word().Matches(Quoted().Replace(condition, " ")).Select(word => word.Value));
        }
        var known = new List<(string, IReadOnlyList<string>)>();
        foreach (var name in names.Distinct())
        {
            if (values[name] is not JsonValue value)
            {
                continue;
            }
            if (value.GetValueKind() is JsonValueKind.True or JsonValueKind.False)
            {
                known.Add((name, []));
            }
            else if (value.GetValueKind() == JsonValueKind.String && texts.TryGetValue(name, out var all))
            {
                var now = Json.Text(value);
                known.Add((name, all.Contains(now) ? all : [now, .. all]));
            }
        }
        return known;
    }

    /// <summary>A text with the values in the places of their names; one that nobody knows stays.</summary>
    public static string Filled(string text, JsonObject values) => Place().Replace(text, found => values[found.Groups[1].Value] switch
    {
        JsonObject rich => Json.Text(rich["markup"]),
        JsonValue value when value.GetValueKind() is JsonValueKind.String => Json.Text(value),
        JsonValue value when value.GetValueKind() is JsonValueKind.Number => value.ToJsonString(),
        _ => found.Value,
    });

    /// <summary>A copy with ids of its own.</summary>
    public static JsonObject Copy(JsonObject part)
    {
        var copy = (JsonObject)part.DeepClone();
        void Renew(JsonObject node)
        {
            node["id"] = NewId();
            foreach (var child in (node["children"] as JsonArray)?.OfType<JsonObject>() ?? [])
            {
                Renew(child);
            }
        }
        Renew(copy);
        return copy;
    }

    public static string NewId() => Guid.CreateVersion7().ToString();

    /// <summary>A length that is so much longer: in pixels, or in parts of what is around it.</summary>
    /// <param name="around">How long that is.</param>
    public static JsonNode Longer(JsonNode? value, double by, double around)
    {
        var text = Json.Text(value);
        if (text.EndsWith('%') && around <= 0)
        {
            // Of nothing, every part is as long.
            return text;
        }
        if (text.EndsWith('%') && double.TryParse(text[..^1], NumberStyles.Float, CultureInfo.InvariantCulture, out var part))
        {
            return string.Create(CultureInfo.InvariantCulture, $"{Math.Round(part + (by * 100 / around), 2)}%");
        }
        return (long)Math.Round(Json.Number(value, 0) + by);
    }

    [GeneratedRegex("([A-Za-z_][A-Za-z0-9_]*)\\s*(?:==|~=)\\s*\"([^\"]*)\"", RegexOptions.CultureInvariant)]
    private static partial Regex Asked();

    [GeneratedRegex("\"[^\"]*\"", RegexOptions.CultureInvariant)]
    private static partial Regex Quoted();

    [GeneratedRegex("[A-Za-z_][A-Za-z0-9_]*", RegexOptions.CultureInvariant)]
    private static partial Regex Word();

    [GeneratedRegex("\\{([A-Za-z_][A-Za-z0-9_]*)\\}", RegexOptions.CultureInvariant)]
    private static partial Regex Place();
}
