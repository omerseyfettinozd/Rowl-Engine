// SPDX-License-Identifier: FSL-1.1-MIT
using System.Globalization;
using System.Text.Json;
using System.Text.Json.Nodes;
using CommunityToolkit.Mvvm.ComponentModel;
using Rowl.Bridge;
using Rowl.Editor.Core.Commands;
using Rowl.Editor.Core.Models;
using Rowl.Editor.Core.Panels;
using Rowl.Editor.Core.Services;

namespace Rowl.Editor.Core.ViewModels;

public enum HistoryFilter
{
    All,

    /// <summary>What changed the scene that is seen.</summary>
    Scene,

    /// <summary>What the author gave a name.</summary>
    Named,
}

/// <param name="Day">The heading above it, if it is the first one of its day.</param>
/// <param name="Scene">The title of the scene, if nothing else than a scene changed.</param>
public sealed record MomentRow(PastMoment Moment, string? Day, string? Scene = null)
{
    public bool IsNamed => Moment is { Kind: "point", Command: "point" };

    public string Time { get; } = TimeOf(Moment).ToString("t", CultureInfo.CurrentCulture);

    public string Icon => Moment switch
    {
        { Kind: "point", Command: "point" } => "Flag",
        { Kind: "undo" } => "Undo",
        { Kind: "redo" } => "Redo",
        { Kind: "outside" } => "Desktop",
        { Command: "back_to" or "drop_trial" } => "History",
        { Command: "trial" } => "Branch",
        { Command: "keep_trial" } => "Check",
        _ when Moment.Command.StartsWith("add_", StringComparison.Ordinal) || Moment.Command is "insert" or "paste" or "duplicate" or "import" => "Plus",
        _ when Moment.Command.StartsWith("remove", StringComparison.Ordinal) => "Trash",
        _ => "Edit",
    };

    /// <summary>What was done.</summary>
    public string Text => IsNamed ? Moment.Name : Moment.Kind switch
    {
        "undo" or "redo" => Words.Get($"History.{Moment.Kind}", Done),
        "outside" or "thinned" => Words.Get($"History.{Moment.Kind}"),
        _ => Done,
    };

    /// <summary>What it was done with.</summary>
    public string About => IsNamed ? "" : Moment.Name.Length > 0 ? Moment.Name : Moment.Files.Count == 0 ? "" : Moment.Files.Count == 1 ? Scene ?? Path.GetFileName(Moment.Files[0]) : Words.Get("History.Files", Moment.Files.Count);

    private string Done => Words.Has($"History.Do.{Moment.Command}") ? Words.Get($"History.Do.{Moment.Command}") : Words.Get("History.Do.set");

    internal static DateTime TimeOf(PastMoment moment) => DateTimeOffset.FromUnixTimeMilliseconds(moment.At).LocalDateTime;
}

/// <summary>A value that is not as it was.</summary>
/// <param name="Where">Such as <c>Guard · Line 2 · Text</c>.</param>
public sealed record ChangeRow(string Where, string State, string Then, string Now);

/// <summary>Something that is not as it was at the moment that is chosen.</summary>
public sealed record ThingRow(PastFile File, string Icon, string Name, string State, IReadOnlyList<ChangeRow> Changes)
{
    /// <summary>How many more changes there are than anybody reads.</summary>
    public int More => File.Count - Changes.Count;

    /// <summary>What was not there then has nothing to go back to.</summary>
    public bool CanGoBack => File.State != "new";
}

/// <summary>What happened to the project, what is different since then, and the way back.</summary>
public sealed partial class HistoryViewModel : PanelViewModel, IDoes
{
    private const int Page = 100;
    private static readonly TimeSpan Pause = TimeSpan.FromMilliseconds(250);
    private readonly List<PastMoment> all = [];
    private IReadOnlyList<ComponentKind>? kinds;
    private int turn;
    private int looking;

    /// <summary>The moment that <see cref="Things"/> belong to.</summary>
    private ulong? compared;
    private int wanted = Page;
    private string? scene;
    private bool isBusy;
    private bool isFilling;

    /// <summary>The newest first.</summary>
    [ObservableProperty]
    public partial IReadOnlyList<MomentRow> Rows { get; private set; } = [];

    /// <summary>There is more than anybody asked for so far.</summary>
    [ObservableProperty]
    public partial bool HasMore { get; private set; }

    [ObservableProperty]
    public partial HistoryFilter Filter { get; set; }

    [ObservableProperty]
    public partial MomentRow? Selected { get; set; }

    /// <summary>What is different since the selected moment; null while somebody looks.</summary>
    [ObservableProperty]
    public partial IReadOnlyList<ThingRow>? Things { get; private set; }

