// SPDX-License-Identifier: FSL-1.1-MIT
using System.Collections.ObjectModel;
using System.Text.Json.Nodes;
using CommunityToolkit.Mvvm.ComponentModel;
using Rowl.Bridge;
using Rowl.Editor.Core.Commands;
using Rowl.Editor.Core.Models;
using Rowl.Editor.Core.Panels;
using Rowl.Editor.Core.Playing;
using Rowl.Editor.Core.Script;
using Rowl.Editor.Core.Services;

namespace Rowl.Editor.Core.ViewModels;

/// <summary>Somebody has to choose one of these before it goes on.</summary>
public sealed record PickAsked(PickList List);

/// <summary>One row of the scene. What is written in it goes to the project with every letter.</summary>
public sealed partial class ScriptRow : ObservableObject
{
    private readonly ScriptViewModel script;
    private bool taking;

    internal ScriptRow(ScriptViewModel script, ScriptPart part)
    {
        this.script = script;
        Part = part;
        Take(part);
    }

    [ObservableProperty]
    public partial ScriptPart Part { get; private set; }

    [ObservableProperty]
    public partial string Text { get; set; } = "";

    [ObservableProperty]
    public partial string When { get; set; } = "";

    public PartKind Kind => Part.Kind;

    internal void Take(ScriptPart part)
    {
        taking = true;
        Part = part;
        Text = part.Text;
        When = part.When ?? "";
        taking = false;
    }

    partial void OnTextChanged(string value)
    {
        if (!taking)
        {
            script.Written(this);
        }
    }

    partial void OnWhenChanged(string value)
    {
        if (!taking)
        {
            script.ConditionWritten(this);
        }
    }

    /// <summary>The author has gone somewhere else.</summary>
    public void Leave() => script.Left(this);

    private ConditionViewModel? condition;

    /// <summary>When it is there, as blocks.</summary>
    public ConditionViewModel AsCondition()
    {
        if (condition is not null)
        {
            return condition;
        }
        condition = script.ConditionOf(this);
        condition.Read(When);
        PropertyChanged += (_, what) =>
        {
            if (what.PropertyName == nameof(When))
            {
                condition.Read(When);
            }
        };
        return condition;
    }
}

/// <summary>
/// A scene as a text to write in. Every change is seen at once and done by the engine one after the other;
/// when nothing is left to do the scene is read again. A new line is only in the project once something
/// is written in it.
/// </summary>
public sealed partial class ScriptViewModel : PanelViewModel, IDoes
{
    private readonly List<Step> steps = [];
    private JsonObject written = [];
    private SceneScript script = new([]);
    private ProjectOutline? outline;
    private Draft? draft;
    private bool working;
    private bool reading;
    private bool stale;
    private bool outlineStale = true;
    private bool resting;
    private int rest;
    private string? joins;
    private bool picking;
    private string? arriving;
    private BoxLook? talk;
    private BoxLook? choice;

    /// <summary>For <see cref="Went"/>: all letters are selected.</summary>
    public const int All = -2;

    /// <summary>For <see cref="Went"/>: to its condition.</summary>
    public const int InCondition = -3;

    /// <summary>A line that nobody has written anything in yet.</summary>
    /// <param name="After">The line before it, or what <see cref="SceneScript.InsertLine"/> takes for that.</param>
    private sealed record Draft(string Key, string? After, Teller Who);

    /// <summary>Something for the engine to do.</summary>
    /// <param name="Of">What letters are written in, so that only the last of those that wait is sent.</param>
    private sealed record Step(string Scene, string Label, Action<SceneScript> Edit, string? Of);

    /// <summary>The scene that is written now.</summary>
    [ObservableProperty]
    public partial string? Scene { get; private set; }

    [ObservableProperty]
    public partial string? Notice { get; private set; }

    /// <summary>What the scene has besides its text.</summary>
    [ObservableProperty]
    public partial IReadOnlyList<ScenePart> Around { get; private set; } = [];

    /// <summary>Where the author is.</summary>
    public ScriptRow? Current
    {
        get;
        set
        {
            field = value;
            OnPropertyChanged();
            // The picture shows what is written now.
            switch (value?.Kind)
            {
                case PartKind.Line:
                    Services.Selection.SelectLine(value.Part.Key);
                    break;
                case PartKind.Prompt or PartKind.Option or PartKind.AddOption
                    when Rows.Take(Rows.IndexOf(value) + 1).LastOrDefault(row => row.Kind == PartKind.Prompt) is { } prompt:
                    Services.Selection.SelectLine(prompt.Part.Key.Split('/')[0]);
                    break;
            }
        }
    }

    /// <summary>The author goes on in this row, at this letter; behind the last one with -1.</summary>
    public event Action<ScriptRow, int>? Went;

    public ObservableCollection<ScriptRow> Rows { get; } = [];

