// SPDX-License-Identifier: FSL-1.1-MIT
using System.Collections.ObjectModel;
using System.Text.Json.Nodes;
using CommunityToolkit.Mvvm.ComponentModel;
using Rowl.Bridge;
using Rowl.Editor.Core.Blocks;
using Rowl.Editor.Core.Models;
using Rowl.Editor.Core.Panels;
using Rowl.Editor.Core.Services;

namespace Rowl.Editor.Core.ViewModels;

/// <summary>Has sentences whose parts can be written in and chosen.</summary>
public abstract partial class PhraseHost(IEditorServices services) : ObservableObject
{
    protected IEditorServices Services { get; } = services;

    protected BlockSheet? Sheet { get; set; }

    /// <summary>What is wrong with what somebody wrote; it is not kept until that is right.</summary>
    [ObservableProperty]
    public partial string? Notice { get; protected set; }

    /// <summary>The scene whose objects are meant.</summary>
    protected virtual string? Scene => Services.Selection.Scene;

    /// <summary>Takes what is written in a box.</summary>
    /// <returns>Whether it can stand there.</returns>
    public bool Write(string at, string text)
    {
        if (Sheet?.Write(at, text) != true)
        {
            return false;
        }
        Changed(isWriting: true);
        return true;
    }

    /// <summary>Somebody has gone somewhere else; what comes next is a step of its own.</summary>
    public virtual void Leave()
    {
    }

    /// <summary>Lists what can stand at a place.</summary>
    public async Task PickAsync(string at, string label)
    {
        if (Sheet is not { } sheet || await FactsAsync() is not { } facts)
        {
            return;
        }
        if (!ReferenceEquals(sheet, Sheet))
        {
            return;
        }
        Ask(label, query => sheet.Choices(at, facts, query), sheet);
    }

    /// <param name="sheet">What the choices are for; nothing happens if there is another one by then.</param>
    protected void Ask(string label, Func<string, IEnumerable<BlockChoice>> choices, BlockSheet sheet) => Services.Events.Publish(new PickAsked(new ChoiceList(
        label,
        query => choices(query).Where(one => Words.Fold($"{one.Name} {one.Detail}").Contains(Words.Fold(query.Trim()), StringComparison.Ordinal))
            .Select(one => new PaletteItem(one.Icon, one.Name, one.Detail, "", () =>
            {
                if (ReferenceEquals(sheet, Sheet))
                {
                    one.Run();
                    Changed(isWriting: false);
                }
            })),
        () => { })));

    protected abstract void Changed(bool isWriting);

    /// <summary>A variable with the name that it has where the sentences are.</summary>
    protected virtual BlockVariable Called(BlockVariable variable) => variable;

    /// <summary>What the project has now. It is asked only when somebody wants to choose.</summary>
    private async Task<BlockFacts?> FactsAsync()
    {
        try
        {
            var project = Services.Project;
            var abouts = new Dictionary<string, string>();
            try
            {
                var file = await project.WrittenAsync("file:variables.json");
                foreach (var one in (file?["variables"] as JsonArray ?? []).OfType<JsonObject>())
                {
                    abouts[(string?)one["name"] ?? ""] = (string?)one["description"] ?? "";
                }
            }
            catch (BridgeException error) when (error.Code == BridgeError.NotFound)
            {
            }
            var variables = (await project.OutlineAsync()).Variables.Where(one => BlockSheet.IsName(one.Name)).Select(one => new BlockVariable(one.Name, one.Type, abouts.GetValueOrDefault(one.Name, "")));
            var sounds = (await project.AssetsAsync()).Where(one => one.Kind == "audio").Select(one => one.Asset["asset:".Length..]);
            var objects = Scene is { } scene ? (await project.SceneAsync(scene)).Objects.Select(one => one.Name).Distinct() : [];
            var fields = (await project.TypesAsync()).Where(kind => kind.Type.StartsWith("rowl.", StringComparison.Ordinal)).SelectMany(kind => kind.Fields
                .Where(field => field.Type is "float" or "int" or "bool" or "vec2" or "color" or "string" or "enum" || field.Type.StartsWith("asset:", StringComparison.Ordinal))
                .Select(field => new BlockField($"{kind.Type["rowl.".Length..]}.{field.Name}", $"{Words.Get(kind.Label)}: {(field.Label is { } label ? Words.Get(label) : field.Name)}", field.Type)));
            return new BlockFacts([.. variables.Select(Called)], await project.ScriptNamesAsync(), [.. sounds], [.. objects], [.. fields]);
        }
        catch (Exception error) when (error is BridgeException or ObjectDisposedException)
        {
            Notice = error is BridgeException told ? Mistakes.InWords(told) : null;
            return null;
        }
    }
}

