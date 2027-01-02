// SPDX-License-Identifier: FSL-1.1-MIT
using System.Globalization;
using System.Text.Json.Nodes;
using System.Text.RegularExpressions;

namespace Rowl.Editor.Core.Blocks;

/// <summary>What a place in the blocks is for.</summary>
internal enum BlockWant
{
    Any,
    Condition,
    Number,
    List,
    Variable,
    Change,
    Sound,
    Channel,
    Object,
    Field,
    Easing,
}

/// <summary>
/// A script or a condition as blocks: what they say, and how they are changed. The engine reads them from
/// the text and writes them back; nothing here knows Luau.
/// </summary>
public sealed partial class BlockSheet
{
    /// <summary>Where the value of a condition is.</summary>
    public const string Value = "/value";

    /// <summary>Where the blocks of a script are.</summary>
    public const string Blocks = "/blocks";

    private const string Change = "rowl.var_change";
    private const string SetVariable = "rowl.var_set";

    /// <summary>What the functions of the engine are given, and how much of it they can be given.</summary>
    private static readonly Dictionary<string, BlockWant[]> Wants = new()
    {
        [SetVariable] = [BlockWant.Variable, BlockWant.Any],
        [Change] = [BlockWant.Variable, BlockWant.Change, BlockWant.Any, BlockWant.Any],
        ["rowl.var_get"] = [BlockWant.Variable],
        ["rowl.play"] = [BlockWant.Sound, BlockWant.Any],
        ["rowl.stop"] = [BlockWant.Channel, BlockWant.Any],
        ["rowl.set"] = [BlockWant.Object, BlockWant.Field, BlockWant.Any, BlockWant.Number, BlockWant.Easing],
        ["rowl.get"] = [BlockWant.Object, BlockWant.Field],
        ["math.random"] = [BlockWant.Number, BlockWant.Number],
        ["has"] = [BlockWant.List, BlockWant.Any],
    };

    /// <summary>The functions that the engine calls by itself.</summary>
    private static readonly string[] Moments = ["on_enter", "on_line", "on_choice", "on_exit"];

    private readonly BlockTree tree;

    public BlockSheet(JsonObject root) => tree = new BlockTree(root);

    public static BlockSheet OfScript(JsonArray blocks) => new(new JsonObject { ["blocks"] = blocks });

    public static BlockSheet OfCondition(JsonNode? value) => new(new JsonObject { ["value"] = value });

    /// <summary>What the engine is told.</summary>
    public JsonNode? Json => (tree.Root["blocks"] ?? tree.Root["value"])?.DeepClone();

    /// <summary>Somebody still has to choose something.</summary>
    public bool HasHoles
    {
        get
        {
            static bool Has(JsonNode? node) => node switch
            {
                JsonObject one => one.ContainsKey("hole") || one.Any(inside => Has(inside.Value)),
                JsonArray all => all.Any(Has),
                _ => false,
            };
            return Has(tree.Root);
        }
    }

    // --- What it says ---

    /// <summary>The condition in words; an empty place if there is none.</summary>
    public IReadOnlyList<BlockPart> Condition() => PartsOf(Value);

    /// <summary>Every row from the first to the last, also what is in closed ones.</summary>
    public IReadOnlyList<BlockRow> Rows()
    {
        var rows = new List<BlockRow>();
        AddRows(rows, Blocks, 0);
        return rows;
    }

    private void AddRows(List<BlockRow> rows, string body, int depth)
    {
        var all = (JsonArray)tree[body]!;
        for (var at = 0; at < all.Count; at++)
        {
            AddBlock(rows, $"{body}/{at}", depth);
        }
        // An empty place says that something can be there. Behind everything there always is one.
        if (all.Count == 0 || depth == 0)
        {
            rows.Add(new BlockRow(all, body, "add", depth, "Plus", [new BlockWord(Words.Get(depth == 0 ? "Block.Add" : "Block.AddHere"))]));
        }
    }

