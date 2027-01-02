// SPDX-License-Identifier: FSL-1.1-MIT
using System.Text.Json.Nodes;

namespace Rowl.Editor.Core.Blocks;

/// <summary>What can be chosen for a place in the blocks.</summary>
public sealed partial class BlockSheet
{
    private static readonly string[] Comparisons = ["==", "~=", ">", ">=", "<", "<="];
    private static readonly string[] Sums = ["+", "-", "*", "/", "%", ".."];
    private static readonly string[] Easings = ["linear", "ease_in", "ease_out", "ease_in_out"];
    private static readonly string[] SoundFields = ["channel", "gain", "pitch", "delay", "seconds", "loop", "slot", "bed", "filter"];
    private static readonly string[] StopFields = ["seconds", "bed"];

    /// <summary>What can stand at a place; every choice puts it there.</summary>
    /// <param name="query">What somebody looks for: a number or a text can be meant as it is.</param>
    public IReadOnlyList<BlockChoice> Choices(string at, BlockFacts facts, string query = "")
    {
        var (above, step) = BlockTree.Split(at);
        BlockChoice Choice(string icon, string key, Action run) => new(icon, Words.Get(key), Words.Has($"{key}.About") ? Words.Get($"{key}.About") : "", run);
        switch (step)
        {
            case "how":
                var type = tree[above]?["of"] is JsonArray { Count: > 0 } given ? facts.TypeOf(BlockTree.Text(given[0], "value")) : "";
                return [.. HowsOf(type).Select(how => Choice("Var", $"Block.How.{how}", () => SetHow(above, how, type)))];
            case "op":
                var isSum = Sums.Contains(BlockTree.Text(tree[above], "op"));
                return [.. (isSum ? Sums.Concat(Comparisons) : Comparisons.Concat(Sums)).Select(op => new BlockChoice("", NameOfSign(op), Words.Get($"Block.Sign.{NameOfSign(op)}"), () => tree[at] = op))];
            case "kind":
                return [Choice("", "Block.and", () => tree[at] = "all"), Choice("", "Block.or", () => tree[at] = "any")];
            case "-" when above.EndsWith("/fields", StringComparison.Ordinal):
                return FieldsToAdd(at, above, query);
        }
        var want = WantOf(at);
        void Put(JsonNode value) => tree[at] = value;
        IEnumerable<BlockChoice> Texts(IEnumerable<string> all, string icon, Func<string, string> name) =>
            all.Select(one => new BlockChoice(icon, name(one), name(one) == one ? "" : one, () => Put(BlockTree.Words(one))));
        IEnumerable<BlockChoice> Known() => NamesAt(at).Select(one => new BlockChoice("Tag", one, Words.Get("Block.Value.local"), () => Put(BlockTree.Named("local", one))));
        IEnumerable<BlockChoice> Own() => query.Trim() is { Length: > 0 } own ? [new BlockChoice("Edit", $"“{own}”", "", () => Put(BlockTree.Words(own)))] : [];
        switch (want)
        {
            case BlockWant.Variable:
                return [.. facts.Variables.Select(one => new BlockChoice("Var", one.Name, one.About.Length > 0 ? one.About : NameOfType(one.Type), () => SetVariableAt(at, one.Name, facts.TypeOf(one.Name))))];
            case BlockWant.Sound:
                return [.. Texts(facts.Sounds, "Sound", one => one), .. Known()];
            case BlockWant.Channel:
                return [.. Texts(facts.Names.GetValueOrDefault("channels", []), "Sound", one => NameOf("Block.Channel", one)), .. Known(), .. Leave(at)];
            case BlockWant.Object:
                return [.. Texts(facts.Objects, "Image", one => one), .. Own()];
            case BlockWant.Field:
                return [.. facts.Fields.Select(one => new BlockChoice("Sliders", one.About, one.Name, () => SetField(at, one))), .. Own()];
            case BlockWant.Easing:
                return [.. Texts(Easings, "", one => NameOf("Value", one)), .. Known(), .. Leave(at)];
        }
        return ValueChoices(at, want, facts, query.Trim());
    }

