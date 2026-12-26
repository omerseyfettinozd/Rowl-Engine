// SPDX-License-Identifier: FSL-1.1-MIT
using System.Text.Json.Nodes;
using Rowl.Editor.Core.Models;
using Rowl.Editor.Core.Panels;
using Rowl.Editor.Core.Services;

namespace Rowl.Editor.Core.ViewModels;

/// <summary>The chapters of the project with their scenes, in the order of the story.</summary>
public sealed class ScenesViewModel : TreeViewModel
{
    private ProjectOutline? outline;

    public ScenesViewModel(IEditorServices services)
        : base(services)
    {
        On<ProjectChanged>(what =>
        {
            // Most changes are inside of components, and there may be thousands of scenes.
            if (what.Id is not { } id || outline is null || outline.Project?.Id == id || outline.Scenes.Any(scene => scene.Id == id) || outline.Chapters.Any(one => one.Id == id))
            {
                Reload();
            }
        });
        On<SelectionChanged>(_ => Follow());
        On<SubjectBrought>(_ => Arrive());
        Reload();
    }

    public override bool HasMarks => false;

    public override string NewName => Words.Get("Scenes.New");

    public override string Empty => Words.Get("Scenes.Empty");

    private bool IsChapter(string? id) => outline?.Chapters.Any(one => one.Id == id) == true;

    private void Reload() => Show(project => project.OutlineAsync(), answer =>
    {
        var before = outline;
        outline = answer;
        var scenes = answer?.Scenes ?? [];
        if (Services.Selection.Scene is not { } scene || scenes.All(entry => entry.Id != scene))
        {
            var start = scenes.FirstOrDefault(entry => entry.Id == answer?.Project?.StartScene);
            Services.Selection.SelectScene((start ?? (scenes.Count > 0 ? scenes[0] : null))?.Id);
        }
        Fill(IsChapter(Selected?.Id) ? null : Services.Selection.Scene);
        if (Services.Selection.Subject is { } subject && before?.Chapters.Any(one => one.Id == subject.Id) == true && !IsChapter(subject.Id))
        {
            // What the inspector shows is gone.
            Services.Selection.SelectSubject(null);
        }
        Arrive();
    });

    private void Arrive()
    {
        if (Services.Selection.Take(BuiltInPanels.Scenes, IsChapter) is { } subject)
        {
            Show(subject.Id);
        }
    }

    private void Follow()
    {
        if (Selected is { } row && Services.Selection.Subject?.Id == row.Id)
        {
            return;
        }
        if (Services.Selection.Scene is { } scene && scene != Selected?.Id)
        {
            Reveal(scene);
            Fill(scene);
        }
    }

    protected override IReadOnlyList<TreeRow> All()
    {
        if (outline is null)
        {
            return [];
        }
        var rows = new List<TreeRow>();
        var known = outline.Chapters.Select(one => one.Id).ToHashSet();
        var scenes = outline.Scenes.ToLookup(one => known.Contains(one.Chapter) ? one.Chapter : "");
        TreeRow Row(SceneEntry scene, string parent) =>
            new(scene.Id, scene.Title, "Image", parent.Length > 0 ? 1 : 0, parent, IsStart: scene.Id == outline.Project?.StartScene);
        foreach (var chapter in outline.Chapters)
        {
            rows.Add(new TreeRow(chapter.Id, chapter.Title, "Folder", 0, Inside: scenes[chapter.Id].Count()));
            rows.AddRange(scenes[chapter.Id].Select(scene => Row(scene, chapter.Id)));
        }
        // Those of a chapter that is gone would never be seen otherwise.
        rows.AddRange(scenes[""].Select(scene => Row(scene, "")));
        return rows;
    }

    protected override void OnSelected(TreeRow? row)
    {
        if (row is not null && IsChapter(row.Id))
        {
            Services.Selection.SelectSubject(new Subject(row.Id));
        }
        else if (row is not null)
        {
            Services.Selection.SelectScene(row.Id);
        }
    }

    public override void Again(TreeRow row) => OnSelected(row);

    public override void Rename(TreeRow row, string name)
    {
        if (name.Trim() is { Length: > 0 } title && title != row.Name)
        {
            Run(Set(row.Id, "/title", title));
        }
    }

    public override bool CanDrop(TreeRow row, TreeRow on, DropPlace place) => row.Id != on.Id
        && (IsChapter(row.Id) ? IsChapter(on.Id) && place != DropPlace.Inside : ChapterOf(on) is { } chapter && chapter != row.Parent);

    private string? ChapterOf(TreeRow row) => IsChapter(row.Id) ? row.Id : row.Parent.Length > 0 ? row.Parent : null;

    public override void Drop(TreeRow row, TreeRow on, DropPlace place)
    {
        if (!CanDrop(row, on, place))
        {
            return;
        }
        if (!IsChapter(row.Id))
        {
            // Within a chapter the story says which one comes next.
            Run(new JsonObject { ["do"] = "move", ["id"] = row.Id, ["into"] = ChapterOf(on) });
            return;
        }
        var others = outline!.Chapters.Where(one => one.Id != row.Id).ToList();
        Run(new JsonObject { ["do"] = "move", ["id"] = row.Id, ["at"] = others.FindIndex(one => one.Id == on.Id) + (place == DropPlace.After ? 1 : 0) });
    }

