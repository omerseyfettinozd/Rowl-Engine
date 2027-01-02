// SPDX-License-Identifier: FSL-1.1-MIT
using System.Collections.ObjectModel;
using System.Text.Json;
using System.Text.Json.Nodes;
using CommunityToolkit.Mvvm.ComponentModel;
using Rowl.Bridge;
using Rowl.Editor.Core.Commands;
using Rowl.Editor.Core.Models;
using Rowl.Editor.Core.Panels;
using Rowl.Editor.Core.Services;

namespace Rowl.Editor.Core.ViewModels;

/// <summary>
/// The selected object with its components, made from the descriptions of the engine alone. When somebody
/// is at a line, what belongs to the line is above; when nothing is selected, what belongs to the scene.
/// </summary>
public sealed partial class InspectorViewModel : PanelViewModel, IFieldHost
{
    private const string Line = "line";
    private const string Object = "object";
    private const string Scene = "scene";

    private static readonly IReadOnlyList<FieldSchema> SceneFields = [new("title", "string", "Inspector.Title", null, null, null)];

    private static readonly IReadOnlyList<FieldSchema> ObjectFields =
    [
        new("name", "string", "Inspector.Name", null, null, null),
        new("active", "bool", "Inspector.Active", JsonElement.Parse("true"), null, null),
        new("locked", "bool", "Inspector.Locked", JsonElement.Parse("false"), null, null),
    ];

    /// <summary>What was opened and closed, for as long as the editor runs: the kind of component and the way in it.</summary>
    private static readonly Dictionary<string, bool> Opened = [];

    /// <param name="Target">What the ways of its values start at in the project, and <paramref name="Way"/> how they start.</param>
    internal sealed record Card(ComponentContent Content, string Target, string Way)
    {
        public Card(ComponentContent content)
            : this(content, content.Id, IsPart(content.Type) ? "/data" : "")
        {
        }

        /// <summary>What it is called, if that is not said by its kind.</summary>
        public string? Title { get; init; }

        /// <summary>Whether its values are seen before anybody said so.</summary>
        public bool IsOpen { get; init; } = true;

        public string Id => Content.Id;

        public string Type => Content.Type;
    }

    private ProjectOutline? outline;
    private IReadOnlyList<ComponentKind> kinds = [];
    private IReadOnlyList<Card> contents = [];
    private bool stale = true;
    private bool reading;
    private bool old;
    private int readings;

    [ObservableProperty]
    public partial string? Notice { get; private set; } = Words.Get("Inspector.Empty");

    /// <summary>Whether an object is selected that can have more components.</summary>
    [ObservableProperty]
    public partial bool HasObject { get; private set; }

    /// <summary>The scene itself is shown; it can have a transition and a camera.</summary>
    [ObservableProperty]
    public partial bool HasScene { get; private set; }

    public InspectorViewModel(IEditorServices services)
        : base(services)
    {
        On<SelectionChanged>(_ => Reload());
        On<LineChanged>(_ => Reload());
        On<SubjectBrought>(_ => Reload());
        On<ProjectChanged>(what =>
        {
            var concerns = what.Id is not { } id || contents.Any(one => one.Target == id) || Services.Selection.Subject?.Id == id
                // A line that was only begun comes into the project with its first letter.
                || (Services.Selection is { Subject: null, Line: { } line } && contents.All(one => one.Id != line));
            // Names that are shown here may be those of something else.
            var isName = what.Id is not { } other || outline is null || outline.Names(other) || other.StartsWith("file:", StringComparison.Ordinal);
            stale |= isName;
            // Nothing else is read again, so that writing elsewhere does not wait for this panel.
            if (concerns || isName)
            {
                Reload();
            }
        });
        Reader = new FieldReader(null, (_, _) => false);
        Reload();
    }

    public ObservableCollection<ComponentViewModel> Components { get; } = [];

    /// <summary>Whether all that has changed is seen.</summary>
    public bool IsSettled => !reading;

    IEditorServices IFieldHost.Services => Services;

    ICommandBus IFieldHost.Commands => Services.Commands;

