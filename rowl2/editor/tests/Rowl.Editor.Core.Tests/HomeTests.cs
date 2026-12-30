// SPDX-License-Identifier: FSL-1.1-MIT
using System.Text.Json.Nodes;
using System.Text.RegularExpressions;
using Rowl.Bridge;
using Rowl.Editor.Core.Models;
using Rowl.Editor.Core.Panels;
using Rowl.Editor.Core.Services;
using Rowl.Editor.Core.ViewModels;
using Rowl.Tests;
using static Rowl.Editor.Core.Tests.InterfaceThread;

namespace Rowl.Editor.Core.Tests;

public sealed class HomeTests : IDisposable
{
    private readonly string place = Directory.CreateTempSubdirectory("rowl-home-").FullName;
    private readonly ProjectShelf shelf;

    public HomeTests()
    {
        Words.Language = "tr";
        shelf = new ProjectShelf(Path.Combine(place, "Rowl"), Path.Combine(place, "own")) { Draw = (path, width, height, pixels) => File.WriteAllText(path, $"{width}x{height}") };
    }

    private sealed class Nowhere : ITextStore
    {
        public string? Read() => null;

        public void Write(string layout)
        {
        }
    }

    public void Dispose()
    {
        Words.Language = "tr";
        Directory.Delete(place, true);
    }

    private ShellViewModel Shell()
    {
        var registry = new PanelRegistry();
        BuiltInPanels.AddTo(registry);
        return new ShellViewModel(registry, new Nowhere()) { Shelf = shelf };
    }

    public static TheoryData<string, string> Beginnings()
    {
        var all = new TheoryData<string, string>();
        foreach (var template in Template.All)
        {
            all.Add(template.Id, "tr");
            all.Add(template.Id, "en");
        }
        return all;
    }

    [Theory]
    [MemberData(nameof(Beginnings))]
    public void Every_beginning_is_a_game_without_mistakes(string id, string language) => Run(async () =>
    {
        Words.Language = language;
        var template = Template.All.Single(one => one.Id == id);
        var name = "Ayşe'nin \"Oyunu\" \\ 1";
        var one = ProjectShelf.Make(template, name, shelf.Home);
        var two = ProjectShelf.Make(template, name, shelf.Home);
        Assert.Equal(one + " 2", two);
        static string All(string folder) => string.Concat(Directory.EnumerateFiles(folder, "*.json", SearchOption.AllDirectories).Order().Select(File.ReadAllText));
        Assert.DoesNotContain("\"@", All(one), StringComparison.Ordinal);
        // Saves of players belong to one game only.
        static HashSet<string> Ids(string text) => [.. Regex.Matches(text, "[0-9a-f]{8}-[0-9a-f-]{27}").Select(found => found.Value)];
        Assert.Empty(Ids(All(one)).Intersect(Ids(All(two))));
        using var session = await ProjectSession.OpenAsync(one, new EventBus());
        var outline = await session.OutlineAsync();
        Assert.Equal(name, outline.Project!.Name);
        Assert.Contains(outline.Scenes, scene => scene.Id == outline.Project.StartScene);
        Assert.Empty(await session.IssuesAsync());
        foreach (var scene in outline.Scenes)
        {
            Assert.Empty((await session.DrawAsync(PictureView.Of(scene.Id), 64, 36, new byte[64 * 36 * 4])).Problems);
        }
        Assert.Contains($"\"{language}\"", All(one), StringComparison.Ordinal);
    });

    [Fact]
    public void The_sample_is_in_the_language_of_whoever_opens_it() => Run(() =>
    {
        Words.Language = "en";
        var template = Template.All.Single(one => one.IsSample);
        var folder = ProjectShelf.Make(template, template.Name, shelf.Home);
        var files = Directory.EnumerateFiles(folder, "*", SearchOption.AllDirectories).Where(one => Path.GetExtension(one) is ".json" or ".luau").ToList();
        var turkish = files.Single(one => Path.GetFileName(one) == "tr.json");
        Assert.DoesNotContain(files, one => Path.GetFileName(one) == "en.json");
        foreach (var file in files.Where(one => one != turkish))
        {
            Assert.DoesNotMatch("[çğışöüÇĞİŞÖÜ]", File.ReadAllText(file));
        }
        var title = JsonNode.Parse(File.ReadAllText(turkish))!["entries"]!.AsObject().Select(one => one.Value!).Single(one => (string?)one["source"] == template.Name);
        Assert.Equal("Sessiz Frekans", (string?)title["text"]);
        return Task.CompletedTask;
    });