/// <summary>A row that is seen. It stays while what it says changes, so that nobody loses the place they write at.</summary>
public sealed class BlockLine(BlockRow row)
{
    public BlockRow Row { get; private set; } = row;

    public bool IsOpen { get; internal set; } = true;

    /// <summary>What is wrong in this line of the text.</summary>
    public ScriptMistake? Mistake { get; internal set; }

    public event Action? Changed;

    internal void Take(BlockRow row, bool isOpen, ScriptMistake? mistake)
    {
        (Row, IsOpen, Mistake) = (row, isOpen, mistake);
        Changed?.Invoke();
    }

    internal bool IsLike(BlockRow other) => Row.Kind == other.Kind && Row.Depth == other.Depth && Row.Icon == other.Icon
        && Row.HasGap == other.HasGap && Row.Inside > 0 == other.Inside > 0 && BlockText.IsAlike(Row.Parts, other.Parts);
}

/// <summary>A script as blocks. Its text is the only thing that is kept; this is another way to see and change it.</summary>
public sealed partial class BlocksViewModel(CodeViewModel panel, IEditorServices services) : PhraseHost(services)
{
    private readonly HashSet<JsonNode> closed = new(ReferenceEqualityComparer.Instance);
    private string? known;
    private bool waits;
    private bool filling;
    private IReadOnlyList<int> lines = [];
    private bool isLost;

    public ObservableCollection<BlockLine> Lines { get; } = [];

    [ObservableProperty]
    public partial BlockLine? Selected { get; set; }

    /// <summary>The text cannot be read as blocks: what is wrong with it.</summary>
    [ObservableProperty]
    public partial BlockMistake? Broken { get; private set; }

    /// <summary>The scene could do the same without a script.</summary>
    [ObservableProperty]
    public partial bool IsSimple { get; private set; }

    /// <summary>What was changed is on its way into the text.</summary>
    internal bool IsSending { get; private set; }

    public Func<string, string> KeysOf => Services.KeysOf;

    /// <summary>Somebody wants to write in the row that is selected.</summary>
    public event Action? Entered;

    /// <summary>Only the control can do these: <c>copy</c>, <c>cut</c> and <c>paste</c>.</summary>
    public event Action<string>? Asked;

    protected override string? Scene => panel.Selected?.Scene ?? base.Scene;

    // --- Reading ---

    /// <summary>Another script takes the place of this one.</summary>
    internal void Reset()
    {
        (Sheet, known, Broken, Notice, isLost, IsSimple) = (null, null, null, null, false, false);
        closed.Clear();
        Selected = null;
        Lines.Clear();
    }

