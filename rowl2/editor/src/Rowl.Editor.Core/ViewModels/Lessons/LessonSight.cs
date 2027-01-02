// SPDX-License-Identifier: FSL-1.1-MIT
using System.Text.Json.Nodes;
using Rowl.Editor.Core.Models;
using Rowl.Editor.Core.Panels;
using Rowl.Editor.Core.Script;
using Rowl.Editor.Core.Services;

namespace Rowl.Editor.Core.ViewModels.Lessons;

/// <summary>All that a lesson can ask about the project.</summary>
public sealed class StorySight
{
    private const string Text = "text";

    public static StorySight Nothing { get; } = new();

    public ProjectOutline? Outline { get; private init; }

    public StoryFlow? Flow { get; private init; }

    public IReadOnlyList<JsonObject> Scenes { get; private init; } = [];

    public IReadOnlyList<ScriptPart> Parts { get; private init; } = [];

    /// <summary>The same, scene by scene.</summary>
    public IReadOnlyDictionary<string, IReadOnlyList<ScriptPart>> PartsOf { get; private init; } = new Dictionary<string, IReadOnlyList<ScriptPart>>();

    /// <summary>The endings as they are written.</summary>
    public IReadOnlyList<JsonObject> Endings { get; private init; } = [];

    public IReadOnlyList<JsonObject> Achievements { get; private init; } = [];

    /// <summary>What is in the gallery, and in the music room.</summary>
    public IReadOnlyList<JsonObject> Pictures { get; private init; } = [];

    public IReadOnlyList<JsonObject> Tracks { get; private init; } = [];

    public IReadOnlyList<JsonObject> Chapters { get; private init; } = [];

    public IReadOnlyList<AssetEntry> Assets { get; private init; } = [];

    public IReadOnlyList<ScriptEntry> Scripts { get; private init; } = [];

    /// <summary>The same with what is written in them, those of single scenes too.</summary>
    public IReadOnlyList<(ScriptEntry Script, string Text)> Codes { get; private init; } = [];

    /// <summary>What the story remembers, with the type and the scope of each.</summary>
    public IReadOnlyList<JsonObject> Variables { get; private init; } = [];

    /// <summary>What is translated into languages that the story is not written in, and how many of those there are.</summary>
    public (int Languages, int Texts) Translated { get; private init; }

    /// <summary>The languages that the story is translated into.</summary>
    public IReadOnlyList<GameLanguage> Languages { get; private init; } = [];

    /// <summary>How many translations would not be read or shown as they should.</summary>
    public int WrongTexts { get; private init; }

    /// <summary>Screens that the game has of its own, as they are written.</summary>
    public IReadOnlyDictionary<string, string> Screens { get; private init; } = new Dictionary<string, string>();

    /// <summary>All parts of those screens, each of them with what is in it after it.</summary>
    public IEnumerable<JsonObject> PartsOfScreens => Screens.Values.SelectMany(one => Inside((JsonNode.Parse(one) as JsonObject)?["root"] as JsonObject));

    public static IEnumerable<JsonObject> Inside(JsonObject? part) =>
        part is null ? [] : [part, .. (part["children"] as JsonArray ?? []).OfType<JsonObject>().SelectMany(Inside)];

    /// <summary>The conversations as they are written.</summary>
    public IReadOnlyList<JsonObject> Chats { get; private init; } = [];

    /// <summary>The characters, each of them as it is written.</summary>
    public IReadOnlyList<JsonObject> People { get; private init; } = [];

    /// <summary>All of that as one text.</summary>
    public string Cast { get; private init; } = "";

    /// <summary>The file of the project itself, with its volumes and its first scene.</summary>
    public string Project { get; private init; } = "";

    /// <summary>The scene that the game begins with.</summary>
    public string? Start => Outline?.Project?.StartScene ?? (Outline?.Scenes is [var first, ..] ? first.Id : null);

    /// <summary>The looks of the boxes that the author made.</summary>
    public IReadOnlyList<JsonObject> Styles { get; private init; } = [];

    public int Named { get; private init; }

    /// <summary>What a mod says about itself; null for a game.</summary>
    public JsonObject? Mod { get; private init; }

    /// <summary>What happened last.</summary>
    public PastMoment? Last { get; private init; }

    public PastSteps? Steps { get; private init; }

