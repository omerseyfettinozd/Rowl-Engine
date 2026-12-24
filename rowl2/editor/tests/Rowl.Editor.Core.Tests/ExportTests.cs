// SPDX-License-Identifier: FSL-1.1-MIT
using System.IO.Compression;
using System.Text.Json.Nodes;
using Rowl.Editor.Core.Commands;
using Rowl.Editor.Core.Models;
using Rowl.Editor.Core.Exporting;
using Rowl.Editor.Core.Panels;
using Rowl.Editor.Core.Services;
using Rowl.Editor.Core.ViewModels;
using static Rowl.Editor.Core.Tests.InterfaceThread;

namespace Rowl.Editor.Core.Tests;

/// <summary>A game leaves the editor for players.</summary>
public sealed class ExportTests : IDisposable
{
    private readonly string place = Directory.CreateTempSubdirectory("rowl-export-").FullName;

    /// <summary>Eight by eight points. Real pictures take seconds each to pack.</summary>
    private static readonly byte[] Small = Convert.FromBase64String(
        "iVBORw0KGgoAAAANSUhEUgAAAAgAAAAICAYAAADED76LAAAAEklEQVR42mMwTpv5Hx9mGBkKAANgjEFZddhTAAAAAElFTkSuQmCC");

    private sealed class NoStore : ITextStore
    {
        public string? Read() => null;

        public void Write(string layout)
        {
        }
    }

    public ExportTests()
    {
        Words.Language = "tr";
        ProjectSession.IsSilent = true;
        foreach (var (system, player) in new[] { ("linux", "rowl-player"), ("windows", "rowl-player.exe") })
        {
            var folder = Directory.CreateDirectory(Path.Combine(place, "players", $"{system}-x86_64")).FullName;
            File.WriteAllText(Path.Combine(folder, player), system);
        }
    }

    public void Dispose() => Directory.Delete(place, recursive: true);

    private static ExportTarget For(ExportViewModel panel, string id) => panel.Targets.Single(one => one.Id == id);

    private void With(Func<ShellViewModel, ExportViewModel, Task> test) => Run(async () =>
    {
        var registry = new PanelRegistry();
        BuiltInPanels.AddTo(registry);
        var places = new ExportPlaces(Path.Combine(place, "players"), Path.Combine(place, "keys", "author.key"), Path.Combine(place, "out"));
        using var shell = new ShellViewModel(registry, new NoStore()) { Places = places };
        var project = ProjectShelf.Make(Template.All.Single(one => one.Id == "choice"), "Fener", place);
        foreach (var picture in Directory.GetFiles(Path.Combine(project, "assets", "images")))
        {
            File.WriteAllBytes(picture, Small);
        }
        Assert.True(await shell.OpenAsync(project), shell.Notice);
        var panel = (ExportViewModel)shell.Panels!.Get(BuiltInPanels.Export);
        await Until(() => panel.Targets.Count > 0 && panel.IsSettled, "what can be made");
        await test(shell, panel);
    });

    private static Task Do(ShellViewModel shell, JsonObject command) => shell.Services!.Commands.DispatchAsync(new EngineCommand(command));

    [Fact]
    public void A_game_is_made_for_every_chosen_system() => With(async (shell, panel) =>
    {
        Assert.Equal("Fener", panel.Name);
        Assert.False(For(panel, "android").IsThere);
        panel.Toggle(For(panel, "android"));
        Assert.False(panel.IsChosen(For(panel, "android")));
        Assert.True(panel.IsChosen(For(panel, "windows")));
        panel.Toggle(For(panel, "linux"));

        await panel.SetVersionAsync(" 1.2 ");
        await Until(() => panel.Version == "1.2" && panel.IsSettled, "the version");
        panel.Start();
        Assert.True(panel.IsBusy);
        Assert.False(panel.CanStart);
        await Until(() => !panel.IsBusy, "the games");
        Assert.Null(panel.Notice);
        Assert.Equal(["Fener-1.2-linux.zip", "Fener-1.2-windows.zip"], panel.Made.Select(one => one.Name));
        foreach (var game in panel.Made)
        {
            Assert.Equal(new FileInfo(game.File).Length, game.Size);
            using var zip = ZipFile.OpenRead(game.File);
            Assert.Contains(zip.Entries, one => one.Name == "game.rowlpkg");
        }
        Assert.True(File.Exists(panel.KeyFile));

        // The same game once more is no other game.
        panel.Start();
        await Until(() => !panel.IsBusy, "the games again");
        Assert.Equal(2, panel.Made.Count);
    });

    [Fact]
    public void What_a_game_is_called_is_in_the_project() => With(async (shell, panel) =>
    {
        async Task<JsonNode> Written() => (await shell.Services!.Project.WrittenAsync((await shell.Services.Project.OutlineAsync()).Project!.Id))!;
        await panel.RenameAsync("Deniz Feneri");
        await Until(() => panel.Name == "Deniz Feneri", "the name");
        await panel.RenameAsync("  ");
        Assert.Equal("Deniz Feneri", (string?)(await Written())["name"]);

        // Until somebody chooses an id, the engine makes one that stays the same.
        Assert.StartsWith("rowl.game.g", panel.AppId, StringComparison.Ordinal);
        await panel.SetAppIdAsync(panel.AppId);
        Assert.Null((await Written())["app_id"]);
        foreach (var wrong in new[] { "deniz", "com.deniz feneri", "com.1deniz", "com.şiir" })
        {
            await panel.SetAppIdAsync(wrong);
            Assert.NotNull(panel.Notice);
            Assert.Null((await Written())["app_id"]);
        }
        await panel.SetAppIdAsync("com.example.deniz");
        await Until(() => panel.HasOwnAppId && panel.AppId == "com.example.deniz", "the id");
        Assert.Null(panel.Notice);
        await panel.SetAppIdAsync("");
        await Until(() => !panel.HasOwnAppId && panel.AppId.StartsWith("rowl.game.g", StringComparison.Ordinal), "the first id");

        // It can be taken back like everything else.
        await shell.Services!.Commands.UndoAsync();
        await Until(() => panel.AppId == "com.example.deniz", "the id again");
    });

