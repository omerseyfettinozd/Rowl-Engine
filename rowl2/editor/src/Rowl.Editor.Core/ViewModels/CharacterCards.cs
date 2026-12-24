// SPDX-License-Identifier: FSL-1.1-MIT
using System.Text.Json;
using System.Text.Json.Nodes;
using Rowl.Editor.Core.Cast;
using Rowl.Editor.Core.Models;

namespace Rowl.Editor.Core.ViewModels;

/// <summary>What the inspector shows of a character: all of it, and the layer that is selected above.</summary>
internal static class CharacterCards
{
    public const string Whole = "file.character";
    public const string Layer = "file.layer";

    private static FieldSchema Field(string name, string type, string label, string? none, FieldHints? hints = null, IReadOnlyList<FieldSchema>? inside = null) =>
        new(name, type, label, none is null ? null : JsonElement.Parse(none), null, inside, hints);

    private static readonly FieldHints Part = new(0, 1);
    private static readonly FieldHints Speed = new(0);

    private static readonly IReadOnlyList<FieldSchema> Manner =
    [
        Field("scale", "float", "Character.Scale", "1", Speed),
        Field("bob", "float", "Character.Bob", "0"),
        Field("bob_speed", "float", "Character.BobSpeed", "4", Speed),
        Field("opacity", "float", "Character.Opacity", "1", Part),
        Field("tint", "color", "Character.Tint", "\"#ffffff\""),
        Field("shift", "vec2", "Character.Shift", "[0,0]"),
    ];

    private static readonly IReadOnlyList<FieldSchema> Fields =
    [
        Field("name", "string", "Character.Name", null),
        Field("color", "color", "Character.Color", null),
        Field("speaking", "struct", "Character.Speaking", null, inside: Manner),
        Field("quiet", "struct", "Character.Quiet", null, inside: Manner),
        Field("turn", "float", "Character.Turn", "0.2", Speed),
        Field("blend", "float", "Character.Blend", "0.15", Speed),
    ];

    private static readonly IReadOnlyList<FieldSchema> Look =
    [
        Field("image", "asset:image", "Character.Image", null),
        Field("opacity", "float", "Character.Opacity", "1", Part),
        Field("shift", "vec2", "Character.Shift", "[0,0]"),
        Field("talk", "list<asset:image>", "Character.Talk", null),
        Field("talk_fps", "float", "Character.TalkFps", "10", Speed),
        Field("blink", "list<asset:image>", "Character.Blink", null),
        Field("blink_every", "float", "Character.BlinkEvery", "4", Speed),
        Field("blink_fps", "float", "Character.BlinkFps", "15", Speed),
    ];

    /// <param name="part">The way to what is selected of it: empty, <c>/layers/0</c> or <c>/expressions/happy/face</c>.</param>
    /// <param name="kinds">They know how pictures that follow each other are described.</param>
    public static IReadOnlyList<InspectorViewModel.Card> Of(string id, JsonObject written, string part, IReadOnlyList<ComponentKind> kinds)
    {
        var cards = new List<InspectorViewModel.Card>();
        var sheet = new CharacterSheet(id, written);
        if (LayerAt(sheet, part) is { } at)
        {
            var own = at.Expression.Length > 0 ? sheet.Layers(at.Expression)[at.Layer].State : LayerState.Same;
            var value = own == LayerState.Same ? sheet.Written(at.Layer) : sheet.Written(at.Layer, at.Expression);
            // An image alone is a look too; the engine makes room for more values when there are any.
            var look = value as JsonObject ?? new JsonObject { ["image"] = value?.DeepClone() };
            var book = kinds.FirstOrDefault(kind => kind.Type == "rowl.sprite")?.Fields.FirstOrDefault(field => field.Name == "flipbook");
            var name = sheet.LayerNames[at.Layer];
            cards.Add(new InspectorViewModel.Card(
                new ComponentContent(id + part, "", Layer, true, null, Element(look), book is null ? Look : [.. Look, book]), id, part)
            {
                Title = at.Expression.Length > 0 ? $"{at.Expression} · {name}" : Words.Get("Character.LayerNamed", name),
            });
        }
        cards.Add(new InspectorViewModel.Card(new ComponentContent(id, "", Whole, true, "Schema.Character", Element(written), Fields), id, ""));
        return cards;
    }

    private static (int Layer, string Expression)? LayerAt(CharacterSheet sheet, string part)
    {
        for (var at = 0; at < sheet.LayerNames.Count; at++)
        {
            if (part == WayOf(sheet, at, ""))
            {
                return (at, "");
            }
            if (sheet.Expressions.FirstOrDefault(one => part == WayOf(sheet, at, one)) is { } expression)
            {
                return (at, expression);
            }
        }
        return null;
    }

    /// <summary>The way to what is written about a layer, for all expressions or only for one.</summary>
    public static string WayOf(CharacterSheet sheet, int layer, string expression) =>
        expression.Length == 0 ? $"/layers/{layer}" : $"/expressions/{Json.Step(expression)}/{Json.Step(sheet.LayerNames[layer])}";

    private static JsonElement Element(JsonObject json) => JsonSerializer.SerializeToElement(json, EngineJson.Default.JsonObject);
}
