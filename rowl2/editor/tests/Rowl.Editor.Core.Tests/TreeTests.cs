// SPDX-License-Identifier: FSL-1.1-MIT
using System.Text.Json.Nodes;
using Rowl.Editor.Core.Commands;
using Rowl.Editor.Core.Models;
using Rowl.Editor.Core.Panels;
using Rowl.Editor.Core.Services;
using Rowl.Editor.Core.ViewModels;
using Rowl.Tests;
using static Rowl.Editor.Core.Tests.InterfaceThread;

namespace Rowl.Editor.Core.Tests;

/// <summary>The trees of scenes and of objects.</summary>
public sealed class TreeTests : IDisposable
{
    private readonly GameFolder game = new();

    private sealed class NoStore : ITextStore
    {
        public string? Read() => null;

        public void Write(string layout)
        {
        }
    }

    public TreeTests() => Words.Language = "tr";

    public void Dispose() => game.Dispose();

    private void With<T>(string panel, Func<ShellViewModel, T, Task> test)
        where T : TreeViewModel => Run(async () =>
    {
        var registry = new PanelRegistry();
        BuiltInPanels.AddTo(registry);
        using var shell = new ShellViewModel(registry, new NoStore());
        Assert.True(await shell.OpenAsync(game.Folder), shell.Notice);
        _ = shell.Panels!.Get(BuiltInPanels.Scenes);
        var tree = (T)shell.Panels.Get(panel);
        await Until(() => tree.Rows.Count > 0, "rows");
        await test(shell, tree);
    });

    private static async Task<string> Do(ShellViewModel shell, string command)
    {
        var done = new EngineCommand((JsonObject)JsonNode.Parse(command)!);
        await shell.Services!.Commands.DispatchAsync(done);
        return done.Made is [var first, ..] ? first : "";
    }

    private static string Seen(TreeViewModel tree) =>
        string.Join(' ', tree.Rows.Select(row => new string('>', row.Depth) + row.Name.Replace(' ', '_') + (row.IsStart ? "*" : "")));

    private static TreeRow Row(TreeViewModel tree, string name) => tree.Rows.Single(row => row.Name == name);

    [Fact]
    public void Scenes_stand_in_their_chapters_and_can_be_moved() => With<ScenesViewModel>(BuiltInPanels.Scenes, async (shell, tree) =>
    {
        var chapter = tree.Rows[0];
        Assert.Equal((1, "Bahçe"), (chapter.Inside, tree.Rows[1].Name));
        await Until(() => tree.Selected?.Name == "Bahçe", "the first scene");
        var asked = new List<string>();
        tree.Asked += asked.Add;
        tree.Do("scene-new");
        await Until(() => asked.Contains("rename"), "a name is asked for");
        Assert.Equal(("Yeni sahne", 2), (tree.Selected?.Name, tree.Rows[0].Inside));
        Assert.Equal(tree.Selected!.Id, shell.Services!.Selection.Scene);
        tree.Rename(tree.Selected, "  İskele ");
        await Until(() => tree.Selected?.Name == "İskele", "the name");
        tree.Rename(chapter, "Bir");
        tree.New()[1].Run!();
        await Until(() => asked.Count == 2 && tree.Rows.Count == 4, "a chapter");
        // The other panels still show the scene.
        Assert.Equal(("Yeni bölüm", Row(tree, "İskele").Id), (tree.Selected.Name, shell.Services.Selection.Scene));
        tree.Rename(tree.Selected, "İki");
        await Until(() => Seen(tree) == "Bir >Bahçe* >İskele İki" || Seen(tree) == "Bir >Bahçe >İskele İki", Seen(tree));

        Assert.False(tree.CanDrop(Row(tree, "İskele"), Row(tree, "Bir"), DropPlace.Inside));
        Assert.False(tree.CanDrop(Row(tree, "İki"), Row(tree, "Bahçe"), DropPlace.Before));
        tree.Drop(Row(tree, "İskele"), Row(tree, "İki"), DropPlace.Inside);
        await Until(() => Seen(tree).EndsWith("İki >İskele", StringComparison.Ordinal), "the other chapter");
        tree.Drop(Row(tree, "İki"), Row(tree, "Bir"), DropPlace.Before);
        await Until(() => Seen(tree).StartsWith("İki >İskele Bir", StringComparison.Ordinal), "another order");
        tree.Selected = Row(tree, "İki");
        tree.Do("move-down");
        await Until(() => Seen(tree).StartsWith("Bir", StringComparison.Ordinal), "and back");

        // The game begins somewhere else.
        tree.Selected = Row(tree, "İskele");
        tree.Offers().Single(one => one.Icon == "Flag").Run!();
        await Until(() => Row(tree, "İskele").IsStart && !Row(tree, "Bahçe").IsStart, "the flag");

        // Closed, searched, and opened for what is selected elsewhere.
        tree.Toggle(Row(tree, "Bir"));
        Assert.Equal("Bir İki >İskele*", Seen(tree));
        tree.Query = "bahce";
        Assert.Equal("Bir >Bahçe", Seen(tree));
        tree.Query = "";
        Assert.Equal("Bir İki >İskele*", Seen(tree));
        shell.Services.Selection.SelectScene(GameFolder.Scene);
        Assert.Equal(("Bir >Bahçe İki >İskele*", "Bahçe"), (Seen(tree), tree.Selected?.Name));

        var text = await tree.CopyAsync();
        await tree.PasteAsync("something else");
        Assert.NotNull(tree.Notice);
        await tree.PasteAsync(text);
        await Until(() => tree.Rows.Count == 5 && tree.Selected?.Id != GameFolder.Scene, "the copy");
        tree.Do("remove");
        await Until(() => tree.Rows.Count == 4, "it is gone");
        await Until(() => tree.Selected?.IsStart == true, "another one is selected");
    });

