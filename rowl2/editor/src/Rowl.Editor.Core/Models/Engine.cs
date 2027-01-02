// SPDX-License-Identifier: FSL-1.1-MIT
using System.Text.Json;
using System.Text.Json.Nodes;
using System.Text.Json.Serialization;

namespace Rowl.Editor.Core.Models;

/// <summary>The project with its chapters, scenes and characters. <see cref="Project"/> is null if its file is broken.</summary>
public sealed record ProjectOutline(
    ProjectInfo? Project, IReadOnlyList<ChapterEntry> Chapters, IReadOnlyList<SceneEntry> Scenes, IReadOnlyList<CharacterEntry> Characters,
    IReadOnlyList<StyleEntry> Styles, IReadOnlyList<VariableEntry> Variables)
{
    public IReadOnlyList<AchievementEntry> Achievements { get => field ?? []; init; }

    public IReadOnlyList<ItemEntry> Items { get => field ?? []; init; }

    public IReadOnlyList<ChatEntry> Chats { get => field ?? []; init; }

    public IReadOnlyList<PictureEntry> Pictures { get => field ?? []; init; }

    public IReadOnlyList<TrackEntry> Tracks { get => field ?? []; init; }

    public IReadOnlyList<EndingEntry> Endings { get => field ?? []; init; }

    /// <summary>Whether this is something that other parts of the project show by its name.</summary>
    public bool Names(string id) => Scenes.Any(one => one.Id == id) || Chapters.Any(one => one.Id == id) || Characters.Any(one => one.Id == id) || Styles.Any(one => one.Id == id)
        || Variables.Any(one => one.Id == id) || Items.Any(one => one.Id == id) || Chats.Any(one => one.Id == id);
}

public sealed record ProjectInfo(string Id, string Name, string? StartScene, IReadOnlyList<int> Resolution);

/// <param name="Selectable">Whether players can begin with it.</param>
public sealed record ChapterEntry(string Id, string Title, string Path, bool Selectable = false);

public sealed record SceneEntry(string Id, string Title, string Path, string Chapter);

/// <param name="Color">As the author wrote it, such as <c>#f6d98e</c>.</param>
public sealed record CharacterEntry(string Id, string Name, string Path, string? Color, IReadOnlyList<string> Expressions);

public sealed record StyleEntry(string Id, string Name, string Path);

/// <param name="Type">Such as <c>int</c> or <c>list&lt;string&gt;</c>.</param>
public sealed record VariableEntry(string Id, string Name, string Type) : INamedEntry;

public sealed record AchievementEntry(string Id, string Name, bool Secret) : INamedEntry;

/// <param name="Key">What it is called in conditions.</param>
public sealed record ItemEntry(string Id, string Name, string Key, string? Icon) : INamedEntry;

/// <summary>A conversation on the phone of the story.</summary>
public sealed record ChatEntry(string Id, string Name, string? Icon) : INamedEntry;

/// <summary>An entry of the gallery.</summary>
public sealed record PictureEntry(string Id, string Name, IReadOnlyList<string> Images) : INamedEntry;

/// <summary>An entry of the music room.</summary>
public sealed record TrackEntry(string Id, string Name, string Artist, string Track, string? Icon) : INamedEntry;

/// <summary>An end of the story that a player can reach.</summary>
public sealed record EndingEntry(string Id, string Name, string? Scene) : INamedEntry;

/// <summary>Something that an author calls by a name.</summary>
public interface INamedEntry
{
    string Id { get; }

    string Name { get; }
}

/// <summary>Every scene in short, with all ways out of it.</summary>
/// <param name="Canvas">What the editor knows about it: where the scenes are, groups and notes.</param>
public sealed record StoryFlow(string? Start, IReadOnlyList<ChapterEntry> Chapters, IReadOnlyList<FlowScene> Scenes, JsonObject? Canvas);

/// <param name="Begins">The first words of it.</param>
public sealed record FlowScene(
    string Id, string Title, string Chapter, string? Begins, int Lines, IReadOnlyList<FlowOption> Options, IReadOnlyList<FlowEdge> Next);

public sealed record FlowOption(string Id, string? Text, string? To, string? When);

public sealed record FlowEdge(string Id, string To, string? When);

public sealed record SceneContent(string Id, string Title, IReadOnlyList<SceneObject> Objects);

public sealed record SceneObject(
    string Id, string Name, bool Active, string? Parent, IReadOnlyList<ObjectComponent> Components, bool Locked = false, double? Layer = null);