    /// <summary>The one whose changes and picture are seen.</summary>
    [ObservableProperty]
    public partial ThingRow? Open { get; private set; }

    /// <summary>Somebody tries something out, and can drop all of it.</summary>
    [ObservableProperty]
    public partial bool IsTrying { get; private set; }

    /// <summary>Somebody writes the name of a moment.</summary>
    [ObservableProperty]
    public partial bool IsNaming { get; set; }

    [ObservableProperty]
    public partial string? Notice { get; private set; }

    [ObservableProperty]
    public partial bool IsSettled { get; private set; }

    public HistoryViewModel(IEditorServices services)
        : base(services)
    {
        scene = services.Selection.Scene;
        On<ProjectChanged>(_ => Later());
        On<HistoryChanged>(_ => Later());
        On<EngineRestarted>(_ => Later());
        On<SelectionChanged>(_ =>
        {
            if (Services.Selection.Scene != scene)
            {
                scene = Services.Selection.Scene;
                if (Filter == HistoryFilter.Scene)
                {
                    Begin();
                }
            }
        });
        On<SubjectBrought>(_ => Arrive());
        Arrive();
        _ = FillAsync(TimeSpan.Zero);
    }

    /// <summary>The scene of the opened change as it was: its size and its pixels, RGBA. They may be used only until this returns.</summary>
    public event Action<int, int, ReadOnlyMemory<byte>>? PictureReady;

    public string Empty => Words.Get(Filter switch
    {
        HistoryFilter.Scene when scene is null => "History.NoScene",
        HistoryFilter.Named => "History.NoNamed",
        _ => "History.Empty",
    });

    public bool Can(string what) => what == "rename";

    public void Do(string what) => IsNaming = true;

    private void Arrive()
    {
        if (Services.Selection.Take(BuiltInPanels.History, id => id == "point") is not null)
        {
            IsNaming = true;
        }
    }

    // --- The list ---

    partial void OnFilterChanged(HistoryFilter value) => Begin();

    private void Begin()
    {
        wanted = Page;
        Selected = null;
        _ = FillAsync(TimeSpan.Zero);
    }

    public void ShowMore()
    {
        wanted += Page;
        _ = FillAsync(TimeSpan.Zero);
    }

    private void Later() => _ = FillAsync(Pause);

    private async Task FillAsync(TimeSpan pause)
    {
        var own = ++turn;
        IsSettled = false;
        // Somebody who writes makes a moment with every letter.
        await Task.Delay(pause);
        if (own != turn || IsClosed)
        {
            return;
        }
        try
        {
            var (filter, asked, count) = (Filter, scene, wanted);
            IReadOnlyList<PastMoment> found = filter == HistoryFilter.Scene && asked is null ? []
                : await Services.Project.HistoryAsync(count + 1, null, filter == HistoryFilter.Scene ? asked : null, filter == HistoryFilter.Named);
            var steps = await Services.Project.StepsAsync();
            var scenes = (await Services.Project.OutlineAsync()).Scenes;
            if (own != turn || IsClosed)
            {
                return;
            }
            all.Clear();
            // Dropping a trial is a change and the end of the trial; one of them is enough.
            all.AddRange(found.Take(count).Where(one => one is not { Kind: "point", Command: "drop_trial" }));
            (HasMore, IsTrying) = (found.Count > count, steps.Trial is not null);
            var before = Selected?.Moment.Moment;
            var today = DateTime.Today;
            isFilling = true;
            Rows = [.. all.Select((one, at) => new MomentRow(one, at > 0 && MomentRow.TimeOf(all[at - 1]).Date == MomentRow.TimeOf(one).Date ? null : DayOf(MomentRow.TimeOf(one).Date, today),
                one.Files.Count == 1 ? scenes.FirstOrDefault(scene => scene.Path == one.Files[0])?.Title : null))];
            // The way it is now may be another one, so what is different is looked for again.
            Selected = Rows.FirstOrDefault(row => row.Moment.Moment == before);
            isFilling = false;
            OnPropertyChanged(nameof(Empty));
            await LookAsync();
            IsSettled = own == turn;
        }
        catch (BridgeException error)
        {
            // The scene is gone, or the engine has begun anew and this is asked again.
            if (own == turn)
            {
                (Rows, HasMore, IsSettled) = ([], false, true);
                Notice = error.Code == BridgeError.NotFound ? null : Mistakes.InWords(error);
            }
        }
        catch (ObjectDisposedException)
        {
        }
    }

