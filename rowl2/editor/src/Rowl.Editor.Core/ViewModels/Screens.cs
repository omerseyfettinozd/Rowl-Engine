// SPDX-License-Identifier: FSL-1.1-MIT
using System.Text.Json;
using System.Text.Json.Nodes;
using CommunityToolkit.Mvvm.ComponentModel;
using Rowl.Bridge;
using Rowl.Editor.Core.Cast;
using Rowl.Editor.Core.Models;
using Rowl.Editor.Core.Panels;
using Rowl.Editor.Core.Screens;
using Rowl.Editor.Core.Services;

namespace Rowl.Editor.Core.ViewModels;

/// <summary>
/// The screens of the player: the title, the pause, the saves and all others, also how a line looks. The
/// tree has the parts of one of them, and their values are in the inspector. A screen that comes with the
/// engine becomes a file of the project before anybody changes it.
/// </summary>
public sealed partial class ScreensViewModel : TreeViewModel, IPictures
{
    /// <summary>The one that says the lines and shows the options.</summary>
    private const string Talk = "talk";
    private const string Copied = "screen_parts";

    /// <summary>What a button has the name of another screen in.</summary>
    private static readonly string[] Leading = ["screen", "ask"];

    private static readonly string[] Shapes = ["look", "layout"];

    private static readonly (string Icon, string Action)[] Usually = [("Plus", "duplicate"), ("Save", "copy"), ("Close", "cut"), ("Save", "paste")];

    private IReadOnlyList<ScreenEntry> entries = [];
    private ScreenSheet? sheet;

    /// <summary>The name of a screen that comes with the engine, or the id of another one.</summary>
    private string chosen = "";
    private string? game;
    private bool stale = true;

    /// <summary>What is seen of each screen instead of what the game would have now.</summary>
    private readonly Dictionary<string, JsonObject> forced = [];

    public ScreensViewModel(IEditorServices services)
        : base(services)
    {
        On<ProjectChanged>(_ =>
        {
            stale = true;
            Redraw();
        });
        On<SelectionChanged>(_ => Behind());
        On<LineChanged>(_ => Behind());
        On<LanguageChosen>(_ => Redraw());
        On<SubjectBrought>(_ => Arrive());
        Redraw();
    }

    /// <summary>Another screen is seen, or it is another one now.</summary>
    public event Action? Changed;

    public override bool HasMarks => false;

    public override string NewName => Words.Get("Screens.NewPart");

    public override string Empty => Words.Get("Screens.NoParts");

    public IReadOnlyList<ScreenEntry> Entries => entries;

    public ScreenEntry? Entry { get; private set; }

    /// <summary>Whether the screen is a file of the project, so that it can be changed.</summary>
    public bool IsOwn => Entry?.Id is not null;

    public string Title => Entry is { } entry ? NameOf(entry.Name) : "";

    /// <summary>What an author should know of the screen as it is.</summary>
    public string? Hint => Entry switch
    {
        null => null,
        { Gone: true } => Words.Get("Screens.Gone"),
        { Id: null, Name: Talk } => Words.Get("Screens.TalkHint"),
        { Id: null } => Words.Get("Screens.ReadyHint"),
        _ => null,
    };

    /// <summary>What a screen is called; those of the engine have words of their own.</summary>
    public static string NameOf(string name) => Words.Get($"Screen.{name}");

    private static string KeyOf(ScreenEntry entry) => entry.Ready ? entry.Name : entry.Id ?? entry.Name;

    // --- Which one ---

    public void Choose(ScreenEntry entry)
    {
        if (KeyOf(entry) != chosen)
        {
            chosen = KeyOf(entry);
            Cancel();
            (Entry, sheet, Areas, Values) = (entry, null, [], []);
            Selected = null;
            stale = true;
            Redraw();
        }
        Tell();
    }

    /// <summary>The id of one, or <c>screen:</c> and the name that the project has for it.</summary>
    private void Arrive()
    {
        ScreenEntry? Of(string id) => entries.FirstOrDefault(one => one.Id == id || $"screen:{one.Name}" == id);
        if (Services.Selection.Take(BuiltInPanels.Screens, id => Of(id) is not null) is { } subject)
        {
            Choose(Of(subject.Id)!);
            if (subject.Part.Length > 0)
            {
                Want(subject.Part, isNew: false);
            }
        }
    }

