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

    public IReadOnlyList<AssetEntry> Assets { get; private init; } = [];

    public IReadOnlyList<ScriptEntry> Scripts { get; private init; } = [];

    /// <summary>What is translated into languages that the story is not written in, and how many of those there are.</summary>
    public (int Languages, int Texts) Translated { get; private init; }

    /// <summary>Screens that the game has of its own, as they are written.</summary>
    public IReadOnlyDictionary<string, string> Screens { get; private init; } = new Dictionary<string, string>();

    /// <summary>The characters as they are written.</summary>
    public string Cast { get; private init; } = "";

    /// <summary>The file of the project itself, with its volumes and its first scene.</summary>
    public string Project { get; private init; } = "";

    /// <summary>The scene that the game begins with.</summary>
    public string? Start => Outline?.Project?.StartScene ?? (Outline?.Scenes is [var first, ..] ? first.Id : null);

    public int Named { get; private init; }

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
        var cast = "";
        foreach (var one in outline.Characters)
        {
            cast += await As(one.Id);
        }
        var screens = new Dictionary<string, string>();
        foreach (var screen in (await project.ScreensAsync()).Where(one => one.Id is not null))
        {
            screens[screen.Name] = await As(screen.Id!);
        }
        var languages = (await project.LanguagesAsync()).Languages.Where(one => !one.IsFirst).ToList();
        return new StorySight
        {
            Outline = outline,
            Flow = await project.FlowAsync(),
            Scenes = scenes,
            Parts = [.. scenes.SelectMany(scene => new SceneScript(scene).Parts())],
            Assets = await project.AssetsAsync(),
            Scripts = await project.ScriptsAsync(),
            Translated = (languages.Count, languages.Sum(one => one.Done)),
            Screens = screens,
            Cast = cast,
            Project = outline.Project is { } own ? await As(own.Id) : "",
            Named = (await project.HistoryAsync(1000, named: true)).Count,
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

    public int Count(string type) => Of(type).Count();

    /// <summary>The same for all of a kind, to see whether one of them is different.</summary>
    public string As(string type) => string.Concat(Of(type).Select(one => one.ToJsonString()));

    public bool Has(LessonNeeds needs) =>
        (!needs.HasFlag(LessonNeeds.Character) || Outline?.Characters.Count > 0)
        && (!needs.HasFlag(LessonNeeds.Scenes) || Scenes.Count > 1)
        && (!needs.HasFlag(LessonNeeds.Choice) || Options.Any())
        && (!needs.HasFlag(LessonNeeds.Images) || Assets.Any(one => one.Kind == "image"))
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
    StorySight Story, Desk Desk, EditorSettings Settings, GameState Game, bool Plays, bool IsMarked, bool Hears, int Made, string? Front, string? Scene, string? Object);