    [Fact]
    public void The_icon_is_one_of_the_images() => With(async (shell, panel) =>
    {
        PickList? list = null;
        using var listening = shell.Services!.Events.Subscribe<PickAsked>(asked => list = asked.List);
        panel.PickIcon();
        await Until(() => list is not null, "the images");
        var image = list!.Items[0];
        Assert.True(File.Exists(image.Picture));
        image.Run();
        await Until(() => panel.IconFile == image.Picture, "the icon");
    });

    [Fact]
    public void Mistakes_are_told_before_a_game_is_made() => With(async (shell, panel) =>
    {
        var outline = await shell.Services!.Project.OutlineAsync();
        // Whoever reads this scene has nowhere to go.
        File.WriteAllText(Path.Combine(shell.Services.Project.Folder, outline.Scenes[0].Path), "{");
        await shell.Services.Project.RefreshAsync();
        await Until(() => panel.KnownMistakes > 0, "the mistake");
        panel.Start();
        Assert.False(panel.IsBusy);
        Assert.True(panel.IsWarned);
        Assert.Empty(panel.Made);
        panel.ShowMistakes();
        Assert.True(shell.Desk.Now.Has(BuiltInPanels.Issues));
    });

    [Fact]
    public void A_story_that_breaks_is_shown_and_can_be_made_all_the_same() => With(async (shell, panel) =>
    {
        // Nobody can choose anything in this scene. Only somebody who plays finds that out.
        var outline = await shell.Services!.Project.OutlineAsync();
        var scene = outline.Scenes.Select(one => (one.Id, File: Path.Combine(shell.Services.Project.Folder, one.Path)))
            .First(one => File.ReadAllText(one.File).Contains("rowl.choice", StringComparison.Ordinal));
        var written = JsonNode.Parse(File.ReadAllText(scene.File))!;
        var parts = written["objects"]!.AsArray().SelectMany(one => one!["components"]!.AsArray());
        foreach (var option in parts.Where(one => (string?)one!["type"] == "rowl.choice").SelectMany(one => one!["data"]!["options"]!.AsArray()))
        {
            option!["when"] = "1 > 2";
        }
        File.WriteAllText(scene.File, written.ToJsonString());
        await shell.Services.Project.RefreshAsync();

        panel.Start();
        await Until(() => !panel.IsBusy, "the end");
        Assert.True(panel.IsWarned);
        Assert.Empty(panel.Made);
        var mistake = Assert.Single(panel.Mistakes);
        Assert.Equal((scene.Id, Words.Get("Issues.Code.story.all_false")), (mistake.Scene, mistake.Text));
        panel.Go(mistake);
        Assert.Equal(scene.Id, shell.Services.Selection.Scene);

        panel.Start(anyway: true);
        Assert.Empty(panel.Mistakes);
        await Until(() => !panel.IsBusy, "the game");
        Assert.Single(panel.Made);
        Assert.False(panel.IsWarned);
    });

    [Fact]
    public void Nothing_is_left_of_a_game_that_nobody_wants_any_more() => With(async (shell, panel) =>
    {
        panel.Start();
        panel.Stop();
        Assert.False(panel.IsBusy);
        Assert.Equal("", panel.Step);
        await shell.Services!.Project.ExportAsync(new JsonObject { ["export"] = "now" });
        Assert.Null(panel.Notice);
        // The next one is made as if nothing had happened.
        panel.Start();
        await Until(() => !panel.IsBusy, "the next game");
        Assert.Null(panel.Notice);
        Assert.Single(panel.Made);
        Assert.Single(Directory.GetFiles(panel.Folder));
    });

    [Fact]
    public void A_game_is_made_while_its_panel_is_closed() => With(async (shell, panel) =>
    {
        panel.Toggle(For(panel, "linux"));
        shell.Arrange(desk => desk.Open(BuiltInPanels.Export, shell.Room));
        panel.Start();
        shell.Arrange(desk => desk.Close(BuiltInPanels.Export));
        var room = shell.Services!.Exports;
        await Until(() => !room.IsBusy, "the games");
        var again = (ExportViewModel)shell.Panels!.Get(BuiltInPanels.Export);
        Assert.Equal(2, again.Made.Count);
        await Until(() => again.IsSettled, "the panel");
        Assert.True(again.HasKey);
    });

    [Fact]
    public void Why_a_game_cannot_be_made_is_told_in_words() => With(async (shell, panel) =>
    {
        File.WriteAllText(Path.Combine(place, "file"), "");
        var chosen = "";
        shell.Places.Moved += folder => chosen = folder;
        panel.MoveTo(Path.Combine(place, "file", "games"));
        Assert.Equal(panel.Folder, chosen);
        panel.Start();
        await Until(() => !panel.IsBusy, "the end");
        Assert.StartsWith("Windows: Dosya yazılamadı", panel.Notice, StringComparison.Ordinal);
        Assert.Empty(panel.Made);
    });
}