    private static string DayOf(DateTime day, DateTime today) => (today - day).Days switch
    {
        0 => Words.Get("History.Today"),
        1 => Words.Get("History.Yesterday"),
        _ => day.ToString(day.Year == today.Year ? "d MMMM dddd" : "d MMMM yyyy", CultureInfo.CurrentCulture),
    };

    // --- What is different ---

    partial void OnSelectedChanged(MomentRow? value)
    {
        if (!isFilling)
        {
            Notice = null;
            _ = LookAsync();
        }
    }

    private async Task LookAsync()
    {
        var own = ++looking;
        try
        {
            await CompareAsync(own);
        }
        catch (BridgeException error)
        {
            if (own == looking)
            {
                (Things, Open, compared) = (null, null, null);
                Notice = Mistakes.InWords(error);
            }
        }
        catch (ObjectDisposedException)
        {
        }
    }

    private async Task CompareAsync(int own)
    {
        var before = Open?.File;
        if (Selected?.Moment.Moment != compared)
        {
            // What goes back to one moment must not go back to another.
            (Things, Open, compared) = (null, null, null);
        }
        if (Selected is not { } row)
        {
            return;
        }
        kinds ??= await Services.Project.TypesAsync();
        var files = await Services.Project.CompareAsync(row.Moment.Moment);
        if (own != looking || IsClosed)
        {
            return;
        }
        compared = row.Moment.Moment;
        // How things lie on the canvas is not worth a word, but it goes back with the rest.
        Things = [.. files.Where(one => one.Kind != "other" || !one.File.StartsWith(".rowl-editor/", StringComparison.Ordinal)).Select(ThingOf).OrderBy(one => one.File.Id != scene)];
        await ShowAsync(Things.FirstOrDefault(one => one.File.File == before?.File && one.File.Id == before.Id) ?? (Things.Count > 0 ? Things[0] : null));
    }

    private ThingRow ThingOf(PastFile file) => new(
        file,
        file.Kind switch
        {
            "scene" => "Image",
            "chapter" => "Folder",
            "character" => "Person",
            "style" => "Sliders",
            "screen" => "UiPanel",
            "variables" => "Var",
            "achievements" => "Cup",
            "items" => "Key",
            "chats" => "Chat",
            "gallery" => "Image",
            "music_room" => "Music",
            "endings" => "Flag",
            "locale" => "Translate",
            "asset" => file.File.EndsWith(".luau", StringComparison.Ordinal) ? "Code" : "Bag",
            _ => "Settings",
        },
        file.Kind switch
        {
            "variables" => Words.Get("Panel.Variables"),
            "achievements" => Words.Get("Panel.Achievements"),
            "items" => Words.Get("Panel.Items"),
            "chats" => Words.Get("Panel.Chats"),
            "gallery" => Words.Get("Panel.Gallery"),
            "music_room" => Words.Get("Panel.MusicRoom"),
            "endings" => Words.Get("Panel.Endings"),
            "locale" => Words.Get("History.Locale", file.Name),
            "screen" when Words.Has($"Screen.{file.Name}") => Words.Get($"Screen.{file.Name}"),
            _ => file.Name.Length > 0 ? file.Name : Path.GetFileName(file.File),
        },
        Words.Get($"History.State.{file.State}"),
        [.. file.Changes.Select(ChangeOf)]);

    private ChangeRow ChangeOf(PastChange change)
    {
        var where = new List<string>();
        if (change.Object.Length > 0)
        {
            where.Add(change.Object);
        }
        var steps = change.At.Split('/', StringSplitOptions.RemoveEmptyEntries).Select(one => one.Replace("~1", "/", StringComparison.Ordinal).Replace("~0", "~", StringComparison.Ordinal)).ToList();
        var kind = kinds?.FirstOrDefault(one => one.Type == change.Type);
        if (kind is not null)
        {
            where.Add(Words.Get(kind.Label));
        }
        var inside = steps.IndexOf("data");
        IReadOnlyList<FieldSchema>? fields = kind is not null && inside >= 0 ? kind.Fields : null;
        // Objects and components are named already.
        steps.RemoveRange(0, fields is not null ? inside + 1 : change.Type.Length > 0 && steps.Count > 4 ? 4 : change.Object.Length > 0 && steps.Count > 2 ? 2 : 0);
        foreach (var step in steps)
        {
            if (int.TryParse(step, NumberStyles.None, CultureInfo.InvariantCulture, out var number))
            {
                var item = Words.Get("History.Item", where.Count > 0 ? where[^1] : "", number + 1).Trim();
                if (where.Count > 0)
                {
                    where.RemoveAt(where.Count - 1);
                }
                where.Add(item);
                continue;
            }
            var field = fields?.FirstOrDefault(one => one.Name == step);
            where.Add(field?.Label is { } label ? Words.Get(label) : Words.Has($"History.At.{step}") ? Words.Get($"History.At.{step}") : step);
            fields = field?.Fields;
        }
        return new(string.Join(" · ", where), change.State, InWords(change.Then), InWords(change.Now));
    }