    private void AddBlock(List<BlockRow> rows, string at, int depth)
    {
        var block = tree[at]!;
        var kind = BlockTree.Kind(block);
        var hasGap = block["gap"] is JsonValue gap && gap.TryGetValue<bool>(out var isGap) && isGap;
        void Add(JsonNode node, string way, string own, string icon, IReadOnlyList<BlockPart> parts, string body = "")
        {
            rows.Add(new BlockRow(node, way, own, depth, icon, parts, body, (tree[body] as JsonArray)?.Count ?? 0, hasGap && way == at));
            if (body.Length > 0)
            {
                AddRows(rows, body, depth + 1);
            }
        }
        switch (kind)
        {
            case "on":
                Add(block, at, kind, "Bolt", FunctionParts(at, block), $"{at}/do");
                break;
            case "if":
                var cases = (JsonArray)block["cases"]!;
                for (var number = 0; number < cases.Count; number++)
                {
                    var way = $"{at}/cases/{number}";
                    var parts = Phrase(Words.Get(number == 0 ? "Block.if" : "Block.elseif"), _ => PartsOf($"{way}/when"));
                    Add(number == 0 ? block : cases[number]!, number == 0 ? at : way, number == 0 ? kind : "case", "Cond", parts, $"{way}/do");
                }
                if (block["otherwise"] is JsonArray otherwise)
                {
                    Add(otherwise, $"{at}/otherwise", "otherwise", "Cond", [new BlockWord(Words.Get("Block.else"))], $"{at}/otherwise");
                }
                break;
            case "repeat":
                Add(block, at, kind, "Loop", Phrase(Words.Get("Block.repeat"), part => part == 0 ? PartsOf($"{at}/count") : [Name(at, "name")]), $"{at}/do");
                break;
            case "each":
                Add(block, at, kind, "Loop", Phrase(Words.Get("Block.each"), part => part switch
                {
                    0 => PartsOf($"{at}/in"),
                    1 => [Name(at, "name")],
                    _ => [Name(at, "index")],
                }), $"{at}/do");
                break;
            case "local" or "set":
                Add(block, at, kind, "Tag", Phrase(Words.Get($"Block.{kind}"), part => part == 0 ? [Name(at, "name")] : PartsOf($"{at}/value")));
                break;
            case "call":
                Add(block, at, kind, IconOf(BlockTree.Text(block, "name")), CallParts(at, block));
                break;
            case "leave":
                Add(block, at, kind, "Stop", [new BlockWord(Words.Get("Block.leave"))]);
                break;
            case "note":
                Add(block, at, kind, "Book", [new BlockBox($"{at}/text", Words.Get("Block.note"), BlockTree.Text(block, "text"), BoxKind.Note, false)]);
                break;
            default:
                Add(block, at, kind, "Code", [new BlockBox($"{at}/text", Words.Get("Block.code"), BlockTree.Text(block, "text"), BoxKind.Code, false)]);
                break;
        }
    }

    internal static string IconOf(string function) => function switch
    {
        SetVariable or Change => "Var",
        "rowl.play" => "Sound",
        "rowl.stop" => "Mute",
        "rowl.set" => "Sliders",
        "math.random" => "Dice",
        _ => "Code",
    };

    private BlockBox Name(string at, string name) => new($"{at}/{name}", Words.Get($"Block.Label.{name}"), BlockTree.Text(tree[at], name), BoxKind.Name, false);

    private IReadOnlyList<BlockPart> FunctionParts(string at, JsonNode block)
    {
        var name = BlockTree.Text(block, "name");
        var isKnown = Moments.Contains(name);
        var given = string.Join(", ", ((JsonArray)block["params"]!).Select(one => one!.GetValue<string>()));
        var names = new BlockBox($"{at}/params", Words.Get("Block.Label.params"), given, BoxKind.Names, false);
        // What the engine tells such a function has a name that somebody can use, and seldom changes.
        return isKnown ? name is "on_enter" or "on_exit" && given.Length == 0 ? [new BlockWord(Words.Get($"Block.{name}"))] : [new BlockWord(Words.Get($"Block.{name}")), names]
            : Phrase(Words.Get("Block.on"), part => part == 0 ? [Name(at, "name")] : [names]);
    }