    public ScriptViewModel(IEditorServices services)
        : base(services)
    {
        On<SelectionChanged>(_ => Follow());
        On<HistoryTurned>(_ => joins = null);
        On<GameMoved>(_ => Filled?.Invoke());
        On<SubjectBrought>(_ => Arrive());
        On<ProjectChanged>(what =>
        {
            stale = true;
            if (!working)
            {
                // Somebody else did that, or it was taken back: the next letter is a step of its own.
                joins = null;
            }
            outlineStale |= what.Id is not { } id || !IsHere(id);
            Read();
        });
        Follow();
    }

    /// <summary>Whether what has this id is in this scene, so that nothing else can have changed.</summary>
    private bool IsHere(string id) => id != Scene && written["objects"] is JsonArray objects && objects.OfType<JsonObject>().Any(item =>
        (string?)item["id"] == id || item["components"] is JsonArray parts && parts.OfType<JsonObject>().Any(part => (string?)part["id"] == id));

    public IReadOnlyList<CharacterEntry> Characters => outline?.Characters ?? [];

    public string? TitleOf(string? scene) => outline?.Scenes.FirstOrDefault(one => one.Id == scene)?.Title;

    /// <summary>What a person is called at a line.</summary>
    public string NameOf(Teller who) => who.Name.Length > 0 ? who.Name : ColorOf(who, one => one.Name) ?? "";

    /// <summary>What the game would stop at here: a line, the component that asks, or the scene.</summary>
    private string? PlaceOf(ScriptRow row) => row.Kind switch
    {
        PartKind.Title => Scene,
        PartKind.Line => Guid.TryParse(row.Part.Key, out _) && draft?.Key != row.Part.Key ? row.Part.Key : null,
        PartKind.Prompt => row.Part.Key.Split('/')[0],
        _ => null,
    };

    /// <summary>Whether the game stands still when it comes here.</summary>
    public bool Stops(ScriptRow row) => Services.Game.StopsAt(PlaceOf(row));

    /// <summary>Whether the game is here now.</summary>
    public bool IsPlayed(ScriptRow row) => row.Kind != PartKind.Title && Services.Game.IsAt(PlaceOf(row));

    public void ToggleStop(ScriptRow row)
    {
        if (PlaceOf(row) is { } place)
        {
            Services.Game.ToggleStop(place);
        }
    }

    /// <summary>The color of a character, if it has one.</summary>
    public string? ColorOf(Teller who) => ColorOf(who, one => one.Color);

    private string? ColorOf(Teller who, Func<CharacterEntry, string?> what) =>
        Characters.FirstOrDefault(one => who.Character is { } id ? one.Id == id : one.Name == who.Name) is { } known ? what(known) : null;

    private void Follow()
    {
        if (Services.Selection.Scene is not { } scene || scene == Scene)
        {
            if (Scene is null)
            {
                Read();
            }
            return;
        }
        Changing?.Invoke();
        Scene = scene;
        (draft, joins, Current) = (null, null, null);
        Notice = null;
        Rows.Clear();
        (written, script) = ([], new([]));
        (stale, resting) = (true, false);
        rest++;
        Read();
    }

    /// <summary>Reads the scene when nothing is left to do; what the author writes is newer than what is read.</summary>
    private void Read()
    {
        if (reading || working || resting || !stale && Scene is not null)
        {
            return;
        }
        reading = true;
        _ = ReadAsync(Scene, outlineStale ? null : outline);
    }

    private async Task ReadAsync(string? scene, ProjectOutline? known)
    {
        (stale, outlineStale) = (false, false);
        JsonObject? json = null;
        try
        {
            outline = known ?? await Services.Project.OutlineAsync();
            json = scene is null ? null : await Services.Project.WrittenAsync(scene) as JsonObject;
        }
        catch (BridgeException error) when (error.Code == BridgeError.NotFound)
        {
            // It was taken away while this asked.
        }
        catch (Exception error) when (error is BridgeException or ObjectDisposedException)
        {
            // What is shown stays. After a new start of the engine everything is read anew.
            (reading, outlineStale) = (false, true);
            return;
        }
        reading = false;
        if (IsClosed)
        {
            return;
        }
        Changing?.Invoke();
        if (scene != Scene || stale || working || resting)
        {
            stale = true;
            Read();
        }
        else if (scene is null)
        {
            // Whoever has just opened a project begins where the game does.
            if ((outline?.Project?.StartScene ?? (outline?.Scenes is [var one, ..] ? one.Id : null)) is { } first)
            {
                Services.Selection.SelectScene(first);
            }
        }
        else if (json is not null)
        {
            written = json;
            Fill();
            if (arriving == scene)
            {
                arriving = null;
                Go("title", All);
            }
            Arrive();
        }
        else
        {
            (Scene, written, script, outlineStale) = (null, [], new([]), true);
            Rows.Clear();
        }
    }

    /// <summary>Somebody was brought to a line or an option.</summary>
    private void Arrive()
    {
        if (Services.Selection.Take(BuiltInPanels.Script, id => Rows.Any(row => row.Part.Key == id)) is { } subject)
        {
            Go(subject.Id, 0);
        }
    }

