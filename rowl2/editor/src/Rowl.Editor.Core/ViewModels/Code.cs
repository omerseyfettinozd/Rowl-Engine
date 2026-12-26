// SPDX-License-Identifier: FSL-1.1-MIT
using System.ComponentModel;
using System.Text.Json.Nodes;
using CommunityToolkit.Mvvm.ComponentModel;
using Rowl.Bridge;
using Rowl.Editor.Core.Commands;
using Rowl.Editor.Core.Models;
using Rowl.Editor.Core.Panels;
using Rowl.Editor.Core.Script;
using Rowl.Editor.Core.Services;

namespace Rowl.Editor.Core.ViewModels;

/// <summary>A long text that somebody writes in the control of their platform.</summary>
public interface ILongText : INotifyPropertyChanged
{
    string Text { get; set; }

    string Label { get; }

    /// <summary>Somebody has gone somewhere else; what comes next is a step of its own.</summary>
    void Leave();
}

/// <summary>The text of a script with what is not right in it.</summary>
public sealed partial class CodeText(CodeViewModel panel) : ObservableObject, ILongText
{
    private bool taking;

    [ObservableProperty]
    public partial string Text { get; set; } = "";

    /// <summary>What is not right, line by line.</summary>
    [ObservableProperty]
    public partial IReadOnlyList<ScriptMistake> Mistakes { get; internal set; } = [];

    public string Label => panel.Selected?.Name ?? "";

    /// <summary>Somebody wants to be brought to a line, counted from one, and maybe to write there.</summary>
    public event Action<int, bool>? Went;

    /// <summary>Something is to be written where the caret is.</summary>
    public event Action<string>? Inserted;

    public CodeWords? WordsAt(int caret, bool isAsked = false) => panel.Help?.At(Text, caret, isAsked);

    public void Leave() => panel.Leave();

    public void Go(int line, bool write = true) => Went?.Invoke(line, write);

    public void Insert(string text) => Inserted?.Invoke(text);

    /// <summary>Takes what the project has.</summary>
    internal void Take(string text)
    {
        taking = true;
        Text = text;
        taking = false;
    }

    partial void OnTextChanged(string value)
    {
        if (!taking)
        {
            panel.Write(value);
        }
    }
}

/// <summary>The scripts of the game: files that many scenes can use, and what is written in a single scene.</summary>
public sealed partial class CodeViewModel : PanelViewModel, IDoes
{
    private static readonly TimeSpan Pause = TimeSpan.FromMilliseconds(200);
    private static readonly System.Buffers.SearchValues<char> Forbidden = System.Buffers.SearchValues.Create("/\\:*?\"<>|");
    private const int Rest = 1500;
    private const string Prefix = "asset:";
    private const string Folder = "asset:scripts/";
    private const string Component = "rowl.script";

    private (string About, string Text)? waiting;
    private string? joins;
    private string? unwritten;
    private string? wanted;
    private int? line;
    private string? project;
    private bool writing;
    private int turn;
    private int lines;
    private long last;

    [ObservableProperty]
    public partial IReadOnlyList<ScriptEntry> Scripts { get; private set; } = [];

    [ObservableProperty]
    public partial ScriptEntry? Selected { get; private set; }

    [ObservableProperty]
    public partial string? Notice { get; private set; }

    /// <summary>Everything is written, read and looked at.</summary>
    [ObservableProperty]
    public partial bool IsSettled { get; private set; }

    public CodeViewModel(IEditorServices services)
        : base(services)
    {
        Code = new CodeText(this);
        Blocks = new BlocksViewModel(this, services);
        ShowsBlocks = services.Settings?.Now.WritesCode != true;
        On<ProjectChanged>(_ => Later(Pause));
        On<HistoryTurned>(_ => joins = null);
        On<ScriptChosen>(what => Go(what.Script.About, what.Script.Line));
        if (services.Selection.Script is { } script)
        {
            (wanted, line) = (script.About, script.Line);
        }
        Later(TimeSpan.Zero);
    }

    public CodeText Code { get; }

    /// <summary>The same script for whoever does not write code.</summary>
    public BlocksViewModel Blocks { get; }

    /// <summary>Whether the script is seen as blocks and not as text.</summary>
    [ObservableProperty]
    public partial bool ShowsBlocks { get; private set; }

    /// <summary>Shows the script the other way, now and the next time.</summary>
    /// <param name="isWanted">Somebody chose it, and wants it so the next time too.</param>
    public void ShowBlocks(bool blocks, bool isWanted = true)
    {
        if (ShowsBlocks != blocks)
        {
            ShowsBlocks = blocks;
            if (isWanted)
            {
                Services.Settings?.Change(now => now with { WritesCode = !blocks });
            }
            Leave();
            // Blocks are only read while somebody sees them.
            Later(TimeSpan.Zero);
        }
    }