    Sound.SoundRoom IFieldHost.Sounds => Services.Sounds;

    FieldReader IFieldHost.Reader => Reader;

    internal FieldReader Reader { get; private set; }

    public Func<string, string> KeysOf => Services.KeysOf;

    void IFieldHost.Read() => Reload();

    int IFieldHost.Reading => readings;

    string IFieldHost.FileOf(string asset) => AssetEntry.FileOf(Services.Project.Folder, asset);

    async Task<string?> IFieldHost.ImportAsync(string path, string type)
    {
        try
        {
            var done = await AssetImport.RunAsync(Services.Commands, [path], "", text => Notice = text);
            Notice = AssetsViewModel.InWords(done);
            if (done.Assets is not [var asset] || IsClosed)
            {
                return null;
            }
            var fits = (await Services.Project.AssetsAsync()).Any(one => one.Asset == asset && (one.Kind == type || AssetEntry.Fits(one.Kind, type)));
            Notice = fits ? Notice : Words.Get("Inspector.OtherKind");
            return fits ? asset : null;
        }
        catch (Exception error) when (error is BridgeException or ObjectDisposedException)
        {
            Notice = error is BridgeException told ? Mistakes.InWords(told) : null;
            return null;
        }
    }

    private async void Reload()
    {
        old = true;
        if (reading)
        {
            return;
        }
        reading = true;
        while (old && !IsClosed)
        {
            old = false;
            readings++;
            (string?, string?, string?, Subject?) Now() => (Services.Selection.Scene, Services.Selection.Object, Services.Selection.Line, Services.Selection.Subject);
            var asked = Now();
            var (scene, item, line, subject) = asked;
            try
            {
                if (stale)
                {
                    stale = false;
                    outline = await Services.Project.OutlineAsync();
                    kinds = await Services.Project.TypesAsync();
                }
                var all = subject is not null ? await ReadAsync(subject) : scene is null ? [] : await ReadAsync(scene, item, line);
                if (asked == Now() && !IsClosed)
                {
                    contents = all;
                    HasObject = all.Any(one => one.Type == Object);
                    HasScene = all.Any(one => one.Type == Scene);
                    Notice = all.Count == 0 ? Words.Get("Inspector.Empty") : null;
                    Fill();
                    Arrive();
                }
            }
            catch (BridgeException error) when (error.Code == BridgeError.NotFound)
            {
                if (asked != Now() || IsClosed)
                {
                    continue;
                }
                // It was taken away while this asked.
                contents = [];
                (HasObject, HasScene, Notice) = (false, false, Words.Get("Inspector.Empty"));
                Fill();
            }
            catch (Exception error) when (error is BridgeException or ObjectDisposedException)
            {
                stale = true;
            }
        }
        reading = false;
    }

    private async Task<IReadOnlyList<Card>> ReadAsync(Subject subject) =>
        await Services.Project.WrittenAsync(subject.Id) is not JsonObject written ? []
            : Cast.Json.Text(written["format"]) == Screens.ScreenSheet.Format ? await ScreenCards.ReadAsync(Services.Project, subject.Id, written, subject.Part)
            : StyleCards.Is(written) ? StyleCards.Of(subject.Id, written, await Services.Project.StylePartsAsync())
            : VariableCards.Is(written) ? VariableCards.Of(subject.Id, written)
            : await Services.Project.OutlineAsync() is var outline && outline.Chats.Any(one => one.Id == subject.Id) ? ChatCards.Of(subject.Id, written)
            : ExtraCards.KindOf(subject.Id, outline) is { } extra ? ExtraCards.Of(subject.Id, written, extra)
            : ItemCards.Is(written) ? ItemCards.Of(subject.Id, written)
            : AchievementCards.Is(written) ? AchievementCards.Of(subject.Id, written)
            : CharacterCards.Of(subject.Id, written, subject.Part, kinds);