    /// <summary>Takes what the engine made of a text.</summary>
    internal void Take(string text, BlockAnswer answer)
    {
        IsSimple = answer.Ops is not null && panel.Selected is { Asset: null };
        Broken = answer.Mistake;
        if (answer.Blocks is not { } blocks)
        {
            (Sheet, known) = (null, null);
            Selected = null;
            Lines.Clear();
            return;
        }
        lines = answer.Lines ?? [];
        // What came from here is known better here: the engine reads a block without anything in it as none.
        if (known != text || Sheet is null)
        {
            var before = Sheet?.Rows() ?? [];
            var shut = before.Where(row => closed.Contains(row.Node)).Select(row => (row.At, row.Kind)).ToHashSet();
            // Whoever loses what they did is told so.
            (Sheet, known, Notice, isLost) = (BlockSheet.OfScript(blocks), text, isLost ? Notice : null, false);
            closed.Clear();
            closed.UnionWith(Sheet.Rows().Where(row => shut.Contains((row.At, row.Kind))).Select(row => row.Node));
        }
        Show();
    }

    /// <summary>The rows that are seen, without making those anew that stay as they are.</summary>
    private void Show(JsonNode? select = null, string? kind = null)
    {
        if (Sheet is null)
        {
            return;
        }
        var all = Sheet.Rows();
        var there = all.Where(row => !row.IsAdd).ToList();
        // Which row a mistake is in is only known if both have the same rows.
        var mistakes = new Dictionary<BlockRow, ScriptMistake>(ReferenceEqualityComparer.Instance);
        foreach (var one in lines.Count == there.Count && !IsSending ? panel.Code.Mistakes : [])
        {
            var at = lines.TakeWhile(line => line <= one.Line).Count() - 1;
            if (at >= 0)
            {
                mistakes.TryAdd(there[at], one);
            }
        }
        var seen = new List<(BlockRow Row, bool IsOpen)>();
        var hidden = int.MaxValue;
        foreach (var row in all)
        {
            if (row.Depth > hidden)
            {
                continue;
            }
            hidden = int.MaxValue;
            var isOpen = row.IsAdd || row.Body.Length == 0 || !closed.Contains(row.Node);
            seen.Add((row, isOpen));
            hidden = isOpen ? hidden : row.Depth;
        }
        var (now, number) = (Selected?.Row, Selected is { } was ? Lines.IndexOf(was) : -1);
        void Take(BlockLine line, int at) => line.Take(seen[at].Row, seen[at].IsOpen, mistakes.GetValueOrDefault(seen[at].Row));
        filling = true;
        var first = 0;
        while (first < Math.Min(Lines.Count, seen.Count) && Lines[first].IsLike(seen[first].Row))
        {
            Take(Lines[first], first);
            first++;
        }
        var last = 0;
        while (last < Math.Min(Lines.Count, seen.Count) - first && Lines[^(last + 1)].IsLike(seen[^(last + 1)].Row))
        {
            last++;
            Take(Lines[^last], seen.Count - last);
        }
        while (Lines.Count > first + last)
        {
            Lines.RemoveAt(first);
        }
        for (var at = first; at < seen.Count - last; at++)
        {
            var line = new BlockLine(seen[at].Row);
            Take(line, at);
            Lines.Insert(at, line);
        }
        filling = false;
        var wanted = select is not null ? Lines.FirstOrDefault(line => ReferenceEquals(line.Row.Node, select) && !line.Row.IsAdd && (kind is null || line.Row.Kind == kind)) : null;
        wanted ??= now is not null ? Lines.FirstOrDefault(line => ReferenceEquals(line.Row.Node, now.Node) && line.Row.Kind == now.Kind) : null;
        // What was selected is gone: whatever took its place is next.
        wanted ??= number >= 0 && Lines.Count > 0 ? Lines[Math.Min(number, Lines.Count - 1)] : null;
        Selected = wanted;
    }

    partial void OnSelectedChanged(BlockLine? value)
    {
        if (!filling)
        {
            Leave();
        }
    }

    /// <summary>Brings somebody to the block that is at a line of the text.</summary>
    internal void Go(int line)
    {
        if (Sheet is null || lines.Count == 0)
        {
            return;
        }
        var rows = Sheet.Rows().Where(row => !row.IsAdd).ToList();
        var at = lines.TakeWhile(one => one <= line).Count() - 1;
        if (at < 0 || at >= rows.Count)
        {
            return;
        }
        var goal = rows[at];
        foreach (var row in rows.Where(row => row.Body.Length > 0 && goal.At.StartsWith(row.Body + "/", StringComparison.Ordinal)))
        {
            closed.Remove(row.Node);
        }
        Show(goal.Node, goal.Kind);
        Entered?.Invoke();
    }