public sealed record ObjectComponent(string Id, string Type, bool Enabled);

/// <param name="Asset">What it is called in the project, such as <c>asset:images/garden.png</c>.</param>
/// <param name="Kind">Such as <c>image</c>; null if nobody knows it.</param>
/// <param name="Uses">At how many places it is used.</param>
public sealed record AssetEntry(string Asset, string? Kind, long Size, int Uses)
{
    public string Name => Asset[(Asset.LastIndexOfAny(['/', ':']) + 1)..];

    /// <summary>Where the file is in the folder of a project.</summary>
    public static string FileOf(string folder, string asset) =>
        Path.Combine(folder, "assets", asset["asset:".Length..].Replace('/', Path.DirectorySeparatorChar));

    public static bool IsFilm(string asset) => asset.EndsWith(".webm", StringComparison.OrdinalIgnoreCase);

    /// <summary>Whether something of this kind can be where a type such as <c>asset:image</c> is wanted. A video is a picture that moves.</summary>
    public static bool Fits(string? kind, string type) => type == $"asset:{kind}" || (type == "asset:image" && kind == "video");

    /// <summary>Where it is among the others.</summary>
    public string Folder => Asset.LastIndexOf('/') is > 0 and var end ? Asset["asset:".Length..end] : "";
}

/// <summary>What is to be seen of a scene.</summary>
/// <param name="Line">The id of a line or of the component with the options; without one it is the beginning.</param>
/// <param name="Set">Values that are other ones only in this picture, such as while something is dragged.</param>
public sealed record PictureView(string Scene, string? Line, IReadOnlyList<PictureTrial> Set)
{
    /// <summary>The beginning of a scene.</summary>
    public static PictureView Of(string scene) => new(scene, null, []);

    /// <summary>So many seconds after the scene began, with everything that moves; without it everything is at rest.</summary>
    public double? At { get; init; }

    /// <summary>For that: the scene whose place it takes. Without one that was an empty picture.</summary>
    public string? Before { get; init; }

    /// <summary>In this language; without it as the author wrote it.</summary>
    public string? Language { get; init; }
}

public sealed record PictureTrial(string Id, string Path, JsonNode? Value);

/// <param name="Problems">What could not be shown.</param>
/// <param name="Objects">From back to front.</param>
public sealed record PictureAbout(IReadOnlyList<string> Problems, IReadOnlyList<PlacedObject> Objects)
{
    /// <summary>Of a screen: where its parts are, the front one last.</summary>
    public IReadOnlyList<PlacedPart> Parts { get; init; } = [];

    /// <summary>Of a screen: what it can use, as it is in this picture.</summary>
    public JsonObject Values { get; init; } = [];
}

/// <summary>Where an object is in a picture, in the pixels of the game.</summary>
/// <param name="Area">Its box as it is written, before it is scaled and turned: left, top, width and height.</param>
/// <param name="Shown">From there to the picture: the six numbers of a transform.</param>
/// <param name="Camera">From a place in the scene to the picture, for something as near as this.</param>
/// <param name="Visible">Whether something of it can be seen.</param>
/// <param name="Sized">Whether its size is written; otherwise it follows from something else.</param>
public sealed record PlacedObject(
    string Id, IReadOnlyList<double> Area, IReadOnlyList<double> Shown, IReadOnlyList<double> Camera, bool Visible, bool Sized);

/// <summary>A screen of the player.</summary>
/// <param name="Ready">Whether one of this name comes with the engine.</param>
/// <param name="Id">Of the file in the project; without one the engine's own is seen.</param>
/// <param name="Gone">The author does not want it in the game.</param>
public sealed record ScreenEntry(string Name, bool Ready, string? Id, string? Path, bool Gone);

/// <summary>What can be written into a part of a screen.</summary>
public sealed record ScreenParts(IReadOnlyList<ScreenGroup> Groups, IReadOnlyList<ScreenAction> Actions);

/// <summary>The languages of the game, that of the author first.</summary>
/// <param name="Known">Languages that many people read.</param>
public sealed record GameLanguages(IReadOnlyList<GameLanguage> Languages, IReadOnlyList<KnownLanguage> Known);

