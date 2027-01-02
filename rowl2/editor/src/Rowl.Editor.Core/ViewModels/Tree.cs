// SPDX-License-Identifier: FSL-1.1-MIT
using System.Collections.ObjectModel;
using System.Text.Json.Nodes;
using CommunityToolkit.Mvvm.ComponentModel;
using Rowl.Bridge;
using Rowl.Editor.Core.Commands;
using Rowl.Editor.Core.Panels;
using Rowl.Editor.Core.Services;

namespace Rowl.Editor.Core.ViewModels;

/// <summary>Something in a tree, such as a scene in its chapter.</summary>
/// <param name="Parent">The row that it is under; empty for none.</param>
/// <param name="Inside">How many are under it.</param>
/// <param name="IsOn">Whether it is in the game.</param>
/// <param name="IsStart">Whether the game begins with it.</param>
public sealed record TreeRow(
    string Id, string Name, string Icon, int Depth, string Parent = "", int Inside = 0, bool IsOpen = true,
    bool IsOn = true, bool IsLocked = false, bool IsStart = false)
{
    /// <summary>Whether it is selected together with others.</summary>
    public bool IsChosen { get; init; }

    /// <summary>What is said about it behind its name.</summary>
    public string Detail { get; init; } = "";
}

/// <summary>Where something that is dragged comes to, seen from the row below it.</summary>
public enum DropPlace
{
    Before,
    Inside,
    After,
}

/// <summary>A tree whose rows are opened, renamed, dragged and taken away; what they are the project knows.</summary>
public abstract partial class TreeViewModel : PanelViewModel, IDoes
{
    private readonly HashSet<string> closed = [];
    private bool filling;
    private string? wanted;
    private bool isWantedNew;

    [ObservableProperty]
    public partial TreeRow? Selected { get; set; }

    /// <summary>Only what has this in its name is seen, with all that it is in.</summary>
    [ObservableProperty]
    public partial string Query { get; set; } = "";

    [ObservableProperty]
    public partial string? Notice { get; protected set; }

    protected TreeViewModel(IEditorServices services)
        : base(services)
    {
    }

    public ObservableCollection<TreeRow> Rows { get; } = [];

    /// <summary>The panel is asked for something that only it can do: rename, copy, cut, paste, menu.</summary>
    public event Action<string>? Asked;

    /// <summary>Whether rows can be locked and taken out of the game.</summary>
    public abstract bool HasMarks { get; }

    /// <summary>What a button for something new is called.</summary>
    public abstract string NewName { get; }

    /// <summary>What is seen when there is nothing.</summary>
    public abstract string Empty { get; }

    public Func<string, string> KeysOf => Services.KeysOf;

    /// <summary>Somebody writes a name, so the keys belong to the text.</summary>
    public bool IsWriting { get; set; }

    /// <summary>What can be added.</summary>
    public abstract IReadOnlyList<Offer> New();

    /// <summary>What can be done with the selected row.</summary>
    public abstract IReadOnlyList<Offer> Offers();

    public abstract bool CanDrop(TreeRow row, TreeRow on, DropPlace place);

    public abstract void Drop(TreeRow row, TreeRow on, DropPlace place);

    public abstract void Rename(TreeRow row, string name);

    /// <summary>What somebody changes when they write its name anew; null if it has none of its own.</summary>
    public virtual string? NameToWrite(TreeRow row) => row.Name;

    /// <summary>Somebody comes back to the row that was selected all the time.</summary>
    public virtual void Again(TreeRow row)
    {
    }

    /// <summary>All rows as they are now, also those that are not seen.</summary>
    protected abstract IReadOnlyList<TreeRow> All();

    protected abstract void OnSelected(TreeRow? row);

    // --- What is open ---

    public void Toggle(TreeRow row) => Open(row, closed.Contains(row.Id));

    public void Open(TreeRow row, bool open)
    {
        if (row.Inside > 0 && (open ? closed.Remove(row.Id) : closed.Add(row.Id)))
        {
            Fill();
        }
    }

    partial void OnQueryChanged(string value) => Fill();

    partial void OnSelectedChanged(TreeRow? value)
    {
        if (!filling)
        {
            OnSelected(value);
        }
    }

    /// <summary>Selects a row that is not there yet as soon as it comes.</summary>
    /// <param name="isNew">Somebody has just made it, and gives it a name.</param>
    protected void Want(string id, bool isNew = true)
    {
        (wanted, isWantedNew) = (id, isNew);
        Fill();
    }

    /// <summary>Opens whatever a row is in.</summary>
    protected void Reveal(string id)
    {
        var all = All().ToDictionary(row => row.Id);
        var seen = new HashSet<string>();
        for (var at = all.GetValueOrDefault(id); at is not null && seen.Add(at.Id); at = all.GetValueOrDefault(at.Parent))
        {
            closed.Remove(at.Parent);
        }
    }

    /// <param name="select">The row that is selected afterwards; without it the one that was.</param>
    /// <summary>Selects a row that somebody was brought to, also when the search hides it.</summary>
    protected void Show(string id)
    {
        if (Rows.All(row => row.Id != id))
        {
            Query = "";
            Reveal(id);
            Fill();
        }
        Selected = Rows.FirstOrDefault(row => row.Id == id);
        // It was selected already, but the inspector may show something else.
        OnSelected(Selected);
    }