    /// <summary>Shows the scene as it is written here. Rows that are still there stay the same.</summary>
    private void Fill()
    {
        script = new SceneScript(written);
        (talk, choice) = (script.Look(PartKind.Line) ?? talk, script.Look(PartKind.Option) ?? choice);
        if (draft is { } line && !script.HasLine(line.Key))
        {
            script.InsertLine(line.After, line.Key, line.Who, "", TalkLook, "");
        }
        var parts = script.Parts();
        var there = parts.Select(part => (part.Key, part.Kind)).ToHashSet();
        var before = new Dictionary<string, ScriptRow>();
        // What is gone goes first: otherwise it would push all others along, and a row that moves loses the keyboard.
        for (var at = Rows.Count - 1; at >= 0; at--)
        {
            if (!there.Contains((Rows[at].Part.Key, Rows[at].Kind)) || !before.TryAdd(Rows[at].Part.Key, Rows[at]))
            {
                Rows.RemoveAt(at);
            }
        }
        for (var at = 0; at < parts.Count; at++)
        {
            var part = parts[at];
            if (before.Remove(part.Key, out var row) && row.Kind == part.Kind)
            {
                row.Take(part);
                // Where somebody writes nothing moves; the others make room for it.
                while (row == Current && Rows[at] != row)
                {
                    Rows.Move(at, Rows.Count - 1);
                }
                if (Rows[at] != row)
                {
                    Rows.Move(Rows.IndexOf(row), at);
                }
            }
            else
            {
                Rows.Insert(at, new ScriptRow(this, part));
            }
        }
        var around = script.Around();
        if (!around.SequenceEqual(Around))
        {
            Around = around;
        }
        Filled?.Invoke();
    }

    /// <summary>Names and colors may be others now.</summary>
    public event Action? Filled;

    /// <summary>
    /// Something is about to change. A box tells a little later what was written in it, and nobody may take
    /// its place before that.
    /// </summary>
    public event Action? Changing;

    /// <summary>Changes the scene here at once, and in the project when it is its turn.</summary>
    private void Edit(string label, Action<SceneScript> edit)
    {
        Changing?.Invoke();
        if (Scene is not { } scene)
        {
            return;
        }
        DropDraft();
        edit(new SceneScript(written));
        joins = null;
        steps.Add(new Step(scene, label, edit, null));
        Fill();
        Work();
    }

    private void DropDraft()
    {
        if (draft is { } line)
        {
            draft = null;
            new SceneScript(written).Remove(line.Key);
        }
    }

    internal void Written(ScriptRow row)
    {
        if (Scene is not { } scene)
        {
            return;
        }
        var key = row.Part.Key;
        if (row.Kind == PartKind.Line && Named(row.Text) is { } named)
        {
            // "Nuri: " at the beginning says who speaks.
            if (draft?.Key != key)
            {
                Edit("speaker", script =>
                {
                    script.Tell(key, named.Who);
                    script.Write(key, named.Said, join: false);
                });
                return;
            }
            draft = draft with { Who = named.Who };
            new SceneScript(written).Tell(key, named.Who);
            Fill();
            row.Text = named.Said;
            return;
        }
        var text = row.Text;
        if (draft is { } line && line.Key == key)
        {
            if (text.Length == 0)
            {
                return;
            }
            var (look, name) = (TalkLook, Words.Get("Template.Dialogue"));
            Edit("line", script => script.InsertLine(line.After, key, line.Who, text, look, name));
            return;
        }
        new SceneScript(written).Write(key, text, join: false);
        Send(scene, $"{key}/text", (script, join) => script.Write(key, text, join));
    }

    internal ConditionViewModel ConditionOf(ScriptRow row) => new(Services, text => row.When = text, row.Leave);

    internal void ConditionWritten(ScriptRow row)
    {
        if (Scene is { } scene)
        {
            var (key, when) = (row.Part.Key, row.When);
            new SceneScript(written).Condition(key, when, join: false);
            Send(scene, $"{key}/when", (script, join) => script.Condition(key, when, join));
        }
    }

    /// <summary>Of all letters that wait only the last ones matter.</summary>
    private void Send(string scene, string of, Action<SceneScript, bool> edit)
    {
        var join = joins == of;
        joins = of;
        if (steps is [.., { Of: { } last } waiting] && last == of && waiting.Scene == scene && (steps.Count > 1 || !working))
        {
            steps[^1] = waiting with { Edit = script => edit(script, join) };
        }
        else
        {
            steps.Add(new Step(scene, "set", script => edit(script, join), of));
        }
        Work();
    }

    internal void Left(ScriptRow row)
    {
        joins = null;
        if (!picking && draft?.Key == row.Part.Key)
        {
            DropDraft();
            Fill();
        }
    }

