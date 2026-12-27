// SPDX-License-Identifier: FSL-1.1-MIT
using System.Buffers;
using System.Collections.ObjectModel;
using System.Globalization;
using System.Text.Json.Nodes;
using CommunityToolkit.Mvvm.ComponentModel;
using Rowl.Bridge;
using Rowl.Editor.Core.Commands;
using Rowl.Editor.Core.Models;
using Rowl.Editor.Core.Panels;
using Rowl.Editor.Core.Services;

namespace Rowl.Editor.Core.ViewModels;

/// <summary>A file or a folder of the project.</summary>
/// <param name="Asset">What the project calls it; a folder ends with a slash.</param>
/// <param name="Kind">Such as <c>image</c>; <c>folder</c> for folders.</param>
/// <param name="Count">How many files are in a folder, or at how many places a file is used.</param>
public sealed record AssetTile(string Asset, string Name, string Kind, long Size, int Count, string Where = "")
{
    public bool IsFolder => Kind == "folder";

    public string Icon => IconOf(Kind);

    public static string IconOf(string? kind) => kind switch
    {
        "folder" => "Folder",
        "image" => "Image",
        "audio" => "Sound",
        "video" => "Film",
        "script" => "Code",
        "font" => "Edit",
        _ => "Save",
    };
}

/// <summary>All images, sounds, fonts and scripts of the project.</summary>
public sealed partial class AssetsViewModel : PanelViewModel, IDoes
{
    public const string Prefix = "asset:";
    private static readonly SearchValues<char> Forbidden = SearchValues.Create("/\\:*?\"<>|");
    private static readonly string[] Known = ["image", "audio", "video", "font", "script", "other"];

    private readonly NewObjects maker;
    private readonly HashSet<string> chosen = [];
    private IReadOnlyList<AssetEntry> all = [];
    private string? wanted;
    private bool filling;
    private int turn;

    /// <summary>The folder that is open, such as <c>images/town</c>; empty for all of them.</summary>
    [ObservableProperty]
    public partial string Folder { get; private set; } = "";

    /// <summary>Whatever has this in its name, in this folder and all in it.</summary>
    [ObservableProperty]
    public partial string Query { get; set; } = "";

    /// <summary>Only this kind; null for every kind.</summary>
    [ObservableProperty]
    public partial string? Kind { get; set; }

    /// <summary>Only what nothing uses.</summary>
    [ObservableProperty]
    public partial bool OnlyUnused { get; set; }

    [ObservableProperty]
    public partial string? Notice { get; private set; }

    /// <summary>Files are on their way into the project.</summary>
    [ObservableProperty]
    public partial bool IsBusy { get; private set; }

    /// <summary>Whether all that has changed is seen.</summary>
    public bool IsSettled { get; private set; }

    public AssetsViewModel(IEditorServices services)
        : base(services)
    {
        maker = new NewObjects(services, told => Notice = told, command => _ = AddAsync(command), () => IsClosed);
        On<ProjectChanged>(what =>
        {
            // Values of a component may name an asset, so the counts can be others; nobody waits for them.
            Later(what.Id is null ? 0 : 400);
        });
        On<Returned>(_ =>
        {
            Later(0);
            PicturesChanged?.Invoke();
        });
        Later(0);
    }

    public ObservableCollection<AssetTile> Tiles { get; } = [];

    /// <summary>The tiles that are selected; what is done is done with all of them.</summary>
    public IReadOnlyList<AssetTile> Chosen => [.. Tiles.Where(tile => chosen.Contains(tile.Asset))];

    /// <summary>Images may have changed without another name or size.</summary>
    public event Action? PicturesChanged;

    public AssetTile? Current => Chosen is [var one] ? one : null;

    /// <summary>The panel is asked for something that only it can do: rename, import, replace, menu.</summary>
    public event Action<string>? Asked;

    /// <summary>Other tiles are selected, or the same with other values.</summary>
    public event Action? ChosenChanged;

    public bool IsWriting { get; set; }

    public Func<string, string> KeysOf => Services.KeysOf;

    /// <summary>What there is any of.</summary>
    public IReadOnlyList<string> Kinds => [.. Known.Where(kind => all.Any(one => KindOf(one) == kind))];

    /// <summary>Whether the project has no files at all.</summary>
    public bool IsEmpty => all.Count == 0;

    public string FileOf(string asset) => AssetEntry.FileOf(Services.Project.Folder, asset);

