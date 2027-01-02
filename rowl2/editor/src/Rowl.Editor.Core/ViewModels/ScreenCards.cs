// SPDX-License-Identifier: FSL-1.1-MIT
using System.Text.Json;
using System.Text.Json.Nodes;
using Rowl.Bridge;
using Rowl.Editor.Core.Cast;
using Rowl.Editor.Core.Models;
using Rowl.Editor.Core.Screens;
using Rowl.Editor.Core.Services;

namespace Rowl.Editor.Core.ViewModels;

/// <summary>What the inspector shows of a screen of the player: the part that is selected, or all of it.</summary>
internal static class ScreenCards
{
    private const string Part = "file.part";
    private static readonly FieldHints Free = new(Optional: true);

    private static FieldSchema Field(string name, string type, string label, IReadOnlyList<string>? values = null, bool isLong = false) =>
        new(name, type, label, null, values, null, isLong ? Free with { Multiline = true } : Free);

    /// <summary>The names that the engine tells, with words for them.</summary>
    private static FieldSchema Named(FieldSchema field) => field with { Label = $"Part.{field.Name}" };

    /// <param name="part">The id of the selected part; empty for the screen.</param>
    public static async Task<IReadOnlyList<InspectorViewModel.Card>> ReadAsync(IProject project, string id, JsonObject written, string part)
    {
        var sheet = new ScreenSheet(written);
        if (sheet.Find(part) is not { } own)
        {
            return [Whole(id, written)];
        }
        var (parts, screens) = (await project.ScreenPartsAsync(), await project.ScreensAsync());
        var cards = new List<InspectorViewModel.Card>();
        void Add(string name, JsonNode? data, string way, IReadOnlyList<FieldSchema> fields, bool isOpen) => cards.Add(new InspectorViewModel.Card(
            new ComponentContent($"{part} {name}", "", $"{Part}.{name}", true, null, Element(data as JsonObject ?? []), fields), part, way)
        {
            Title = Words.Get($"Part.Group.{name}"),
            IsOpen = isOpen,
        });

        List<FieldSchema> what = [];
        if (own.HasText)
        {
            what.Add(Field("text", "string", "Part.text", isLong: true));
        }
        what.Add(Field("label", "string", "Part.label"));
        if (own.Type == "meter")
        {
            what.AddRange([Field("with/value", "loose", "Part.value"), Field("with/from", "loose", "Part.from"), Field("with/to", "loose", "Part.to")]);
        }
        Add("what", own.Written, "", what, true);
        if (own.IsUsed)
        {
            Add("does", own.Written, "", await DoesAsync(project, own, parts, screens), true);
        }
        foreach (var group in parts.Groups.Where(group => group.Only is not { } only || only.Contains(own.Type)))
        {
            JsonNode? data = own.Written;
            foreach (var step in group.In.Split('/'))
            {
                data = data is JsonObject inside ? inside[step] : null;
            }
            // What is written is seen at once.
            var isOpen = group.Name is "letters" ? own.HasText : group.Name is "ground" || data is JsonObject some && group.Fields.Any(field => some.ContainsKey(field.Name));
            Add(group.Name, data, "/" + group.In, [.. group.Fields.Select(Named)], isOpen);
        }
        List<FieldSchema> when = [Field("when", "string", "Part.when")];
        if (own.IsUsed)
        {
            when.Add(Field("enabled", "string", "Part.enabled"));
        }
        if (own.Parent.Length > 0)
        {
            when.Add(Field("each", "string", "Part.each"));
        }
        Add("when", own.Written, "", when, when.Any(field => own.Written.ContainsKey(field.Name)));
        return cards;
    }

    /// <summary>What a button does, and what it needs for that.</summary>
    private static async Task<IReadOnlyList<FieldSchema>> DoesAsync(IProject project, ScreenPart part, ScreenParts parts, IReadOnlyList<ScreenEntry> screens)
    {
        var action = Json.Text(part.Written["do"]);
        IReadOnlyList<string> names = [.. screens.OrderBy(screen => screen.Ready).Select(screen => screen.Name).Distinct()];
        var with = parts.Actions.FirstOrDefault(one => one.Name == action)?.Fields.Select(Named).Select(field => field.Type == "screen" ? field with { Values = names } : field).ToList() ?? [];
        // A screen can have values of its own, and a button can open it with other ones.
        IEnumerable<string> more = (part.Written["with"] as JsonObject)?.Select(one => one.Key) ?? [];
        if (action == "open" && screens.FirstOrDefault(screen => screen.Name == Json.Text((part.Written["with"] as JsonObject)?["screen"])) is { } opened)
        {
            try
            {
                var target = opened.Id is { } id ? await project.WrittenAsync(id) : await project.ReadyScreenAsync(opened.Name);
                more = more.Concat((target?["values"] as JsonObject)?.Select(one => one.Key) ?? []);
            }
            catch (BridgeException)
            {
                // It was taken away while this asked.
            }
        }
        with.AddRange(more.Distinct().Where(name => with.All(field => field.Name != name)).ToList().Select(name => new FieldSchema(name, "loose", null, null, null, null, Free)));
        var does = new FieldSchema("do", "action", "Part.do", null, [.. parts.Actions.Select(one => one.Name)], null);
        return with.Count == 0 ? [does] : [does, .. with.Select(field => field with { Name = $"with/{field.Name}", Label = field.Label ?? field.Name })];
    }

    private static InspectorViewModel.Card Whole(string id, JsonObject written) => new(
        new ComponentContent(id, "", "file.screen", true, null, Element(written),
        [
            new FieldSchema("height", "float", "Part.screen_height", JsonElement.Parse("1080"), null, null, new FieldHints(1)),
            new FieldSchema("values", "map", "Part.values", JsonElement.Parse("{}"), null, null),
        ]), id, "")
    {
        Title = Words.Get("Screens.Named", ScreensViewModel.NameOf(Json.Text(written["name"]))),
    };

    private static JsonElement Element(JsonObject json) => JsonSerializer.SerializeToElement(json, EngineJson.Default.JsonObject);
}