    [Fact]
    public void Objects_are_ordered_from_the_front_to_the_back() => With<ObjectsViewModel>(BuiltInPanels.Objects, async (shell, tree) =>
    {
        var image = Path.Combine(game.Folder, "assets", "images", "a.png");
        Directory.CreateDirectory(Path.GetDirectoryName(image)!);
        await File.WriteAllBytesAsync(image, Convert.FromBase64String("iVBORw0KGgoAAAANSUhEUgAAAAEAAAABCAYAAAAfFcSJAAAADUlEQVR42mNk+M9QDwADhgGAWjR9awAAAABJRU5ErkJggg=="));
        await shell.ReturnAsync();
        string Add(string name, int layer) => $$$"""{"do": "add_object", "scene": "{{{GameFolder.Scene}}}", "name": "{{{name}}}", "components": [{"type": "rowl.transform", "data": {"layer": {{{layer}}}, "size": [50, 50]}}, {"type": "rowl.sprite", "data": {"image": "asset:images/a.png"}}]}""";
        await Do(shell, Add("Gök", 0));
        await Do(shell, Add("Deniz", 0));
        await Do(shell, Add("Ayşe", 5));
        await Until(() => Seen(tree) == "Diyalog Ayşe Deniz Gök", "the order");
        async Task<IEnumerable<string>> Painted() => (await shell.Services!.Project.DrawAsync(PictureView.Of(GameFolder.Scene), 8, 8, new byte[256])).Objects
            .Select(one => tree.Rows.First(row => row.Id == one.Id).Name).Reverse();
        Assert.Equal(["Diyalog", "Ayşe", "Deniz", "Gök"], await Painted());

        // It gets the layer of its new neighbour.
        tree.Drop(Row(tree, "Gök"), Row(tree, "Ayşe"), DropPlace.Before);
        await Until(() => Seen(tree) == "Diyalog Gök Ayşe Deniz", "in front");
        Assert.Equal(["Diyalog", "Gök", "Ayşe", "Deniz"], await Painted());
        tree.Drop(Row(tree, "Gök"), Row(tree, "Deniz"), DropPlace.After);
        await Until(() => Seen(tree) == "Diyalog Ayşe Deniz Gök", "behind");
        Assert.Equal(["Diyalog", "Ayşe", "Deniz", "Gök"], await Painted());
        tree.Selected = Row(tree, "Gök");
        tree.Do("move-up");
        await Until(() => Seen(tree) == "Diyalog Ayşe Gök Deniz", "one step");
        Assert.Equal(GameFolder.Scene, shell.Services!.Selection.Scene);
        Assert.Equal(Row(tree, "Gök").Id, shell.Services.Selection.Object);

        // One hangs on another one, and not on itself.
        tree.Drop(Row(tree, "Gök"), Row(tree, "Ayşe"), DropPlace.Inside);
        await Until(() => Seen(tree) == "Diyalog Ayşe >Gök Deniz", "inside");
        Assert.False(tree.CanDrop(Row(tree, "Ayşe"), Row(tree, "Gök"), DropPlace.Inside));
        Assert.False(tree.CanDrop(Row(tree, "Ayşe"), Row(tree, "Gök"), DropPlace.After));
        tree.Offers().Single(one => one.Name == "Bağlı olduğu nesneden ayır").Run!();
        await Until(() => Row(tree, "Gök").Depth == 0, "free again");
    });

    [Fact]
    public void Objects_are_hidden_locked_and_made() => With<ObjectsViewModel>(BuiltInPanels.Objects, async (shell, tree) =>
    {
        var scene = (SceneViewModel)shell.Panels!.Get(BuiltInPanels.Scene);
        scene.Resize(640, 360);
        await Until(() => scene.Things.Count == 1 && scene.IsSettled, "the picture");
        var middle = scene.Things[0].Middle;
        Assert.Single(scene.At(middle));
        tree.Lock(tree.Rows[0], true);
        await Until(() => tree.Rows[0].IsLocked && scene.IsSettled && scene.IsLocked(GameFolder.Object), "the lock");
        shell.Services!.Selection.SelectObject(GameFolder.Object);
        Assert.Empty(scene.At(middle));
        Assert.Empty(scene.Grips);
        Assert.False(scene.Begin(Core.Stage.Grip.Move, middle));
        tree.Lock(tree.Rows[0], false);
        await Until(() => !tree.Rows[0].IsLocked, "it is open");
        Assert.DoesNotContain("locked", game.SceneText, StringComparison.Ordinal);
        tree.Show(tree.Rows[0], false);
        await Until(() => !tree.Rows[0].IsOn, "it is hidden");
        Assert.Contains("\"active\": false", game.SceneText, StringComparison.Ordinal);

        tree.New().Single(one => one.Icon == "Grid").Run!();
        await Until(() => tree.Rows.Count == 2 && tree.Selected?.Id != GameFolder.Object && tree.Selected is not null, "an object");
        tree.Rename(tree.Selected!, "Kapı");
        await Until(() => tree.Selected?.Name == "Kapı", "its name");
        tree.Do("duplicate");
        await Until(() => tree.Rows.Count == 3, "two of them");
        tree.Do("remove");
        await Until(() => tree.Rows.Count == 2, "one less");
        Assert.Null(tree.Notice);
    });
}
