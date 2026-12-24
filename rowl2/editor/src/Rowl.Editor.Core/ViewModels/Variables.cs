// SPDX-License-Identifier: FSL-1.1-MIT
using System.Text;
using System.Text.Json.Nodes;
using Rowl.Bridge;
using Rowl.Editor.Core.Cast;
using Rowl.Editor.Core.Models;
using Rowl.Editor.Core.Panels;
using Rowl.Editor.Core.Services;

namespace Rowl.Editor.Core.ViewModels;

/// <summary>What the story remembers. What one of them begins with is in the inspector.</summary>
public sealed class VariablesViewModel : TreeViewModel
{
    private const string File = "file:variables.json";

    /// <summary>What somebody mostly wants; the others are in the inspector.</summary>
    private static readonly string[] Usual = ["bool", "int", "float", "string", "list<string>", "map<string,string>"];

    private IReadOnlyList<VariableEntry> variables = [];

    public VariablesViewModel(IEditorServices services)
        : base(services)
    {
        On<ProjectChanged>(what =>
        {
            if (what.Id is not { } id || id.StartsWith("file:", StringComparison.Ordinal) || variables.Any(one => one.Id == id))
            {
                Reload();
            }
        });
        On<SelectionChanged>(_ => Follow());
        On<SubjectBrought>(_ => Arrive());
        Reload();
    }

    public override bool HasMarks => false;

    public override string NewName => Words.Get("Variables.New");

    public override string Empty => Words.Get("Variables.Empty");

    private void Reload() => Show(project => project.OutlineAsync(), answer =>
    {
        var before = variables;
        variables = answer?.Variables ?? [];
        Fill();
        if (Services.Selection.Subject is { } subject && before.Any(one => one.Id == subject.Id) && variables.All(one => one.Id != subject.Id))
        {
            // What the inspector shows is gone.
            Services.Selection.SelectSubject(null);
        }
        Arrive();
    });

