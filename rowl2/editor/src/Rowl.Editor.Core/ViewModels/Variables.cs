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
public sealed class VariablesViewModel : EntriesViewModel<VariableEntry>
{
    /// <summary>What somebody mostly wants; the others are in the inspector.</summary>
    private static readonly string[] Usual = ["bool", "int", "float", "string", "list<string>", "map<string,string>"];

    public VariablesViewModel(IEditorServices services)
        : base(services, "variables.json", "variables", BuiltInPanels.Variables)
    {
    }

    public override string NewName => Words.Get("Variables.New");

    public override string Empty => Words.Get("Variables.Empty");

    protected override IReadOnlyList<VariableEntry> Of(ProjectOutline outline) => outline.Variables;

    private static string IconOf(string type) => type switch
    {
        "bool" => "Check",
        "int" or "float" => "Dice",
        "string" => "Talk",
        _ => type.StartsWith("list", StringComparison.Ordinal) ? "Layers" : "Grid",
    };

    protected override TreeRow RowOf(VariableEntry one) => new(one.Id, one.Name, IconOf(one.Type), 0) { Detail = Words.Get($"Value.{one.Type}") };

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
        if (Entries.Any(one => one.Id != row.Id && one.Name == made))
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

    protected override async Task DuplicateAsync(string id)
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
    protected override async Task RemoveAsync(TreeRow row)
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

    protected override IEnumerable<Offer> More(TreeRow row) => [new("Search", Words.Get("Variables.Uses"), "", () => _ = ShowUsesAsync(row))];
}