    /// <summary>Does what waits. The first step stays on the list until it is done.</summary>
    private async void Work()
    {
        if (working)
        {
            return;
        }
        working = true;
        string? mistake = null;
        while (steps is [var step, ..])
        {
            try
            {
                await Services.Commands.DispatchAsync(new ScriptCommand(step.Scene, step.Label, step.Edit));
            }
            catch (BridgeException error)
            {
                mistake = Mistakes.InWords(error);
            }
            catch (ObjectDisposedException)
            {
                steps.Clear();
                break;
            }
            steps.RemoveAt(0);
        }
        Notice = mistake;
        working = false;
        stale = true;
        _ = Rest();
    }

    /// <summary>
    /// What was written is shown already, and to read a long scene takes longer than there is between two
    /// letters. So that waits for the author to pause.
    /// </summary>
    private async Task Rest()
    {
        const int Pause = 150;
        (resting, var turn) = (true, ++rest);
        await Task.Delay(Pause);
        if (turn == rest)
        {
            resting = false;
            Read();
        }
    }

    /// <summary>Whether everything is in the project and shown as it is there.</summary>
    public bool IsSettled => !working && !reading && !stale;

    /// <summary>The character whose name and a colon a text begins with.</summary>
    private (Teller Who, string Said)? Named(string text)
    {
        var colon = text.IndexOf(": ", StringComparison.Ordinal);
        if (colon is <= 0 or > 80)
        {
            return null;
        }
        var name = Words.Fold(text[..colon].Trim());
        return Characters.FirstOrDefault(one => Words.Fold(one.Name) == name) is { } known ? (new Teller(known.Id, ""), text[(colon + 2)..]) : null;
    }

    private double Scale => (outline?.Project?.Resolution is [_, > 0 and var high] ? high : 1080) / 1080.0;

    private double Across => (outline?.Project?.Resolution is [> 0 and var wide, _] ? wide : 1920) / 1920.0;

    private BoxLook TalkLook => talk ?? Look(160, 800, 1600, 220, 2);

    private BoxLook ChoiceLook => choice ?? Look(560, 320, 800, 360, 3);

    private BoxLook Look(double x, double y, double width, double height, int layer) => new(new JsonObject
    {
        ["position"] = new JsonArray(Math.Round(x * Across), Math.Round(y * Scale)),
        ["size"] = new JsonArray(Math.Round(width * Across), Math.Round(height * Scale)),
        ["layer"] = layer,
    }, []);

    private void Go(string key, int at)
    {
        if (Rows.FirstOrDefault(row => row.Part.Key == key) is { } row)
        {
            Go(row, at);
        }
    }

    /// <summary>The author wants to write there.</summary>
    public void Go(ScriptRow row, int at)
    {
        Current = row;
        Went?.Invoke(row, at);
    }

    /// <summary>The next row to write in, or the one before.</summary>
    public ScriptRow? Beside(ScriptRow row, int by)
    {
        var at = Rows.IndexOf(row) + by;
        while (at >= 0 && at < Rows.Count && Rows[at].Kind is PartKind.AddOption)
        {
            at += by;
        }
        return Rows.ElementAtOrDefault(at);
    }

    /// <summary>Begins a new line. Nothing is in the project before something is written there.</summary>
    /// <param name="after">Null is the end, and "" the beginning.</param>
    public void Begin(string? after, Teller? who = null)
    {
        Changing?.Invoke();
        if (Scene is null)
        {
            return;
        }
        DropDraft();
        var lines = Rows.Where(row => row.Kind == PartKind.Line).ToList();
        var before = after is null ? lines.LastOrDefault() : lines.Find(row => row.Part.Key == after);
        draft = new Draft(SceneScript.NewId(), after ?? before?.Part.Key, who ?? before?.Part.Who ?? Teller.Nobody);
        joins = null;
        Fill();
        Go(draft.Key, 0);
    }

    /// <summary>What Enter does: a new line, or another option.</summary>
    public void Enter(ScriptRow row, int start, int end)
    {
        var key = row.Part.Key;
        switch (row.Kind)
        {
            case PartKind.Title:
                Begin("");
                break;
            case PartKind.Line when row.Text.Length == 0:
                // Twice Enter ends what somebody says, as it ends a list elsewhere.
                Tell(row, Teller.Nobody);
                break;
            case PartKind.Line when end >= row.Text.Length && start == end:
                Begin(key);
                break;
            case PartKind.Line:
                var id = SceneScript.NewId();
                Edit("line", script => script.Split(key, id, start, end));
                Go(id, 0);
                break;
            case PartKind.Prompt or PartKind.Option when Beside(row, 1) is { Kind: PartKind.Option } next:
                Go(next.Part.Key, -1);
                break;
            case PartKind.Prompt:
            case PartKind.Option:
                AddOption(row.Kind == PartKind.Option ? key : null);
                break;
            case PartKind.AddOption:
                AddOption(null);
                break;
            case PartKind.Exit:
                Lead(row);
                break;
            case PartKind.End:
                Begin(null);
                break;
        }
    }