/// <param name="Language">Such as <c>pt-BR</c>.</param>
/// <param name="Name">What it calls itself.</param>
/// <param name="IsShown">Whether players can choose it.</param>
/// <param name="Old">What the author has written anew since it was translated.</param>
public sealed record GameLanguage(string Language, string Name, bool IsFirst, bool IsShown, int Done, int Old, int Missing)
{
    /// <summary>How much of it is done, from 0 to 100; all of it only when nothing is left.</summary>
    public int Percent => Done + Old + Missing is > 0 and var all ? (int)(100L * Done / all) : 100;
}

public sealed record KnownLanguage(string Language, string Name);

/// <summary>Something that a player reads, and what it is in another language.</summary>
/// <param name="Id">An id, or <c>word:</c> and the name of a word in the screens; null until somebody translates it.</param>
/// <param name="Kind">Such as <c>line</c> or <c>option</c>.</param>
/// <param name="About">What it belongs to; <paramref name="At"/> leads from there to the text.</param>
/// <param name="Place">The title of the scene, or the name of the screen or the word.</param>
/// <param name="IsKnown">Whoever says it is a character, whose name is translated once.</param>
/// <param name="Source">What the author had written when it was translated.</param>
/// <param name="Usual">What the engine has for a word anyway.</param>
/// <param name="State"><c>done</c>, <c>old</c> or <c>missing</c>.</param>
public sealed record TranslationRow(
    string? Id, string Kind, string About, string At, string? Scene, string Place, string Own, string OwnSpeaker, string OwnAlt, bool IsKnown,
    string Text, string Speaker, string AltText, string? Source, string? Usual, string State, TranslationFault? Wrong)
{
    /// <summary>What it is called for as long as nobody moves it.</summary>
    public string Key => Id ?? About + At;
}

/// <param name="Why"><c>format</c>, <c>missing</c> or <c>unknown</c>.</param>
public sealed record TranslationFault(string Why, string What);

/// <summary>A script of the game: a file, or what is written in a component of a scene.</summary>
/// <param name="Name">That of the file or of the object.</param>
/// <param name="Place">The title of the scene; empty for a file.</param>
/// <param name="IsEverywhere">It runs in every scene.</param>
public sealed record ScriptEntry(string? Asset, string? Id, string Name, string? Scene, string Place, bool IsEverywhere, int Uses)
{
    public string About => Asset ?? Id ?? "";
}

/// <param name="Line">Counted from one.</param>
/// <param name="What">What the engine does not know, or does not understand.</param>
public sealed record ScriptMistake(int Line, string Code, string Message, string What, string Severity)
{
    /// <summary>The script does not run at all like this.</summary>
    public bool IsBroken => Code == "editor.script_syntax";

    /// <summary>For people who write scripts.</summary>
    public string InWords => Words.Has($"Code.Wrong.{Code}") ? Words.Get($"Code.Wrong.{Code}", What) : Message;
}

public sealed record ScriptText(string Text);

/// <summary>A script or a condition as blocks.</summary>
/// <param name="Blocks">The blocks of a script; null if there is a mistake.</param>
/// <param name="Value">The condition; null for none.</param>
/// <param name="Lines">Where each block and each further case is, counted from one.</param>
/// <param name="Ops">What <c>rowl.set_variables</c> would do instead of the script, if it can.</param>
/// <param name="IsData">The story can ask this without a script.</param>
public sealed record BlockAnswer(JsonArray? Blocks, JsonNode? Value, IReadOnlyList<int>? Lines, JsonNode? Ops, BlockMistake? Mistake, bool IsData = false);

/// <summary>Why a text cannot be read as blocks.</summary>
public sealed record BlockMistake(int Line, string Message)
{
    /// <summary>For people who write scripts.</summary>
    public string InWords => Words.Get("Code.Wrong.editor.script_syntax", Message);
}

/// <summary>The text of blocks.</summary>
public sealed record BlockWritten(string Text, IReadOnlyList<ScriptMistake>? Wrong, BlockMistake? Mistake, bool IsData = false);

/// <summary>What can be written into a style.</summary>
public sealed record StyleParts(IReadOnlyList<ScreenGroup> Groups);

/// <param name="In">Where its values are, such as <c>look/hover</c>.</param>
/// <param name="Only">The kinds of parts that have them; without it all.</param>
public sealed record ScreenGroup(string Name, string In, IReadOnlyList<FieldSchema> Fields, IReadOnlyList<string>? Only);

/// <summary>Something that a button can do, with what it needs.</summary>
public sealed record ScreenAction(string Name, IReadOnlyList<FieldSchema> Fields);