    // --- Changing ---

    public override void Leave() => panel.Leave();

    protected override void Changed(bool isWriting)
    {
        Show();
        Send(isWriting);
    }

    /// <summary>Changes the blocks and selects the row of what is given back.</summary>
    private void Edit(Func<BlockSheet, JsonNode?> change)
    {
        if (Sheet is { } sheet)
        {
            var next = change(sheet);
            Show(next);
            Send(isWriting: false);
        }
    }

    private async void Send(bool isWriting)
    {
        if (!isWriting)
        {
            Leave();
        }
        waits = true;
        if (IsSending || panel.Selected is not { } script)
        {
            return;
        }
        IsSending = true;
        panel.Hold();
        var isWritten = false;
        try
        {
            while (waits && Sheet is { } sheet)
            {
                waits = false;
                var answer = await Services.Project.TextOfBlocksAsync(sheet.Json!, known ?? "");
                if (waits || !ReferenceEquals(sheet, Sheet))
                {
                    continue;
                }
                if ((answer.Wrong ?? []).FirstOrDefault(one => one.IsBroken) is { } broken)
                {
                    // The text would not run at all, and could not be read as blocks any more.
                    Notice = Words.Get("Block.NotKept", broken.InWords);
                    isWritten = false;
                    continue;
                }
                (known, Notice, isWritten) = (answer.Text, null, true);
            }
        }
        catch (Exception error) when (error is BridgeException or ObjectDisposedException)
        {
            Notice = error is BridgeException told ? Mistakes.InWords(told) : null;
            // Nobody knows what is right now but the text.
            (known, waits, isWritten, isLost) = (null, false, false, true);
        }
        IsSending = false;
        if (isWritten && known is { } text)
        {
            panel.Put(script.About, text);
        }
        else
        {
            panel.Look();
        }
    }

    // --- What can be done ---

    public void Toggle(BlockLine line, bool? open = null)
    {
        if (line.Row.Body.Length == 0 || line.IsOpen == open)
        {
            return;
        }
        if (line.IsOpen)
        {
            closed.Add(line.Row.Node);
        }
        else
        {
            closed.Remove(line.Row.Node);
        }
        Show();
    }

    /// <summary>The row that a row is in; null for none.</summary>
    public BlockLine? Above(BlockLine line) => Lines.TakeWhile(one => one != line).LastOrDefault(one => one.Row.Depth < line.Row.Depth);

    /// <summary>Lists the blocks that can be put into a row, or behind it.</summary>
    public void Add(BlockLine line, bool isInside)
    {
        if (Sheet is not { } sheet)
        {
            return;
        }
        var isInto = isInside && line.Row.Body.Length > 0;
        var (body, at) = isInto ? (line.Row.Body, int.MaxValue) : BlockSheet.Spot(line.Row) is var (own, number) ? (own, line.Row.IsAdd ? number : number + 1) : (line.Row.Body, 0);
        JsonNode? made = null;
        Ask(Words.Get("Block.AddHint"), _ => sheet.ToAdd(body, block =>
        {
            if (isInto)
            {
                closed.Remove(line.Row.Node);
            }
            made = sheet.Insert(body, at, block);
        }).Select(one => one with
        {
            Run = () =>
            {
                one.Run();
                Show(made);
                Entered?.Invoke();
            },
        }), sheet);
    }

    public void AddCase(BlockLine line, bool isOtherwise) => Edit(sheet => sheet.AddCase(line.Row, isOtherwise));

    public void Remove(BlockLine line) => Edit(sheet =>
    {
        // It may have gone while the clipboard took it.
        if (Lines.Contains(line))
        {
            sheet.Remove(line.Row);
        }
        return null;
    });