    /// <summary>Goes to a line of the text, or to the block that it is.</summary>
    public void GoTo(int to)
    {
        if (ShowsBlocks && Blocks.Broken is null)
        {
            Blocks.Go(to);
        }
        else
        {
            ShowBlocks(false, isWanted: false);
            Code.Go(to);
        }
    }

    /// <summary>What can be written in a script; null until the engine has said it.</summary>
    internal CodeHelp? Help { get; private set; }

    /// <summary>Only the control can do this: <c>rename</c>.</summary>
    public event Action<string>? Asked;

    public Func<string, string> KeysOf => Services.KeysOf;

    public static string NameOf(ScriptEntry script) =>
        script.Asset is null ? $"{script.Place} · {script.Name}" : Path.GetFileNameWithoutExtension(script.Name);

    /// <summary>Where it runs.</summary>
    public static string UseOf(ScriptEntry script) => script.Asset is null ? ""
        : script.IsEverywhere ? Words.Get("Code.IsEverywhere") : script.Uses == 0 ? Words.Get("Code.Unused") : Words.Get("Code.Used", script.Uses);

    /// <summary>All scripts, to go to one where there is no room for a list.</summary>
    public IReadOnlyList<Offer> Choices() =>
        [.. Scripts.Select(one => new Offer(one.About == Selected?.About ? "Check" : one.Asset is null ? "Image" : "Code", NameOf(one), "", () => Go(one.About)))];

    // --- What there is ---

    private async void Later(TimeSpan pause)
    {
        var own = ++turn;
        IsSettled = false;
        if (pause > TimeSpan.Zero)
        {
            await Task.Delay(pause);
        }
        // What is being written comes first, and changes the project once more.
        if (own != turn || IsClosed || writing || Blocks.IsSending)
        {
            return;
        }
        try
        {
            await ReadAsync(own);
        }
        catch (BridgeException error)
        {
            Notice = Mistakes.InWords(error);
            if (own == turn)
            {
                // Nobody is brought to a script later that could not be opened now.
                (wanted, line, IsSettled) = (null, null, true);
            }
        }
        catch (ObjectDisposedException)
        {
        }
    }

    private async Task ReadAsync(int own)
    {
        var scripts = await Services.Project.ScriptsAsync();
        var there = scripts.FirstOrDefault(one => one.About == wanted) ?? scripts.FirstOrDefault(one => one.About == Selected?.About);
        there ??= scripts.Count > 0 ? scripts[0] : null;
        var text = there is null ? "" : await Services.Project.ScriptTextAsync(there.About);
        var mistakes = there is null ? [] : await Services.Project.CheckScriptAsync(text);
        var blocks = there is not null && ShowsBlocks ? await Services.Project.BlocksAsync(text) : null;
        var help = new CodeHelp(await Services.Project.ScriptNamesAsync(), await VariablesAsync(), await SoundsAsync());
        project ??= (await Services.Project.OutlineAsync()).Project?.Id;
        if (own != turn || IsClosed)
        {
            return;
        }
        var isOther = there?.About != Selected?.About;
        Help = help;
        Scripts = Scripts.SequenceEqual(scripts) ? Scripts : scripts;
        Selected = there;
        // What could not be written is still there to be written again.
        if (unwritten != there?.About)
        {
            unwritten = null;
            Code.Take(text);
        }
        if (isOther)
        {
            joins = null;
            Blocks.Reset();
            Code.Go(1, false);
        }
        Code.Mistakes = mistakes;
        if (blocks is not null && unwritten is null && ShowsBlocks)
        {
            Blocks.Take(text, blocks);
        }
        if (there is not null && there.About == wanted)
        {
            wanted = null;
            if (line is { } to)
            {
                line = null;
                GoTo(to);
            }
        }
        IsSettled = true;
    }

    private async Task<IReadOnlyList<CodeWord>> VariablesAsync()
    {
        try
        {
            var file = await Services.Project.WrittenAsync("file:variables.json");
            return [.. (file?["variables"] as JsonArray ?? []).OfType<JsonObject>()
                .Select(one => new CodeWord((string?)one["name"] ?? "", (string?)one["description"] ?? "")).Where(one => one.Text.Length > 0)];
        }
        catch (BridgeException error) when (error.Code == BridgeError.NotFound)
        {
            return [];
        }
    }

    private async Task<IReadOnlyList<string>> SoundsAsync() =>
        [.. (await Services.Project.AssetsAsync()).Where(one => one.Kind == "audio").Select(one => one.Asset[Prefix.Length..])];

    /// <summary>Opens a script, and goes to a line of it.</summary>
    public void Go(string about, int? to = null)
    {
        if (about == Selected?.About && IsSettled)
        {
            if (to is { } there)
            {
                GoTo(there);
            }
            return;
        }
        (wanted, line, joins) = (about, to, null);
        Later(TimeSpan.Zero);
    }