/// <summary>Where a part of a screen is, in the pixels of the game.</summary>
/// <param name="Rows">Which entry of each list it is in.</param>
/// <param name="Area">Left, top, width and height.</param>
/// <param name="Seen">The same without what is scrolled out of sight.</param>
public sealed record PlacedPart(string Part, IReadOnlyList<int> Rows, IReadOnlyList<double> Area, IReadOnlyList<double> Seen);

/// <summary>A component with its data; without <see cref="Fields"/> when nobody knows its type.</summary>
public sealed record ComponentContent(
    string Id, string Object, string Type, bool Enabled, string? Label, JsonElement Data,
    IReadOnlyList<FieldSchema>? Fields);

public sealed record FieldSchema(
    string Name, string Type, string? Label, JsonElement? Default, IReadOnlyList<string>? Values,
    IReadOnlyList<FieldSchema>? Fields, FieldHints? Inspector = null);

/// <summary>What the description of a field tells the inspector.</summary>
/// <param name="Source">Where the texts are that it can have.</param>
/// <param name="Optional">It need not be written at all.</param>
public sealed record FieldHints(double? Min = null, double? Max = null, string? Source = null, bool Multiline = false, bool Optional = false);

/// <summary>A kind of component that an object can have.</summary>
public sealed record ComponentKind(string Type, string Label, string? Icon, string? Category, IReadOnlyList<string> Requires, IReadOnlyList<FieldSchema> Fields);

/// <summary>
/// Something that is not right, and where: <see cref="About"/> is what has an id there, or <c>file:</c> and
/// the path of the file, and <see cref="At"/> leads from there to the value.
/// </summary>
/// <param name="Line">In a script or a file that cannot be read, counted from one.</param>
/// <param name="What">The name that is wrong, or that of what is wrong.</param>
/// <param name="Language">Of a translation, with the <paramref name="Count"/> of what is left to do.</param>
public sealed record Issue(
    string File, string About, string At, string? Scene, string Code, string Message, string Severity,
    int? Line = null, string? What = null, string? Language = null, int? Count = null)
{
    /// <summary>The game does something else than the author wants; the others are only worth a look.</summary>
    public bool IsMistake => Severity != "warn";

    /// <summary>For authors.</summary>
    public string InWords => Language is not null && Count is null ? $"{Said} ({Language})" : Said;

    private string Said
    {
        get
        {
            var key = $"Issues.Code.{Code}";
            var named = What is null ? key : $"{key}.named";
            return Words.Has(named) ? Words.Get(named, What ?? "", Count ?? 0)
                : Words.Has(key) ? Words.Get(key, What ?? "", Count ?? 0)
                : Words.Has($"Code.Wrong.{Code}") ? Words.Get($"Code.Wrong.{Code}", What ?? "") : Message;
        }
    }
}

/// <summary>Something that happened to the project; it can become again what it was right after it.</summary>
/// <param name="First">Several letters are one moment; this is the first of them.</param>
/// <param name="At">Milliseconds since 1970.</param>
/// <param name="Kind"><c>change</c>, <c>outside</c>, <c>undo</c>, <c>redo</c>, <c>point</c> or <c>thinned</c>.</param>
/// <param name="Command">What was done, and <paramref name="Name"/> what it was done with.</param>
public sealed record PastMoment(ulong Moment, ulong First, long At, string Kind, string Command, string Name, string About, IReadOnlyList<string> Files);

/// <summary>A file that is not as it was at a moment.</summary>
/// <param name="ThenFile">Where it was then; null if it was not there.</param>
/// <param name="State"><c>changed</c>, <c>moved</c>, <c>new</c> since then, or <c>gone</c>.</param>
/// <param name="Count">There can be more than are in <paramref name="Changes"/>.</param>
public sealed record PastFile(string File, string? ThenFile, string Kind, string? Id, string Name, string State, IReadOnlyList<PastChange> Changes, int Count);

/// <summary>A value in a file that is not as it was.</summary>
/// <param name="Object">The name of the object that it is in, if it is in one.</param>
/// <param name="Type">The type of the component that it is in.</param>
/// <param name="State"><c>changed</c>, <c>new</c>, <c>gone</c>, or <c>order</c> if only that is different.</param>
public sealed record PastChange(string Object, string Type, string At, string State, JsonElement? Then, JsonElement? Now);