    private void Arrive()
    {
        if (Services.Selection.Take(BuiltInPanels.Variables, id => variables.Any(one => one.Id == id)) is { } subject)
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

    private static string IconOf(string type) => type switch
    {
        "bool" => "Check",
        "int" or "float" => "Dice",
        "string" => "Talk",
        _ => type.StartsWith("list", StringComparison.Ordinal) ? "Layers" : "Grid",
    };

    protected override IReadOnlyList<TreeRow> All() =>
        [.. variables.Select(one => new TreeRow(one.Id, one.Name, IconOf(one.Type), 0) { Detail = Words.Get($"Value.{one.Type}") })];

    protected override void OnSelected(TreeRow? row)
    {
        if (row is not null)
        {
            Services.Selection.SelectSubject(new Subject(row.Id));
        }
    }

    public override void Again(TreeRow row) => OnSelected(row);

    // --- Names ---

    /// <summary>
    /// A name that conditions and scripts can use, made of whatever somebody wrote: <c>Altın sayısı</c>
    /// becomes <c>altin_sayisi</c>. Empty if nothing of it can be used.
    /// </summary>
    public static string NameFrom(string text)
    {
        text = text.Trim();
        if (text.Length > 0 && !char.IsAsciiDigit(text[0]) && text.All(letter => char.IsAsciiLetterOrDigit(letter) || letter == '_'))
        {
            return text;
        }
        var name = new StringBuilder();
        foreach (var letter in Words.Fold(text))
        {
            if (char.IsAsciiLetterOrDigit(letter))
            {
                name.Append(letter);
            }
            else if (name.Length > 0 && name[^1] != '_')
            {
                name.Append('_');
            }
        }
        var made = name.ToString().TrimEnd('_');
        return made.Length > 0 && char.IsAsciiDigit(made[0]) ? "_" + made : made;
    }

    private string Free(string name)
    {
        var free = name;
        for (var at = 2; variables.Any(one => one.Name == free); at++)
        {
            free = $"{name}_{at}";
        }
        return free;
    }

    public override void Rename(TreeRow row, string name)
    {
        var made = NameFrom(name);
        if (made == row.Name || name.Trim().Length == 0)
        {
            return;
        }
        if (made.Length == 0)
        {
            Notice = Words.Get("Variables.Letters");
            return;
        }
        if (variables.Any(one => one.Id != row.Id && one.Name == made))
        {
            Notice = Words.Get("Variables.Taken", made);
            return;
        }
        Run(new JsonObject { ["do"] = "rename_variable", ["id"] = row.Id, ["to"] = made });
    }

    // --- What can be done ---

    public override IReadOnlyList<Offer> New() =>
        [.. Usual.Select(type => new Offer(IconOf(type), Words.Get($"Value.{type}"), "", () => _ = AddAsync(type)))];

    public async Task AddAsync(string type)
    {
        var command = new JsonObject { ["do"] = "add_variable", ["name"] = Free(Words.Get($"Variables.Called.{type.Split('<')[0]}")), ["type"] = type };
        if (await RunAsync(command) is [var id, ..])
        {
            Want(id);
        }
    }

    private async Task DuplicateAsync(string id)
    {
        try
        {
            if (await Services.Project.WrittenAsync(id) is not JsonObject written)
            {
                return;
            }
            var made = Guid.CreateVersion7().ToString();
            var commands = new JsonArray(new JsonObject
            {
                ["do"] = "add_variable",
                ["id"] = made,
                ["name"] = Free(Json.Text(written["name"])),
                ["type"] = Json.Text(written["type"]),
                ["default"] = written["default"]?.DeepClone(),
            });
            if (written["scope"] is { } scope)
            {
                commands.Add(Set(made, "/scope", scope.DeepClone()));
            }
            await RunAsync(new JsonObject { ["do"] = "many", ["label"] = "duplicate", ["commands"] = commands });
            if (Notice is null)
            {
                Want(made);
            }
        }
        catch (Exception error) when (error is BridgeException or ObjectDisposedException)
        {
            Notice = error is BridgeException told ? Mistakes.InWords(told) : null;
        }
    }

    /// <summary>It goes, and somebody is told if the story still asks for it.</summary>
    private async Task RemoveAsync(TreeRow row)
    {
        try
        {
            var uses = await Services.Project.UsesAsync(row.Id, null);
            await RunAsync(new JsonObject { ["do"] = "remove", ["ids"] = new JsonArray(row.Id) });
            if (Notice is null && uses.Count > 0)
            {
                Notice = Words.Get("Variables.WasUsed", row.Name, uses.Count);
            }
        }
        catch (Exception error) when (error is BridgeException or ObjectDisposedException)
        {
            Notice = error is BridgeException told ? Mistakes.InWords(told) : null;
        }
    }

    private async Task ShowUsesAsync(TreeRow row)
    {
        try
        {
            await UsesList.ShowAsync(Services, row.Id, row.Name, () => IsClosed);
        }
        catch (Exception error) when (error is BridgeException or ObjectDisposedException)
        {
            Notice = error is BridgeException told ? Mistakes.InWords(told) : null;
        }
    }

    public override IReadOnlyList<Offer> Offers()
    {
        if (Selected is not { } row)
        {
            return New();
        }
        var offers = new List<Offer> { Same("Edit", "rename"), Same("Plus", "duplicate"), new("Search", Words.Get("Variables.Uses"), "", () => _ = ShowUsesAsync(row)) };
        offers.AddRange(new[] { ("Up", "move-up"), ("Down", "move-down") }.Where(one => Can(one.Item2)).Select(one => Same(one.Item1, one.Item2)));
        offers.Add(Same("Trash", "remove", isDanger: true));
        return offers;
    }

    private int At(string id) => variables.ToList().FindIndex(one => one.Id == id);

    public override bool Can(string what) => what == "menu" || Selected is { } row && what switch
    {
        "rename" or "duplicate" or "remove" => true,
        "move-up" => Query.Length == 0 && At(row.Id) > 0,
        "move-down" => Query.Length == 0 && At(row.Id) + 1 < variables.Count,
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
            Run(new JsonObject { ["do"] = "reorder", ["target"] = File, ["path"] = "/variables", ["from"] = from, ["to"] = to });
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