    private async Task<IReadOnlyList<Card>> ReadAsync(string scene, string? item, string? line)
    {
        var project = Services.Project;
        var all = new List<Card>();
        if (item is not null && (await project.SceneAsync(scene)).Objects.FirstOrDefault(one => one.Id == item) is { } known)
        {
            all.Add(new Card(new ComponentContent(item, item, Object, true, "Inspector.Object", Element(new JsonObject
            {
                ["name"] = known.Name,
                ["active"] = known.Active,
                ["locked"] = known.Locked,
            }), ObjectFields)));
            all.AddRange((await Task.WhenAll(known.Components.Select(part => project.ComponentAsync(part.Id)))).Select(part => new Card(part)));
        }
        if (Guid.TryParse(line, out _) && all.All(one => one.Id != line))
        {
            if (all.Select(one => LineIn(one.Content, line)).FirstOrDefault(one => one is not null) is { } said)
            {
                all.Insert(0, said);
            }
            else if (item is null && await FindAsync(scene, line) is { } own)
            {
                all.Insert(0, own);
            }
        }
        if (all.Count == 0 && outline?.Scenes.FirstOrDefault(one => one.Id == scene) is { } entry)
        {
            all.Add(new Card(new ComponentContent(scene, "", Scene, true, "Inspector.Scene", Element(new JsonObject { ["title"] = entry.Title }), SceneFields)));
        }
        return all;
    }

    /// <summary>A line or a menu of a scene. One that is only begun is not in the project yet.</summary>
    private async Task<Card?> FindAsync(string scene, string id)
    {
        var parts = (await Services.Project.SceneAsync(scene)).Objects.SelectMany(one => one.Components);
        foreach (var part in parts.Where(one => one.Type == "rowl.dialogue" || one.Id == id))
        {
            var content = await Services.Project.ComponentAsync(part.Id);
            if (part.Id == id || LineIn(content, id) is not null)
            {
                return part.Id == id ? new Card(content) : LineIn(content, id);
            }
        }
        return null;
    }

    private static Card? LineIn(ComponentContent part, string line)
    {
        if (part.Type != "rowl.dialogue" || part.Data.ValueKind != JsonValueKind.Object
            || !part.Data.TryGetProperty("lines", out var lines) || lines.ValueKind != JsonValueKind.Array)
        {
            return null;
        }
        var at = 0;
        foreach (var one in lines.EnumerateArray())
        {
            if (one.ValueKind == JsonValueKind.Object && one.TryGetProperty("content_id", out var id) && id.ValueKind == JsonValueKind.String && id.ValueEquals(line))
            {
                var columns = part.Fields?.FirstOrDefault(field => field.Name == "lines")?.Fields ?? [];
                return new Card(new ComponentContent(line, "", Line, true, "Inspector.Line", one, columns), part.Id, $"/data/lines/{at}");
            }
            at++;
        }
        return null;
    }

    private static JsonElement Element(JsonObject json) => JsonSerializer.SerializeToElement(json, EngineJson.Default.JsonObject);

    private void Fill()
    {
        // The same fields keep their places, so that nobody loses the one they are writing in.
        var same = contents.Count == Components.Count && contents.Zip(Components).All(pair => pair.Second.Id == pair.First.Id);
        if (!same)
        {
            Components.Clear();
        }
        for (var at = 0; at < contents.Count; at++)
        {
            var card = contents[at];
            var content = card.Content;
            Reader = new FieldReader(outline, (path, byDefault) => IsOpen(content.Type, path, byDefault));
            var isOpen = IsOpen(content.Type, "", card.IsOpen);
            var rows = isOpen && content.Fields is { } fields
                ? Reader.Read(fields, content.Data, card.Way).ToList() : [];
            if (same)
            {
                Components[at].Take(card, rows, isOpen);
            }
            else
            {
                Components.Add(new ComponentViewModel(card, rows, isOpen, IconOf(content.Type), this));
            }
        }
        if (expected is var (owner, path) && Components.FirstOrDefault(one => one.Id == owner) is { } component
            && component.Fields.Where(one => one.Path == path || one.Path.StartsWith(path + "/", StringComparison.Ordinal)).ToList() is [var first, ..] item)
        {
            expected = null;
            Came?.Invoke(first, item[^1]);
        }
        if (added is { } type && !same && contents.Select(one => one.Type).ToList().LastIndexOf(type) is >= 0 and var place && Components[place].Fields is [var top, ..] all)
        {
            // It stands below everything else, often where nobody sees it.
            added = null;
            Came?.Invoke(top, all[^1]);
        }
    }