    /// <summary>The folders that lead here, each with its way.</summary>
    public IReadOnlyList<(string Name, string Way)> Path
    {
        get
        {
            var steps = Folder.Split('/', StringSplitOptions.RemoveEmptyEntries);
            return [.. steps.Select((step, at) => (step, string.Join('/', steps[..(at + 1)])))];
        }
    }

    private static string KindOf(AssetEntry one) => one.Kind is { } kind && Known.Contains(kind) ? kind : "other";

    private async void Later(int wait)
    {
        var own = ++turn;
        IsSettled = false;
        if (wait > 0)
        {
            await Task.Delay(wait);
        }
        if (own != turn || IsClosed)
        {
            return;
        }
        Show(project => project.AssetsAsync(), answer =>
        {
            if (own != turn)
            {
                return;
            }
            all = answer ?? [];
            // The folder may be gone, but not the one that it was in.
            while (Folder.Length > 0 && !all.Any(one => IsIn(one, Folder)))
            {
                Folder = Folder.LastIndexOf('/') is > 0 and var end ? Folder[..end] : "";
            }
            IsSettled = true;
            Fill();
            OnPropertyChanged(nameof(Kinds));
            OnPropertyChanged(nameof(IsEmpty));
        });
    }

    private static string WayOf(AssetEntry one) => one.Asset[Prefix.Length..];

    private static bool IsIn(AssetEntry one, string folder) => folder.Length == 0 || WayOf(one).StartsWith(folder + "/", StringComparison.Ordinal);

    partial void OnFolderChanged(string value) => Fill();

    partial void OnQueryChanged(string value) => Fill();

    partial void OnKindChanged(string? value) => Fill();

    partial void OnOnlyUnusedChanged(bool value) => Fill();

    private void Fill()
    {
        var words = Words.Fold(Query.Trim());
        var here = all.Where(one => IsIn(one, Folder) && (Kind is null || KindOf(one) == Kind) && (!OnlyUnused || one.Uses == 0)).ToList();
        var start = Folder.Length > 0 ? Folder.Length + 1 : 0;
        // People count: 10 comes after 9.
        var order = StringComparer.Create(CultureInfo.CurrentCulture, CompareOptions.IgnoreCase | CompareOptions.NumericOrdering);
        AssetTile Tile(AssetEntry one, string where = "") => new(one.Asset, one.Name, KindOf(one), one.Size, one.Uses, where);
        List<AssetTile> tiles;
        if (words.Length > 0 || OnlyUnused)
        {
            tiles = [.. here.Where(one => Words.Fold(one.Name).Contains(words, StringComparison.Ordinal)).OrderBy(one => one.Name, order).ThenBy(one => one.Asset, StringComparer.Ordinal).Select(one => Tile(one, one.Folder))];
        }
        else
        {
            var folders = here.Where(one => WayOf(one).IndexOf('/', start) > 0).GroupBy(one => WayOf(one)[start..WayOf(one).IndexOf('/', start)]);
            tiles =
            [
                .. folders.OrderBy(group => group.Key, order).Select(group => new AssetTile(
                    $"{Prefix}{(start > 0 ? Folder + "/" : "")}{group.Key}/", group.Key, "folder", group.Sum(one => one.Size), group.Count())),
                .. here.Where(one => WayOf(one).IndexOf('/', start) < 0).OrderBy(one => one.Name, order).Select(one => Tile(one)),
            ];
        }
        var isWanted = wanted is not null && tiles.Any(tile => tile.Asset == wanted);
        if (isWanted)
        {
            chosen.Clear();
            chosen.Add(wanted!);
            wanted = null;
        }
        var there = tiles.Select(tile => tile.Asset).ToHashSet();
        chosen.RemoveWhere(asset => !there.Contains(asset));
        filling = true;
        Put(tiles);
        filling = false;
        ChosenChanged?.Invoke();
    }

    /// <summary>Only what is different changes, so that the list does not jump.</summary>
    private void Put(List<AssetTile> tiles)
    {
        var there = tiles.Select(tile => tile.Asset).ToHashSet();
        if (Tiles.Count == 0 || Math.Max(tiles.Count, Tiles.Count) - Tiles.Count(tile => there.Contains(tile.Asset)) > 200 || !Tiles.Any(tile => there.Contains(tile.Asset)))
        {
            Tiles.Clear();
            foreach (var tile in tiles)
            {
                Tiles.Add(tile);
            }
            return;
        }
        for (var at = Tiles.Count - 1; at >= 0; at--)
        {
            if (!there.Contains(Tiles[at].Asset))
            {
                Tiles.RemoveAt(at);
            }
        }
        var before = Tiles.Select(tile => tile.Asset).ToHashSet();
        for (var at = 0; at < tiles.Count; at++)
        {
            if (at == Tiles.Count || (Tiles[at].Asset != tiles[at].Asset && !before.Contains(tiles[at].Asset)))
            {
                Tiles.Insert(at, tiles[at]);
            }
            else if (Tiles[at] != tiles[at])
            {
                Tiles[at] = tiles[at];
            }
        }
        while (Tiles.Count > tiles.Count)
        {
            Tiles.RemoveAt(Tiles.Count - 1);
        }
    }