    private string InWords(JsonElement? value) => value switch
    {
        null or { ValueKind: JsonValueKind.Null or JsonValueKind.Undefined } => "",
        { ValueKind: JsonValueKind.True } => Words.Get("History.Yes"),
        { ValueKind: JsonValueKind.False } => Words.Get("History.No"),
        { ValueKind: JsonValueKind.String } own when own.GetString() is { } text => kinds?.FirstOrDefault(one => one.Type == text) is { } kind ? Words.Get(kind.Label) : text,
        { } own => own.GetRawText(),
    };

    public async Task ShowAsync(ThingRow? thing)
    {
        Open = thing;
        if (thing is not { File: { Kind: "scene", Id: { } id, ThenFile: { } file, State: "changed" or "moved" } } || Selected is not { } row)
        {
            return;
        }
        try
        {
            var text = await Services.Project.TextAtAsync(row.Moment.Moment, file);
            var resolution = (await Services.Project.OutlineAsync()).Project?.Resolution;
            if (text is null || JsonNode.Parse(text)?["objects"]?.DeepClone() is not JsonArray objects || resolution is not [> 0 and var wide, > 0 and var high])
            {
                return;
            }
            const int Width = 480;
            var height = Math.Clamp((int)((long)Width * high / wide), 1, 2 * Width);
            var pixels = new byte[Width * height * 4];
            await Services.Project.DrawAsync(new PictureView(id, null, [new PictureTrial(id, "/objects", objects)]), Width, height, pixels);
            if (Open == thing && !IsClosed)
            {
                PictureReady?.Invoke(Width, height, pixels);
            }
        }
        catch (Exception error) when (error is BridgeException or ObjectDisposedException or JsonException)
        {
            // What it was cannot be shown. The list still tells what is different.
        }
    }

    // --- What can be done ---

    /// <summary>Makes all of the project what it was at the selected moment.</summary>
    public Task BackAsync() => Selected is { } row
        ? RunAsync(new JsonObject { ["do"] = "back_to", ["moment"] = row.Moment.Moment }, Words.Get("History.WentBack")) : Task.CompletedTask;

    /// <summary>Only one thing, such as a scene.</summary>
    public Task BackAsync(ThingRow thing)
    {
        if (Selected is not { } row || !thing.CanGoBack)
        {
            return Task.CompletedTask;
        }
        var command = new JsonObject { ["do"] = "back_to", ["moment"] = row.Moment.Moment };
        // Its file may have been somewhere else then. Files without an id never move.
        command[thing.File.Id is null ? "file" : "id"] = thing.File.Id ?? thing.File.File;
        return RunAsync(command, Words.Get("History.ThingWentBack", thing.Name));
    }

    /// <summary>Gives the project as it is now a name, to find it again.</summary>
    public async Task NameAsync(string name)
    {
        IsNaming = false;
        name = name.Trim();
        if (name.Length > 0)
        {
            await RunAsync(new JsonObject { ["do"] = "point", ["name"] = name }, Words.Get("History.Named", name));
        }
    }

    /// <summary>From here on everything can be dropped at once.</summary>
    public Task TryAsync() => RunAsync(new JsonObject { ["do"] = "trial" }, null);

    public Task KeepAsync() => RunAsync(new JsonObject { ["do"] = "keep_trial" }, Words.Get("History.Kept"));

    public Task DropAsync() => RunAsync(new JsonObject { ["do"] = "drop_trial" }, Words.Get("History.Dropped"));

    private async Task RunAsync(JsonObject command, string? done)
    {
        if (isBusy)
        {
            return;
        }
        // Twice in a row would be a step too many.
        isBusy = true;
        Notice = null;
        try
        {
            await Services.Commands.DispatchAsync(new EngineCommand(command));
            Notice = done;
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
            isBusy = false;
        }
        await FillAsync(TimeSpan.Zero);
    }

    /// <summary>What can be done with the selected moment.</summary>
    public IReadOnlyList<Offer> Offers() =>
    [
        new Offer("History", Words.Get("History.Back"), "", Selected is null ? null : () => _ = BackAsync()),
        new Offer("Flag", Words.Get("History.Name"), "point", () => IsNaming = true),
        IsTrying ? new Offer("Check", Words.Get("History.Keep"), "", () => _ = KeepAsync()) : new Offer("Branch", Words.Get("History.Try"), "", () => _ = TryAsync()),
    ];
}
