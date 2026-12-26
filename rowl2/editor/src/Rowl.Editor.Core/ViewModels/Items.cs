// SPDX-License-Identifier: FSL-1.1-MIT
using System.Text.Json;
using System.Text.Json.Nodes;
using Rowl.Editor.Core.Cast;
using Rowl.Editor.Core.Models;
using Rowl.Editor.Core.Panels;
using Rowl.Editor.Core.Services;

namespace Rowl.Editor.Core.ViewModels;

/// <summary>What a player can carry. Where it is found and used is in the places of the scenes.</summary>
public sealed class ItemsViewModel : EntriesViewModel<ItemEntry>
{
    public ItemsViewModel(IEditorServices services)
        : base(services, "extras/items.json", "items", BuiltInPanels.Items)
    {
    }

    public override string NewName => Words.Get("Items.New");

    public override string Empty => Words.Get("Items.Empty");

    protected override IReadOnlyList<ItemEntry> Of(ProjectOutline outline) => outline.Items;

    protected override TreeRow RowOf(ItemEntry one) => new(one.Id, one.Name, "Key", 0) { Detail = one.Key };

    public override IReadOnlyList<Offer> New() => [new Offer("Key", Words.Get("Items.New"), "", () => _ = AddAsync(Words.Get("Items.Called"), null))];

    protected override Task DuplicateAsync(string id) => AddAsync(Entries.FirstOrDefault(one => one.Id == id)?.Name ?? "", id);

    private async Task AddAsync(string name, string? like)
    {
        if (await RunAsync(new JsonObject { ["do"] = "add_item", ["name"] = Free(name, " "), ["like"] = like }) is [var id, ..])
        {
            Want(id);
        }
    }

    protected override Task RemoveAsync(TreeRow row) => RunAsync(new JsonObject { ["do"] = "remove", ["ids"] = new JsonArray(row.Id) });

    public override void Rename(TreeRow row, string name)
    {
        name = name.Trim();
        if (name.Length > 0 && name != row.Name)
        {
            Run(Set(row.Id, "/name", name));
        }
    }
}

/// <summary>What the inspector shows of an item.</summary>
internal static class ItemCards
{
    public const string Whole = "file.item";

    private static readonly IReadOnlyList<FieldSchema> Fields =
    [
        new("name", "string", "Item.Name", null, null, null),
        new("text", "text", "Item.Text", JsonElement.Parse("\"\""), null, null),
        new("icon", "asset:image", "Item.Icon", null, null, null),
        new("key", "string", "Item.Key", null, null, null),
    ];

    /// <summary>Only an item has a word for conditions.</summary>
    public static bool Is(JsonObject written) => written.ContainsKey("key") && !written.ContainsKey("format") && !VariableCards.Is(written);

    public static IReadOnlyList<InspectorViewModel.Card> Of(string id, JsonObject written)
    {
        var content = new ComponentContent(id, "", Whole, true, null, JsonSerializer.SerializeToElement(written, EngineJson.Default.JsonObject), Fields);
        return [new InspectorViewModel.Card(content, id, "") { Title = Words.Get("Item.Named", Json.Text(written["name"])) }];
    }
}