    public void Step(BlockLine line, bool isUp) => Edit(sheet =>
    {
        var first = Lines.TakeWhile(one => one != line).LastOrDefault(one => one.Row.Kind == "if" && one.Row.Depth == line.Row.Depth);
        sheet.Step(line.Row, isUp);
        // The first case is the row of the whole block.
        return sheet.Rows().Any(one => ReferenceEquals(one.Node, line.Row.Node)) ? line.Row.Node : first?.Row.Node;
    });

    /// <summary>Whether what is dragged can come to a row.</summary>
    public static bool CanDrop(BlockLine what, BlockLine on, DropPlace place) => what != on && Goal(on, place) is var (body, _) && BlockSheet.CanMove(what.Row, body);

    public void Drop(BlockLine what, BlockLine on, DropPlace place)
    {
        if (CanDrop(what, on, place) && Goal(on, place) is var (body, at))
        {
            Edit(sheet =>
            {
                sheet.Move(what.Row, body, at);
                if (place == DropPlace.Inside)
                {
                    closed.Remove(on.Row.Node);
                }
                return what.Row.Node;
            });
        }
    }

    /// <summary>What the lower end of a row means for something that is dropped there.</summary>
    public DropPlace Below(BlockLine line)
    {
        var at = Lines.IndexOf(line);
        var isCase = at >= 0 && at + 1 < Lines.Count && Lines[at + 1].Row is { IsBranch: true } next && next.Depth == line.Row.Depth;
        return line.Row.IsAdd ? DropPlace.Before : line.Row.Body.Length > 0 && (line.IsOpen || isCase) ? DropPlace.Inside : DropPlace.After;
    }

    /// <summary>The block that ends below a row and is this far in, or the row itself.</summary>
    public BlockLine Climb(BlockLine line, int depth)
    {
        var at = Lines.IndexOf(line);
        if (at < 0 || depth >= line.Row.Depth)
        {
            return line;
        }
        var next = at + 1 < Lines.Count ? Lines[at + 1].Row : null;
        var least = Math.Max(depth, next is null ? 0 : next.IsBranch ? next.Depth + 1 : next.Depth);
        return least >= line.Row.Depth ? line : Lines.Take(at).LastOrDefault(one => one.Row.Depth == least && !one.Row.IsBranch) ?? line;
    }

    private static (string Body, int At)? Goal(BlockLine on, DropPlace place) => place == DropPlace.Inside && on.Row.Body.Length > 0 ? (on.Row.Body, 0)
        : place != DropPlace.Inside && BlockSheet.Spot(on.Row) is var (body, at) ? (body, on.Row.IsAdd || place == DropPlace.Before ? at : at + 1) : null;

    /// <summary>A block as the text of a script, which other programs know too.</summary>
    public async Task<string?> CopyAsync(BlockLine line)
    {
        try
        {
            return BlockSheet.Copy(line.Row) is { } block ? (await Services.Project.TextOfBlocksAsync(new JsonArray(block), "")).Text : null;
        }
        catch (Exception error) when (error is BridgeException or ObjectDisposedException)
        {
            Notice = error is BridgeException told ? Mistakes.InWords(told) : null;
            return null;
        }
    }

