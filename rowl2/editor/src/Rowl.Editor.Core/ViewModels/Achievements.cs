// SPDX-License-Identifier: FSL-1.1-MIT
using System.Text.Json;
using System.Text.Json.Nodes;
using Rowl.Editor.Core.Cast;
using Rowl.Editor.Core.Models;
using Rowl.Editor.Core.Panels;
using Rowl.Editor.Core.Services;

namespace Rowl.Editor.Core.ViewModels;

/// <summary>What a player can achieve. When that is, is in the inspector.</summary>
public sealed class AchievementsViewModel : EntriesViewModel<AchievementEntry>
{
    public AchievementsViewModel(IEditorServices services)
        : base(services, "extras/achievements.json", "achievements", BuiltInPanels.Achievements)
    {
    }

    public override string NewName => Words.Get("Achievements.New");

    public override string Empty => Words.Get("Achievements.Empty");

    protected override IReadOnlyList<AchievementEntry> Of(ProjectOutline outline) => outline.Achievements;

    protected override TreeRow RowOf(AchievementEntry one) =>
        new(one.Id, one.Name, one.Secret ? "Lock" : "Cup", 0) { Detail = one.Secret ? Words.Get("Achievement.Secret") : "" };

    public override IReadOnlyList<Offer> New() => [new Offer("Cup", Words.Get("Achievements.New"), "", () => _ = AddAsync(Words.Get("Achievements.Called"), null))];

    protected override Task DuplicateAsync(string id) => AddAsync(Entries.FirstOrDefault(one => one.Id == id)?.Name ?? "", id);

    private async Task AddAsync(string name, string? like)
    {
        if (await RunAsync(new JsonObject { ["do"] = "add_achievement", ["name"] = Free(name, " "), ["like"] = like }) is [var id, ..])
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

/// <summary>What the inspector shows of an achievement.</summary>
internal static class AchievementCards
{
    public const string Whole = "file.achievement";

    private static FieldSchema Field(string name, string type, string label, string? none = null) =>
        new(name, type, $"Achievement.{label}", none is null ? null : JsonElement.Parse(none), null, null);

    private static readonly IReadOnlyList<FieldSchema> Fields =
    [
        Field("name", "string", "Name"),
        Field("text", "text", "Text", "\"\""),
        Field("done_text", "text", "DoneText", "\"\""),
        Field("icon", "asset:image", "Icon"),
        Field("secret", "bool", "Secret", "false"),
        Field("when", "string", "When", "\"\""),
        Field("progress", "string", "Progress", "\"\""),
        Field("target", "float", "Target", "1"),
    ];

    private static readonly IReadOnlyList<FieldSchema> Stores =
        [Field("platform_ids/steam", "string", "Steam"), Field("platform_ids/google_play", "string", "GooglePlay"), Field("platform_ids/game_center", "string", "GameCenter")];

    /// <summary>Everything else that has an id and no format is a variable.</summary>
    public static bool Is(JsonObject written) => !written.ContainsKey("format") && !VariableCards.Is(written);

    public static IReadOnlyList<InspectorViewModel.Card> Of(string id, JsonObject written)
    {
        ComponentContent Content(string part, IReadOnlyList<FieldSchema> fields) =>
            new(id + part, "", Whole + part.Trim(), true, null, JsonSerializer.SerializeToElement(written, EngineJson.Default.JsonObject), fields);
        return
        [
            new InspectorViewModel.Card(Content("", Fields), id, "") { Title = Words.Get("Achievement.Named", Json.Text(written["name"])) },
            new InspectorViewModel.Card(Content(" .stores", Stores), id, "") { Title = Words.Get("Achievement.Stores"), IsOpen = written["platform_ids"] is JsonObject { Count: > 0 } },
        ];
    }
}
