// SPDX-License-Identifier: FSL-1.1-MIT
using System.Text.Json;
using System.Text.Json.Nodes;
using Rowl.Editor.Core.Cast;
using Rowl.Editor.Core.Models;
using Rowl.Editor.Core.Panels;
using Rowl.Editor.Core.Services;

namespace Rowl.Editor.Core.ViewModels;

/// <summary>What a player can come back to: pictures, music and ends of the story.</summary>
public abstract class ExtrasViewModel<T> : EntriesViewModel<T>
    where T : class, INamedEntry
{
    /// <summary>More than that nobody looks through in a list.</summary>
    private const int Most = 40;

    private readonly string words;
    private readonly string icon;

    /// <param name="words">The first part of the names of its texts.</param>
    private protected ExtrasViewModel(IEditorServices services, string file, string list, string panel, string words, string icon)
        : base(services, file, list, panel)
    {
        (this.words, this.icon) = (words, icon);
        On<ProjectChanged>(_ => Look());
        Look();
    }

    public override string NewName => Words.Get($"{words}.New");

    public override string Empty => Words.Get($"{words}.Empty");

    /// <summary>The files or the scenes that an entry has.</summary>
    protected abstract IEnumerable<string> PartsOf(T one);

    /// <summary>What makes one of a file or a scene, or an empty one.</summary>
    protected abstract JsonObject Command(string? of);

    /// <summary>Reads what the story has for it.</summary>
    protected abstract void Look();

    /// <summary>What of the story can become one: what it is, how a list shows it, and what the new one is called.</summary>
    protected abstract IEnumerable<(string Of, string Shown, string Name)> Found();

    public override IReadOnlyList<Offer> New()
    {
        var there = Entries.SelectMany(PartsOf).ToHashSet();
        var free = Found().Where(one => !there.Contains(one.Of)).Take(Most);
        var offers = new List<Offer> { new(icon, NewName, "", () => _ = AddAsync(Command(null), Words.Get($"{words}.Called"))) };
        if (free.Select(one => new Offer(icon, one.Shown, "", () => _ = AddAsync(Command(one.Of), one.Name))).ToList() is { Count: > 0 } found)
        {
            offers.Add(new Offer("Plus", Words.Get($"{words}.FromStory"), "", null, found));
        }
        return offers;
    }

    protected override Task DuplicateAsync(string id)
    {
        var command = Command(null);
        command["like"] = id;
        return AddAsync(command, Entries.FirstOrDefault(one => one.Id == id)?.Name ?? "");
    }

    private async Task AddAsync(JsonObject command, string name)
    {
        command["name"] = Free(name, " ");
        if (await RunAsync(command) is [var id, ..])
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

/// <summary>What a player can come back to that lies in files.</summary>
/// <param name="kind">What its files are, such as <c>image</c>.</param>
public abstract class FileExtrasViewModel<T>(IEditorServices services, string file, string list, string panel, string words, string icon, string kind)
    : ExtrasViewModel<T>(services, file, list, panel, words, icon)
    where T : class, INamedEntry
{
    private IReadOnlyList<AssetEntry> assets = [];

    protected override void Look() => Show(project => project.AssetsAsync(), answer => assets = answer ?? []);

    // Whole pictures and music are wanted first, and they are larger than parts and noises.
    protected override IEnumerable<(string Of, string Shown, string Name)> Found() =>
        assets.Where(one => one.Kind == kind && one.Uses > 0).OrderByDescending(one => one.Size).Select(one => (one.Asset, one.Name, Called(one.Name)));

    /// <summary>What a file is called without what only computers need.</summary>
    private static string Called(string file)
    {
        var name = Path.GetFileNameWithoutExtension(file).Replace('_', ' ').Replace('-', ' ').Trim();
        return name.Length == 0 ? file : char.ToUpper(name[0], System.Globalization.CultureInfo.CurrentCulture) + name[1..];
    }
}

/// <summary>The pictures that a player can look at again.</summary>
public sealed class GalleryViewModel(IEditorServices services)
    : FileExtrasViewModel<PictureEntry>(services, "extras/gallery.json", "pictures", BuiltInPanels.Gallery, "Gallery", "Image", "image")
{
    protected override IReadOnlyList<PictureEntry> Of(ProjectOutline outline) => outline.Pictures;

    protected override TreeRow RowOf(PictureEntry one) =>
        new(one.Id, one.Name, "Image", 0) { Detail = one.Images.Count > 1 ? $"× {one.Images.Count}" : "" };

    protected override IEnumerable<string> PartsOf(PictureEntry one) => one.Images;

    protected override JsonObject Command(string? of)
    {
        var command = new JsonObject { ["do"] = "add_picture" };
        if (of is not null)
        {
            command["images"] = new JsonArray(of);
        }
        return command;
    }
}

/// <summary>The music that a player can hear again.</summary>
public sealed class MusicRoomViewModel(IEditorServices services)
    : FileExtrasViewModel<TrackEntry>(services, "extras/music-room.json", "tracks", BuiltInPanels.MusicRoom, "MusicRoom", "Music", "audio")
{
    protected override IReadOnlyList<TrackEntry> Of(ProjectOutline outline) => outline.Tracks;

    protected override TreeRow RowOf(TrackEntry one) => new(one.Id, one.Name, "Music", 0) { Detail = one.Artist };

    protected override IEnumerable<string> PartsOf(TrackEntry one) => [one.Track];

    protected override JsonObject Command(string? of) => new() { ["do"] = "add_track", ["track"] = of };
}

/// <summary>The ends of the story that a player collects.</summary>
public sealed class EndingsViewModel(IEditorServices services)
    : ExtrasViewModel<EndingEntry>(services, "extras/endings.json", "endings", BuiltInPanels.Endings, "Endings", "Flag")
{
    private IReadOnlyList<FlowScene> scenes = [];

    protected override void Look() => Show(project => project.FlowAsync(), answer => scenes = answer?.Scenes ?? []);

    protected override IReadOnlyList<EndingEntry> Of(ProjectOutline outline) => outline.Endings;

    protected override TreeRow RowOf(EndingEntry one) => new(one.Id, one.Name, "Flag", 0);

    protected override IEnumerable<string> PartsOf(EndingEntry one) => one.Scene is { } scene ? [scene] : [];

    // The story is over where no way leads on.
    protected override IEnumerable<(string Of, string Shown, string Name)> Found() =>
        scenes.Where(one => one.Next.Count == 0 && one.Options.All(option => string.IsNullOrEmpty(option.To))).Select(one => (one.Id, one.Title, one.Title));

    protected override JsonObject Command(string? of) => new() { ["do"] = "add_ending", ["scene"] = of };
}

/// <summary>What the inspector shows of what a player can come back to, and of a chapter.</summary>
internal static class ExtraCards
{
    public const string Picture = "file.picture";
    public const string Track = "file.track";
    public const string Ending = "file.ending";
    public const string Chapter = "file.chapter";

    private static FieldSchema Field(string name, string type, string label, string? none = null) =>
        new(name, type, $"Extra.{label}", none is null ? null : JsonElement.Parse(none), null, null);

    private static readonly IReadOnlyList<FieldSchema> Opens =
    [
        Field("always", "bool", "Always", "false"),
        Field("when", "string", "When", "\"\""),
        Field("hidden", "bool", "Hidden", "false"),
        Field("hint", "text", "Hint", "\"\""),
    ];

    private static readonly IReadOnlyList<FieldSchema> Pictures =
    [
        Field("name", "string", "Name"),
        Field("images", "list<asset:image>", "Images", "[]"),
        Field("text", "text", "Text", "\"\""),
    ];

    private static readonly IReadOnlyList<FieldSchema> Tracks =
    [
        Field("name", "string", "Name"),
        Field("track", "asset:audio", "Track", "\"\""),
        Field("artist", "string", "Artist", "\"\""),
        Field("text", "text", "Text", "\"\""),
        Field("icon", "asset:image", "Icon"),
    ];

    private static readonly IReadOnlyList<FieldSchema> Endings =
    [
        Field("name", "string", "Name"),
        Field("scene", "ref:scene", "Scene"),
        Field("image", "asset:image", "Image"),
        Field("text", "text", "Text", "\"\""),
        Field("replay", "bool", "Replay", "true"),
    ];

    private static readonly IReadOnlyList<FieldSchema> Chapters =
    [
        Field("title", "string", "Name"),
        Field("start_scene", "ref:scene", "Start"),
        Field("selectable", "bool", "Selectable", "false"),
    ];

    /// <summary>What only matters for a chapter that a player can begin with.</summary>
    private static readonly IReadOnlyList<FieldSchema> Selectable =
    [
        Field("image", "asset:image", "Image"),
        Field("text", "text", "Text", "\"\""),
        new("values", "list<struct>", "Extra.Values", JsonElement.Parse("[]"), null, [Field("var", "ref:variable", "Var"), Field("value", "any", "Value")]),
    ];

    /// <summary>What it is; <c>null</c> for something else.</summary>
    public static string? KindOf(string id, ProjectOutline outline) =>
        outline.Pictures.Any(one => one.Id == id) ? Picture
        : outline.Tracks.Any(one => one.Id == id) ? Track
        : outline.Endings.Any(one => one.Id == id) ? Ending
        : outline.Chapters.Any(one => one.Id == id) ? Chapter : null;

    public static IReadOnlyList<InspectorViewModel.Card> Of(string id, JsonObject written, string kind)
    {
        ComponentContent Content(string part, IReadOnlyList<FieldSchema> fields) =>
            new(id + part, "", kind + part.Trim(), true, null, JsonSerializer.SerializeToElement(written, EngineJson.Default.JsonObject), fields);
        var (title, fields) = kind switch
        {
            Picture => ("Gallery.Named", Pictures),
            Track => ("MusicRoom.Named", Tracks),
            Ending => ("Endings.Named", Endings),
            _ => ("Scenes.ChapterNamed", written["selectable"]?.GetValueKind() == JsonValueKind.True ? [.. Chapters, .. Selectable] : Chapters),
        };
        var cards = new List<InspectorViewModel.Card>
        {
            new(Content("", fields), id, "") { Title = Words.Get(title, Json.Text(written[kind == Chapter ? "title" : "name"])) },
        };
        if (fields != Chapters)
        {
            // An end has no `always`: nobody has reached it from the beginning.
            var opens = kind == Ending ? Opens.Skip(1).ToList() : Opens;
            cards.Add(new InspectorViewModel.Card(Content(" .opens", opens), id, "") { Title = Words.Get("Extra.Opens") });
        }
        return cards;
    }
}