    [Theory]
    [InlineData("Oyunum", "Oyunum")]
    [InlineData("  a/b\\c:  d?  ", "a b c d")]
    [InlineData("..", "rowl")]
    [InlineData("", "rowl")]
    [InlineData(".gizli", "gizli")]
    [InlineData("con", "rowl con")]
    [InlineData("LPT1.txt", "rowl LPT1.txt")]
    [InlineData("Comet", "Comet")]
    [InlineData("satır\nsonu", "satır sonu")]
    [InlineData("月の灯台 🌙", "月の灯台 🌙")]
    public void Folders_have_names_that_every_system_allows(string name, string folder) => Assert.Equal(folder, ProjectShelf.FolderName(name));

    [Fact]
    public void Long_names_are_cut_between_signs() =>
        Assert.Equal(new string('a', 59), ProjectShelf.FolderName(new string('a', 59) + "🌙🌙"));

    [Fact]
    public void A_project_is_made_opened_renamed_taken_away_and_brought_back() => Run(async () =>
    {
        using var shell = Shell();
        var home = shell.Home!;
        Assert.True(home.IsEmpty);
        home.ChooseCommand.Execute(Template.All[0]);
        Assert.Equal("Yeni oyun", home.Name);
        home.Name = " ";
        Assert.False(home.CreateCommand.CanExecute(null));
        home.Name = "Fener ";
        await home.CreateCommand.ExecuteAsync(null);
        Assert.Null(home.Chosen);
        Assert.Equal("Fener — Rowl Editör", shell.Title);
        var folder = shell.Folder!;
        await Until(() => shelf.List()[0].Cover is not null, "the cover");
        Assert.Equal("480x270", File.ReadAllText(shelf.List()[0].Cover!));
        // Whoever leaves gets a new one: the first scene may look different now.
        File.Delete(shelf.List()[0].Cover!);
        Assert.True(shell.Actions.Find("home").TryRun());
        Assert.Null(shell.Panels);
        Assert.False(shell.Actions.Find("home").CanRun());
        await Until(() => home.Projects is [{ Cover: not null }], "the card");

        var card = home.Projects.Single();
        card.NewName = "Son Fener";
        await card.FinishAsync();
        Assert.Null(home.Notice);
        card = home.Projects.Single();
        Assert.Equal(("Son Fener", folder), (card.Name, card.Entry.Folder));
        card.NewName = "";
        await card.FinishAsync();
        Assert.Equal("Son Fener", home.Projects.Single().Name);

        Assert.Equal("Sil", card.RemoveName);
        card.RemoveCommand.Execute(null);
        Assert.False(Directory.Exists(folder));
        // It is still known, but its folder is not there.
        Assert.False(home.Projects.Single().IsThere);
        Assert.True(home.CanBringBack);
        home.BringBackCommand.Execute(null);
        Assert.True(home.Projects.Single().IsThere);
        Assert.False(home.CanBringBack);
        await home.Projects.Single().OpenCommand.ExecuteAsync(null);
        Assert.Equal(folder, shell.Folder);
    });

    [Fact]
    public void Projects_from_elsewhere_are_only_forgotten() => Run(async () =>
    {
        using var game = new GameFolder();
        using var shell = Shell();
        var home = shell.Home!;
        await home.TakeAsync(game.Folder + Path.DirectorySeparatorChar);
        Assert.NotNull(shell.Panels);
        shell.Leave();
        await home.TakeAsync(game.Folder);
        shell.Leave();
        var card = home.Projects.Single();
        Assert.Equal(("Oyun", "Listeden çıkar"), (card.Name, card.RemoveName));
        card.RemoveCommand.Execute(null);
        Assert.True(home.IsEmpty);
        Assert.True(File.Exists(Path.Combine(game.Folder, ProjectShelf.ProjectFile)));
        await home.TakeAsync(place);
        Assert.NotNull(home.Notice);
        Assert.Null(shell.Panels);
    });