    /// <summary>Many lines at once, such as from another program: each becomes a line of its own.</summary>
    public void Paste(ScriptRow row, int start, int end, string text)
    {
        var pieces = text.ReplaceLineEndings("\n").Split('\n').Select(one => one.Trim()).Where(one => one.Length > 0).ToList();
        if (row.Kind != PartKind.Line || pieces.Count == 0)
        {
            return;
        }
        var (key, own) = (row.Part.Key, row.Text);
        (start, end) = (Math.Clamp(start, 0, own.Length), Math.Clamp(end, 0, own.Length));
        var (isNew, after, who) = (draft?.Key == key, draft?.After, row.Part.Who);
        var lines = new List<(string Key, Teller Who, string Text)>();
        for (var at = 0; at < pieces.Count; at++)
        {
            var first = at == 0 ? own[..start] + pieces[at] : pieces[at];
            var whole = at == pieces.Count - 1 ? first + own[end..] : first;
            var (told, rest) = Named(whole) ?? (at == 0 ? who : Teller.Nobody, whole);
            lines.Add((at == 0 ? key : SceneScript.NewId(), told, rest));
        }
        var (look, name) = (TalkLook, Words.Get("Template.Dialogue"));
        Edit("paste", script =>
        {
            var before = after;
            foreach (var line in lines)
            {
                if (line.Key == key && !isNew)
                {
                    script.Tell(key, line.Who);
                    script.Write(key, line.Text, join: false);
                }
                else
                {
                    script.InsertLine(before, line.Key, line.Who, line.Text, look, name);
                }
                before = line.Key;
            }
        });
        Go(lines[^1].Key, lines[^1].Text.Length - (own.Length - end));
    }

    /// <summary>Takes a row away and goes to the one before.</summary>
    public void Remove(ScriptRow row)
    {
        if (row.Kind is not (PartKind.Line or PartKind.Option or PartKind.Exit))
        {
            return;
        }
        var near = Beside(row, -1) is { Kind: not PartKind.Title } before ? before : Beside(row, 1);
        var key = row.Part.Key;
        if (draft?.Key == key)
        {
            DropDraft();
            Fill();
        }
        else
        {
            Edit("remove", script => script.Remove(key));
        }
        if (near is not null && Rows.Contains(near))
        {
            Go(near.Part.Key, -1);
        }
    }

    public void Duplicate(ScriptRow row)
    {
        if (row.Kind is PartKind.Line or PartKind.Option && draft?.Key != row.Part.Key)
        {
            var (key, id, content) = (row.Part.Key, SceneScript.NewId(), SceneScript.NewId());
            Edit("duplicate", script => script.Duplicate(key, id, content));
            Go(id, -1);
        }
    }

    public void Move(ScriptRow row, int by)
    {
        if (row.Kind is PartKind.Line or PartKind.Option && draft?.Key != row.Part.Key && Beside(row, by)?.Kind == row.Kind)
        {
            var key = row.Part.Key;
            Edit("reorder", script => script.Move(key, by));
            Go(key, -1);
        }
    }

    public void Tell(ScriptRow row, Teller who)
    {
        if (row.Kind != PartKind.Line)
        {
            return;
        }
        var key = row.Part.Key;
        if (draft?.Key == key)
        {
            draft = draft with { Who = who };
            new SceneScript(written).Tell(key, who);
            Fill();
        }
        else if (row.Part.Who != who)
        {
            Edit("speaker", script => script.Tell(key, who));
        }
        Go(key, -1);
    }

    /// <summary>The next one of those who speak in this scene, and nobody after them.</summary>
    public void TellNext(ScriptRow row, int by)
    {
        var all = new List<Teller> { Teller.Nobody };
        foreach (var who in Rows.Where(one => one.Kind == PartKind.Line).Select(one => one.Part.Who).Concat(Characters.Select(one => new Teller(one.Id, ""))))
        {
            if (!all.Exists(one => one.Is(who) || who.Is(one)))
            {
                all.Add(who);
            }
        }
        var now = all.FindIndex(one => one.Is(row.Part.Who) || row.Part.Who.Is(one));
        Tell(row, all[(now + by + all.Count) % all.Count]);
    }

    public void AddOption(string? after)
    {
        var (id, content) = (SceneScript.NewId(), SceneScript.NewId());
        Edit("option", script => script.AddOption(after, id, content));
        Go(id, 0);
    }

    /// <summary>Asks the player something at the end of the scene.</summary>
    public void AddChoice()
    {
        if (Rows.FirstOrDefault(row => row.Kind == PartKind.Option) is { } there)
        {
            Go(there.Part.Key, -1);
            return;
        }
        var (id, content, look, name) = (SceneScript.NewId(), SceneScript.NewId(), ChoiceLook, Words.Get("Template.Choice"));
        Edit("choice", script => script.AddChoice(id, content, look, name));
        Go(id, 0);
    }