    /// <summary>The words of a sentence with what is in its gaps, which every language has somewhere else.</summary>
    private static List<BlockPart> Phrase(string sentence, Func<int, IEnumerable<BlockPart>> fill)
    {
        var parts = new List<BlockPart>();
        var from = 0;
        void Say(string text)
        {
            if (text.Trim() is { Length: > 0 } words)
            {
                parts.Add(new BlockWord(words));
            }
        }
        foreach (Match gap in Gap().Matches(sentence))
        {
            Say(sentence[from..gap.Index]);
            parts.AddRange(fill(int.Parse(gap.Groups[1].Value, CultureInfo.InvariantCulture)));
            from = gap.Index + gap.Length;
        }
        Say(sentence[from..]);
        return parts;
    }

    private IReadOnlyList<BlockPart> PartsOf(string at)
    {
        var value = tree[at];
        var kind = BlockTree.Kind(value);
        var label = Words.Get($"Block.Want.{WantOf(at)}");
        BlockPart Group(IReadOnlyList<BlockPart> parts) => new BlockGroup(at, Words.Get("Block.Label.group"), parts);
        switch (kind)
        {
            case "nothing":
                return WantOf(at) == BlockWant.Condition ? [new BlockPick(at, label, Words.Get("Block.PickCondition"), "", IsEmpty: true)]
                    : value?["hole"] is not null ? [new BlockPick(at, label, Words.Get("Block.Pick"), "", IsEmpty: true)] : [new BlockPick(at, label, Words.Get("Block.nil"))];
            case "truth":
                return [new BlockPick(at, label, Words.Get(value!["value"]!.GetValue<bool>() ? "Block.true" : "Block.false"))];
            case "number":
                return [new BlockBox(at, label, BlockTree.Text(value, "value"), BoxKind.Number, true)];
            case "negative" when BlockTree.Kind(value!["of"]) == "number":
                return [new BlockBox(at, label, "-" + BlockTree.Text(value["of"], "value"), BoxKind.Number, true)];
            case "text":
                return [TextPart(at, label, BlockTree.Text(value, "value"))];
            case "variable":
                return [new BlockPick(at, label, BlockTree.Text(value, "name"), "Var")];
            case "local":
                return [new BlockPick(at, label, BlockTree.Text(value, "name"), "Tag")];
            case "all" or "any":
                var all = (JsonArray)value!["of"]!;
                var parts = new List<BlockPart>();
                for (var number = 0; number < all.Count; number++)
                {
                    if (number > 0)
                    {
                        parts.Add(new BlockPick($"{at}/kind", Words.Get("Block.Label.op"), Words.Get(kind == "all" ? "Block.and" : "Block.or")));
                    }
                    parts.AddRange(PartsOf($"{at}/of/{number}"));
                }
                parts.Add(new BlockMore($"{at}/of/-", Words.Get("Block.MoreConditions")));
                return [Group(parts)];
            case "not" or "negative" or "count":
                return [Group(Phrase(Words.Get($"Block.{kind}"), _ => PartsOf($"{at}/of")))];
            case "op":
                var op = BlockTree.Text(value, "op");
                return [Group([.. PartsOf($"{at}/left"), new BlockPick($"{at}/op", Words.Get("Block.Label.op"), NameOfSign(op)), .. PartsOf($"{at}/right")])];
            case "field":
                return [Group(Phrase(Words.Get("Block.field"), part => part == 0 ? PartsOf($"{at}/of") : [Name(at, "name")]))];
            case "call":
                return [Group(CallParts(at, value!))];
            case "list":
                return [Group([new BlockWord("["), .. Several(at, 0), new BlockMore($"{at}/of/-", Words.Get("Block.More")), new BlockWord("]")])];
            case "table":
                var fields = (JsonArray)value!["fields"]!;
                var filled = new List<BlockPart>();
                for (var number = 0; number < fields.Count; number++)
                {
                    var own = $"{at}/fields/{number}";
                    var name = BlockTree.Text(fields[number], "name");
                    filled.Add(SoundOf(at).Length > 0 && Words.Has($"Block.Field.{name}") ? new BlockWord(Words.Get($"Block.Field.{name}")) : Name(own, "name"));
                    filled.AddRange(PartsOf($"{own}/value"));
                }
                filled.Add(new BlockMore($"{at}/fields/-", Words.Get("Block.More")));
                return [Group(filled)];
            default:
                return [new BlockBox(at, label, BlockTree.Text(value, "text"), BoxKind.Code, true)];
        }
    }