    public void Choose(IEnumerable<AssetTile> tiles)
    {
        if (filling)
        {
            return;
        }
        var now = tiles.Select(tile => tile.Asset).ToHashSet();
        if (!now.SetEquals(chosen))
        {
            chosen.Clear();
            chosen.UnionWith(now);
            Notice = null;
            ChosenChanged?.Invoke();
        }
    }

    public void Go(string folder)
    {
        Query = "";
        OnlyUnused = false;
        Folder = folder;
    }

    /// <summary>The folder that this one is in.</summary>
    public void Up()
    {
        if (Folder.Length > 0)
        {
            var before = Folder;
            wanted = $"{Prefix}{before}/";
            Go(before.LastIndexOf('/') is > 0 and var end ? before[..end] : "");
        }
    }

    /// <summary>Goes into a folder; true if it was one.</summary>
    public bool Open(AssetTile tile)
    {
        if (tile.IsFolder)
        {
            Go(tile.Asset[Prefix.Length..].TrimEnd('/'));
        }
        return tile.IsFolder;
    }

    /// <summary>Opens a script to write in it; false if it is something else.</summary>
    public bool EditScript(AssetTile tile)
    {
        if (tile.Kind != "script")
        {
            return false;
        }
        Services.Selection.SelectScript(new ScriptPlace(tile.Asset));
        Services.Events.Publish(new PanelAsked(BuiltInPanels.Code));
        return true;
    }

    // --- What can be done ---

    private async Task<bool> RunAsync(JsonObject command)
    {
        try
        {
            Notice = null;
            await Services.Commands.DispatchAsync(new EngineCommand(command));
            return true;
        }
        catch (BridgeException error)
        {
            Notice = error.Code == BridgeError.Refused ? Words.Get("Assets.Refused") : Mistakes.InWords(error);
        }
        catch (ObjectDisposedException)
        {
        }
        return false;
    }

    /// <summary>Files from anywhere on the device come into the open folder.</summary>
    public Task ImportAsync(IReadOnlyList<string> paths) => ImportAsync(paths, Folder);

    public async Task ImportAsync(IReadOnlyList<string> paths, string folder)
    {
        IsBusy = true;
        Notice = null;
        try
        {
            var done = await AssetImport.RunAsync(Services.Commands, paths, folder, text => Notice = text);
            Notice = InWords(done);
            if (done.Assets.Count > 0 && !IsClosed)
            {
                // They are seen, wherever they went.
                wanted = done.Assets[0];
                (Query, Kind, OnlyUnused) = ("", null, false);
                Folder = done.Assets[0][Prefix.Length..].LastIndexOf('/') is > 0 and var end ? done.Assets[0].Substring(Prefix.Length, end) : "";
                Later(0);
            }
        }
        catch (BridgeException error)
        {
            Notice = Mistakes.InWords(error);
        }
        catch (ObjectDisposedException)
        {
        }
        finally
        {
            IsBusy = false;
        }
    }

    /// <summary>What did not come in; null if everything did.</summary>
    public static string? InWords(ImportAnswer done) => done.Refused.Count == 0 ? null
        : Words.Get("Assets.NotTaken", done.Refused.Count, string.Join(", ", done.Refused.Take(3)) + (done.Refused.Count > 3 ? "…" : ""))
            + (done.Reason is { } reason ? $" {reason}" : "");

    public void Tell(Exception error) => Notice = error.Message;

    /// <param name="name">Without the ending, which stays.</param>
    public void Rename(AssetTile tile, string name)
    {
        name = name.Trim().Trim('/', '.');
        if (name.Length == 0 || name == NameToWrite(tile) || name.AsSpan().ContainsAny(Forbidden))
        {
            Notice = name.Length == 0 || name == NameToWrite(tile) ? null : Words.Get("Assets.BadName");
            return;
        }
        var way = tile.Asset.TrimEnd('/');
        var parent = way[..(way.LastIndexOfAny(['/', ':']) + 1)];
        var to = parent + name + (tile.IsFolder ? "/" : System.IO.Path.GetExtension(tile.Name));
        wanted = to;
        _ = RunAsync(new JsonObject { ["do"] = "move_asset", ["from"] = tile.Asset, ["to"] = to }).ContinueWith(
            done => wanted = done.Result || wanted != to ? wanted : null, TaskScheduler.FromCurrentSynchronizationContext());
    }