    /// <summary>Makes a scene in the same chapter whose texts look like those here, and goes there.</summary>
    /// <param name="from">The option or the way out that leads to it; the end of this scene without one.</param>
    public void AddScene(string title, ScriptRow? from, bool leads, bool go)
    {
        if (outline is null)
        {
            return;
        }
        if (Scene is not { } scene || outline.Scenes.FirstOrDefault(one => one.Id == scene)?.Chapter is not { } chapter)
        {
            _ = AddFirst(title);
            return;
        }
        var (id, way, key) = (SceneScript.NewId(), SceneScript.NewId(), from?.Part.Key);
        var add = new JsonObject { ["do"] = "add_scene", ["id"] = id, ["title"] = title, ["chapter"] = chapter };
        outline = outline with { Scenes = [.. outline.Scenes, new SceneEntry(id, title, "", chapter)] };
        Edit("add_scene", script =>
        {
            script.Also((JsonObject)add.DeepClone());
            if (key is not null)
            {
                script.Lead(key, id);
            }
            else if (leads)
            {
                script.AddExit(id, way);
            }
        });
        outlineStale = true;
        if (go)
        {
            arriving = id;
            Services.Selection.SelectScene(id);
        }
        else
        {
            Go(key ?? "end", -1);
        }
    }

    /// <summary>Makes a scene where there is none, and a chapter for it if there is none of those either.</summary>
    private async Task AddFirst(string title)
    {
        try
        {
            if (outline?.Chapters.Count == 0)
            {
                await Services.Commands.DispatchAsync(new EngineCommand(new JsonObject { ["do"] = "add_chapter", ["title"] = Words.Get("Script.NewChapter") }));
            }
            // It is shown because it is the only one.
            await Services.Commands.DispatchAsync(new EngineCommand(new JsonObject { ["do"] = "add_scene", ["title"] = title }));
        }
        catch (BridgeException error)
        {
            Notice = Mistakes.InWords(error);
        }
        catch (ObjectDisposedException)
        {
            // The project was closed meanwhile.
        }
    }

    /// <summary>Goes to the scene that a row leads to.</summary>
    public void GoTo(ScriptRow row)
    {
        if (row.Part.To is { } to)
        {
            Services.Selection.SelectScene(to);
        }
        else if (row.Kind is PartKind.Option)
        {
            Lead(row);
        }
    }

    private void GoBeside(int by)
    {
        var scenes = outline?.Scenes ?? [];
        var order = outline?.Chapters.SelectMany(chapter => scenes.Where(scene => scene.Chapter == chapter.Id)).ToList() ?? [];
        if (order.ElementAtOrDefault(order.FindIndex(one => one.Id == Scene) + by) is { } next)
        {
            Services.Selection.SelectScene(next.Id);
        }
    }

    public void Select(ScenePart part) => Services.Selection.SelectObject(part.Object);

    /// <summary>What the keys of the editor do here.</summary>
    public bool Can(string what) => what is "menu" or "move-up" or "move-down" or "duplicate" or "remove" or "follow" or "scene-new" or "scene-next" or "scene-before";

    public void Do(string what)
    {
        switch (what)
        {
            case "scene-new":
                AddScene(Words.Get("Script.NewScene"), null, leads: false, go: true);
                break;
            case "scene-next":
                GoBeside(1);
                break;
            case "scene-before":
                GoBeside(-1);
                break;
            default:
                if (Current is { } row && Rows.Contains(row))
                {
                    Do(row, what);
                }
                break;
        }
    }

    private void Do(ScriptRow row, string what)
    {
        switch (what)
        {
            case "move-up":
                Move(row, -1);
                break;
            case "move-down":
                Move(row, 1);
                break;
            case "remove":
                Remove(row);
                break;
            case "duplicate":
                Duplicate(row);
                break;
            case "menu":
                Offer(row);
                break;
            case "follow":
                GoTo(row);
                break;
        }
    }

    /// <summary>Lets the author choose. A line that is still empty waits for that.</summary>
    private void Pick(string hint, Func<string, IEnumerable<PaletteItem>> find, Action? none = null)
    {
        picking = true;
        Services.Events.Publish(new PickAsked(new ChoiceList(Words.Get(hint), query => find(query).Select(item => item with
        {
            Run = () =>
            {
                picking = false;
                item.Run();
            },
        }), () =>
        {
            picking = false;
            none?.Invoke();
        })));
    }

    private static PaletteItem Item(string icon, string name, string detail, Action run) => new(icon, name, detail, "", run);

    private static bool Fits(string name, string query) =>
        Words.Fold(query).Split(' ', StringSplitOptions.RemoveEmptyEntries).All(word => Words.Fold(name).Contains(word, StringComparison.Ordinal));