    // --- Writing ---

    internal void Leave() => joins = null;

    /// <summary>The text is about to change: what was asked about the old one does not count any more.</summary>
    internal void Hold()
    {
        turn++;
        IsSettled = false;
    }

    /// <summary>Nothing came of it.</summary>
    internal void Look() => Later(TimeSpan.Zero);

    /// <summary>Takes the text that blocks were made into.</summary>
    internal void Put(string about, string text)
    {
        if (about == Selected?.About)
        {
            Code.Take(text);
        }
        waiting = (about, text);
        _ = WriteAsync();
    }

    /// <summary>A part of a scene that only changes variables does that without a script.</summary>
    internal async Task MakeSimpleAsync(string id)
    {
        await WrittenAsync();
        try
        {
            // Only what is written by now counts.
            if (Selected is not { Scene: { } scene } script || script.Id != id || (await Services.Project.BlocksAsync(await Services.Project.ScriptTextAsync(script.About))).Ops is not { } ops || (await Services.Project.SceneAsync(scene)).Objects.FirstOrDefault(one => one.Components.Any(part => part.Id == id)) is not { } item)
            {
                return;
            }
            await RunAsync(new JsonObject
            {
                ["do"] = "many",
                ["label"] = "simplify_script",
                ["commands"] = new JsonArray(
                    new JsonObject { ["do"] = "add_component", ["object"] = item.Id, ["component"] = new JsonObject { ["type"] = "rowl.set_variables", ["data"] = new JsonObject { ["ops"] = ops } } },
                    new JsonObject { ["do"] = "remove", ["ids"] = new JsonArray(id) }),
            });
        }
        catch (Exception error) when (error is BridgeException or ObjectDisposedException)
        {
            Notice = error is BridgeException told ? Mistakes.InWords(told) : null;
        }
    }

    internal void Write(string text)
    {
        if (Selected is not { } script)
        {
            return;
        }
        // An answer that is on its way does not know this yet.
        turn++;
        waiting = (script.About, text);
        _ = WriteAsync();
    }

    private async Task WriteAsync()
    {
        if (writing)
        {
            return;
        }
        (writing, IsSettled) = (true, false);
        while (waiting is var (about, text))
        {
            waiting = null;
            // A new line and a rest begin a new step, so that taking one back does not take everything.
            var (now, count) = (Environment.TickCount64, text.Count('\n'));
            var isSame = joins == about && count == lines && now - last < Rest;
            (joins, lines, last) = (about, count, now);
            var isWritten = await RunAsync(about.StartsWith(Prefix, StringComparison.Ordinal)
                ? new JsonObject { ["do"] = "write_script", ["asset"] = about, ["text"] = text, ["join"] = isSame }
                : new JsonObject { ["do"] = "set", ["target"] = about, ["path"] = "/data/code", ["value"] = text, ["join"] = isSame });
            unwritten = isWritten ? null : about;
        }
        writing = false;
        Later(Pause);
    }

    private async Task<bool> RunAsync(JsonObject command)
    {
        try
        {
            await Services.Commands.DispatchAsync(new EngineCommand(command));
            Notice = null;
            return true;
        }
        catch (Exception error) when (error is BridgeException or ObjectDisposedException)
        {
            Notice = error is BridgeException told ? Mistakes.InWords(told) : null;
            return false;
        }
    }

    // --- What can be done ---

    /// <summary>What is written goes into the file before something happens to it.</summary>
    private async Task WrittenAsync()
    {
        while (writing || Blocks.IsSending)
        {
            await Task.Delay(10);
        }
    }

    /// <summary>Makes a script with the functions that the engine calls, and what they are for.</summary>
    public async Task AddAsync()
    {
        await WrittenAsync();
        var name = Words.Get("Code.NewName");
        HashSet<string?> there;
        try
        {
            there = (await Services.Project.ScriptsAsync()).Select(one => one.Asset).ToHashSet(StringComparer.OrdinalIgnoreCase);
        }
        catch (Exception error) when (error is BridgeException or ObjectDisposedException)
        {
            Notice = error is BridgeException told ? Mistakes.InWords(told) : null;
            return;
        }
        string Of(int number) => $"{Folder}{name}{(number > 1 ? $"-{number}" : "")}.luau";
        var asset = Of(Enumerable.Range(1, there.Count + 1).First(number => !there.Contains(Of(number))));
        if (await RunAsync(new JsonObject { ["do"] = "write_script", ["asset"] = asset, ["text"] = Words.Get("Code.NewText") }))
        {
            Go(asset);
        }
    }

