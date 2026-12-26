// SPDX-License-Identifier: FSL-1.1-MIT
using System.Text.Json;

namespace Rowl.Editor.Core.Guides;

/// <summary>
/// The pages that are made of what the engine says about itself (<c>api/rowl-api.json</c> and the schemas).
/// What each thing is for stands in <c>about.md</c>; a test fails as soon as something is not explained there.
/// </summary>
internal sealed class GuideReference
{
    private readonly GuideBook book;
    private readonly JsonElement api = GuideBook.JsonOf("api.json");
    private readonly Dictionary<string, string> about;
    private readonly HashSet<string> used = [];

    public GuideReference(GuideBook book)
    {
        this.book = book;
        about = Explained(book.Fill(GuideBook.TextOf($"{book.Language}/about.md")));
    }

    /// <summary>What <c>about.md</c> tells, by its headings.</summary>
    private static Dictionary<string, string> Explained(string text) =>
        text.Split("\n## ").Skip(1).Select(part => part.Split('\n', 2)).ToDictionary(part => part[0].Trim(), part => part[1].Trim('\n'));

    /// <summary>A page that is made; null for those that somebody wrote.</summary>
    public string? Page(string id) => id switch
    {
        "ref-keys" => Keys(),
        "ref-components" => Components(),
        "ref-scripts" => Scripts(),
        "ref-screens" => Screens(),
        // The last one: what is explained but was never needed is told as missing.
        "ref-files" => Files(),
        _ => null,
    };

    private string About(string key)
    {
        used.Add(key);
        return about.GetValueOrDefault(key) ?? throw new KeyNotFoundException($"about.md ({book.Language}) does not explain {key}.");
    }

    private string Word(string key) => book.OfEditor(key);

    private static string Code(string text) => $"`{text}`";

    private GuideWriter Begin(string id) => new GuideWriter().Block($"# {Word($"Guide.Page.{id}")}").Block(About(id));

    private string Keys()
    {
        var write = Begin("ref-keys");
        // Nine of a kind are one row.
        var rows = book.Keys.Where(one => !one.Id.StartsWith("workspace-", StringComparison.Ordinal) && !one.Id.StartsWith("send-", StringComparison.Ordinal))
            .Select(one => (one.Name, Keys: GuideBook.Said(one.Keys))).ToList();
        foreach (var (kind, name) in new[] { ("workspace-", "Action.workspace"), ("send-", "Action.send") })
        {
            var nine = book.Keys.Where(one => one.Id.StartsWith(kind, StringComparison.Ordinal)).ToList();
            if (nine.Count > 0)
            {
                rows.Add((Words.Get(name, "1–9"), nine.Count == 1 ? GuideBook.Said(nine[0].Keys) : $"{GuideBook.Said(nine[0].Keys)} … {GuideBook.Said(nine[^1].Keys)}"));
            }
        }
        return write.Table([Word("Guide.What"), Word("Guide.Keys")], rows.Select(one => new[] { one.Name, one.Keys })).ToString();
    }

    private string Components()
    {
        var write = Begin("ref-components");
        var types = new SortedSet<string>(StringComparer.Ordinal);
        foreach (var component in api.GetProperty("components").EnumerateObject())
        {
            var schema = GuideBook.JsonOf($"schemas/{component.Name}.json");
            write.Block($"## {Word(schema.GetProperty("label").GetString()!)}")
                .Block($"{Code(component.Name)}: {About($"component.{component.Name[5..]}")}")
                .Table([Word("Guide.Field"), Word("Guide.Code"), Word("Guide.Type"), Word("Guide.Usual")], Fields(schema.GetProperty("fields"), "", "", types));
        }
        write.Block($"## {Word("Guide.Types")}").Table([Word("Guide.Type"), Word("Guide.What")], types.Select(type => new[] { Code(type), About($"type.{type}") }));
        return write.ToString();
    }

    /// <summary>A row for each field; those inside another one come after it, with its name before theirs.</summary>
    private IEnumerable<string[]> Fields(JsonElement fields, string words, string code, SortedSet<string> types)
    {
        foreach (var field in fields.EnumerateArray())
        {
            var (name, type) = (code + field.GetProperty("name").GetString(), field.GetProperty("type").GetString()!);
            var label = words + Word(field.GetProperty("label").GetString()!);
            var inner = field.TryGetProperty("fields", out var more);
            types.Add(type);
            var usual = field.TryGetProperty("default", out var value) && !inner && value.ValueKind != JsonValueKind.Null && value.GetRawText() is not ("\"\"" or "[]")
                ? value.ValueKind == JsonValueKind.String ? value.GetString()! : OneLine(value) : null;
            yield return [label, Code(name), Code(type) + Range(field) + ValuesOf(field), usual is null ? "" : Code(usual)];
            foreach (var row in inner ? Fields(more, $"{label} › ", type.StartsWith("list", StringComparison.Ordinal) ? $"{name}[]." : $"{name}.", types) : [])
            {
                yield return row;
            }
        }
    }

    private static string OneLine(JsonElement value) => value.ValueKind == JsonValueKind.Array
        ? $"[{string.Join(", ", value.EnumerateArray().Select(OneLine))}]"
        : value.GetRawText();

    private static string Range(JsonElement field)
    {
        string? Of(string side) => field.TryGetProperty("inspector", out var inspector) && inspector.TryGetProperty(side, out var number) ? number.GetRawText() : null;
        return (Of("min"), Of("max")) switch
        {
            (null, null) => "",
            ({ } least, null) => $" ≥ {least}",
            (null, { } most) => $" ≤ {most}",
            var (least, most) => $" {least}–{most}",
        };
    }