    private BlockPart TextPart(string at, string label, string text) => WantOf(at) switch
    {
        BlockWant.Variable => new BlockPick(at, label, text.Length > 0 ? text : Words.Get("Block.PickVariable"), "Var", text.Length == 0),
        BlockWant.Sound => new BlockPick(at, label, text.Length > 0 ? text[(text.LastIndexOf('/') + 1)..] : Words.Get("Block.PickSound"), "", text.Length == 0),
        BlockWant.Channel => new BlockPick(at, label, NameOf("Block.Channel", text), "", text.Length == 0),
        BlockWant.Easing => new BlockPick(at, label, NameOf("Value", text), "", text.Length == 0),
        BlockWant.Object => new BlockPick(at, label, text.Length > 0 ? text : Words.Get("Block.Pick"), "", text.Length == 0),
        BlockWant.Field => new BlockPick(at, label, NameOfField(text), "", text.Length == 0),
        _ => new BlockBox(at, label, text, BoxKind.Text, true),
    };

    /// <summary>Such as <c>sprite.opacity</c>, as the inspector calls it. What is only in the schema of a plugin keeps its name.</summary>
    private static string NameOfField(string name)
    {
        var parts = name.Split('.');
        string Key(string part) => string.Concat(part.Split('_', StringSplitOptions.RemoveEmptyEntries).Select(one => char.ToUpperInvariant(one[0]) + one[1..]));
        if (name.Length == 0 || parts.Length != 2)
        {
            return name.Length == 0 ? Words.Get("Block.Pick") : name;
        }
        var (kind, field) = ($"Schema.{Key(parts[0])}", $"Schema.{Key(parts[0])}.{Key(parts[1])}");
        return Words.Has(kind) && Words.Has(field) ? $"{Words.Get(kind)}: {Words.Get(field)}" : name;
    }

    private static string NameOf(string group, string value) => value.Length == 0 ? Words.Get("Block.Pick") : Words.Has($"{group}.{value}") ? Words.Get($"{group}.{value}") : value;

    private static string NameOfSign(string op) => op switch
    {
        "==" => "=",
        "~=" => "≠",
        "<=" => "≤",
        ">=" => "≥",
        "*" => "×",
        "/" => "÷",
        "-" => "−",
        ".." => "&",
        _ => op,
    };

    /// <summary>All values of a list or of the brackets of a function, from one on.</summary>
    private IEnumerable<BlockPart> Several(string at, int from)
    {
        for (var number = from; number < ((JsonArray)tree[at]!["of"]!).Count; number++)
        {
            if (number > from)
            {
                yield return new BlockWord(",");
            }
            foreach (var part in PartsOf($"{at}/of/{number}"))
            {
                yield return part;
            }
        }
    }