    /// <summary>All screens to choose from. There are many, so what the author makes comes first.</summary>
    public IReadOnlyList<Offer> Screens() =>
    [
        new Offer("Plus", Words.Get("Screens.New"), "", () => _ = AddScreenAsync()),
        .. entries.OrderBy(entry => entry.Ready).Select(entry => new Offer(
            entry == Entry ? "Check" : "",
            entry.Gone ? Words.Get("Screens.IsGone", NameOf(entry.Name)) : entry is { Ready: true, Id: not null } ? Words.Get("Screens.IsOwn", NameOf(entry.Name)) : NameOf(entry.Name),
            "", () => Choose(entry))),
    ];

    /// <summary>What can be done with the whole screen.</summary>
    public IReadOnlyList<Offer> ScreenOffers()
    {
        if (Entry is not { } entry)
        {
            return [];
        }
        var offers = new List<Offer>();
        if (entry.Id is null && !entry.Gone)
        {
            offers.Add(new Offer("Edit", Words.Get(entry.Name == Talk ? "Screens.TakeTalk" : "Screens.Take"), "", () => _ = TakeAsync()));
        }
        if (!entry.Ready)
        {
            offers.Add(new Offer("Edit", Words.Get("Action.rename"), "", () => Ask("rename-screen")));
        }
        offers.Add(new Offer("Plus", Words.Get("Screens.Copy"), "", () => _ = CopyScreenAsync()));
        if (entry.Gone)
        {
            offers.Add(new Offer("Restore", Words.Get("Screens.Return"), "", () => _ = KeepAsync(true)));
        }
        else if (entry.Ready && entry.Name != Talk)
        {
            offers.Add(new Offer("EyeOff", Words.Get("Screens.Drop"), "", () => _ = KeepAsync(false)));
        }
        if (entry is { Id: { } id })
        {
            offers.Add(entry.Ready
                ? new Offer("Undo", Words.Get("Screens.Back"), "", () => _ = BackAsync(id), IsDanger: true)
                : new Offer("Trash", Words.Get("Screens.Remove"), "", () => _ = BackAsync(id), IsDanger: true));
        }
        return offers;
    }

    /// <summary>The engine's own becomes a file of the project that looks the same.</summary>
    public async Task TakeAsync()
    {
        if (Entry is { Id: null, Gone: false } entry)
        {
            // The parts get other ids, and what was selected is at the same place.
            var at = sheet?.Parts.ToList().FindIndex(part => part.Id == Selected?.Id) ?? -1;
            if (await RunAsync(new JsonObject { ["do"] = "add_screen", ["name"] = entry.Name, ["like"] = entry.Name }) is [var id, ..])
            {
                await ReadyAsync(() => Entry?.Id == id);
                if (at >= 0 && at < sheet?.Parts.Count && Entry?.Id == id)
                {
                    Fill(sheet.Parts[at].Id);
                }
                Tell();
            }
        }
    }

    private string FreeName(string name)
    {
        var taken = entries.Select(entry => entry.Name).Concat(entries.Select(entry => NameOf(entry.Name)));
        return CharacterSheet.Free(name, [.. taken]);
    }

    /// <summary>A new screen with its name and a button that closes it.</summary>
    public async Task AddScreenAsync()
    {
        var name = FreeName(Words.Get("Screens.NewName"));
        var root = JsonNode.Parse("""
            {"type": "box", "layout": {"padding": [96, 72], "gap": 24, "align": "start"}, "look": {"background": "#0f172af2", "color": "#ffffff"}, "children": [
              {"type": "text", "look": {"size": 56}},
              {"type": "button", "do": "close", "text": "{word_close}", "layout": {"padding": [28, 14]},
               "look": {"background": "#1e293bcc", "border": "#ffffff26", "border_width": 1, "radius": 12, "size": 22, "hover": {"background": "#38bdf8", "color": "#082f49"}}}]}
            """)!.AsObject();
        root["children"]![0]!["text"] = name;
        await SeeAsync(new JsonObject
        {
            ["do"] = "add_file",
            ["kind"] = "screen",
            ["name"] = name,
            ["data"] = new JsonObject { ["root"] = ScreenSheet.Copy(root) },
        });
    }