    /// <summary>What kind of component was added just now.</summary>
    private string? added;

    private (string Owner, string Path)? expected;

    void IFieldHost.Expect(string owner, string path) => expected = (owner, path);

    /// <summary>A new item is there, from this field to that one.</summary>
    public event Action<FieldViewModel, FieldViewModel>? Came;

    /// <summary>Somebody is brought to a value.</summary>
    public event Action<FieldViewModel>? Went;

    private void Arrive()
    {
        if (Services.Selection.Take(BuiltInPanels.Inspector, id => contents.Any(one => one.Target == id)) is not { } subject
            || Components.FirstOrDefault(one => contents.Any(card => card.Id == one.Id && card.Target == subject.Id)) is not { } component)
        {
            return;
        }
        if (!component.IsOpen)
        {
            component.Toggle();
        }
        while (true)
        {
            var near = component.Fields.Where(one => subject.Part == one.Path || subject.Part.StartsWith(one.Path + "/", StringComparison.Ordinal))
                .MaxBy(one => one.Path.Length);
            if (near is { IsHeading: true, IsOpen: false })
            {
                near.Toggle();
                if (near.IsOpen)
                {
                    continue;
                }
            }
            if (near is not null)
            {
                Went?.Invoke(near);
            }
            return;
        }
    }

    // --- What is open ---

    private static bool IsOpen(string type, string path, bool byDefault) => Opened.GetValueOrDefault($"{type} {path}", byDefault);

    void IFieldHost.Open(string owner, string path, bool open) => Open(owner, path, open);

    private void Open(string owner, string path, bool open)
    {
        if (contents.FirstOrDefault(one => one.Id == owner) is { } content)
        {
            Opened[$"{content.Type} {path}"] = open;
            Fill();
        }
    }

    /// <summary>What somebody folded is open again, as when a lesson is about one of the values in it.</summary>
    internal void Unfold()
    {
        foreach (var folded in Opened.Where(one => !one.Value && one.Key.EndsWith(' ')).Select(one => one.Key).ToList())
        {
            Opened.Remove(folded);
        }
        Fill();
    }

    internal void Toggle(ComponentViewModel component) => Open(component.Id, "", !component.IsOpen);

    // --- What can be done ---

    void IFieldHost.Run(JsonObject command)
    {
        // There are other rows afterwards, so what still waits could end up in the wrong one.
        var (target, path) = ((string)command["target"]!, (string)command["path"]!);
        var list = (string)command["do"]! == "unset" ? path[..path.LastIndexOf('/')] : path;
        foreach (var field in Components.SelectMany(component => component.Fields).Where(field => field.IsIn(target, list)))
        {
            field.Forget();
        }
        Run(command);
    }

