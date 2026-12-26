// SPDX-License-Identifier: FSL-1.1-MIT
using System.Text.Json;
using System.Text.Json.Nodes;
using Rowl.Editor.Core.Cast;
using Rowl.Editor.Core.Models;
using Rowl.Editor.Core.Panels;
using Rowl.Editor.Core.Services;

namespace Rowl.Editor.Core.ViewModels;

/// <summary>Pictures or music of the story that a player can come back to.</summary>
public abstract class ExtrasViewModel<T> : EntriesViewModel<T>
    where T : class, INamedEntry
{
    /// <summary>More than that nobody looks through in a list.</summary>
    private const int Most = 40;

    private readonly string words;
    private readonly string icon;
    private readonly string kind;
    private IReadOnlyList<AssetEntry> assets = [];

    /// <param name="words">The first part of the names of its texts.</param>
    /// <param name="kind">What its files are, such as <c>image</c>.</param>
    private protected ExtrasViewModel(IEditorServices services, string file, string list, string panel, string words, string icon, string kind)
        : base(services, file, list, panel)
    {
        (this.words, this.icon, this.kind) = (words, icon, kind);
        On<ProjectChanged>(_ => Look());
        Look();
    }

    public override string NewName => Words.Get($"{words}.New");

    public override string Empty => Words.Get($"{words}.Empty");

    /// <summary>The files that an entry has.</summary>
    protected abstract IEnumerable<string> FilesOf(T one);

    /// <summary>What makes one of a file, or an empty one.</summary>
    protected abstract JsonObject Command(string? asset);

    private void Look() => Show(project => project.AssetsAsync(), answer => assets = answer ?? []);

    public override IReadOnlyList<Offer> New()
    {
        var there = Entries.SelectMany(FilesOf).ToHashSet();
        // Whole pictures and music are wanted first, and they are larger than parts and noises.
        var free = assets.Where(one => one.Kind == kind && one.Uses > 0 && !there.Contains(one.Asset)).OrderByDescending(one => one.Size).Take(Most);
        var offers = new List<Offer> { new(icon, NewName, "", () => _ = AddAsync(Command(null), Words.Get($"{words}.Called"))) };
        if (free.Select(one => new Offer(icon, one.Name, "", () => _ = AddAsync(Command(one.Asset), Called(one.Name)))).ToList() is { Count: > 0 } files)
        {
            offers.Add(new Offer("Plus", Words.Get($"{words}.FromStory"), "", null, files));
        }
        return offers;
    }

    /// <summary>What a file is called without what only computers need.</summary>
    internal static string Called(string file)
    {
        var name = Path.GetFileNameWithoutExtension(file).Replace('_', ' ').Replace('-', ' ').Trim();
        return name.Length == 0 ? file : char.ToUpper(name[0], System.Globalization.CultureInfo.CurrentCulture) + name[1..];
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

/// <summary>The pictures that a player can look at again.</summary>
public sealed class GalleryViewModel(IEditorServices services)
    : ExtrasViewModel<PictureEntry>(services, "extras/gallery.json", "pictures", BuiltInPanels.Gallery, "Gallery", "Image", "image")
{
    protected override IReadOnlyList<PictureEntry> Of(ProjectOutline outline) => outline.Pictures;

    protected override TreeRow RowOf(PictureEntry one) =>
        new(one.Id, one.Name, "Image", 0) { Detail = one.Images.Count > 1 ? $"× {one.Images.Count}" : "" };

    protected override IEnumerable<string> FilesOf(PictureEntry one) => one.Images;

    protected override JsonObject Command(string? asset)
    {
        var command = new JsonObject { ["do"] = "add_picture" };
        if (asset is not null)
        {
            command["images"] = new JsonArray(asset);
        }
        return command;
    }
}

/// <summary>The music that a player can hear again.</summary>
public sealed class MusicRoomViewModel(IEditorServices services)
    : ExtrasViewModel<TrackEntry>(services, "extras/music-room.json", "tracks", BuiltInPanels.MusicRoom, "MusicRoom", "Music", "audio")
{
    protected override IReadOnlyList<TrackEntry> Of(ProjectOutline outline) => outline.Tracks;

    protected override TreeRow RowOf(TrackEntry one) => new(one.Id, one.Name, "Music", 0) { Detail = one.Artist };

    protected override IEnumerable<string> FilesOf(TrackEntry one) => [one.Track];

    protected override JsonObject Command(string? asset) => new() { ["do"] = "add_track", ["track"] = asset };
}

/// <summary>What the inspector shows of an entry of the gallery or the music room.</summary>
internal static class ExtraCards
{
    public const string Picture = "file.picture";
    public const string Track = "file.track";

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

    /// <summary>What it is; <c>null</c> for something else.</summary>
    public static string? KindOf(string id, ProjectOutline outline) =>
        outline.Pictures.Any(one => one.Id == id) ? Picture : outline.Tracks.Any(one => one.Id == id) ? Track : null;

    public static IReadOnlyList<InspectorViewModel.Card> Of(string id, JsonObject written, string kind)
    {
        ComponentContent Content(string part, IReadOnlyList<FieldSchema> fields) =>
            new(id + part, "", kind + part.Trim(), true, null, JsonSerializer.SerializeToElement(written, EngineJson.Default.JsonObject), fields);
        var title = kind == Picture ? "Gallery.Named" : "MusicRoom.Named";
        return
        [
            new InspectorViewModel.Card(Content("", kind == Picture ? Pictures : Tracks), id, "") { Title = Words.Get(title, Json.Text(written["name"])) },
            new InspectorViewModel.Card(Content(" .opens", Opens), id, "") { Title = Words.Get("Extra.Opens") },
        ];
    }
}