    public override IReadOnlyList<Offer> New() =>
    [
        new Offer("Image", Words.Get("Scenes.NewScene"), "scene-new", () => Do("scene-new")),
        new Offer("Folder", Words.Get("Scenes.NewChapter"), "", AddChapter),
    ];

    private async void AddChapter()
    {
        if (await RunAsync(new JsonObject { ["do"] = "add_chapter", ["title"] = Words.Get("Scenes.Chapter") }) is [var made, ..])
        {
            Want(made);
        }
    }

    private async void AddScene()
    {
        var chapter = Selected is { } row ? ChapterOf(row) : outline?.Chapters is [.., var last] ? last.Id : null;
        var command = new JsonObject { ["do"] = "add_scene", ["title"] = Words.Get("Scenes.Scene"), ["chapter"] = chapter };
        if (await RunAsync(command) is { Count: > 0 } made)
        {
            // Without any chapter there is a new one too.
            Want(made[^1]);
        }
    }

    public override IReadOnlyList<Offer> Offers()
    {
        if (Selected is not { } row)
        {
            return New();
        }
        if (IsChapter(row.Id))
        {
            return [Same("Edit", "rename"), Same("Up", "move-up"), Same("Down", "move-down"), .. New(), Same("Save", "paste"), Same("Trash", "remove", isDanger: true)];
        }
        var start = new Offer(row.IsStart ? "Check" : "Flag", Words.Get("Scenes.Start"), "", () => Start(row));
        var into = outline!.Chapters.Where(one => one.Id != row.Parent)
            .Select(one => new Offer("Folder", one.Title, "", () => Run(new JsonObject { ["do"] = "move", ["id"] = row.Id, ["into"] = one.Id }))).ToList();
        return
        [
            new Offer("Book", Words.Get("Flow.Write"), "follow", () => Do("follow")), .. GameViewModel.OffersFor(Services, row.Id), Same("Edit", "rename"), start,
            .. into.Count > 0 ? [new Offer("Folder", Words.Get("Scenes.MoveTo"), "", null, into)] : Array.Empty<Offer>(),
            .. New(), Same("Plus", "duplicate"), Same("Save", "copy"), Same("Close", "cut"), Same("Save", "paste"), Same("Trash", "remove", isDanger: true),
        ];
    }

    private void Start(TreeRow row)
    {
        if (outline?.Project is { } project && !row.IsStart)
        {
            Run(Set(project.Id, "/start_scene", row.Id));
        }
    }

    public override bool Can(string what) => !IsWriting && what switch
    {
        "menu" or "paste" or "scene-new" => true,
        "scene-next" or "scene-before" => outline is { Scenes.Count: > 1 },
        "rename" or "remove" => Selected is not null,
        "move-up" or "move-down" => IsChapter(Selected?.Id),
        "duplicate" or "copy" or "cut" or "follow" => Selected is not null && !IsChapter(Selected.Id),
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
            case "scene-new":
                AddScene();
                break;
            case "scene-next" or "scene-before":
                var scenes = outline!.Scenes.ToList();
                var next = scenes.FindIndex(one => one.Id == Services.Selection.Scene) + (what == "scene-next" ? 1 : -1);
                if (next >= 0 && next < scenes.Count)
                {
                    Services.Selection.SelectScene(scenes[next].Id);
                }
                break;
            case "move-up" or "move-down":
                var chapters = outline!.Chapters.ToList();
                var to = chapters.FindIndex(one => one.Id == Selected!.Id) + (what == "move-down" ? 1 : -1);
                if (to >= 0 && to < chapters.Count)
                {
                    Run(new JsonObject { ["do"] = "move", ["id"] = Selected!.Id, ["at"] = to });
                }
                break;
            case "duplicate":
                Duplicate(new JsonObject { ["do"] = "duplicate", ["ids"] = new JsonArray(Selected!.Id) });
                break;
            case "remove":
                Remove(Selected!.Id);
                break;
            case "follow":
                Services.Events.Publish(new PanelAsked(BuiltInPanels.Script));
                break;
            default:
                Ask(what);
                break;
        }
    }

    private async void Duplicate(JsonObject command)
    {
        if (await RunAsync(command) is [var made, ..])
        {
            Services.Selection.SelectScene(made);
        }
    }

    public override async Task PasteAsync(string? text)
    {
        if (Clip(text, "scenes") is not { } clip)
        {
            Notice = Words.Get("Flow.NothingToPaste");
            return;
        }
        var into = Selected is { } row ? ChapterOf(row) : null;
        if (await RunAsync(new JsonObject { ["do"] = "paste", ["what"] = clip, ["into"] = into }) is [var made, ..])
        {
            Services.Selection.SelectScene(made);
        }
    }
}