    /// <summary>The part of a name that people choose.</summary>
    public static string NameToWrite(AssetTile tile) => tile.IsFolder ? tile.Name : System.IO.Path.GetFileNameWithoutExtension(tile.Name);

    /// <summary>Puts files and folders into another folder.</summary>
    public void Move(IReadOnlyList<AssetTile> tiles, string folder)
    {
        var to = Prefix + (folder.Length > 0 ? folder.Trim('/') + "/" : "");
        var commands = new JsonArray([.. tiles
            .Where(tile => to != tile.Asset && !to.StartsWith(tile.IsFolder ? tile.Asset : "\n", StringComparison.Ordinal))
            .Select(tile => (From: tile.Asset, To: to + tile.Name + (tile.IsFolder ? "/" : "")))
            .Where(one => one.From != one.To)
            .Select(one => (JsonNode)new JsonObject { ["do"] = "move_asset", ["from"] = one.From, ["to"] = one.To })]);
        if (commands.Count > 0)
        {
            _ = RunAsync(new JsonObject { ["do"] = "many", ["label"] = "move_asset", ["commands"] = commands });
        }
    }

    private void PickFolder()
    {
        var tiles = Chosen;
        var folders = all.Select(one => one.Folder).SelectMany(way =>
            way.Split('/').Select((_, at) => string.Join('/', way.Split('/')[..(at + 1)]))).Where(way => way.Length > 0).Distinct().Order(StringComparer.CurrentCultureIgnoreCase).ToList();
        Services.Events.Publish(new PickAsked(new ChoiceList(Words.Get("Assets.PickFolder"), query =>
        {
            var name = query.Trim().Trim('/');
            var known = folders.Where(way => way.Contains(name, StringComparison.CurrentCultureIgnoreCase))
                .Select(way => new PaletteItem("Folder", way, "", "", () => Move(tiles, way)));
            return name.Length == 0 || folders.Contains(name) ? known
                : known.Append(new PaletteItem("Plus", Words.Get("Assets.NewFolder", name), "", "", () => Move(tiles, name)));
        }, () => { })));
    }

    public async Task ReplaceAsync(AssetTile tile, string path)
    {
        using var films = new FilmMaker();
        IsBusy = true;
        try
        {
            var film = await films.ReadyAsync(path, text => Notice = text);
            if (film.File is { } ready)
            {
                await RunAsync(new JsonObject { ["do"] = "replace_asset", ["asset"] = tile.Asset, ["from"] = ready });
            }
            else
            {
                Notice = film.Reason;
            }
        }
        finally
        {
            IsBusy = false;
        }
    }

    /// <summary>What used them uses nothing then. It can be taken back.</summary>
    public async void Remove()
    {
        var tiles = Chosen;
        var uses = all.Where(one => tiles.Any(tile => one.Asset == tile.Asset || (tile.IsFolder && one.Asset.StartsWith(tile.Asset, StringComparison.Ordinal)))).Sum(one => one.Uses);
        if (tiles.Count > 0 && await RunAsync(new JsonObject { ["do"] = "remove_assets", ["assets"] = new JsonArray([.. tiles.Select(tile => (JsonNode)tile.Asset)]) }) && uses > 0)
        {
            Notice = Words.Get("Assets.WereUsed", uses);
        }
    }

    /// <summary>Lists the places where the selected file is used, to go there.</summary>
    public async void ShowUses()
    {
        if (Current is not { IsFolder: false } tile)
        {
            return;
        }
        try
        {
            await UsesList.ShowAsync(Services, tile.Asset, tile.Name, () => IsClosed);
        }
        catch (Exception error) when (error is BridgeException or ObjectDisposedException)
        {
            Notice = error is BridgeException told ? Mistakes.InWords(told) : null;
        }
    }

    private AssetEntry? EntryOf(AssetTile tile) => all.FirstOrDefault(one => one.Asset == tile.Asset);

