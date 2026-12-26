// SPDX-License-Identifier: FSL-1.1-MIT
using System.Globalization;
using System.Text.Json.Nodes;
using Rowl.Editor.Core.Script;

namespace Rowl.Editor.Core.Blocks;

/// <summary>How blocks are written in, added, moved and taken away.</summary>
public sealed partial class BlockSheet
{
    // --- Writing ---

    /// <summary>Takes what somebody wrote in a box.</summary>
    /// <returns>Whether it can stand there; if not, everything stays as it was.</returns>
    public bool Write(string at, string text)
    {
        var (above, step) = BlockTree.Split(at);
        switch (step)
        {
            case "name" or "index" when tree[at] is JsonValue:
                // Of two functions with one name only the last one would ever run.
                if (!IsName(text.Trim()) || (step == "name" && BlockTree.Kind(tree[above]) == "on" && ((JsonArray)tree[Blocks]!).Any(one => one != tree[above] && BlockTree.Kind(one) == "on" && BlockTree.Text(one, "name") == text.Trim())))
                {
                    return false;
                }
                tree[at] = text.Trim();
                return true;
            case "params":
                var names = text.Split(',', StringSplitOptions.TrimEntries | StringSplitOptions.RemoveEmptyEntries);
                if (!names.All(IsName) || names.Distinct().Count() < names.Length)
                {
                    return false;
                }
                tree[at] = new JsonArray([.. names.Select(name => (JsonNode)name)]);
                return true;
            case "text" when tree[at] is JsonValue:
                tree[at] = text;
                return true;
        }
        var value = tree[at];
        switch (BlockTree.Kind(value))
        {
            case "number" or "negative":
                var number = text.Trim().Replace(',', '.').Replace('−', '-');
                if (!Decimal().IsMatch(number))
                {
                    return false;
                }
                tree[at] = BlockTree.Number(number);
                return true;
            case "text":
                value!["value"] = text;
                return true;
            case "code" when text.Trim().Length > 0:
                value!["text"] = text;
                return true;
            default:
                return false;
        }
    }

    internal static bool IsName(string text) => Word().IsMatch(text) && !LuauText.Keywords.Contains(text);

    // --- Blocks ---

    /// <summary>Puts a block into a list of blocks.</summary>
    /// <returns>The block, as it is known from now on.</returns>
    public JsonNode Insert(string body, int at, JsonNode block)
    {
        var all = (JsonArray)tree[body]!;
        all.Insert(Math.Clamp(at, 0, all.Count), block);
        Tidy(all);
        return block;
    }

    /// <summary>Takes a block away, or a case of one with all that is in it.</summary>
    public void Remove(BlockRow row)
    {
        if (row.IsAdd)
        {
            return;
        }
        var (above, step) = BlockTree.Split(row.At);
        if (row.Kind == "otherwise")
        {
            ((JsonObject)tree[above]!).Remove(step);
            return;
        }
        tree.Remove(row.At);
        Tidy(tree[above] as JsonArray);
    }

    /// <summary>The blocks of a row as the engine is told them; null if they are no whole block.</summary>
    public static JsonNode? Copy(BlockRow row) => row.IsAdd || row.IsBranch ? null : row.Node.DeepClone();

    /// <summary>The same once more, right below.</summary>
    public JsonNode? Duplicate(BlockRow row) => Copy(row) is { } copy && Spot(row) is var (body, at) ? Insert(body, at + 1, copy) : null;

    /// <summary>One more case behind this row: another condition, or what happens if none holds.</summary>
    public JsonNode? AddCase(BlockRow row, bool isOtherwise)
    {
        var way = row.Kind == "if" ? row.At : row.Kind == "case" ? row.At[..row.At.LastIndexOf("/cases/", StringComparison.Ordinal)] : null;
        if (way is null || tree[way] is not JsonObject block)
        {
            return null;
        }
        if (isOtherwise)
        {
            if (block["otherwise"] is not null)
            {
                return null;
            }
            var body = new JsonArray();
            block["otherwise"] = body;
            return body;
        }
        var at = row.Kind == "if" ? 1 : int.Parse(BlockTree.Split(row.At).Step, CultureInfo.InvariantCulture) + 1;
        var own = new JsonObject { ["when"] = BlockTree.Nothing(), ["do"] = new JsonArray() };
        ((JsonArray)block["cases"]!).Insert(at, own);
        return own;
    }