    /// <param name="name">Without the ending, which stays.</param>
    public async Task RenameAsync(string name)
    {
        name = name.Trim().Trim('/', '.');
        if (Selected is not { Asset: { } asset } script || name.Length == 0 || name == NameOf(script))
        {
            return;
        }
        if (name.AsSpan().ContainsAny(Forbidden))
        {
            Notice = Words.Get("Assets.BadName");
            return;
        }
        var to = asset[..(asset.LastIndexOf('/') + 1)] + name + Path.GetExtension(asset);
        await WrittenAsync();
        wanted = to;
        if (!await RunAsync(new JsonObject { ["do"] = "move_asset", ["from"] = asset, ["to"] = to }) && wanted == to)
        {
            wanted = null;
        }
    }

    /// <summary>The scene that somebody works on runs the script from now on.</summary>
    public async Task UseHereAsync()
    {
        if (Selected is { Asset: { } asset } script && Services.Selection.Scene is { } scene)
        {
            await RunAsync(new JsonObject
            {
                ["do"] = "add_object",
                ["scene"] = scene,
                ["name"] = NameOf(script),
                ["components"] = new JsonArray(new JsonObject { ["type"] = Component, ["data"] = new JsonObject { ["file"] = asset } }),
            });
        }
    }

    public IReadOnlyList<Offer> Offers()
    {
        var offers = new List<Offer> { new("Plus", Words.Get("Code.Add"), "", () => _ = AddAsync()) };
        if (Selected is not { } script)
        {
            return offers;
        }
        offers.Add(new Offer("Sparkle", Words.Get("Code.Insert"), "menu", PickBeginning));
        if (script.Asset is { } asset)
        {
            if (Services.Selection.Scene is not null)
            {
                offers.Add(new Offer("Stage", Words.Get("Code.UseHere"), "", () => _ = UseHereAsync()));
            }
            if (project is { } own)
            {
                offers.Add(new Offer(script.IsEverywhere ? "Check" : "Globe", Words.Get(script.IsEverywhere ? "Code.NotEverywhere" : "Code.Everywhere"), "", () => _ = RunAsync(
                    new JsonObject { ["do"] = "set", ["target"] = own, ["path"] = "/script", ["value"] = script.IsEverywhere ? null : asset })));
            }
            offers.Add(new Offer("Edit", Words.Get("Action.rename"), "rename", () => Asked?.Invoke("rename")));
            offers.Add(new Offer("Search", Words.Get("Assets.Uses"), "", () => ShowUses(script)));
            offers.Add(new Offer("Trash", Words.Get("Code.Remove", NameOf(script)), "", () => _ = RemoveAsync(asset), IsDanger: true));
        }
        else
        {
            offers.Add(new Offer("Image", Words.Get("Code.ToScene"), "", ShowScene));
        }
        return offers;
    }

    private async Task RemoveAsync(string asset)
    {
        await WrittenAsync();
        await RunAsync(new JsonObject { ["do"] = "remove_assets", ["assets"] = new JsonArray(asset) });
    }

    private async void ShowUses(ScriptEntry script)
    {
        try
        {
            await UsesList.ShowAsync(Services, script.About, NameOf(script), () => IsClosed);
        }
        catch (Exception error) when (error is BridgeException or ObjectDisposedException)
        {
            Notice = error is BridgeException told ? Mistakes.InWords(told) : null;
        }
    }

    private void ShowScene()
    {
        Services.Selection.SelectScene(Selected?.Scene);
        Services.Events.Publish(new PanelAsked(BuiltInPanels.Scene));
    }

    /// <summary>Lists what the engine can do in words, and writes it into the script.</summary>
    public void PickBeginning()
    {
        if (!ShowsBlocks)
        {
            PickCode();
        }
        else if (Blocks.Lines.Count > 0)
        {
            Blocks.Add(Blocks.Selected ?? Blocks.Lines[^1], isInside: false);
        }
    }

    private void PickCode() => Services.Events.Publish(new PickAsked(new ChoiceList(
        Words.Get("Code.InsertHint"),
        query => CodeHelp.Beginnings.Where(one => Words.Fold(one.About + one.Text).Contains(Words.Fold(query.Trim()), StringComparison.Ordinal))
            .Select(one => new PaletteItem("Code", one.About, one.Text.Trim().Split('\n')[0], "", () => Code.Insert(one.Text))),
        () => { })));

    public bool Can(string what) => (ShowsBlocks && Blocks.Can(what)) || what switch
    {
        "menu" => Selected is not null,
        "rename" => Selected?.Asset is not null,
        _ => false,
    };

    public void Do(string what)
    {
        if (ShowsBlocks && Blocks.Can(what))
        {
            Blocks.Do(what);
        }
        else if (Can(what))
        {
            if (what == "menu")
            {
                PickBeginning();
            }
            else
            {
                Asked?.Invoke(what);
            }
        }
    }
}