    /// <summary>Everything that can stand here, or be done with what stands here.</summary>
    /// <param name="slash">Whether it was asked for with a slash, which is written when nothing is chosen.</param>
    public void Offer(ScriptRow row, bool slash = false) => Pick("Script.Menu", query => Offers(row, query), slash ? () =>
    {
        Go(row.Part.Key, -1);
        row.Text += "/";
    }
    : () => Go(row.Part.Key, -1));

    private IEnumerable<PaletteItem> Offers(ScriptRow row, string query)
    {
        var items = new List<PaletteItem>();
        var line = row.Kind == PartKind.Line ? row : null;
        void Add(string icon, string key, string detail, Action run) => items.Add(Item(icon, Words.Get(key), detail, run));
        if (line is not null)
        {
            if (line.Part.Who.Character is { } id && Characters.FirstOrDefault(one => one.Id == id) is { } known)
            {
                items.AddRange(known.Expressions.Select(face => Item("UserEdit", face, Words.Get("Script.Expression"), () => Express(line, face))));
            }
            items.AddRange(Characters.Select(one => Item("Person", one.Name, Words.Get("Script.Speaker"), () => Tell(line, new Teller(one.Id, "")))));
            Add("Book", "Script.Narration", Words.Get("Script.NarrationAbout"), () => Tell(line, Teller.Nobody));
            if (draft?.Key != line.Part.Key)
            {
                items.AddRange((outline?.Chats ?? []).Where(one => one.Id != line.Part.Chat)
                    .Select(one => Item("Chat", Words.Get("Script.Chat", one.Name), Words.Get("Script.ChatAbout"), () => Chat(line, one.Id))));
                if (line.Part.Chat is null)
                {
                    Add("Chat", "Script.NewChat", Words.Get("Script.ChatAbout"), () => AddChat(line));
                }
                else
                {
                    Add("Chat", "Script.NoChat", Words.Get("Script.NoChatAbout"), () => Chat(line, null));
                }
            }
        }
        if (row.Kind == PartKind.Option)
        {
            Add("Jump", "Script.Leads", TitleOf(row.Part.To) ?? "", () => Lead(row));
        }
        if (row.Kind is PartKind.Option or PartKind.Exit)
        {
            if (row.Part.When is null)
            {
                Add("Cond", "Script.AddCondition", "", () => SetCondition(row, ""));
            }
            else
            {
                Add("Cond", "Script.RemoveCondition", row.Part.When, () => SetCondition(row, null));
            }
        }
        if (Scene is { } scene && PlaceOf(row) is { } place)
        {
            items.AddRange(GameViewModel.OffersFor(Services, scene, place == scene ? null : place)
                .Select(one => Item(one.Icon, one.Name, "", () =>
                {
                    Go(row.Part.Key, -1);
                    one.Run?.Invoke();
                })));
        }
        Add("Choice", "Script.Choice", Words.Get("Script.ChoiceAbout"), AddChoice);
        Add("Jump", "Script.Exit", Words.Get("Script.ExitAbout"), Leave);
        Add("Image", "Script.AddScene", "", () => AddScene(Words.Get("Script.NewScene"), null, leads: false, go: true));
        if (row.Kind is PartKind.Line or PartKind.Option && row.Text.Length > 0)
        {
            Add("Up", "Action.move-up", "", () => Move(row, -1));
            Add("Down", "Action.move-down", "", () => Move(row, 1));
            Add("Plus", "Action.duplicate", "", () => Duplicate(row));
        }
        if (row.Kind is PartKind.Line or PartKind.Option or PartKind.Exit)
        {
            Add("Trash", "Action.remove", "", () => Remove(row));
        }
        var name = query.Trim();
        var fitting = items.Where(item => Fits(item.Name, query));
        return line is null || name.Length == 0 || Characters.Any(one => Words.Fold(one.Name) == Words.Fold(name)) ? fitting
            : fitting.Append(Item("Plus", Words.Get("Script.NewCharacter", name), "", () => AddCharacter(line, name)));
    }

    /// <summary>What the conversation of a line is called.</summary>
    public string ChatOf(ScriptPart part) => outline?.Chats.FirstOrDefault(one => one.Id == part.Chat)?.Name ?? "";

    /// <summary>From this line on it is written on the phone, or said as usual again.</summary>
    public void Chat(ScriptRow row, string? chat)
    {
        if (row.Kind == PartKind.Line && draft?.Key != row.Part.Key)
        {
            Chat(row, chat, null);
        }
    }

    private void Chat(ScriptRow row, string? chat, JsonObject? make)
    {
        var (key, id, name) = (row.Part.Key, SceneScript.NewId(), Words.Get(chat is null ? "Script.Talk" : "Script.Messages"));
        Edit("chat", script =>
        {
            if (make is not null)
            {
                script.Also((JsonObject)make.DeepClone());
            }
            script.Chat(key, chat, id, name);
        });
        Go(key, -1);
    }