    public bool HasOtherwise(BlockRow row) =>
        tree[row.Kind == "case" ? row.At[..row.At.LastIndexOf("/cases/", StringComparison.Ordinal)] : row.At]?["otherwise"] is not null;

    /// <summary>The list that a row is in, and its place there.</summary>
    public static (string Body, int At)? Spot(BlockRow row) => row.IsBranch ? null
        : row.IsAdd ? (row.At, ((JsonArray)row.Node).Count)
        : (BlockTree.Split(row.At).Above, int.Parse(BlockTree.Split(row.At).Step, CultureInfo.InvariantCulture));

    // --- Moving ---

    /// <summary>Whether a block can be in a list of blocks: functions are beside each other, and nothing is in itself.</summary>
    public static bool CanMove(BlockRow row, string body) => !row.IsAdd && !row.IsBranch
        && (row.Kind != "on" || body == Blocks) && !body.StartsWith(row.At + "/", StringComparison.Ordinal);

    /// <summary>Moves a block to a place, counted as long as it still is where it was.</summary>
    public bool Move(BlockRow row, string body, int at)
    {
        if (!CanMove(row, body) || Spot(row) is not var (from, old) || tree[body] is not JsonArray to || (from == body && at is var same && (same == old || same == old + 1)))
        {
            return false;
        }
        var all = (JsonArray)tree[from]!;
        all.RemoveAt(old);
        to.Insert(Math.Clamp(ReferenceEquals(all, to) && at > old ? at - 1 : at, 0, to.Count), row.Node);
        Tidy(all);
        Tidy(to);
        return true;
    }

    /// <summary>
    /// Moves a block past the one above or below it; into it if it has blocks, and out of the one that it
    /// is in where that ends. A case changes places with the one beside it.
    /// </summary>
    public bool Step(BlockRow row, bool isUp)
    {
        if (row.Kind == "case")
        {
            var (list, step) = BlockTree.Split(row.At);
            var cases = (JsonArray)tree[list]!;
            var (one, other) = (int.Parse(step, CultureInfo.InvariantCulture), int.Parse(step, CultureInfo.InvariantCulture) + (isUp ? -1 : 1));
            if (other < 0 || other >= cases.Count)
            {
                return false;
            }
            var own = cases[one]!;
            cases.RemoveAt(one);
            cases.Insert(other, own);
            return true;
        }
        if (Spot(row) is not var (body, at) || row.IsAdd)
        {
            return false;
        }
        var beside = at + (isUp ? -1 : 1);
        if (beside >= 0 && beside < ((JsonArray)tree[body]!).Count)
        {
            var into = BodiesOf($"{body}/{beside}");
            if (into.Count > 0 && CanMove(row, isUp ? into[^1] : into[0]))
            {
                return Move(row, isUp ? into[^1] : into[0], isUp ? int.MaxValue : 0);
            }
            return Move(row, body, isUp ? beside : beside + 1);
        }
        if (body == Blocks)
        {
            return false;
        }
        // Out of the case that it is in, into the next one of the same block or out of all of it.
        var (above, last) = BlockTree.Split(body);
        var owner = last == "otherwise" || !above.Contains("/cases/", StringComparison.Ordinal) || above.LastIndexOf("/cases/", StringComparison.Ordinal) < above.LastIndexOf("/do/", StringComparison.Ordinal)
            ? above : above[..above.LastIndexOf("/cases/", StringComparison.Ordinal)];
        var bodies = BodiesOf(owner);
        var next = bodies.IndexOf(body) + (isUp ? -1 : 1);
        if (next >= 0 && next < bodies.Count)
        {
            return Move(row, bodies[next], isUp ? int.MaxValue : 0);
        }
        var (outer, place) = BlockTree.Split(owner);
        return Move(row, outer, int.Parse(place, CultureInfo.InvariantCulture) + (isUp ? 0 : 1));
    }