    /// <summary>A new screen that begins as this one.</summary>
    public async Task CopyScreenAsync()
    {
        if (Entry is { } entry)
        {
            await SeeAsync(new JsonObject { ["do"] = "add_screen", ["name"] = FreeName(NameOf(entry.Name)), ["like"] = entry.Id ?? entry.Name });
        }
    }

    private async Task SeeAsync(JsonObject command)
    {
        if (await RunAsync(command) is [var id, ..])
        {
            await ReadyAsync(() => entries.Any(one => one.Id == id));
            if (entries.FirstOrDefault(one => one.Id == id) is { } made)
            {
                Choose(made);
                // The name that it comes with says nothing.
                Ask("rename-screen");
            }
        }
    }

    /// <summary>Takes the screen out of the game or puts it back.</summary>
    private async Task KeepAsync(bool keep)
    {
        if (Entry is { } entry && game is not null)
        {
            var path = $"/screens/{Json.Step(entry.Name)}";
            await RunAsync(keep ? new JsonObject { ["do"] = "unset", ["target"] = game, ["path"] = path } : Set(game, path, null));
        }
    }

    /// <summary>The file goes. A screen that comes with the engine is again as it came.</summary>
    private async Task BackAsync(string id)
    {
        if (Services.Selection.Subject?.Id == id)
        {
            Services.Selection.SelectSubject(null);
        }
        await RunAsync(new JsonObject { ["do"] = "remove", ["ids"] = new JsonArray(id) });
    }

    /// <summary>Gives a screen of the project another name. Buttons that open it know the new one.</summary>
    public async Task RenameScreenAsync(string name)
    {
        name = name.Trim();
        if (Entry is not { Ready: false, Id: { } id } entry || name.Length == 0 || name == entry.Name)
        {
            return;
        }
        if (entries.Any(one => one.Name == name))
        {
            Notice = Words.Get("Screens.Taken");
            return;
        }
        var commands = new JsonArray(Set(id, "/name", name));
        try
        {
            foreach (var other in entries.Where(one => one.Id is not null))
            {
                if (await Services.Project.WrittenAsync(other.Id!) is not JsonObject written)
                {
                    continue;
                }
                foreach (var part in new ScreenSheet(written).Parts)
                {
                    foreach (var field in Leading.Where(field => Json.Text((part.Written["with"] as JsonObject)?[field]) == entry.Name))
                    {
                        commands.Add(Set(part.Id, $"/with/{field}", name));
                    }
                }
            }
        }
        catch (Exception error) when (error is BridgeException or ObjectDisposedException)
        {
            Notice = error is BridgeException told ? Mistakes.InWords(told) : null;
            return;
        }
        await RunAsync(new JsonObject { ["do"] = "many", ["label"] = "rename", ["commands"] = commands });
    }

    // --- Its parts ---

    private ScreenPart? Part => sheet?.Find(Selected?.Id);

    /// <summary>What was asked for is seen once nothing is on its way any more.</summary>
    private async Task ReadyAsync(Func<bool> isDone)
    {
        for (var waits = 0; waits < MostWaits && !IsClosed && !(isDone() && !drawing); waits++)
        {
            if (!drawing && !stale)
            {
                stale = true;
                Redraw();
            }
            await Task.Delay(5);
        }
    }

    private const int MostWaits = 1000;

    private static string IconOf(ScreenPart part) => part.Type switch
    {
        "text" => "Talk",
        "image" => "Image",
        "button" => "Bolt",
        "slider" => "Sliders",
        "check" => "Check",
        "meter" => "Sliders",
        _ => "UiPanel",
    };

    /// <summary>What a part can use: in a list also what its first entry has.</summary>
    private JsonObject Known(ScreenPart part)
    {
        var around = part.Parent.Length > 0 && sheet?.Find(part.Parent) is { } parent ? Known(parent) : Values;
        if (part.Written["each"] is not { } list || (around[Json.Text(list)] as JsonArray)?.FirstOrDefault() is not JsonObject first)
        {
            return around;
        }
        var known = (JsonObject)around.DeepClone();
        foreach (var (name, value) in first)
        {
            known[name] = value?.DeepClone();
        }
        return known;
    }