    /// <summary>What belongs to the whole scene has an object of its own; if there is one already, that is the one.</summary>
    private async void AddToScene(string scene, ComponentKind kind)
    {
        try
        {
            var there = ((await Services.Project.WrittenAsync(scene))?["objects"] as JsonArray ?? [])
                .LastOrDefault(one => (one?["components"] as JsonArray ?? []).Any(part => (string?)part?["type"] == kind.Type));
            if ((string?)there?["id"] is not { } item)
            {
                var command = new EngineCommand(new JsonObject
                {
                    ["do"] = "add_object",
                    ["scene"] = scene,
                    ["name"] = Words.Get(kind.Label),
                    ["components"] = new JsonArray(new JsonObject { ["type"] = kind.Type, ["data"] = new JsonObject() }),
                });
                await Services.Commands.DispatchAsync(command);
                item = command.Made[0];
            }
            if (Services.Selection.Scene == scene)
            {
                Services.Selection.SelectObject(item);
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

    private async void Run(JsonObject command)
    {
        try
        {
            await Services.Commands.DispatchAsync(new EngineCommand(command));
        }
        catch (BridgeException error)
        {
            Notice = Mistakes.InWords(error);
        }
        catch (ObjectDisposedException)
        {
        }
    }

    internal static string IconOf(string type) => type switch
    {
        Line or "rowl.dialogue" => "Talk",
        Object => "Grid",
        Scene => "Image",
        "rowl.transform" => "Move",
        "rowl.sprite" => "Image",
        "rowl.character" or CharacterCards.Whole => "Person",
        CharacterCards.Layer => "Layers",
        "file.screen" => "UiPanel",
        "file.part.does" => "Bolt",
        "file.part.place" or "file.part.free" => "Move",
        "file.part.inside" => "Layout",
        "file.part.letters" => "Edit",
        "file.part.picture" => "Image",
        "file.part.when" => "Cond",
        "file.part.hover" or "file.part.disabled" => "Thumbs",
        "file.part.what" => "Tag",
        "file.part.slides" or "file.part.waiting" or "file.part.ground" => "Sliders",
        "rowl.choice" => "Choice",
        "rowl.hotspot" => "Hotspot",
        "rowl.video" => "Film",
        "rowl.particles" => "Snow",
        "rowl.music" => "Music",
        "rowl.sound" or "rowl.ambience" => "Sound",
        "rowl.script" => "Code",
        "rowl.camera" => "Stage",
        "rowl.transition" => "Sparkle",
        "rowl.animation" => "Speed",
        "rowl.set_variables" or VariableCards.Whole => "Var",
        AchievementCards.Whole => "Cup",
        ItemCards.Whole => "Key",
        ChatCards.Whole => "Chat",
        ExtraCards.Picture => "Image",
        ExtraCards.Track => "Music",
        ExtraCards.Ending => "Flag",
        ExtraCards.Chapter => "Folder",
        "file.style.box" or "file.style.option_ground" => "UiPanel",
        "file.style.letters" or "file.style.option_letters" => "Edit",
        "file.style.speaker" => "Person",
        "file.style.option_place" => "Move",
        "file.style.options" => "Choice",
        _ => "Puzzle",
    };

    internal static bool IsPart(string type) => type is not (Line or Object or Scene) && !type.StartsWith("file.", StringComparison.Ordinal);

    internal void Enable(string component, bool on) =>
        Run(new JsonObject { ["do"] = "set", ["target"] = component, ["path"] = "/enabled", ["value"] = on });

    /// <summary>Opens the file that the component names, else what is written in the component itself.</summary>
    internal void EditScript(string component)
    {
        var data = contents.FirstOrDefault(one => one.Content.Id == component)?.Content.Data;
        var file = data is { ValueKind: JsonValueKind.Object } own && own.TryGetProperty("file", out var name) && name.ValueKind == JsonValueKind.String ? name.GetString() : null;
        Services.Selection.SelectScript(new ScriptPlace(string.IsNullOrEmpty(file) ? component : file));
        Services.Events.Publish(new PanelAsked(BuiltInPanels.Code));
    }

    /// <summary>The components of the object in their order, without the object itself.</summary>
    private List<string> Order() => [.. Components.Where(one => one.IsPart).Select(one => one.Id)];

    internal bool CanMove(string component, int by) => Order() is var all && all.IndexOf(component) is >= 0 and var at && at + by >= 0 && at + by < all.Count;

    internal void Move(string component, int by)
    {
        if (CanMove(component, by))
        {
            Run(new JsonObject { ["do"] = "move", ["id"] = component, ["at"] = Order().IndexOf(component) + by });
        }
    }

    internal void Remove(string component) => Run(new JsonObject { ["do"] = "remove", ["ids"] = new JsonArray(component) });

    /// <summary>The components that the selected object does not have yet, by what they are for.</summary>
    public IReadOnlyList<Offer> New()
    {
        if (Services.Selection.Object is not { } item)
        {
            return HasScene && Services.Selection.Scene is { } scene
                ? [.. kinds.Where(kind => kind.Type is "rowl.transition" or "rowl.camera").Select(kind => new Offer(IconOf(kind.Type), Words.Get(kind.Label), "", () => AddToScene(scene, kind)))]
                : [];
        }
        var there = contents.Select(one => one.Type).ToHashSet();
        return
        [
            .. kinds.Where(kind => !there.Contains(kind.Type)).GroupBy(kind => kind.Category ?? "").Select(group => new Offer(
                "", Words.Get(group.Key.Length > 0 ? $"Inspector.Kind.{group.Key}" : "Inspector.Kind.other"), "", null,
                [.. group.Select(kind => new Offer(IconOf(kind.Type), Words.Get(kind.Label), "", () => Add(item, kind.Type)))])),
        ];
    }

    private void Add(string item, string type)
    {
        Opened[$"{type} "] = true;
        added = type;
        Run(new JsonObject { ["do"] = "add_component", ["object"] = item, ["component"] = new JsonObject { ["type"] = type, ["data"] = new JsonObject() } });
    }

    async void IFieldHost.Pick(FieldViewModel field, Action<string> take)
    {
        IEnumerable<(string Icon, string Value, string Name, string Detail)> all;
        try
        {
            all = field.Type switch
            {
                "ref:character" => outline?.Characters.Select(one => ("Person", one.Id, one.Name, "")) ?? [],
                "ref:style" => outline?.Styles.Select(one => ("Sliders", one.Id, one.Name, "")) ?? [],
                "ref:variable" => outline?.Variables.Select(one => ("Var", one.Id, one.Name, Words.Get($"Value.{one.Type}"))) ?? [],
                "ref:chat" => outline?.Chats.Select(one => ("Chat", one.Id, one.Name, "")) ?? [],
                "ref:item" => outline?.Items.Select(one => ("Key", one.Id, one.Name, one.Key)) ?? [],
                "font" => FontNames.All(await Services.Project.AssetsAsync()).Select(name => ("Edit", name, name, "")),
                "ref:scene" => outline?.Scenes.Select(one => ("Image", one.Id, one.Title, outline.Chapters.FirstOrDefault(chapter => chapter.Id == one.Chapter)?.Title ?? "")) ?? [],
                var type when type.StartsWith("asset:", StringComparison.Ordinal) => (await Services.Project.AssetsAsync())
                    .Where(one => AssetEntry.Fits(one.Kind, type)).Select(one => (IconOfAsset(one.Kind), one.Asset, one.Name, one.Folder)),
                _ => [],
            };
        }
        catch (Exception error) when (error is BridgeException or ObjectDisposedException)
        {
            return;
        }
        var list = all.ToList();
        // Another field may be in its place by now.
        bool IsThere() => !IsClosed && Components.Any(component => component.Fields.Contains(field));
        if (!IsThere())
        {
            return;
        }
        void Take(string value)
        {
            if (IsThere())
            {
                take(value);
            }
        }
        Services.Events.Publish(new PickAsked(new ChoiceList(
            list.Count > 0 ? field.Name : Words.Get(field.Type switch { "ref:item" => "Inspector.NoItems", "ref:chat" => "Inspector.NoChats", "ref:variable" => "Inspector.NoVariables", _ => "Inspector.NothingToPick" }),
            query => list.Where(one => one.Name.Contains(query, StringComparison.CurrentCultureIgnoreCase) || one.Detail.Contains(query, StringComparison.CurrentCultureIgnoreCase))
                .Select(one => new PaletteItem(one.Icon, one.Name, one.Detail, "", () => Take(one.Value))
                {
                    Picture = field.Type == "asset:image" && !AssetEntry.IsFilm(one.Value) ? AssetEntry.FileOf(Services.Project.Folder, one.Value) : null,
                }),
            () => { })));
    }

    private static string IconOfAsset(string? kind) => kind switch { "audio" => "Sound", "video" => "Film", "script" => "Code", _ => "Image" };
}

/// <summary>One component: its name and all values in it, those deep inside too.</summary>
public sealed partial class ComponentViewModel : ObservableObject
{
    private readonly InspectorViewModel panel;
    private readonly bool isScript;
    private string way;

    internal ComponentViewModel(InspectorViewModel.Card card, IReadOnlyList<FieldValue> rows, bool isOpen, string icon, InspectorViewModel panel)
    {
        var content = card.Content;
        way = card.Way;
        (Id, this.panel, Icon) = (content.Id, panel, icon);
        IsPart = InspectorViewModel.IsPart(content.Type);
        isScript = content.Type == "rowl.script";
        Take(card, rows, isOpen);
    }

    public string Id { get; }

    [ObservableProperty]
    public partial string Title { get; private set; } = "";

    public string Icon { get; }

    /// <summary>It can be taken away; the object itself and the line cannot.</summary>
    public bool IsPart { get; }

    [ObservableProperty]
    public partial bool IsOpen { get; private set; }

    [ObservableProperty]
    public partial bool IsEnabled { get; private set; }

    public ObservableCollection<FieldViewModel> Fields { get; } = [];

    public void Toggle() => panel.Toggle(this);

    public void Enable(bool on)
    {
        if (on != IsEnabled)
        {
            panel.Enable(Id, on);
        }
    }

    public IReadOnlyList<Offer> Offers() => !IsPart ? [] :
    [
        .. isScript ? [new Offer("Code", Words.Get("Code.Edit"), "", () => panel.EditScript(Id))] : Array.Empty<Offer>(),
        new Offer(IsEnabled ? "Eye" : "Check", Words.Get(IsEnabled ? "Inspector.Disable" : "Inspector.Enable"), "", () => panel.Enable(Id, !IsEnabled)),
        .. panel.CanMove(Id, -1) ? [new Offer("Up", Words.Get("Inspector.ItemUp"), "", () => panel.Move(Id, -1))] : Array.Empty<Offer>(),
        .. panel.CanMove(Id, 1) ? [new Offer("Down", Words.Get("Inspector.ItemDown"), "", () => panel.Move(Id, 1))] : Array.Empty<Offer>(),
        new Offer("Trash", Words.Get("Action.remove"), "", () => panel.Remove(Id), IsDanger: true),
    ];

    /// <summary>Takes new values. Fields that are still there stay as they are, with the caret in them.</summary>
    internal void Take(InspectorViewModel.Card card, IReadOnlyList<FieldValue> rows, bool isOpen)
    {
        (IsOpen, IsEnabled) = (isOpen, card.Content.Enabled);
        Title = card.Title ?? (card.Content.Label is { } label ? Words.Get(label) : Words.Get("Inspector.UnknownType", card.Type));
        if (way != card.Way)
        {
            // It has another place now, and another one is where it was.
            foreach (var field in Fields)
            {
                field.Cancel();
            }
            way = card.Way;
        }
        var before = Fields.GroupBy(field => field.Path).ToDictionary(group => group.Key, group => group.First());
        // Behind an item that came or went there is another one at every place.
        var shifted = rows.Where(row => before.TryGetValue(row.Path, out var field) && field.IsList && field.Count != row.Count)
            .Select(row => row.Path + "/").ToList();
        foreach (var gone in Fields.Where(field => shifted.Any(way => field.Path.StartsWith(way, StringComparison.Ordinal))))
        {
            gone.Cancel();
        }
        for (var at = 0; at < rows.Count; at++)
        {
            var row = rows[at];
            var kept = before.GetValueOrDefault(row.Path) is { } field && field.Fits(row)
                && !shifted.Any(way => row.Path.StartsWith(way, StringComparison.Ordinal)) ? field : null;
            // Whatever stands here and is not wanted any more goes.
            while (at < Fields.Count && Fields[at] != kept && (kept is not null || !rows.Skip(at).Any(other => other.Path == Fields[at].Path && Fields[at].Fits(other)
                && !shifted.Any(way => other.Path.StartsWith(way, StringComparison.Ordinal)))))
            {
                Fields.RemoveAt(at);
            }
            if (kept is null)
            {
                Fields.Insert(at, new FieldViewModel(Id, card.Target, row, panel));
            }
            else
            {
                kept.Take(row);
            }
        }
        while (Fields.Count > rows.Count)
        {
            Fields.RemoveAt(Fields.Count - 1);
        }
    }
}