    private static string ValuesOf(JsonElement field) => field.TryGetProperty("values", out var values)
        ? $": {string.Join(", ", values.EnumerateArray().Select(one => one.GetString()!).Select(one => Words.Has($"Value.{one}") ? $"{Code(one)} ({Words.Get($"Value.{one}")})" : Code(one)))}"
        : "";

    private string Scripts()
    {
        var write = Begin("ref-scripts");
        var scripts = api.GetProperty("scripts");
        write.Block($"## {Word("Guide.Functions")}");
        foreach (var (start, list) in new[] { ("rowl.", "rowl"), ("", "alone") })
        {
            foreach (var one in scripts.GetProperty(list).EnumerateObject())
            {
                write.Block($"### {start}{one.Name}").Block($"```lua\n{start}{one.Name}: {one.Value.GetString()}\n```").Block(About($"script.{one.Name}"));
            }
        }
        write.Block($"## {Word("Guide.Handlers")}").Block(About("handlers"));
        write.Table([Word("Guide.Code"), Word("Guide.What")], scripts.GetProperty("handlers").EnumerateObject()
            .Select(one => new[] { Code($"function {one.Name}{one.Value.GetString()!.Split(" ->")[0]}"), About($"script.{one.Name}") }));
        write.Block($"## {Word("Guide.Values")}");
        Listed("moments", one => About($"moment.{one}"));
        Listed("changes", one => About($"change.{one}"));
        Listed("channels", one => Word($"Block.Channel.{one}"));
        Listed("sound", one => About($"sound.{one}"));
        Listed("variables", one => About($"variable.{one}"));
        write.Block($"## {Word("Guide.Luau")}").Block(About("luau"));
        // What it calls `changes` are the words of var_change, which stand above.
        write.Table([Word("Guide.Library"), Word("Guide.Functions")], scripts.GetProperty("luau").EnumerateObject().Where(one => one.Name != "changes")
            .Select(one => new[] { one.Name.Length == 0 ? "" : Code(one.Name), string.Join(", ", one.Value.EnumerateArray().Select(own => Code(own.GetString()!))) }));
        return write.ToString();

        void Listed(string list, Func<string, string> what)
        {
            write.Block($"### {Word($"Guide.List.{list}")}");
            write.Table([Word("Guide.Code"), Word("Guide.What")], scripts.GetProperty(list).EnumerateArray().Select(one => new[] { Code(one.GetString()!), what(one.GetString()!) }));
        }
    }

    private string Screens()
    {
        var write = Begin("ref-screens");
        var screens = api.GetProperty("screens");
        write.Block($"## {Word("Guide.Parts")}").Table([Word("Guide.Code"), Word("Guide.What")],
            Words.Under("Part.Kind.").Select(key => key["Part.Kind.".Length..]).Select(kind => new[] { Code(kind), $"{Word($"Part.Kind.{kind}")}. {About($"part.{kind}")}" }));
        foreach (var group in screens.GetProperty("parts").EnumerateObject())
        {
            write.Block($"### {Word($"Part.Group.{group.Name}")}").Table([Word("Guide.Field"), Word("Guide.Code"), Word("Guide.Type")], Plain(group.Value, "Part"));
        }
        write.Block($"## {Word("Guide.Deeds")}").Block(About("deeds"));
        write.Table([Word("Guide.Code"), Word("Guide.What"), Word("Guide.With")], screens.GetProperty("actions").EnumerateObject().Select(one => new[]
        {
            Code(one.Name), Word($"Do.{one.Name}"), string.Join(", ", one.Value.EnumerateObject().Select(own => $"{Code(own.Name)} ({Word($"Part.{own.Name}")})")),
        }));
        write.Block($"## {Word("Guide.States")}").Block(About("states"));
        write.Table([Word("Guide.Code"), Word("Guide.What")], Words.Under("State.").Select(key => new[] { Code(key["State.".Length..]), Word(key) }));
        write.Block($"## {Word("Panel.Styles")}").Block(About("styles"));
        foreach (var group in screens.GetProperty("styles").EnumerateObject())
        {
            write.Block($"### {Word($"Style.Group.{group.Name}")}").Table([Word("Guide.Field"), Word("Guide.Code"), Word("Guide.Type")], Plain(group.Value, "Style", group.Name.StartsWith("option_", StringComparison.Ordinal) ? "option." : ""));
        }
        return write.ToString();
    }

    private IEnumerable<string[]> Plain(JsonElement fields, string words, string within = "")
    {
        foreach (var field in fields.EnumerateObject())
        {
            yield return [Word($"{words}.{field.Name}"), Code(within + field.Name), Code(field.Value.GetProperty("type").GetString()!) + ValuesOf(field.Value)];
        }
    }

    private string Files()
    {
        var write = Begin("ref-files");
        write.Table([Word("Guide.File"), Word("Guide.What"), Word("Guide.Version")],
            api.GetProperty("files").EnumerateObject().Select(one => new[] { Code($"rowl.{one.Name}"), About($"file.{one.Name}"), one.Value.GetRawText() }));
        write.Block($"## {Word("Guide.Manifest")}").Block(About("manifest"));
        write.Block($"### {Word("Guide.Permissions")}").Table([Word("Guide.Code"), Word("Guide.What")],
            api.GetProperty("permissions").EnumerateArray().Select(one => new[] { Code(one.GetString()!), About($"permission.{one.GetString()}") }));
        if (about.Keys.Except(used).ToList() is { Count: > 0 } left)
        {
            throw new InvalidOperationException($"about.md ({book.Language}) explains what is not there: {string.Join(", ", left)}.");
        }
        return write.ToString();
    }
}