    public static async Task<StorySight> OfAsync(IProject project)
    {
        ArgumentNullException.ThrowIfNull(project);
        var outline = await project.OutlineAsync();
        var scenes = new List<JsonObject>();
        foreach (var scene in outline.Scenes)
        {
            if (await project.WrittenAsync(scene.Id) is JsonObject written)
            {
                scenes.Add(written);
            }
        }
        async Task<string> As(string id) => (await project.WrittenAsync(id))?.ToJsonString() ?? "";
        async Task<IReadOnlyList<JsonObject>> All(IEnumerable<string> ids)
        {
            var all = new List<JsonObject>();
            foreach (var id in ids)
            {
                if (await project.WrittenAsync(id) is JsonObject written)
                {
                    all.Add(written);
                }
            }
            return all;
        }
        var people = await All(outline.Characters.Select(one => one.Id));
        var screens = new Dictionary<string, string>();
        foreach (var screen in (await project.ScreensAsync()).Where(one => one.Id is not null))
        {
            screens[screen.Name] = await As(screen.Id!);
        }
        var parts = scenes.ToDictionary(scene => (string)scene["id"]!, scene => (IReadOnlyList<ScriptPart>)[.. new SceneScript(scene).Parts()]);
        var codes = new List<(ScriptEntry, string)>();
        foreach (var script in await project.ScriptsAsync())
        {
            codes.Add((script, await project.ScriptTextAsync(script.About)));
        }
        var languages = (await project.LanguagesAsync()).Languages.Where(one => !one.IsFirst).ToList();
        var wrong = 0;
        foreach (var language in languages)
        {
            wrong += (await project.TranslationsAsync(language.Language)).Count(one => one.Wrong is not null);
        }
        return new StorySight
        {
            Outline = outline,
            Flow = await project.FlowAsync(),
            Scenes = scenes,
            Parts = [.. scenes.SelectMany(scene => parts[(string)scene["id"]!])],
            PartsOf = parts,
            Endings = await All(outline.Endings.Select(one => one.Id)),
            Chats = await All(outline.Chats.Select(one => one.Id)),
            Styles = await All(outline.Styles.Select(one => one.Id)),
            Achievements = await All(outline.Achievements.Select(one => one.Id)),
            Pictures = await All(outline.Pictures.Select(one => one.Id)),
            Tracks = await All(outline.Tracks.Select(one => one.Id)),
            Chapters = await All(outline.Chapters.Select(one => one.Id)),
            Assets = await project.AssetsAsync(),
            Scripts = [.. codes.Select(one => one.Item1)],
            Codes = codes,
            Variables = await All(outline.Variables.Select(one => one.Id)),
            Translated = (languages.Count, languages.Sum(one => one.Done)),
            Languages = languages,
            WrongTexts = wrong,
            Screens = screens,
            Cast = string.Concat(people.Select(one => one.ToJsonString())),
            People = people,
            Project = outline.Project is { } own ? await As(own.Id) : "",
            Named = (await project.HistoryAsync(1000, named: true)).Count,
            Mod = ModFile.Read(project.Folder),
            Last = (await project.HistoryAsync(1)) is [var last, ..] ? last : null,
            Steps = await project.StepsAsync(),
        };
    }

    /// <summary>Lines that say something, those of characters or the others.</summary>
    public int Lines(bool? spoken = null) =>
        Parts.Count(part => part.Kind == PartKind.Line && part.Text.Trim().Length > 0 && (spoken is null || part.Who.IsNobody != spoken));

    /// <summary>All that is said, to see whether something is said differently.</summary>
    public string Said => string.Join('\n', Parts.Where(part => part.Kind == PartKind.Line).Select(part => part.Text));

    public IEnumerable<ScriptPart> Options => Parts.Where(part => part.Kind == PartKind.Option);

    /// <summary>Ways from one scene to another.</summary>
    public int Ways => Parts.Count(part => part.Kind is PartKind.Option or PartKind.Exit && part.To is not null);

    public int Conditions => Parts.Count(part => !string.IsNullOrWhiteSpace(part.When));

    public int Objects => Scenes.Sum(scene => (scene["objects"] as JsonArray)?.Count ?? 0);

    /// <summary>What components of a kind have in them.</summary>
    public IEnumerable<JsonObject> Of(string type) =>
        from scene in Scenes
        from one in scene["objects"] as JsonArray ?? []
        from part in one?["components"] as JsonArray ?? []
        where (string?)part?["type"] == type
        select part["data"] as JsonObject ?? [];

    /// <summary>The same in one scene only.</summary>
    public IEnumerable<JsonObject> In(string? scene, string type) =>
        from one in Scenes.FirstOrDefault(one => (string?)one["id"] == scene)?["objects"] as JsonArray ?? []
        from part in one?["components"] as JsonArray ?? []
        where (string?)part?["type"] == type
        select part["data"] as JsonObject ?? [];

    /// <summary>The object that has a component of a kind, and its scene; the last one, which is the newest.</summary>
    public LessonFocus? Where(string type) =>
        (from scene in Scenes
         from one in scene["objects"] as JsonArray ?? []
         where (one?["components"] as JsonArray ?? []).Any(part => (string?)part?["type"] == type)
         select new LessonFocus((string?)scene["id"], Object: (string?)one?["id"])).LastOrDefault();

    /// <summary>The last line of this kind, and its scene.</summary>
    public LessonFocus? Where(Func<ScriptPart, bool> what) =>
        (from scene in PartsOf from part in scene.Value where what(part) select new LessonFocus(scene.Key, Line: part.Key)).LastOrDefault();