    private List<BlockPart> CallParts(string at, JsonNode call)
    {
        var (name, of) = (BlockTree.Text(call, "name"), (JsonArray)call["of"]!);
        var key = $"Block.Call.{(name.StartsWith("rowl.", StringComparison.Ordinal) ? name[5..] : name)}";
        var how = HowOf(call);
        var sentence = Words.Has(key) ? Words.Get(key) : "";
        var needed = sentence.Length == 0 ? 0 : Gap().Matches(sentence).Max(gap => int.Parse(gap.Groups[1].Value, CultureInfo.InvariantCulture)) + 1;
        var isOdd = needed == 0 || of.Count < needed || (name is Change or SetVariable && how.Length == 0);
        List<BlockPart> parts;
        if (isOdd)
        {
            parts = [new BlockWord($"{name} ("), .. Several(at, 0)];
        }
        else
        {
            parts = Phrase(sentence, part => part == 1 && (name is Change or SetVariable)
                ? [new BlockPick($"{at}/how", Words.Get("Block.Want.Change"), Words.Get($"Block.How.{how}")), .. name == SetVariable ? PartsOf($"{at}/of/1") : []]
                : PartsOf($"{at}/of/{part}"));
            for (var number = needed; number < of.Count; number++)
            {
                var own = number;
                parts.AddRange(Phrase(Words.Has($"{key}.{own}") ? Words.Get($"{key}.{own}") : "{0}", _ => PartsOf($"{at}/of/{own}")));
            }
        }
        if (name is not (Change or SetVariable) && of.Count < MostOf(name))
        {
            parts.Add(new BlockMore($"{at}/of/-", Words.Get("Block.More")));
        }
        if (isOdd)
        {
            parts.Add(new BlockWord(")"));
        }
        return parts;
    }

    private static int MostOf(string function) => Wants.TryGetValue(function, out var wants) ? wants.Length : int.MaxValue;

    /// <summary>What happens to a variable; empty if only the script knows.</summary>
    private static string HowOf(JsonNode call) => BlockTree.Text(call, "name") switch
    {
        SetVariable => "set",
        Change when call["of"] is JsonArray { Count: > 1 } of && BlockTree.Kind(of[1]) == "text" => BlockTree.Text(of[1], "value"),
        _ => "",
    };

    // --- What it is for ---

    /// <summary>The call whose sound a table says more about; empty for any other table.</summary>
    private string SoundOf(string table) => table.EndsWith("/of/1", StringComparison.Ordinal) && BlockTree.Text(tree[table[..^5]], "name") is "rowl.play" or "rowl.stop"
        ? BlockTree.Text(tree[table[..^5]], "name") : "";

    private BlockWant WantOf(string at)
    {
        if (at == Value || at.EndsWith("/when", StringComparison.Ordinal))
        {
            return BlockWant.Condition;
        }
        var (above, step) = BlockTree.Split(at);
        if (step == "in")
        {
            return BlockWant.List;
        }
        if (step == "count")
        {
            return BlockWant.Number;
        }
        if (step is "left" or "right")
        {
            return BlockTree.Text(tree[above], "op") is "+" or "-" or "*" or "/" or "%" ? BlockWant.Number : BlockWant.Any;
        }
        if (step == "of")
        {
            return BlockTree.Kind(tree[above]) switch { "not" => BlockWant.Condition, "negative" => BlockWant.Number, "count" => BlockWant.List, _ => BlockWant.Any };
        }
        if (step == "value" && above.LastIndexOf("/fields/", StringComparison.Ordinal) is var end and >= 0 && SoundOf(above[..end]).Length > 0)
        {
            return BlockTree.Text(tree[above], "name") switch
            {
                "channel" => BlockWant.Channel,
                "gain" or "pitch" or "delay" or "seconds" or "slot" => BlockWant.Number,
                _ => BlockWant.Any,
            };
        }
        if (above.EndsWith("/of", StringComparison.Ordinal))
        {
            var owner = tree[above[..^3]];
            var number = step == "-" ? ((JsonArray)tree[above]!).Count : int.Parse(step, CultureInfo.InvariantCulture);
            return BlockTree.Kind(owner) switch
            {
                "all" or "any" => BlockWant.Condition,
                "call" when Wants.TryGetValue(BlockTree.Text(owner, "name"), out var wants) && number < wants.Length => wants[number],
                _ => BlockWant.Any,
            };
        }
        return BlockWant.Any;
    }

    [GeneratedRegex(@"\{(\d)\}")]
    private static partial Regex Gap();

    [GeneratedRegex(@"^-?(\d+(\.\d*)?|\.\d+)$")]
    private static partial Regex Decimal();

    [GeneratedRegex("^[A-Za-z_][A-Za-z0-9_]*$")]
    private static partial Regex Word();
}
