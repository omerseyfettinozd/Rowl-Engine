// SPDX-License-Identifier: FSL-1.1-MIT
using System.Text.Json;
using System.Text.Json.Nodes;
using Rowl.Editor.Core.Cast;
using Rowl.Editor.Core.Models;

namespace Rowl.Editor.Core.ViewModels;

/// <summary>What the inspector shows of a style: the box, the letters, who speaks and the options.</summary>
internal static class StyleCards
{
    public const string Format = "rowl.style/1";
    private const string Buttons = "options";

    private static FieldSchema Named(FieldSchema field) =>
        field with { Label = $"Style.{field.Name}", Fields = field.Fields is { } inside ? [.. inside.Select(Named)] : null };

    public static IReadOnlyList<InspectorViewModel.Card> Of(string id, JsonObject written, StyleParts parts) =>
    [
        .. parts.Groups.Select(group =>
        {
            var data = group.In.Length == 0 ? written : written[group.In] as JsonObject ?? [];
            var content = new ComponentContent(
                $"{id} {group.Name}", "", $"file.style.{group.Name}", true, null,
                JsonSerializer.SerializeToElement(data, EngineJson.Default.JsonObject), [.. group.Fields.Select(Named)]);
            return new InspectorViewModel.Card(content, id, group.In.Length == 0 ? "" : $"/{group.In}")
            {
                Title = Words.Get($"Style.Group.{group.Name}"),
                IsOpen = group.Name != Buttons || written["buttons"] is JsonArray { Count: > 0 },
            };
        }),
    ];

    public static bool Is(JsonObject written) => Json.Text(written["format"]) == Format;
}