    private IReadOnlyList<BlockChoice> ValueChoices(string at, BlockWant want, BlockFacts facts, string query)
    {
        var (value, kind) = (tree[at], BlockTree.Kind(tree[at]));
        var isEmpty = kind == "nothing";
        var isCondition = want == BlockWant.Condition;
        var all = new List<BlockChoice>();
        void Add(string icon, string key, Func<JsonNode> make) =>
            all.Add(new BlockChoice(icon, Words.Get(key), Words.Has($"{key}.About") ? Words.Get($"{key}.About") : "", () => tree[at] = make()));
        void AddNamed(string icon, string name, string about, Func<JsonNode> make) => all.Add(new BlockChoice(icon, name, about, () => tree[at] = make()));

        var number = query.Replace(',', '.').Replace('−', '-');
        if (Decimal().IsMatch(number))
        {
            AddNamed("", query, Words.Get("Block.Value.number"), () => BlockTree.Number(number));
        }
        // What is there already goes on, with something more.
        if (isCondition && !isEmpty)
        {
            foreach (var (word, other) in new[] { ("all", "Block.AndMore"), ("any", "Block.OrMore") })
            {
                all.Add(new BlockChoice("Plus", Words.Get(other), "", () =>
                {
                    if (kind == word)
                    {
                        ((JsonArray)value!["of"]!).Add(BlockTree.Nothing());
                    }
                    else
                    {
                        tree[at] = BlockTree.Of(word, tree.Lift(at), BlockTree.Nothing());
                    }
                }));
            }
            all.Add(new BlockChoice("Refresh", Words.Get(kind == "not" ? "Block.NotNot" : "Block.MakeNot"), "", () =>
                tree[at] = kind == "not" ? tree.Lift($"{at}/of") : BlockTree.One("not", tree.Lift(at))));
        }
        foreach (var one in facts.Variables)
        {
            var type = facts.TypeOf(one.Name);
            if ((want == BlockWant.Number && type is not ("int" or "float")) || (want == BlockWant.List && type is not ("list" or "map" or "string")))
            {
                continue;
            }
            var about = one.About.Length > 0 ? one.About : NameOfType(one.Type);
            all.Add(new BlockChoice("Var", one.Name, about, () =>
            {
                tree[at] = isCondition ? Asked(one.Name, type) : BlockTree.Named("variable", one.Name);
                FitBeside(at, type);
            }));
        }
        foreach (var (name, isNumber) in NamedAt(at))
        {
            var own = BlockTree.Named("local", name);
            // A number by itself is always true.
            AddNamed("Tag", name, Words.Get("Block.Value.local"), () => isCondition && isNumber ? BlockTree.Op("==", own, BlockTree.Number("1")) : own);
        }
        if (isCondition)
        {
            Add("Cond", "Block.Value.compare", () => BlockTree.Op("==", BlockTree.Nothing(), BlockTree.Nothing()));
            Add("Cond", "Block.Value.has", () => BlockTree.Call("has", BlockTree.Nothing(), BlockTree.Words("")));
        }
        if (want != BlockWant.List)
        {
            if (!isCondition)
            {
                Add("", "Block.Value.number", () => BlockTree.Number("0"));
            }
            if (want == BlockWant.Any)
            {
                // Who writes where a number is looks for something else first.
                if (query.Length > 0 && kind != "number")
                {
                    AddNamed("Edit", $"“{query}”", Words.Get("Block.Value.text"), () => BlockTree.Words(query));
                }
                Add("Edit", "Block.Value.text", () => BlockTree.Words(""));
            }
            if (want != BlockWant.Number)
            {
                Add("Check", "Block.true", () => BlockTree.Truth(true));
                Add("Close", "Block.false", () => BlockTree.Truth(false));
            }
        }
        if (!isCondition && want != BlockWant.List)
        {
            // The number that is there is the first of the sum.
            Add("Plus", "Block.Value.sum", () => BlockTree.Op("+", isEmpty || kind == "text" ? BlockTree.Nothing() : tree.Lift(at), BlockTree.Number("1")));
            Add("Dice", "Block.Value.random", () => BlockTree.Call("math.random", BlockTree.Number("1"), BlockTree.Number("6")));
            Add("Tag", "Block.Value.count", () => BlockTree.One("count", kind is "variable" or "local" ? tree.Lift(at) : BlockTree.Nothing()));
        }
        if (want == BlockWant.Any)
        {
            Add("Cond", "Block.Value.compare", () => BlockTree.Op("==", BlockTree.Nothing(), BlockTree.Nothing()));
        }
        Add("Sliders", "Block.Value.get", () => BlockTree.Call("rowl.get", BlockTree.Words(""), BlockTree.Words("")));
        Add("Tag", "Block.Value.field", () => new JsonObject { ["kind"] = "field", ["of"] = kind is "variable" or "local" ? tree.Lift(at) : BlockTree.Nothing(), ["name"] = "name" });
        if (want is BlockWant.Any or BlockWant.List)
        {
            Add("Layers", "Block.Value.list", () => BlockTree.Of("list"));
            Add("Layers", "Block.Value.table", () => new JsonObject { ["kind"] = "table", ["fields"] = new JsonArray() });
        }
        if (want == BlockWant.Any && query.Length > 0 && kind == "number")
        {
            AddNamed("Edit", $"“{query}”", Words.Get("Block.Value.text"), () => BlockTree.Words(query));
        }
        // It cannot be written without anything in it.
        Add("Code", "Block.Value.code", () => new JsonObject { ["kind"] = "code", ["text"] = "nil" });
        foreach (var (way, part) in InsideOf(at, kind))
        {
            all.Add(new BlockChoice("Minus", Words.Get("Block.Only", part), "", () => tree[at] = tree.Lift(way)));
        }
        all.AddRange(Leave(at));
        return all;
    }