    private string NameOf(ScreenPart part)
    {
        var text = Json.Text(part.Written["text"]) is { Length: > 0 } own ? own : Json.Text(part.Written["label"]);
        var name = text.Contains("->", StringComparison.Ordinal) ? "" : ScreenSheet.Filled(text, Known(part)).ReplaceLineEndings(" ").Trim();
        name = name.Length > 0 ? name : Words.Get($"Part.Kind.{part.Type}");
        return part.Written["each"] is null ? name : Words.Get("Screens.Each", name);
    }

    protected override IReadOnlyList<TreeRow> All()
    {
        var seen = Areas.Where(area => area.Seen is [_, _, > 0, > 0]).Select(area => area.Part).ToHashSet();
        return [.. (sheet?.Parts ?? []).Select(part => new TreeRow(
            part.Id, NameOf(part), IconOf(part), part.Depth, part.Parent, part.Inside, IsOn: Areas.Count == 0 || seen.Contains(part.Id)))];
    }

    protected override void OnSelected(TreeRow? row)
    {
        rows = null;
        Tell();
        if (Touches)
        {
            Redraw();
        }
        Changed?.Invoke();
    }

    public override void Again(TreeRow row) => Tell();

    /// <summary>The inspector shows the selected part, or the whole screen.</summary>
    private void Tell()
    {
        if (!IsClosed)
        {
            Services.Selection.SelectSubject(Entry?.Id is { } id ? new Subject(id, Selected?.Id ?? "") : null);
        }
    }

    public override string? NameToWrite(TreeRow row) => IsOwn && sheet?.Find(row.Id) is { HasText: true } part ? Json.Text(part.Written["text"]) : null;

    public override void Rename(TreeRow row, string name)
    {
        if (NameToWrite(row) is { } old && old != name)
        {
            Run(Set(row.Id, "/text", name));
        }
    }

    /// <summary>Whether other parts can be put into it.</summary>
    private static bool Holds(ScreenPart part) => !part.HasText && part.Type is not ("image" or "slider" or "meter") || part.Inside > 0;

    public override bool CanDrop(TreeRow row, TreeRow on, DropPlace place) =>
        IsOwn && sheet?.Find(row.Id) is { Parent.Length: > 0 } && sheet.Find(on.Id) is { } other && !sheet.IsIn(on.Id, row.Id)
            && (place == DropPlace.Inside ? Holds(other) && row.Parent != on.Id : other.Parent.Length > 0);

    public override void Drop(TreeRow row, TreeRow on, DropPlace place)
    {
        if (CanDrop(row, on, place) && sheet?.Find(on.Id) is { } other)
        {
            Move(row.Id, place == DropPlace.Inside ? on.Id : other.Parent, place == DropPlace.Inside ? other.Inside : other.At + (place == DropPlace.After ? 1 : 0));
        }
    }

    /// <param name="at">Its place as they are now, with the part still where it was.</param>
    private void Move(string id, string into, int at)
    {
        if (sheet?.Find(id) is not { } part)
        {
            return;
        }
        if (part.Parent == into)
        {
            var to = at > part.At ? at - 1 : at;
            if (to != part.At)
            {
                Run(new JsonObject { ["do"] = "reorder", ["target"] = into, ["path"] = "/children", ["from"] = part.At, ["to"] = to });
            }
            return;
        }
        Run(new JsonObject
        {
            ["do"] = "many",
            ["label"] = "move",
            ["commands"] = new JsonArray(
                new JsonObject { ["do"] = "unset", ["target"] = part.Parent, ["path"] = $"/children/{part.At}" },
                Insert(into, at, (JsonObject)part.Written.DeepClone())),
        });
    }

    private static JsonObject Insert(string into, int at, JsonObject part) =>
        new() { ["do"] = "insert", ["target"] = into, ["path"] = "/children", ["at"] = at, ["value"] = part };

