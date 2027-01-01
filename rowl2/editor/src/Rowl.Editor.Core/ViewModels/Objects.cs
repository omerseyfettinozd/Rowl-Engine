// SPDX-License-Identifier: FSL-1.1-MIT
using System.Text.Json.Nodes;
using Rowl.Editor.Core.Models;
using Rowl.Editor.Core.Panels;
using Rowl.Editor.Core.Services;

namespace Rowl.Editor.Core.ViewModels;

/// <summary>The objects of the selected scene. What is nearer to the players is further up.</summary>
public sealed class ObjectsViewModel : TreeViewModel
{
    private const string Place = "rowl.transform";
    private readonly NewObjects maker;
    private string? scene;
    private SceneContent? content;
    private ProjectOutline? outline;

    public ObjectsViewModel(IEditorServices services)
        : base(services)
    {
        maker = new NewObjects(services, told => Notice = told, command => _ = AddAsync(command), () => IsClosed);
        On<ProjectChanged>(what =>
        {
            // A layer is a value of a component.
            if (what.Id is not { } id || content is null || content.Objects.Any(one => one.Id == id || one.Components.Any(part => part.Id == id && part.Type == Place)))
            {
                Reload();
            }
            if (what.Id is not { } other || outline?.Characters.Any(one => one.Id == other) != false)
            {
                Show(project => project.OutlineAsync(), answer => outline = answer);
            }
        });
        On<SelectionChanged>(_ => Follow());
        Show(project => project.OutlineAsync(), answer => outline = answer);
        Follow();
    }

    public override bool HasMarks => true;

    public override string NewName => Words.Get("Scene.New");

    public override string Empty => Words.Get(scene is null ? "Scene.Empty" : "Objects.Empty");

    private SceneObject? Object(string? id) => content?.Objects.FirstOrDefault(one => one.Id == id);

    private void Follow()
    {
        if (scene != Services.Selection.Scene || content is null)
        {
            scene = Services.Selection.Scene;
            Reload();
        }
        else if (Services.Selection.Object != Selected?.Id || !Rows.Where(row => row.IsChosen).Select(row => row.Id).ToHashSet().SetEquals(Together))
        {
            Shown();
        }
    }

    private void Reload()
    {
        if (scene is not { } here)
        {
            content = null;
            Fill();
            return;
        }
        Show(project => project.SceneAsync(here), answer =>
        {
            // Another one may have been selected since.
            if (here == scene)
            {
                content = answer;
                Shown();
            }
        });
    }

    private void Shown()
    {
        if (Services.Selection.Object is { } id)
        {
            Reveal(id);
        }
        Fill(Services.Selection.Object ?? "");
    }

    /// <summary>All that are selected, if they are several.</summary>
    private IReadOnlyList<string> Together => Services.Selection.Objects is { Count: > 1 } several ? several : [];

    public override IReadOnlyList<string> Chosen => Services.Selection.Objects;

    /// <summary>Selects one more, or one less.</summary>
    public void Mark(TreeRow row) => Services.Selection.ToggleObject(row.Id);

    /// <summary>Selects all rows from the first selected one to this one.</summary>
    public void Extend(TreeRow row)
    {
        var all = Services.Selection.Objects;
        var (from, to) = (Rows.ToList().FindIndex(one => one.Id == (all.Count > 0 ? all[0] : row.Id)), Rows.IndexOf(row));
        if (to >= 0)
        {
            from = from < 0 ? to : from;
            var ids = Rows.Skip(Math.Min(from, to)).Take(Math.Abs(to - from) + 1).Select(one => one.Id);
            // The one it began with stays the first, and this one is the last.
            Services.Selection.SelectObjects(from <= to ? ids : ids.Reverse());
        }
    }

    private static bool Has(SceneObject item, string type) => item.Components.Any(part => part.Type == type);

    /// <summary>Boxes of texts are in front of all images.</summary>
    private static bool IsTalk(SceneObject item) => Has(item, "rowl.dialogue") && !Has(item, "rowl.sprite");