    /// <summary>The choice that the game begins with.</summary>
    public IReadOnlyList<ScriptPart> FirstOptions =>
        Start is { } start && PartsOf.TryGetValue(start, out var parts) ? [.. parts.Where(part => part.Kind == PartKind.Option && part.Text.Trim().Length > 0)] : [];

    /// <summary>The options of choices as they are written.</summary>
    public IEnumerable<JsonObject> Choices => Of("rowl.choice").SelectMany(one => one["options"] as JsonArray ?? []).OfType<JsonObject>();

    /// <summary>The ids of options with a condition.</summary>
    public IEnumerable<string> Guarded => Choices.Where(one => !string.IsNullOrWhiteSpace((string?)one["when"])).Select(one => (string?)one["id"] ?? "");

    /// <summary>The places in scenes that can be chosen, with the scene and the object of each.</summary>
    public IReadOnlyList<(LessonFocus Where, JsonObject Data)> Spots => field ??=
        [.. from scene in Scenes
            from one in scene["objects"] as JsonArray ?? []
            from part in one?["components"] as JsonArray ?? []
            where (string?)part?["type"] == "rowl.hotspot"
            select (new LessonFocus((string?)scene["id"], Object: (string?)one?["id"]), part["data"] as JsonObject ?? [])];

    public int Count(string type) => Of(type).Count();

    /// <summary>The same for all of a kind, to see whether one of them is different.</summary>
    public string As(string type) => string.Concat(Of(type).Select(one => one.ToJsonString()));

    public bool Has(LessonNeeds needs) =>
        (!needs.HasFlag(LessonNeeds.Character) || Outline?.Characters.Count > 0)
        && (!needs.HasFlag(LessonNeeds.Scenes) || Scenes.Count > 1)
        && (!needs.HasFlag(LessonNeeds.Choice) || Options.Any())
        && (!needs.HasFlag(LessonNeeds.Images) || Assets.Any(one => one.Kind == "image"))
        && (!needs.HasFlag(LessonNeeds.Variable) || (Outline?.Variables.Any(one => one.Type == "bool") == true && Count("rowl.set_variables") > 0))
        && (!needs.HasFlag(LessonNeeds.Sounds) || Assets.Any(one => one.Kind == "audio"));

    /// <summary>How often something is written in the texts, such as <c>&lt;b&gt;</c>.</summary>
    public int Marked(string tag) => Parts.Sum(part => part.Text.Split(tag).Length - 1);
}

/// <summary>All that a lesson can ask about.</summary>
/// <param name="Front">What covers the panels: <c>palette</c>, <c>settings</c>, or null.</param>
/// <param name="Hears">Whether a sound is played in the editor.</param>
/// <param name="Scene">The scene that is open.</param>
/// <param name="Object">What is selected in the scene.</param>
/// <param name="Made">How many finished games there are since the project was opened.</param>
public sealed record LessonSight(
    StorySight Story, Desk Desk, EditorSettings Settings, GameState Game, bool Plays, bool IsMarked, bool Hears, int Made, string? Front, string? Scene, string? Object)
{
    /// <summary>The line that somebody is at.</summary>
    public string? Line { get; init; }

    /// <summary>A file of its own that is selected, such as a character.</summary>
    public string? File { get; init; }

    /// <summary>What of that file is selected, such as a button of a screen.</summary>
    public string? Part { get; init; }

    /// <summary>What is not right in the project; null until somebody has looked.</summary>
    public IReadOnlyList<Issue>? Issues { get; init; }

    /// <summary>The scenes that the game came through since it was started.</summary>
    public IReadOnlyList<string> Seen { get; init; } = [];

    /// <summary>How wide the picture of the game is for its height.</summary>
    public double Shape { get; init; }

    /// <summary>How often the player chose something since then.</summary>
    public int Chosen { get; init; }

    /// <summary>The language of the game that is played; null for that of the author.</summary>
    public string? Speaks { get; init; }

    /// <summary>What the finished games were made for, such as <c>android</c>, the newest first.</summary>
    public IReadOnlyList<string> Exported { get; init; } = [];

    /// <summary>The project has a common place.</summary>
    public bool IsShared { get; init; }

    /// <summary>Something went there, and nothing is left to send.</summary>
    public bool IsSent { get; init; }

    /// <summary>How much both have changed and nobody has decided yet.</summary>
    public int Clashes { get; init; }

    /// <summary>What was decided: <c>mine</c>, <c>theirs</c>, or what somebody wrote, below <c>value</c>.</summary>
    public IReadOnlyList<JsonNode> Decided { get; init; } = [];

    /// <summary>Only files that nothing uses are shown.</summary>
    public bool ShowsUnused { get; init; }

    public bool HasIssue(params string[] codes) => Issues?.Any(one => codes.Contains(one.Code)) != false;

    /// <summary>An option with a condition, as the player has it now: one that is open or one that is not.</summary>
    public bool Offers(bool open) => Game.Options.Any(one => one.Open == open && Story.Guarded.Contains(one.Id));
}
