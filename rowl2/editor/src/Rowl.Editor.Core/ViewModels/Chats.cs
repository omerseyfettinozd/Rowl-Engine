// SPDX-License-Identifier: FSL-1.1-MIT
using System.Text.Json;
using System.Text.Json.Nodes;
using Rowl.Editor.Core.Cast;
using Rowl.Editor.Core.Models;
using Rowl.Editor.Core.Panels;
using Rowl.Editor.Core.Services;

namespace Rowl.Editor.Core.ViewModels;

/// <summary>The conversations on the phone of the story. What is written in them stands in the scenes.</summary>
public sealed class ChatsViewModel : EntriesViewModel<ChatEntry>
{
    public ChatsViewModel(IEditorServices services)
        : base(services, "extras/chats.json", "chats", BuiltInPanels.Chats)
    {
    }

    public override string NewName => Words.Get("Chats.New");

    public override string Empty => Words.Get("Chats.Empty");

    protected override IReadOnlyList<ChatEntry> Of(ProjectOutline outline) => outline.Chats;

    protected override TreeRow RowOf(ChatEntry one) => new(one.Id, one.Name, "Chat", 0);

    public override IReadOnlyList<Offer> New() => [new Offer("Chat", Words.Get("Chats.New"), "", () => _ = AddAsync(Words.Get("Chats.Called"), null))];

    protected override Task DuplicateAsync(string id) => AddAsync(Entries.FirstOrDefault(one => one.Id == id)?.Name ?? "", id);

    private async Task AddAsync(string name, string? like)
    {
        if (await RunAsync(new JsonObject { ["do"] = "add_chat", ["name"] = Free(name, " "), ["like"] = like }) is [var id, ..])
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

/// <summary>What the inspector shows of a conversation.</summary>
internal static class ChatCards
{
    public const string Whole = "file.chat";

    private static readonly IReadOnlyList<FieldSchema> Fields =
    [
        new("name", "string", "Chat.Name", null, null, null),
        new("icon", "asset:image", "Chat.Icon", null, null, null),
        new("me", "ref:character", "Chat.Me", null, null, null),
    ];

    public static IReadOnlyList<InspectorViewModel.Card> Of(string id, JsonObject written)
    {
        var content = new ComponentContent(id, "", Whole, true, null, JsonSerializer.SerializeToElement(written, EngineJson.Default.JsonObject), Fields);
        return [new InspectorViewModel.Card(content, id, "") { Title = Words.Get("Chat.Named", Json.Text(written["name"])) }];
    }
}