    protected void Fill(string? select = null)
    {
        var all = All();
        var words = Words.Fold(Query.Trim());
        var isWanted = wanted is not null && all.Any(row => row.Id == wanted);
        if (isWanted)
        {
            Reveal(wanted!);
        }
        if (isWanted && words.Length > 0 && !Words.Fold(all.First(row => row.Id == wanted).Name).Contains(words, StringComparison.Ordinal))
        {
            // Nobody could see what they have just made. This comes here again.
            Query = "";
            return;
        }
        var rows = new List<TreeRow>();
        if (words.Length > 0)
        {
            var parents = all.ToDictionary(row => row.Id, row => row.Parent);
            var seen = new HashSet<string>();
            foreach (var row in all.Where(row => Words.Fold(row.Name).Contains(words, StringComparison.Ordinal)))
            {
                for (var at = row.Id; at.Length > 0 && seen.Add(at); at = parents.GetValueOrDefault(at, ""))
                {
                }
            }
            rows.AddRange(all.Where(row => seen.Contains(row.Id)));
        }
        else
        {
            var hidden = new HashSet<string>();
            foreach (var row in all)
            {
                // What is in a row always comes behind it.
                if (hidden.Contains(row.Parent) || closed.Contains(row.Parent))
                {
                    hidden.Add(row.Id);
                }
                else
                {
                    rows.Add(row with { IsOpen = !closed.Contains(row.Id) });
                }
            }
        }
        var now = isWanted ? wanted : select ?? Selected?.Id;
        filling = true;
        // Only what is different changes, so that the list does not jump.
        for (var at = 0; at < rows.Count; at++)
        {
            while (at < Rows.Count && Rows[at].Id != rows[at].Id && rows.All(row => row.Id != Rows[at].Id))
            {
                Rows.RemoveAt(at);
            }
            if (at == Rows.Count || (Rows[at].Id != rows[at].Id && Rows.All(row => row.Id != rows[at].Id)))
            {
                Rows.Insert(at, rows[at]);
            }
            else if (Rows[at] != rows[at])
            {
                Rows[at] = rows[at];
            }
        }
        while (Rows.Count > rows.Count)
        {
            Rows.RemoveAt(Rows.Count - 1);
        }
        Selected = Rows.FirstOrDefault(row => row.Id == now);
        filling = false;
        if (isWanted)
        {
            wanted = null;
            OnSelected(Selected);
            if (isWantedNew)
            {
                Asked?.Invoke("rename");
            }
        }
    }

    // --- What can be done ---

    protected void Ask(string what) => Asked?.Invoke(what);

    public abstract bool Can(string what);

    public abstract void Do(string what);

    /// <summary>The selected row as a text for the clipboard.</summary>
    public virtual async Task<string?> CopyAsync()
    {
        try
        {
            return Chosen is { Count: > 0 } ids ? await Services.Project.CopyAsync(ids) : null;
        }
        catch (Exception error) when (error is BridgeException or ObjectDisposedException)
        {
            Notice = error is BridgeException told ? Mistakes.InWords(told) : null;
            return null;
        }
    }

    public abstract Task PasteAsync(string? text);

    /// <summary>The clipboard belongs to the system, and sometimes it does not answer.</summary>
    public void Tell(Exception error) => Notice = error.Message;

    public void Remove(params IEnumerable<string> ids) => Run(new JsonObject { ["do"] = "remove", ["ids"] = Ids(ids) });

    protected static JsonArray Ids(IEnumerable<string> ids) => new([.. ids.Select(id => (JsonNode)id)]);

    /// <summary>What is copied, cut and taken away: the selected row, or more where several can be selected.</summary>
    public virtual IReadOnlyList<string> Chosen => Selected is { } row ? [row.Id] : [];

    protected void Run(JsonObject command) => _ = RunAsync(command);

    /// <summary>What is new, or nothing if it was not done.</summary>
    protected async Task<IReadOnlyList<string>> RunAsync(JsonObject command)
    {
        try
        {
            var done = new EngineCommand(command);
            await Services.Commands.DispatchAsync(done);
            Notice = null;
            return done.Made;
        }
        catch (BridgeException error)
        {
            Notice = Mistakes.InWords(error);
        }
        catch (ObjectDisposedException)
        {
        }
        return [];
    }

    protected static JsonObject Set(string target, string path, JsonNode? value) =>
        new() { ["do"] = "set", ["target"] = target, ["path"] = path, ["value"] = value };

    protected Offer Same(string icon, string action, bool isDanger = false) =>
        new(icon, Words.Get($"Action.{action}"), action, () => Do(action), IsDanger: isDanger);

    /// <summary>What somebody copied in an editor, if there is something of this kind in it.</summary>
    protected static JsonObject? Clip(string? text, string kind)
    {
        try
        {
            return !string.IsNullOrWhiteSpace(text) && JsonNode.Parse(text) is JsonObject clip && clip[kind] is JsonArray { Count: > 0 } ? clip : null;
        }
        catch (System.Text.Json.JsonException)
        {
            // Somebody copied something else.
            return null;
        }
    }
}