    private static string IconOf(SceneObject item) =>
        item.Components.Select(part => part.Type).Where(type => type != Place)
            .OrderBy(type => type is "rowl.character" ? 0 : type is "rowl.sprite" ? 1 : 2)
            .Select(InspectorViewModel.IconOf).FirstOrDefault() ?? "Grid";

    protected override IReadOnlyList<TreeRow> All()
    {
        if (content is null)
        {
            return [];
        }
        var known = content.Objects.Select(one => one.Id).ToHashSet();
        // Behind each other: the texts, then what has a higher layer, then what is further behind in the file.
        var inside = content.Objects.Select((item, at) => (Item: item, At: at))
            .OrderByDescending(one => IsTalk(one.Item)).ThenByDescending(one => one.Item.Layer ?? 0).ThenByDescending(one => one.At)
            .Select(one => one.Item).ToLookup(one => one.Parent is { } parent && known.Contains(parent) ? parent : "");
        var rows = new List<TreeRow>();
        TreeRow Row(SceneObject item, string parent, int depth) =>
            new(item.Id, item.Name, IconOf(item), depth, parent, inside[item.Id].Count(), IsOn: item.Active, IsLocked: item.Locked) { IsChosen = Together.Contains(item.Id) };
        void Add(string parent, int depth)
        {
            foreach (var item in inside[parent])
            {
                rows.Add(Row(item, parent, depth));
                Add(item.Id, depth + 1);
            }
        }
        Add("", 0);
        // Those that are their own ancestors would never be seen otherwise.
        var seen = rows.Select(row => row.Id).ToHashSet();
        rows.AddRange(content.Objects.Where(item => !seen.Contains(item.Id)).Select(item => Row(item, "", 0) with { Inside = 0 }));
        return rows;
    }

    protected override void OnSelected(TreeRow? row) => Services.Selection.SelectObject(row?.Id);

    /// <summary>The inspector may show something else by now, such as a variable; if several are selected they all stay.</summary>
    public override void Again(TreeRow row) => Services.Selection.SelectSubject(null);

    public override void Rename(TreeRow row, string name)
    {
        if (name.Trim() is { Length: > 0 } called && called != row.Name)
        {
            Run(Set(row.Id, "/name", called));
        }
    }

    /// <summary>In the game or not.</summary>
    public void Show(TreeRow row, bool on) => Run(Set(row.Id, "/active", on));

    /// <summary>What is locked cannot be taken hold of in the picture.</summary>
    public void Lock(TreeRow row, bool on) =>
        Run(on ? Set(row.Id, "/locked", true) : new JsonObject { ["do"] = "unset", ["target"] = row.Id, ["path"] = "/locked" });

    public override bool CanDrop(TreeRow row, TreeRow on, DropPlace place)
    {
        // Nothing hangs on itself.
        var all = All().ToDictionary(one => one.Id);
        for (var at = all.GetValueOrDefault(on.Id); at is not null; at = all.GetValueOrDefault(at.Parent))
        {
            if (at.Id == row.Id)
            {
                return false;
            }
        }
        return Object(row.Id) is { } own && Object(on.Id) is { } other && !(place == DropPlace.Inside && row.Parent == on.Id)
            // One without a place in the picture has no layer that could change.
            && (place == DropPlace.Inside || (own.Layer ?? 0) == (other.Layer ?? 0) || Has(own, Place));
    }

    public override void Drop(TreeRow row, TreeRow on, DropPlace place)
    {
        if (!CanDrop(row, on, place) || Object(row.Id) is not { } own || Object(on.Id) is not { } other || content is null || scene is null)
        {
            return;
        }
        var into = place == DropPlace.Inside ? on.Id : on.Parent.Length > 0 ? on.Parent : scene;
        var move = new JsonObject { ["do"] = "move", ["id"] = row.Id };
        if (into != (row.Parent.Length > 0 ? row.Parent : scene))
        {
            move["into"] = into;
        }
        if (place == DropPlace.Inside)
        {
            Run(move);
            return;
        }
        // Further up is further behind in the file: right behind the other one, or right before it.
        var others = content.Objects.Where(one => one.Id != row.Id).ToList();
        move["at"] = others.IndexOf(other) + (place == DropPlace.Before ? 1 : 0);
        var commands = new JsonArray(move);
        if ((own.Layer ?? 0) != (other.Layer ?? 0) && own.Components.FirstOrDefault(part => part.Type == Place) is { } where)
        {
            commands.Insert(0, Set(where.Id, "/data/layer", (long)(other.Layer ?? 0)));
        }
        Run(new JsonObject { ["do"] = "many", ["label"] = "order", ["commands"] = commands });
    }