    [Fact]
    public void A_project_of_the_old_engine_is_converted() => Run(async () =>
    {
        using var shell = Shell();
        var old = Path.Combine(GameFolder.Engine, "../samples/first_light");
        var before = Directory.GetFiles(old, "*", SearchOption.AllDirectories).Order().ToList();
        await shell.Home!.TakeAsync(old);
        Assert.NotNull(shell.Panels);
        Assert.Equal(Path.Combine(shelf.Home, "first_light"), shell.Folder);
        Assert.StartsWith("Eski proje dönüştürüldü.", shell.Notice, StringComparison.Ordinal);
        Assert.Equal(before, Directory.GetFiles(old, "*", SearchOption.AllDirectories).Order());
        shell.Leave();
        // What is no project leaves nothing behind.
        var broken = Directory.CreateDirectory(Path.Combine(place, "broken")).FullName;
        File.WriteAllText(Path.Combine(broken, ProjectShelf.OldProjectFile), "{");
        await shell.Home.TakeAsync(broken);
        Assert.NotNull(shell.Home.Notice);
        Assert.Single(Directory.GetDirectories(shelf.Home));
        // On a phone the old one was only a copy.
        var copy = Path.Combine(place, "copy");
        foreach (var file in before)
        {
            var to = Path.Combine(copy, Path.GetRelativePath(old, file));
            Directory.CreateDirectory(Path.GetDirectoryName(to)!);
            File.Copy(file, to);
        }
        await shell.Home.TakeAsync(copy, isCopy: true);
        Assert.False(Directory.Exists(copy));
        Assert.NotNull(shell.Panels);
        // A copy of a new one goes to the others, and what is no project at all is gone.
        var made = shell.Folder!;
        shell.Leave();
        var game = Path.Combine(place, "coming", "game");
        Directory.CreateDirectory(Path.GetDirectoryName(game)!);
        Directory.Move(made, game);
        await shell.Home.TakeAsync(game, isCopy: true);
        Assert.Equal(Path.Combine(shelf.Home, "game"), shell.Folder);
        Assert.False(Directory.Exists(game));
        shell.Leave();
        Directory.CreateDirectory(game);
        await shell.Home.TakeAsync(game, isCopy: true);
        Assert.NotNull(shell.Home.Notice);
        Assert.False(Directory.Exists(game));
    });

    [Fact]
    public void Only_what_was_taken_away_long_ago_is_deleted()
    {
        var away = Path.Combine(shelf.Home, ".deleted");
        string Made(string name) => Directory.CreateDirectory(Path.Combine(away, name, "game")).FullName;
        var old = Made($"{DateTime.UtcNow.AddDays(-31):yyyyMMdd}-{Guid.NewGuid():N}");
        var young = Made($"{DateTime.UtcNow.AddDays(-29):yyyyMMdd}-{Guid.NewGuid():N}");
        var other = Made("20200101-notes");
        shelf.CleanUp();
        Assert.Equal((false, true, true), (Directory.Exists(old), Directory.Exists(young), Directory.Exists(other)));
        Assert.Empty(shelf.List());
        Assert.Throws<IOException>(() => shelf.PutAway(place));
    }

    [Fact]
    public void A_list_that_cannot_be_read_is_empty()
    {
        Directory.CreateDirectory(Path.Combine(place, "own"));
        foreach (var text in new[] { "{", "null", "[null]", """[{"folder": null}]""" })
        {
            File.WriteAllText(Path.Combine(place, "own", "projects.json"), text);
            Assert.Empty(shelf.List());
        }
        var folder = ProjectShelf.Make(Template.All[0], "a", shelf.Home);
        File.WriteAllText(Path.Combine(folder, ProjectShelf.ProjectFile), "{");
        Assert.Equal("a", shelf.List().Single().Name);
        Assert.Throws<BridgeException>(() => ProjectShelf.Rename(folder, "b"));
    }
}