    private async Task AddAsync(JsonObject command)
    {
        var done = new EngineCommand(command);
        try
        {
            await Services.Commands.DispatchAsync(done);
            if (done.Made is [var first, ..])
            {
                Services.Selection.SelectObject(first);
            }
        }
        catch (BridgeException error)
        {
            Notice = Mistakes.InWords(error);
        }
        catch (ObjectDisposedException)
        {
        }
    }

    public IReadOnlyList<Offer> New() =>
    [
        new Offer("Plus", Words.Get("Assets.Import"), "", () => Asked?.Invoke("import")),
        new Offer("Folder", Words.Get("Assets.ImportFolder"), "", () => Asked?.Invoke("import-folder")),
    ];

    /// <summary>Plays a sound, or ends it.</summary>
    /// <returns>False if it is none.</returns>
    public bool Hear(AssetTile tile)
    {
        if (tile.Kind == "audio")
        {
            Services.Sounds.Toggle(tile.Asset);
        }
        return tile.Kind == "audio";
    }

    /// <summary>What can be done with the selected tiles.</summary>
    public IReadOnlyList<Offer> Offers()
    {
        Offer Same(string icon, string action, bool isDanger = false) => new(icon, Words.Get($"Action.{action}"), action, () => Do(action), IsDanger: isDanger);
        if (Chosen.Count == 0)
        {
            return New();
        }
        var offers = new List<Offer>();
        if (Current is { } tile)
        {
            if (tile.Kind == "audio")
            {
                var plays = Services.Sounds.IsPlaying && Services.Sounds.Asset == tile.Asset;
                offers.Add(new Offer(plays ? "Pause" : "Play", Words.Get(plays ? "Sound.Pause" : "Sound.Play"), "", () => Services.Sounds.Toggle(tile.Asset)));
            }
            if (Services.Selection.Scene is not null && EntryOf(tile) is { } entry)
            {
                if (tile.Kind == "image")
                {
                    offers.Add(new Offer("Stage", Words.Get("Assets.ToScene"), "", () => maker.AddImage(entry)));
                }
                else if (tile.Kind == "video")
                {
                    offers.Add(new Offer("Stage", Words.Get("Assets.ToScene"), "", null,
                    [
                        new Offer("Image", Words.Get("Assets.AsPicture"), "", () => maker.AddImage(entry)),
                        new Offer("Film", Words.Get("Assets.AsCutscene"), "", () => maker.AddFilm(entry)),
                    ]));
                }
                else if (tile.Kind == "audio")
                {
                    offers.Add(new Offer("Stage", Words.Get("Assets.ToScene"), "", null,
                        [.. new[] { ("Music", "rowl.music", "Schema.Music"), ("Sound", "rowl.sound", "Schema.Sound"), ("Sound", "rowl.ambience", "Schema.Ambience") }
                            .Select(one => new Offer(one.Item1, Words.Get(one.Item3), "", () => maker.AddSound(entry, one.Item2)))]));
                }
            }
            if (tile.Kind == "script")
            {
                offers.Add(new Offer("Code", Words.Get("Code.Edit"), "", () => EditScript(tile)));
            }
            offers.Add(Same("Edit", "rename"));
            if (!tile.IsFolder)
            {
                offers.Add(new Offer("Search", Words.Get("Assets.Uses"), "", ShowUses));
                offers.Add(new Offer("Popout", Words.Get("Assets.Open"), "", () => Asked?.Invoke("open")));
                offers.Add(new Offer("Rotate", Words.Get("Assets.Replace"), "", () => Asked?.Invoke("replace")));
            }
        }
        return [.. offers, new Offer("Folder", Words.Get("Assets.Move"), "", PickFolder), .. New(), Same("Trash", "remove", isDanger: true)];
    }

    public bool Can(string what) => !IsWriting && what switch
    {
        "menu" or "select-all" => true,
        "rename" => Current is not null,
        "remove" => Chosen.Count > 0,
        _ => false,
    };

    public void Do(string what)
    {
        if (!Can(what))
        {
            return;
        }
        switch (what)
        {
            case "remove":
                Remove();
                break;
            case "select-all":
                Choose(Tiles);
                break;
            default:
                Asked?.Invoke(what);
                break;
        }
    }

    /// <summary>How much room something takes, for people.</summary>
    public static string SizeInWords(long bytes) => bytes switch
    {
        < 1000 => $"{bytes} B",
        < 1_000_000 => $"{bytes / 1000.0:0.#} KB",
        < 1_000_000_000 => $"{bytes / 1_000_000.0:0.#} MB",
        _ => $"{bytes / 1_000_000_000.0:0.##} GB",
    };
}