    /// <summary>What a variable is compared with is of its type, as long as nobody chose something else.</summary>
    private void FitBeside(string at, string type)
    {
        var (above, step) = BlockTree.Split(at);
        var other = $"{above}/{(step == "left" ? "right" : "left")}";
        if (step is "left" or "right" && type.Length > 0 && Comparisons.Contains(BlockTree.Text(tree[above], "op"))
            && IsFixed(tree[other]) && (BlockTree.Kind(tree[other]) is var kind && kind == "negative" ? "number" : kind) != BlockTree.Kind(UsualOf(type)))
        {
            tree[other] = UsualOf(type);
        }
    }

    /// <summary>The question that is asked of a variable most of the time.</summary>
    private static JsonObject Asked(string name, string type)
    {
        var own = BlockTree.Named("variable", name);
        return type switch
        {
            "int" or "float" => BlockTree.Op(">=", own, BlockTree.Number("1")),
            "string" => BlockTree.Op("==", own, BlockTree.Words("")),
            "list" => BlockTree.Call("has", own, BlockTree.Words("")),
            "map" => BlockTree.Op(">=", BlockTree.One("count", own), BlockTree.Number("1")),
            _ => own,
        };
    }

    private static string NameOfType(string type) => NameOf("Value", type);

    /// <summary>The values that a value is made of, in words.</summary>
    private IEnumerable<(string Way, string Text)> InsideOf(string at, string kind)
    {
        IEnumerable<string> ways = kind switch
        {
            "all" or "any" => Enumerable.Range(0, ((JsonArray)tree[at]!["of"]!).Count).Select(number => $"{at}/of/{number}"),
            "op" => [$"{at}/left", $"{at}/right"],
            "negative" or "count" or "field" => [$"{at}/of"],
            _ => [],
        };
        return ways.Where(way => BlockTree.Kind(tree[way]) != "nothing").Select(way => (way, BlockText.Say(PartsOf(way)))).Where(one => one.Item2.Length > 0);
    }

    /// <summary>Takes something away that need not be there.</summary>
    private IEnumerable<BlockChoice> Leave(string at)
    {
        var (above, step) = BlockTree.Split(at);
        BlockChoice Away(Action run) => new("Trash", Words.Get("Block.Away"), "", run);
        if (at == Value && BlockTree.Kind(tree[at]) != "nothing")
        {
            return [Away(() => tree[at] = null)];
        }
        if (step == "value" && above.Contains("/fields/", StringComparison.Ordinal))
        {
            return [Away(() => tree.Remove(above))];
        }
        if (step == "-" || !above.EndsWith("/of", StringComparison.Ordinal) || tree[above] is not JsonArray of)
        {
            return [];
        }
        var owner = above[..^3];
        var isLast = step == $"{of.Count - 1}";
        switch (BlockTree.Kind(tree[owner]))
        {
            case "all" or "any":
                return [Away(() =>
                {
                    tree.Remove(at);
                    // One alone needs no word between.
                    if (of.Count == 1)
                    {
                        tree[owner] = tree.Lift($"{above}/0");
                    }
                })];
            case "list":
                return [Away(() => tree.Remove(at))];
            // Only the last one can go: the others would mean something else then.
            case "call" when isLast && of.Count > LeastOf(BlockTree.Text(tree[owner], "name")):
                return [Away(() => tree.Remove(at))];
            default:
                return [];
        }
    }