    /// <summary>Puts something new into the selected part, or behind it if nothing can be in it.</summary>
    private async Task PutAsync(IReadOnlyList<JsonObject> parts)
    {
        if (Entry?.Id is not { } id || sheet is null || parts.Count == 0)
        {
            return;
        }
        if (sheet.Root is not { } root)
        {
            var whole = new JsonObject { ["id"] = ScreenSheet.NewId(), ["type"] = "box", ["children"] = new JsonArray([.. parts]) };
            await PutAsync(Set(id, "/root", whole), parts);
            return;
        }
        var part = Part ?? root;
        var (into, at) = Holds(part) || part.Parent.Length == 0 ? (part.Id, part.Inside) : (part.Parent, part.At + 1);
        await PutAsync(new JsonObject { ["do"] = "many", ["label"] = "insert", ["commands"] = new JsonArray([.. parts.Select((one, next) => Insert(into, at + next, one))]) }, parts);
    }

    private async Task PutAsync(JsonObject command, IReadOnlyList<JsonObject> parts)
    {
        var id = Json.Text(parts[0]["id"]);
        var isText = parts is [var one] && Json.Text(one["type"]) is "text" or "button";
        await RunAsync(command);
        if (Notice is not null)
        {
            return;
        }
        await ReadyAsync(() => sheet?.Find(id) is not null);
        if (sheet?.Find(id) is null)
        {
            return;
        }
        if (isText)
        {
            Want(id);
            return;
        }
        Reveal(id);
        Fill(id);
        OnSelected(Selected);
    }

    /// <summary>Every image becomes a part.</summary>
    public Task AddImagesAsync(IReadOnlyList<string> images) => PutAsync([.. images.Select(image => new JsonObject
    {
        ["id"] = ScreenSheet.NewId(),
        ["type"] = "image",
        ["layout"] = new JsonObject { ["width"] = 240, ["height"] = 240 },
        ["look"] = new JsonObject { ["image"] = image, ["fit"] = "contain" },
    })]);

    /// <summary>Takes images into the project and into the screen.</summary>
    public async Task ImportAsync(IReadOnlyList<string> paths)
    {
        var entry = Entry;
        try
        {
            var done = await AssetImport.RunAsync(Services.Commands, paths, "", text => Notice = text);
            var told = AssetsViewModel.InWords(done);
            var images = (await Services.Project.AssetsAsync()).Where(one => one.Kind is "image" or "video").Select(one => one.Asset).ToHashSet();
            if (Entry?.Id == entry?.Id)
            {
                await AddImagesAsync([.. done.Assets.Where(images.Contains)]);
            }
            Notice ??= told;
        }
        catch (Exception error) when (error is BridgeException or ObjectDisposedException)
        {
            Notice = error is BridgeException told ? Mistakes.InWords(told) : null;
        }
    }

    /// <summary>What can be added. A button looks like those that are there.</summary>
    public override IReadOnlyList<Offer> New()
    {
        if (!IsOwn)
        {
            return [];
        }
        Offer One(string icon, string kind, string json) => new(icon, Words.Get($"Part.Kind.{kind}"), "", () =>
        {
            var part = JsonNode.Parse(json)!.AsObject();
            if (kind is "text" or "button")
            {
                part["text"] = Words.Get($"Part.New.{kind}");
            }
            if (sheet?.Parts.FirstOrDefault(other => other.Type == kind && other.Type is "button" or "slider" or "check")?.Written is { } like)
            {
                foreach (var name in Shapes)
                {
                    if (like[name] is JsonObject own)
                    {
                        part[name] = own.DeepClone();
                    }
                }
                ScreenSheet.Edges.ToList().ForEach(edge => (part["layout"] as JsonObject)?.Remove(edge));
            }
            _ = PutAsync([ScreenSheet.Copy(part)]);
        });
        return
        [
            One("Bolt", "button", """{"type": "button", "do": "close", "layout": {"padding": [28, 14]}, "look": {"background": "#1e293bcc", "border": "#ffffff26", "border_width": 1, "radius": 12, "size": 22, "hover": {"background": "#38bdf8", "color": "#082f49"}}}"""),
            One("Talk", "text", """{"type": "text", "look": {"size": 32}}"""),
            One("Image", "image", """{"type": "image", "layout": {"width": 240, "height": 240}, "look": {"fit": "contain"}}"""),
            One("UiPanel", "box", """{"type": "box", "layout": {"padding": 16, "gap": 12, "min_width": 80, "min_height": 80}, "look": {"background": "#ffffff14", "radius": 12}}"""),
            One("Layout", "row", """{"type": "box", "layout": {"direction": "row", "gap": 12, "min_width": 80, "min_height": 48}}"""),
            One("Sliders", "slider", """{"type": "slider", "do": "set", "with": {"name": "text_speed", "value": "{text_speed}", "from": 0.25, "to": 4, "step": 0.25}, "layout": {"width": 320, "height": 46, "padding": [12, 9]}}"""),
            One("Check", "check", """{"type": "check", "do": "set", "with": {"name": "text_at_once", "value": "{text_at_once}"}, "text": "{word_text_at_once}", "layout": {"padding": [12, 0], "min_height": 64}}"""),
            One("Sliders", "meter", """{"type": "meter", "with": {"value": "{time_left}", "from": 0, "to": 1}, "layout": {"width": 320, "height": 12}}"""),
        ];
    }

