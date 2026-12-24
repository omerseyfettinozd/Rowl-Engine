// SPDX-License-Identifier: FSL-1.1-MIT
using System.Text.Json;
using System.Text.Json.Nodes;
using System.Text.Json.Serialization;

namespace Rowl.Editor.Core.Models;

/// <summary>The project with its chapters, scenes and characters. <see cref="Project"/> is null if its file is broken.</summary>
public sealed record ProjectOutline(
    ProjectInfo? Project, IReadOnlyList<ChapterEntry> Chapters, IReadOnlyList<SceneEntry> Scenes, IReadOnlyList<CharacterEntry> Characters,
    IReadOnlyList<StyleEntry> Styles, IReadOnlyList<VariableEntry> Variables);

public sealed record ProjectInfo(string Id, string Name, string? StartScene, IReadOnlyList<int> Resolution);

public sealed record ChapterEntry(string Id, string Title, string Path);

public sealed record SceneEntry(string Id, string Title, string Path, string Chapter);

/// <param name="Color">As the author wrote it, such as <c>#f6d98e</c>.</param>
public sealed record CharacterEntry(string Id, string Name, string Path, string? Color, IReadOnlyList<string> Expressions);

public sealed record StyleEntry(string Id, string Name, string Path);

/// <param name="Type">Such as <c>int</c> or <c>list&lt;string&gt;</c>.</param>
public sealed record VariableEntry(string Id, string Name, string Type);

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
public sealed record Issue(
    string File, string About, string At, string? Scene, string Code, string Message, string Severity);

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
public sealed partial class EngineJson : JsonSerializerContext;