    /// <summary>Puts the text of a script behind the row that is selected.</summary>
    public async Task PasteAsync(string? text)
    {
        if (string.IsNullOrWhiteSpace(text) || Sheet is not { } sheet)
        {
            return;
        }
        BlockAnswer answer;
        try
        {
            answer = await Services.Project.BlocksAsync(text);
        }
        catch (Exception error) when (error is BridgeException or ObjectDisposedException)
        {
            Notice = error is BridgeException told ? Mistakes.InWords(told) : null;
            return;
        }
        if (answer.Blocks is not { } blocks)
        {
            Notice = Words.Get("Block.NoScript");
            return;
        }
        if (!ReferenceEquals(sheet, Sheet))
        {
            return;
        }
        var line = Selected ?? Lines[^1];
        Edit(_ =>
        {
            JsonNode? last = null;
            var hasFunctions = blocks.Any(one => BlockTree.Kind(one) == "on");
            var (body, at) = BlockSheet.Spot(line.Row) is var (own, number) ? (own, line.Row.IsAdd ? number : number + 1) : (line.Row.Body, 0);
            if (hasFunctions && body != BlockSheet.Blocks)
            {
                (body, at) = (BlockSheet.Blocks, int.MaxValue);
            }
            foreach (var one in blocks.ToList())
            {
                blocks.Remove(one);
                last = sheet.Insert(body, at, one!);
                at = at == int.MaxValue ? at : at + 1;
            }
            return last;
        });
    }

    /// <summary>The scene does what the script did, without one: such a story is only data.</summary>
    public async Task MakeSimpleAsync()
    {
        // What is not kept yet would be lost.
        if (IsSimple && Notice is null && panel.Selected is { Asset: null, Id: { } id })
        {
            await panel.MakeSimpleAsync(id);
        }
    }

    public IReadOnlyList<Offer> Offers(BlockLine line)
    {
        var (row, all) = (line.Row, new List<Offer>());
        void Same(string icon, string action, Action run, bool isDanger = false) => all.Add(new Offer(icon, Words.Get($"Action.{action}"), action, run, IsDanger: isDanger));
        if (row.Body.Length > 0 && !row.IsAdd)
        {
            all.Add(new Offer("Plus", Words.Get("Block.AddInside"), "", () => Add(line, isInside: true)));
        }
        if (row.IsAdd || !row.IsBranch)
        {
            all.Add(new Offer("Plus", Words.Get(row.IsAdd ? "Block.Add" : "Block.AddBelow"), "", () => Add(line, isInside: false)));
        }
        if (row.Kind is "if" or "case")
        {
            all.Add(new Offer("Cond", Words.Get("Block.AddCase"), "", () => AddCase(line, isOtherwise: false)));
            if (Sheet?.HasOtherwise(row) == false)
            {
                all.Add(new Offer("Cond", Words.Get("Block.AddOtherwise"), "", () => AddCase(line, isOtherwise: true)));
            }
        }
        if (!row.IsAdd && row.Kind != "otherwise")
        {
            Same("Up", "move-up", () => Step(line, isUp: true));
            Same("Down", "move-down", () => Step(line, isUp: false));
        }
        if (!row.IsAdd && !row.IsBranch)
        {
            Same("Plus", "duplicate", () => Do("duplicate"));
            Same("Save", "copy", () => Asked?.Invoke("copy"));
            Same("Close", "cut", () => Asked?.Invoke("cut"));
        }
        Same("Save", "paste", () => Asked?.Invoke("paste"));
        if (!row.IsAdd)
        {
            Same("Trash", "remove", () => Remove(line), isDanger: true);
        }
        return all;
    }

    /// <summary>Somebody writes in a box, and the clipboard belongs to it.</summary>
    public bool IsWriting { get; set; }

    public bool Can(string what) => Sheet is not null && (!IsWriting || what is not ("copy" or "cut" or "paste")) && what switch
    {
        "paste" => true,
        "move-up" or "move-down" => Selected is { Row: { IsAdd: false, Kind: not "otherwise" } },
        "duplicate" or "copy" or "cut" => Selected is { Row: { IsAdd: false, IsBranch: false } },
        "remove" => Selected is { Row.IsAdd: false },
        "menu" => Selected is not null,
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
            case "move-up" or "move-down":
                Step(Selected!, what == "move-up");
                break;
            case "duplicate":
                Edit(sheet => sheet.Duplicate(Selected!.Row));
                break;
            case "remove":
                Remove(Selected!);
                break;
            default:
                Asked?.Invoke(what);
                break;
        }
    }

    public void Tell(Exception error) => Notice = error.Message;
}
