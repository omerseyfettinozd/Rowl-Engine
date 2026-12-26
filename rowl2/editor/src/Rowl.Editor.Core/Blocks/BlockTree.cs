// SPDX-License-Identifier: FSL-1.1-MIT
using System.Globalization;
using System.Text.Json.Nodes;

namespace Rowl.Editor.Core.Blocks;

/// <summary>
/// The blocks as the engine tells them, with a way to every value. The last step of a way can be
/// <c>-</c>: then it is the place behind the last one of a list.
/// </summary>
internal sealed class BlockTree(JsonObject root)
{
    public JsonObject Root { get; } = root;

    public JsonNode? this[string at]
    {
        get
        {
            JsonNode? now = Root;
            foreach (var step in at.Split('/', StringSplitOptions.RemoveEmptyEntries))
            {
                now = now switch
                {
                    JsonObject one => one[step],
                    JsonArray all when int.TryParse(step, CultureInfo.InvariantCulture, out var number) && number >= 0 && number < all.Count => all[number],
                    _ => null,
                };
            }
            return now;
        }
        set
        {
            var (above, step) = Split(at);
            switch (this[above])
            {
                case JsonObject one:
                    one[step] = value;
                    break;
                case JsonArray all when step == "-":
                    all.Add(value);
                    break;
                case JsonArray all when int.TryParse(step, CultureInfo.InvariantCulture, out var number) && number < all.Count:
                    all[number] = value;
                    break;
            }
        }
    }

    public static (string Above, string Step) Split(string at) => (at[..at.LastIndexOf('/')], at[(at.LastIndexOf('/') + 1)..]);

    public static string Kind(JsonNode? value) => value is JsonObject one && one["kind"] is JsonValue kind ? kind.GetValue<string>() : "nothing";

    public static string Text(JsonNode? value, string name) => value?[name] is JsonValue own && own.TryGetValue<string>(out var text) ? text : "";

    /// <summary>Takes a value out, so that it can be put somewhere else; a hole stays.</summary>
    public JsonNode Lift(string at)
    {
        var own = this[at];
        this[at] = Nothing();
        return own ?? Nothing();
    }

    /// <summary>Takes something out of its list.</summary>
    public void Remove(string at)
    {
        var (above, step) = Split(at);
        if (this[above] is JsonArray all && int.TryParse(step, CultureInfo.InvariantCulture, out var number) && number < all.Count)
        {
            all.RemoveAt(number);
        }
    }

    // --- New values ---

    /// <summary>A place that somebody still has to fill; <c>nil</c> in a script is the same without the mark.</summary>
    public static JsonObject Nothing() => new() { ["kind"] = "nothing", ["hole"] = true };

    public static JsonObject Number(string value) => value.StartsWith('-')
        ? new() { ["kind"] = "negative", ["of"] = Number(value[1..]) }
        : new() { ["kind"] = "number", ["value"] = value };

    public static JsonObject Words(string value) => new() { ["kind"] = "text", ["value"] = value };

    public static JsonObject Truth(bool value) => new() { ["kind"] = "truth", ["value"] = value };

    public static JsonObject Named(string kind, string name) => new() { ["kind"] = kind, ["name"] = name };

    public static JsonObject Of(string kind, params JsonNode[] of) => new() { ["kind"] = kind, ["of"] = new JsonArray(of) };

    public static JsonObject One(string kind, JsonNode of) => new() { ["kind"] = kind, ["of"] = of };

    public static JsonObject Op(string op, JsonNode left, JsonNode right) => new() { ["kind"] = "op", ["op"] = op, ["left"] = left, ["right"] = right };

    public static JsonObject Call(string name, params JsonNode[] of) => new() { ["kind"] = "call", ["name"] = name, ["of"] = new JsonArray(of) };
}