    public override IReadOnlyList<Offer> New() => scene is null ? [] : maker.Offers(outline, content?.Objects.Any(one => Has(one, "rowl.dialogue")) == true);

    public override IReadOnlyList<Offer> Offers()
    {
        var add = new Offer("Plus", Words.Get("Scene.New"), "", null, New());
        if (Selected is not { } row)
        {
            return [add, Same("Save", "paste")];
        }
        if (Together.Count > 0)
        {
            return [add, Same("", "select-all"), Same("Plus", "duplicate"), Same("Save", "copy"), Same("Close", "cut"), Same("Save", "paste"), Same("Trash", "remove", isDanger: true)];
        }
        return
        [
            Same("Edit", "rename"),
            new Offer("Eye", Words.Get(row.IsOn ? "Objects.Hide" : "Objects.Show"), "", () => Show(row, !row.IsOn)),
            new Offer("Lock", Words.Get(row.IsLocked ? "Objects.Unlock" : "Objects.Lock"), "", () => Lock(row, !row.IsLocked)),
            new Offer("Up", Words.Get("Scene.Forward"), "move-up", () => Do("move-up")), new Offer("Down", Words.Get("Scene.Back"), "move-down", () => Do("move-down")),
            .. row.Parent.Length > 0 ? [new Offer("Layers", Words.Get("Objects.Free"), "", () => Run(new JsonObject { ["do"] = "move", ["id"] = row.Id, ["into"] = scene }))] : Array.Empty<Offer>(),
            add, Same("Plus", "duplicate"), Same("Save", "copy"), Same("Close", "cut"), Same("Save", "paste"), Same("Trash", "remove", isDanger: true),
        ];
    }

    public override bool Can(string what) => !IsWriting && scene is not null && what switch
    {
        "menu" or "paste" => true,
        "select-all" => Rows.Count > 0,
        "remove" or "duplicate" or "copy" or "cut" => Selected is not null,
        "rename" or "move-up" or "move-down" => Selected is not null && Together.Count == 0,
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
            case "move-up" or "move-down":
                var beside = All().Where(row => row.Parent == Selected!.Parent).ToList();
                var to = beside.FindIndex(row => row.Id == Selected!.Id) + (what == "move-down" ? 1 : -1);
                if (to >= 0 && to < beside.Count)
                {
                    Drop(Selected!, beside[to], what == "move-down" ? DropPlace.After : DropPlace.Before);
                }
                break;
            case "duplicate":
                _ = AddAsync(new JsonObject { ["do"] = "duplicate", ["ids"] = Ids(Chosen) });
                break;
            case "remove":
                Remove(Chosen);
                break;
            case "select-all":
                Services.Selection.SelectObjects(Rows.Select(row => row.Id));
                break;
            default:
                Ask(what);
                break;
        }
    }

    private async Task AddAsync(JsonObject command)
    {
        var here = scene;
        if (await RunAsync(command) is { Count: > 0 } made && here == scene && !IsClosed)
        {
            Services.Selection.SelectObjects(made.Skip(1).Append(made[0]));
        }
    }

    public override Task PasteAsync(string? text)
    {
        if (Clip(text, "objects") is { } clip && scene is not null)
        {
            return AddAsync(new JsonObject { ["do"] = "paste", ["what"] = clip, ["into"] = scene });
        }
        Notice = Words.Get("Scene.NothingToPaste");
        return Task.CompletedTask;
    }
}