    public override IReadOnlyList<Offer> Offers()
    {
        if (!IsOwn)
        {
            return ScreenOffers();
        }
        var add = new Offer("Plus", Words.Get("Screens.NewPart"), "", null, New());
        if (Part is not { } part)
        {
            return [add, Same("Save", "paste")];
        }
        var offers = new List<Offer>();
        foreach (var (icon, action) in new[] { ("Edit", "rename"), ("Up", "move-up"), ("Down", "move-down") })
        {
            if (Can(action))
            {
                offers.Add(Same(icon, action));
            }
        }
        if (part.Parent.Length > 0)
        {
            offers.Add(part.IsFree
                ? new Offer("Layers", Words.Get("Screens.InRow"), "", () => Free(false))
                : new Offer("Move", Words.Get("Screens.Free"), "", () => Free(true)));
        }
        offers.Add(add);
        foreach (var (icon, action) in Usually)
        {
            if (Can(action))
            {
                offers.Add(Same(icon, action));
            }
        }
        if (Can("remove"))
        {
            offers.Add(Same("Trash", "remove", isDanger: true));
        }
        return offers;
    }

    public override bool Can(string what) => !IsWriting && what switch
    {
        "menu" => Entry is not null,
        "paste" => IsOwn,
        "copy" => Part is not null,
        "rename" => Selected is { } row && NameToWrite(row) is not null,
        "remove" or "duplicate" or "cut" => IsOwn && Part is { Parent.Length: > 0 },
        "move-up" => IsOwn && Part is { Parent.Length: > 0, At: > 0 },
        "move-down" => IsOwn && Part is { Parent.Length: > 0 } part && part.At + 1 < sheet?.Find(part.Parent)?.Inside,
        _ => false,
    };

    public override void Do(string what)
    {
        if (!Can(what))
        {
            return;
        }
        switch (what)
        {
            case "remove":
                var beside = sheet!.Parts.Where(one => one.Parent == Part!.Parent).ToList();
                var next = beside.ElementAtOrDefault(Part!.At + 1)?.Id ?? beside.ElementAtOrDefault(Part.At - 1)?.Id ?? Part.Parent;
                Remove(Part.Id);
                Selected = Rows.FirstOrDefault(row => row.Id == next);
                break;
            case "duplicate":
                var (id, at) = (Part!.Parent, Part.At + 1);
                var copy = ScreenSheet.Copy(Part.Written);
                _ = PutAsync(Insert(id, at, copy), [copy, copy]);
                break;
            case "move-up":
                Move(Part!.Id, Part.Parent, Part.At - 1);
                break;
            case "move-down":
                Move(Part!.Id, Part.Parent, Part.At + 2);
                break;
            default:
                Ask(what);
                break;
        }
    }

    public override Task<string?> CopyAsync() =>
        Task.FromResult(Part is { } part ? new JsonObject { [Copied] = new JsonArray(part.Written.DeepClone()) }.ToJsonString() : null);

    public override Task PasteAsync(string? text)
    {
        if (IsOwn && Clip(text, Copied) is { } clip)
        {
            return PutAsync([.. clip[Copied]!.AsArray().OfType<JsonObject>().Select(ScreenSheet.Copy)]);
        }
        Notice = Words.Get("Scene.NothingToPaste");
        return Task.CompletedTask;
    }
}