    /// <summary>Somebody new writes.</summary>
    private void AddChat(ScriptRow row)
    {
        var id = SceneScript.NewId();
        // Mostly it is called like who writes.
        var known = (outline?.Chats ?? []).Select(one => one.Name);
        var name = Cast.CharacterSheet.Free(row.Part.Who.IsNobody ? Words.Get("Chats.Called") : NameOf(row.Part.Who), known);
        if (outline is not null)
        {
            outline = outline with { Chats = [.. outline.Chats, new ChatEntry(id, name, null)] };
        }
        outlineStale = true;
        Chat(row, id, new JsonObject { ["do"] = "add_chat", ["id"] = id, ["name"] = name });
    }

    /// <summary>Only who speaks.</summary>
    public void OfferTellers(ScriptRow row) => Pick("Script.Speaker", query =>
    {
        var name = query.Trim();
        var all = Characters.Select(one => Item("Person", one.Name, "", () => Tell(row, new Teller(one.Id, ""))))
            .Append(Item("Book", Words.Get("Script.Narration"), Words.Get("Script.NarrationAbout"), () => Tell(row, Teller.Nobody)))
            .Where(item => Fits(item.Name, query));
        return name.Length == 0 || Characters.Any(one => Words.Fold(one.Name) == Words.Fold(name)) ? all
            : all.Append(Item("Plus", Words.Get("Script.NewCharacter", name), "", () => AddCharacter(row, name)));
    }, () => Go(row.Part.Key, -1));

    /// <summary>Only the faces of who speaks.</summary>
    public void OfferExpressions(ScriptRow row) => Pick("Script.Expression", query =>
        (Characters.FirstOrDefault(one => one.Id == row.Part.Who.Character)?.Expressions ?? [])
            .Select(face => Item("UserEdit", face, "", () => Express(row, face)))
            .Append(Item("UserEdit", Words.Get("Script.NoExpression"), "", () => Express(row, "")))
            .Where(item => Fits(item.Name, query)), () => Go(row.Part.Key, -1));

    private void Express(ScriptRow row, string face)
    {
        var key = row.Part.Key;
        if (draft?.Key != key)
        {
            Edit("expression", script => script.Express(key, face));
        }
        Go(key, -1);
    }

    private void SetCondition(ScriptRow row, string? when)
    {
        var key = row.Part.Key;
        Edit("condition", script => script.Condition(key, when, join: false));
        // A new one is empty, and whoever asked for it wants to choose it now.
        Go(key, when is null ? -1 : InCondition);
    }

    /// <summary>Somebody new says this line.</summary>
    private void AddCharacter(ScriptRow row, string name)
    {
        var (id, key) = (SceneScript.NewId(), row.Part.Key);
        if (outline is not null)
        {
            outline = outline with { Characters = [.. outline.Characters, new CharacterEntry(id, name, "", null, [])] };
        }
        outlineStale = true;
        var add = new JsonObject { ["do"] = "add_file", ["id"] = id, ["kind"] = "character", ["name"] = name };
        if (draft is { } line && line.Key == key)
        {
            // The line is not there yet, but who will say it is.
            Edit("add_file", script => script.Also((JsonObject)add.DeepClone()));
            Begin(line.After, new Teller(id, ""));
            return;
        }
        Edit("add_file", script =>
        {
            script.Also((JsonObject)add.DeepClone());
            script.Tell(key, new Teller(id, ""));
        });
        Go(key, -1);
    }

    /// <summary>Chooses where a row leads to.</summary>
    public void Lead(ScriptRow row) => Targets(row.Kind == PartKind.Option, to =>
    {
        var key = row.Part.Key;
        Edit("link", script => script.Lead(key, to));
        Go(key, -1);
    }, title => AddScene(title, row, leads: true, go: false), () => Go(row.Part.Key, -1));

    /// <summary>Chooses with which scene the story goes on.</summary>
    public void Leave() => Targets(false, to =>
    {
        var id = SceneScript.NewId();
        Edit("link", script => script.AddExit(to!, id));
        Go("end", -1);
    }, title => AddScene(title, null, leads: true, go: false), () => Go("end", -1));

    private void Targets(bool none, Action<string?> choose, Action<string> make, Action? back) => Pick("Script.Target", query =>
    {
        var chapters = outline?.Chapters.ToDictionary(chapter => chapter.Id, chapter => chapter.Title) ?? [];
        var title = query.Trim();
        var all = (outline?.Scenes ?? []).Where(scene => scene.Id != Scene && Fits(scene.Title, query))
            .Select(scene => Item("Image", scene.Title, chapters.GetValueOrDefault(scene.Chapter) ?? "", () => choose(scene.Id)));
        if (none && title.Length == 0)
        {
            all = all.Prepend(Item("Down", Words.Get("Script.GoesOn"), "", () => choose(null)));
        }
        return all.Append(Item("Plus", title.Length > 0 ? Words.Get("Script.NewSceneCalled", title) : Words.Get("Script.AddScene"), "",
            () => make(title.Length > 0 ? title : Words.Get("Script.NewScene"))));
    }, back);
}
