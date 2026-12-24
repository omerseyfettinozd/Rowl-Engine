// SPDX-License-Identifier: FSL-1.1-MIT
using System.Text.Json.Nodes;
using Rowl.Editor.Core.Models;
using Rowl.Editor.Core.Panels;
using Rowl.Editor.Core.Services;

namespace Rowl.Editor.Core.ViewModels;

/// <summary>Things that lie in one file of the project as a list, in the order of the author.</summary>
public abstract class EntriesViewModel<T> : TreeViewModel
    where T : class, INamedEntry
{
    private readonly string file;
    private readonly string list;
    private readonly string panel;

    /// <param name="file">Where they are written, such as <c>variables.json</c>.</param>
    /// <param name="list">What the list is called there.</param>
    protected EntriesViewModel(IEditorServices services, string file, string list, string panel)
        : base(services)
    {
        (this.file, this.list, this.panel) = ($"file:{file}", $"/{list}", panel);
        On<ProjectChanged>(what =>
        {
            if (what.Id is not { } id || id.StartsWith("file:", StringComparison.Ordinal) || Entries.Any(one => one.Id == id))
            {
                Reload();
            }
        });
        On<SelectionChanged>(_ => Follow());
        On<SubjectBrought>(_ => Arrive());
        Reload();
    }

    public override bool HasMarks => false;

    protected IReadOnlyList<T> Entries { get; private set; } = [];

    protected abstract IReadOnlyList<T> Of(ProjectOutline outline);

    protected abstract TreeRow RowOf(T one);

    protected abstract Task DuplicateAsync(string id);

    protected abstract Task RemoveAsync(TreeRow row);

    /// <summary>What can be done with one of them besides what can be done with all lists.</summary>
    protected virtual IEnumerable<Offer> More(TreeRow row) => [];

    private void Reload() => Show(project => project.OutlineAsync(), answer =>
    {
        var before = Entries;
        Entries = answer is null ? [] : Of(answer);
        Fill();
        if (Services.Selection.Subject is { } subject && before.Any(one => one.Id == subject.Id) && Entries.All(one => one.Id != subject.Id))
        {
            // What the inspector shows is gone.
            Services.Selection.SelectSubject(null);
        }
        Arrive();
    });

    private void Arrive()
    {
        if (Services.Selection.Take(panel, id => Entries.Any(one => one.Id == id)) is { } subject)
        {
            Show(subject.Id);
        }
    }

    /// <summary>Somebody selected something else, so the inspector shows none of these.</summary>
    private void Follow()
    {
        if (Selected is { } row && Services.Selection.Subject?.Id != row.Id)
        {
            Fill("");
        }
    }

    protected override IReadOnlyList<TreeRow> All() => [.. Entries.Select(RowOf)];

    protected override void OnSelected(TreeRow? row)
    {
        if (row is not null)
        {
            Services.Selection.SelectSubject(new Subject(row.Id));
        }
    }

    public override void Again(TreeRow row) => OnSelected(row);

    /// <summary>A name that none of the others has.</summary>
    protected string Free(string name, string between = "_")
    {
        var free = name;
        for (var at = 2; Entries.Any(one => one.Name == free); at++)
        {
            free = $"{name}{between}{at}";
        }
        return free;
    }

    // --- What can be done ---

    public override IReadOnlyList<Offer> Offers()
    {
        if (Selected is not { } row)
        {
            return New();
        }
        var offers = new List<Offer> { Same("Edit", "rename"), Same("Plus", "duplicate") };
        offers.AddRange(More(row));
        offers.AddRange(new[] { ("Up", "move-up"), ("Down", "move-down") }.Where(one => Can(one.Item2)).Select(one => Same(one.Item1, one.Item2)));
        offers.Add(Same("Trash", "remove", isDanger: true));
        return offers;
    }

    private int At(string id) => Entries.ToList().FindIndex(one => one.Id == id);

    public override bool Can(string what) => what == "menu" || Selected is { } row && what switch
    {
        "rename" or "duplicate" or "remove" => true,
        "move-up" => Query.Length == 0 && At(row.Id) > 0,
        "move-down" => Query.Length == 0 && At(row.Id) + 1 < Entries.Count,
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
            case "duplicate":
                _ = DuplicateAsync(Selected!.Id);
                break;
            case "remove":
                _ = RemoveAsync(Selected!);
                break;
            case "move-up" or "move-down":
                var at = At(Selected!.Id);
                Move(at, what == "move-up" ? at - 1 : at + 1);
                break;
            default:
                Ask(what);
                break;
        }
    }

    public override Task PasteAsync(string? text) => Task.CompletedTask;

    // --- Their order ---

    private void Move(int from, int to)
    {
        if (from >= 0 && from != to)
        {
            Run(new JsonObject { ["do"] = "reorder", ["target"] = file, ["path"] = list, ["from"] = from, ["to"] = to });
        }
    }

    public override bool CanDrop(TreeRow row, TreeRow on, DropPlace place) => place != DropPlace.Inside && row.Id != on.Id && Query.Length == 0;

    public override void Drop(TreeRow row, TreeRow on, DropPlace place)
    {
        if (CanDrop(row, on, place) && At(on.Id) is >= 0 and var other)
        {
            var from = At(row.Id);
            var to = other + (place == DropPlace.After ? 1 : 0);
            Move(from, to > from ? to - 1 : to);
        }
    }
}