    /// <summary>The lists of blocks that are directly in a block.</summary>
    private List<string> BodiesOf(string at)
    {
        var block = tree[at];
        return BlockTree.Kind(block) switch
        {
            "if" => [.. Enumerable.Range(0, ((JsonArray)block!["cases"]!).Count).Select(number => $"{at}/cases/{number}/do"), .. block["otherwise"] is null ? Array.Empty<string>() : [$"{at}/otherwise"]],
            "on" or "repeat" or "each" => [$"{at}/do"],
            _ => [],
        };
    }

    /// <summary>Nothing is above the first block of a list.</summary>
    private static void Tidy(JsonArray? all)
    {
        if (all is { Count: > 0 } && all[0] is JsonObject first)
        {
            first.Remove("gap");
        }
    }

    // --- Variables ---

    private static JsonObject UsualOf(string type) => type switch
    {
        "bool" => BlockTree.Truth(true),
        "string" => BlockTree.Words(""),
        "list" => BlockTree.Of("list"),
        "map" => new JsonObject { ["kind"] = "table", ["fields"] = new JsonArray() },
        _ => BlockTree.Number("0"),
    };

    /// <summary>What can be done with a variable of a type.</summary>
    private static string[] HowsOf(string type) => type switch
    {
        "bool" => ["set", "toggle"],
        "string" => ["set"],
        "int" or "float" => ["set", "add", "sub"],
        "list" => ["set", "push", "remove"],
        "map" => ["set_key", "remove", "set"],
        _ => ["set", "add", "sub", "toggle", "push", "remove", "set_key"],
    };

    private static bool IsFixed(JsonNode? value) => BlockTree.Kind(value) is "nothing" or "number" or "text" or "truth" or "list" or "table"
        || (BlockTree.Kind(value) == "negative" && IsFixed(value!["of"]));

    /// <summary>Something else happens to a variable; what it is given stays if it can.</summary>
    private void SetHow(string at, string how, string type)
    {
        var call = (JsonObject)tree[at]!;
        var of = (JsonArray)call["of"]!;
        var name = of.Count > 0 ? of[0]!.DeepClone() : BlockTree.Words("");
        var now = BlockTree.Text(call, "name") == SetVariable ? 1 : 2;
        var value = of.Count > now ? of[now]!.DeepClone() : null;
        var key = of.Count > 3 ? of[3]!.DeepClone() : BlockTree.Words("");
        // What is taken out of a map is what has that name.
        (value, key) = (HowOf(call), how) switch
        {
            ("set_key", "remove") => (key, key),
            ("remove", "set_key") when type == "map" && value is not null => (null, value),
            _ => (value, key),
        };
        var usual = how is "add" or "sub" ? BlockTree.Number("1") : how is "push" or "remove" ? BlockTree.Words("") : how == "set" ? UsualOf(type) : BlockTree.Number("1");
        if (value is null || (IsFixed(value) && (BlockTree.Kind(value) is var kind && kind == "negative" ? "number" : kind) != BlockTree.Kind(usual) && how != "set_key"))
        {
            value = usual;
        }
        var next = how switch
        {
            "set" => BlockTree.Call(SetVariable, name, value),
            "toggle" => BlockTree.Call(Change, name, BlockTree.Words(how)),
            "set_key" => BlockTree.Call(Change, name, BlockTree.Words(how), value, key),
            _ => BlockTree.Call(Change, name, BlockTree.Words(how), value),
        };
        // The block itself stays the same one, with everything else that is known of it.
        call["name"] = next["name"]!.DeepClone();
        call["of"] = next["of"]!.DeepClone();
    }

    private void SetVariableAt(string at, string name, string type)
    {
        tree[at] = BlockTree.Words(name);
        var call = at[..at.LastIndexOf("/of/", StringComparison.Ordinal)];
        if (type.Length > 0 && tree[call] is { } own && HowOf(own) is { Length: > 0 } how)
        {
            var fitting = HowsOf(type);
            SetHow(call, fitting.Contains(how) ? how : fitting[^1] == "remove" ? "push" : fitting.Contains("add") ? "add" : fitting[0], type);
        }
    }
}