    private static int LeastOf(string function) => function switch
    {
        "rowl.play" or "rowl.stop" => 1,
        "rowl.get" or "has" or SetVariable => 2,
        "rowl.set" or Change => 3,
        _ => 0,
    };

    /// <summary>What can be said more about a sound, or any name in other tables.</summary>
    private BlockChoice[] FieldsToAdd(string at, string above, string query)
    {
        var there = ((JsonArray)tree[above]!).Select(one => BlockTree.Text(one, "name")).ToHashSet();
        var call = SoundOf(above[..^"/fields".Length]);
        var known = call == "rowl.play" ? SoundFields : call == "rowl.stop" ? StopFields : [];
        JsonObject Usual(string name) => name switch
        {
            "channel" => BlockTree.Words("music"),
            "loop" => BlockTree.Truth(true),
            "bed" or "filter" => BlockTree.Words(""),
            _ => BlockTree.Number(name == "slot" ? "0" : "1"),
        };
        BlockChoice Choice(string name, string shown) => new("Plus", shown, shown == name ? "" : name, () => tree[at] = new JsonObject { ["name"] = name, ["value"] = Usual(name) });
        var own = known.Length == 0 ? [query.Length > 0 && IsName(query) ? query : Free("name", there)] : Array.Empty<string>();
        return [.. known.Concat(own).Where(name => !there.Contains(name)).Select(name => Choice(name, NameOf("Block.Field", name)))];
    }

    private void SetField(string at, BlockField field)
    {
        tree[at] = BlockTree.Words(field.Name);
        var (above, _) = BlockTree.Split(at);
        if (BlockTree.Text(tree[above[..^3]], "name") == "rowl.set" && IsFixed(tree[$"{above}/2"]))
        {
            tree[$"{above}/2"] = field.Type switch
            {
                "vec2" => BlockTree.Of("list", BlockTree.Number("0"), BlockTree.Number("0")),
                "bool" => BlockTree.Truth(true),
                "float" or "int" => BlockTree.Number(field.Name.EndsWith("opacity", StringComparison.Ordinal) ? "1" : "0"),
                "color" => BlockTree.Words("#ffffff"),
                _ => BlockTree.Words(""),
            };
        }
    }

    // --- Names ---

    /// <summary>The names that a script has given until here.</summary>
    internal IReadOnlyList<string> NamesAt(string at) => [.. NamedAt(at).Select(one => one.Name)];

    /// <summary>The names, and whether they are numbers for sure.</summary>
    private IEnumerable<(string Name, bool IsNumber)> NamedAt(string at)
    {
        var names = new List<(string Name, bool IsNumber)>();
        var steps = at.Split('/', StringSplitOptions.RemoveEmptyEntries);
        var way = "";
        for (var step = 0; step < steps.Length; step++)
        {
            var next = $"{way}/{steps[step]}";
            if (tree[way] is JsonArray all && int.TryParse(steps[step], out var number) && !way.EndsWith("/of", StringComparison.Ordinal))
            {
                names.AddRange(all.Take(number).Where(one => BlockTree.Kind(one) == "local").Select(one => (BlockTree.Text(one, "name"), false)));
            }
            else if (tree[way] is JsonObject block && steps[step] == "do")
            {
                switch (BlockTree.Kind(block))
                {
                    case "on":
                        names.AddRange(((JsonArray)block["params"]!).Select(one => (one!.GetValue<string>(), Moments.Contains(BlockTree.Text(block, "name")))));
                        break;
                    case "repeat":
                        names.Add((BlockTree.Text(block, "name"), true));
                        break;
                    case "each":
                        names.AddRange([(BlockTree.Text(block, "name"), false), (BlockTree.Text(block, "index"), true)]);
                        break;
                }
            }
            way = next;
        }
        return names.Where(one => one.Name is not ("" or "_")).DistinctBy(one => one.Name);
    }