/// <param name="Trial">The moment at which somebody began to try something, if that is not over.</param>
public sealed record PastSteps(int Undo, int Redo, ulong? Trial);

/// <summary>How a game stands that is played in the editor.</summary>
/// <param name="Error">Why it could not begin or go on.</param>
/// <param name="Paused">Everything stands still, whoever wanted that.</param>
/// <param name="Stopped">What it was stopped by: a scene, a line, or a component that asks.</param>
/// <param name="Fullscreen">The player wants all the room there is.</param>
/// <param name="Screen">The screen that is open, such as the title.</param>
/// <param name="Component">What says the line, or asks.</param>
/// <param name="Index">The place of the line among the others.</param>
/// <param name="Over">The story has come to its end.</param>
/// <param name="Stale">Why it does not show the last changes.</param>
/// <param name="Silent">Nothing can be heard, because the device has no speakers now.</param>
/// <param name="Lasting">The story has variables that all saves share.</param>
public sealed record GameState(
    bool Running, string? Error = null, bool Paused = false, string? Stopped = null, double Speed = 1, bool Fullscreen = false,
    string? Screen = null, string? Scene = null, string? Component = null, string? Line = null, int? Index = null, bool Over = false,
    string? Stale = null, bool Silent = false, bool Lasting = false)
{
    public static readonly GameState None = new(false);

    /// <summary>What can be chosen now. A game that does not run has none of these lists.</summary>
    public IReadOnlyList<GameOption> Options { get => field ?? []; init; }

    public IReadOnlyList<GameVariable> Variables { get => field ?? []; init; }

    /// <summary>What the player had to do without.</summary>
    public IReadOnlyList<string> Problems { get => field ?? []; init; }

    /// <summary>The scenes in which something flashed so often that it can harm players.</summary>
    public IReadOnlyList<GameFlash> Flashes { get => field ?? []; init; }

    /// <summary>It stands still, by the author or at a mark.</summary>
    public bool IsStill => Running && (Paused || Stopped is not null);
}

/// <param name="Kind"><c>light</c>, or <c>red</c> if a full red flashed.</param>
public sealed record GameFlash(string Scene, string Kind);

/// <param name="Open">It can be chosen.</param>
/// <param name="Hidden">Players do not see it.</param>
public sealed record GameOption(string Id, bool Open, bool Hidden);

public sealed record GameVariable(string Name, JsonNode? Value);

[JsonSourceGenerationOptions(PropertyNamingPolicy = JsonKnownNamingPolicy.SnakeCaseLower)]
[JsonSerializable(typeof(ProjectOutline))]
[JsonSerializable(typeof(SceneContent))]
[JsonSerializable(typeof(StoryFlow))]
[JsonSerializable(typeof(ComponentContent))]
[JsonSerializable(typeof(IReadOnlyList<Issue>))]
[JsonSerializable(typeof(SearchAnswer))]
[JsonSerializable(typeof(JsonObject))]
[JsonSerializable(typeof(IReadOnlyList<Place>))]
[JsonSerializable(typeof(IReadOnlyList<ComponentKind>))]
[JsonSerializable(typeof(PictureView))]
[JsonSerializable(typeof(IReadOnlyList<AssetEntry>))]
[JsonSerializable(typeof(PictureAbout))]
[JsonSerializable(typeof(IReadOnlyList<string>))]
[JsonSerializable(typeof(IReadOnlyList<ScreenEntry>))]
[JsonSerializable(typeof(ScreenParts))]
[JsonSerializable(typeof(StyleParts))]
[JsonSerializable(typeof(GameLanguages))]
[JsonSerializable(typeof(IReadOnlyList<ScriptEntry>))]
[JsonSerializable(typeof(IReadOnlyList<ScriptMistake>))]
[JsonSerializable(typeof(ScriptText))]
[JsonSerializable(typeof(BlockAnswer))]
[JsonSerializable(typeof(BlockWritten))]
[JsonSerializable(typeof(IReadOnlyList<PastMoment>))]
[JsonSerializable(typeof(IReadOnlyList<PastFile>))]
[JsonSerializable(typeof(PastSteps))]
[JsonSerializable(typeof(GameState))]
[JsonSerializable(typeof(Dictionary<string, string>))]
[JsonSerializable(typeof(Dictionary<string, IReadOnlyList<string>>))]
[JsonSerializable(typeof(IReadOnlyList<TranslationRow>))]
public sealed partial class EngineJson : JsonSerializerContext;