    /// <summary>A name that nobody has yet.</summary>
    private static string Free(string name, ICollection<string> there) =>
        there.Contains(name) ? Enumerable.Range(2, there.Count + 1).Select(number => $"{name}{number}").First(one => !there.Contains(one)) : name;

    // --- New blocks ---

    /// <summary>The functions of the script that somebody wrote.</summary>
    private IEnumerable<(string Name, int Given)> Functions() => (tree[Blocks] as JsonArray ?? []).Where(one => BlockTree.Kind(one) == "on")
        .Select(one => (BlockTree.Text(one, "name"), ((JsonArray)one!["params"]!).Count)).Where(one => !Moments.Contains(one.Item1));

    /// <summary>What can be put into a list of blocks.</summary>
    /// <param name="make">Gets the new block.</param>
    public IReadOnlyList<BlockChoice> ToAdd(string body, Action<JsonNode> make)
    {
        var all = new List<BlockChoice>();
        void Add(string icon, string name, Func<JsonNode> block, string about = "") => all.Add(new BlockChoice(icon, name, about, () => make(block())));
        void Known(string icon, string key, Func<JsonNode> block) => Add(icon, Words.Get($"Block.New.{key}"), block, Words.Has($"Block.New.{key}.About") ? Words.Get($"Block.New.{key}.About") : "");
        JsonObject Function(string name, params string[] given) => new()
        {
            ["kind"] = "on", ["name"] = name, ["params"] = new JsonArray([.. given.Select(one => (JsonNode)one)]), ["do"] = new JsonArray(),
        };
        if (body == Blocks)
        {
            var there = (tree[Blocks] as JsonArray ?? []).Where(one => BlockTree.Kind(one) == "on").Select(one => BlockTree.Text(one, "name")).ToHashSet();
            foreach (var (name, given) in new (string, string[])[] { ("on_enter", []), ("on_line", ["line"]), ("on_choice", ["number"]), ("on_exit", []) })
            {
                if (!there.Contains(name))
                {
                    Known("Bolt", name, () => Function(name, given));
                }
            }
            Known("Bolt", "function", () => Function(Free("action", there)));
        }
        var names = NamesAt($"{body}/{int.MaxValue}").ToHashSet();
        Known("Var", "variable", () => BlockTree.Call(Change, BlockTree.Words(""), BlockTree.Words("add"), BlockTree.Number("1")));
        Known("Cond", "if", () => new JsonObject { ["kind"] = "if", ["cases"] = new JsonArray(new JsonObject { ["when"] = BlockTree.Nothing(), ["do"] = new JsonArray() }) });
        Known("Sound", "play", () => BlockTree.Call("rowl.play", BlockTree.Words("")));
        Known("Mute", "stop", () => BlockTree.Call("rowl.stop", BlockTree.Words("music")));
        Known("Sliders", "set", () => BlockTree.Call("rowl.set", BlockTree.Words(""), BlockTree.Words(""), BlockTree.Number("0")));
        Known("Loop", "repeat", () => new JsonObject { ["kind"] = "repeat", ["name"] = Free("i", names), ["count"] = BlockTree.Number("3"), ["do"] = new JsonArray() });
        Known("Loop", "each", () => new JsonObject { ["kind"] = "each", ["index"] = Free("index", names), ["name"] = Free("item", names), ["in"] = BlockTree.Nothing(), ["do"] = new JsonArray() });
        Known("Tag", "local", () => new JsonObject { ["kind"] = "local", ["name"] = Free("value", names), ["value"] = BlockTree.Number("0") });
        foreach (var name in names)
        {
            Add("Tag", Words.Get("Block.New.change", name), () => new JsonObject { ["kind"] = "set", ["name"] = name, ["value"] = BlockTree.Number("0") });
        }
        foreach (var (name, given) in Functions())
        {
            Add("Bolt", Words.Get("Block.New.call", name), () => BlockTree.Call(name, [.. Enumerable.Range(0, given).Select(_ => (JsonNode)BlockTree.Nothing())]));
        }
        if (body != Blocks)
        {
            Known("Stop", "leave", () => new JsonObject { ["kind"] = "leave" });
        }
        Known("Book", "note", () => new JsonObject { ["kind"] = "note", ["text"] = "" });
        Known("Code", "code", () => new JsonObject { ["kind"] = "code", ["text"] = "" });
        return all;
    }
}
