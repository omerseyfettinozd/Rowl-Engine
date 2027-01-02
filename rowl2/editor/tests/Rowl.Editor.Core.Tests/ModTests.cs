// SPDX-License-Identifier: FSL-1.1-MIT
using System.IO.Compression;
using System.Text.Json.Nodes;
using Rowl.Tests;
using Rowl.Editor.Core.Commands;
using Rowl.Editor.Core.Exporting;
using Rowl.Editor.Core.Panels;
using Rowl.Editor.Core.Services;
using Rowl.Editor.Core.ViewModels;
using static Rowl.Editor.Core.Tests.InterfaceThread;

namespace Rowl.Editor.Core.Tests;

/// <summary>A mod or an additional package from the first click to the file that players get.</summary>
public sealed class ModTests : IDisposable
{
    private readonly string place = Directory.CreateTempSubdirectory("rowl-mod-").FullName;
    private readonly ProjectShelf shelf;

    private sealed class NoStore : ITextStore
    {
        public string? Read() => null;

        public void Write(string layout)
        {
        }
    }

    public ModTests()
    {
        Words.Language = "tr";
        ProjectSession.IsSilent = true;
        shelf = new ProjectShelf(Path.Combine(place, "home"), Path.Combine(place, "own"));
        Players.Make(Path.Combine(place, "players"));
    }

    public void Dispose()
    {
        Words.Language = "tr";
        Directory.Delete(place, recursive: true);
    }

    private ShellViewModel Shell()
    {
        var registry = new PanelRegistry();
        BuiltInPanels.AddTo(registry);
        return new ShellViewModel(registry, new NoStore())
        {
            Shelf = shelf,
            Places = new ExportPlaces(Path.Combine(place, "players"), Path.Combine(place, "keys", "author.key"), Path.Combine(place, "out")),
        };
    }

    /// <summary>Eight by eight points. Real pictures take seconds each to pack.</summary>
    private static readonly byte[] Small = Convert.FromBase64String(
        "iVBORw0KGgoAAAANSUhEUgAAAAgAAAAICAYAAADED76LAAAAEklEQVR42mMwTpv5Hx9mGBkKAANgjEFZddhTAAAAAElFTkSuQmCC");

    private string Game()
    {
        var folder = ProjectShelf.Make(Template.All.Single(one => one.Id == "choice"), "Fener", shelf.Home);
        foreach (var picture in Directory.GetFiles(Path.Combine(folder, "assets", "images")))
        {
            File.WriteAllBytes(picture, Small);
        }
        return folder;
    }

    private static async Task<ExportViewModel> Panel(ShellViewModel shell)
    {
        var panel = (ExportViewModel)shell.Panels!.Get(BuiltInPanels.Export);
        await Until(() => panel is { Targets.Count: > 0, IsSettled: true, Mod: not null, Changes: not null }, "what differs");
        return panel;
    }

    [Fact]
    public void A_mod_is_begun_changed_and_made() => Run(async () =>
    {
        Game();
        using var shell = Shell();
        var home = shell.Home!;
        home.Refresh();
        var card = Assert.Single(home.Projects);
        Assert.True(card.CanBeModded);
        card.MakeMod();
        Assert.True(home.IsMaking);
        Assert.Equal(("Fener modu", Words.Get("Home.ModOf", "Fener")), (home.Name, home.MakingWhat));
        Assert.False(home.CreateCommand.CanExecute(null));
        (home.Name, home.Author) = ("Işıksız Gece", " Şule Ak ");
        await home.CreateCommand.ExecuteAsync(null);
        Assert.Null(home.Notice);
        Assert.False(home.IsMaking);
        Assert.Equal(Path.Combine(shelf.Home, "Işıksız Gece"), shell.Folder);

        var panel = await Panel(shell);
        Assert.True(panel.IsMod);
        Assert.Equal(("sule-ak.isiksiz-gece", "1.0.0", "Şule Ak"), (panel.Mod!.Id, panel.Mod.Version, panel.Mod.Author));
        Assert.Equal("Işıksız Gece", Assert.Single(panel.Mod.Texts).Name);
        Assert.Empty(panel.Changes!.Files);
        // It fits every system, so there is nothing else to choose.
        var target = Assert.Single(panel.Targets);
        Assert.Equal(("mod", true), (target.Id, target.IsThere && panel.IsChosen(target)));
        panel.Start();
        await Until(() => !panel.IsBusy, "the end");
        Assert.Contains(Words.Get("Export.Error.nothing_new"), panel.Notice, StringComparison.Ordinal);

        await panel.SetModAboutAsync("tr", "Fener bu gece yanmıyor.");
        await panel.SetModVersionAsync("1.1.0");
        await shell.Services!.Commands.DispatchAsync(new EngineCommand(new JsonObject { ["do"] = "add_scene", ["title"] = "Karanlık" }));
        await Until(() => panel is { Mod.Version: "1.1.0", Changes.Files.Count: > 0 }, "the new scene");
        Assert.Contains("Karanlık", panel.Changes!.Names);
        panel.Start(anyway: true);
        await Until(() => !panel.IsBusy, "the file");
        Assert.Null(panel.Notice);
        var made = Assert.Single(panel.Made);
        Assert.Equal("Işıksız Gece-1.1.0.rowlmod", made.Name);
        Assert.True(made.Size > 0);

        // The shelf knows both by their names, and there is no mod of a mod.
        shell.Leave();
        home.Refresh();
        Assert.Equal(["Fener", "Işıksız Gece"], home.Projects.Select(one => one.Name).Order());
        var own = home.Projects.Single(one => one.Name != "Fener");
        Assert.False(own.CanBeModded);
        Assert.StartsWith(Words.Get("Home.IsMod"), own.Detail, StringComparison.Ordinal);
        ProjectShelf.Rename(own.Entry.Folder, "Zifiri");
        home.Refresh();
        Assert.Equal(["Fener", "Zifiri"], home.Projects.Select(one => one.Name).Order());
    });

    [Fact]
    public void What_a_mod_says_is_written_only_when_it_makes_sense() => Run(async () =>
    {
        var folder = ProjectShelf.MakeMod(Game(), "Gece", "Ada", shelf.Home);
        using var shell = Shell();
        Assert.True(await shell.OpenAsync(folder), shell.Notice);
        var panel = await Panel(shell);
        async Task Refused(Task task, string key)
        {
            await task;
            Assert.Equal(Words.Get(key), panel.Notice);
        }
        await Refused(panel.SetModVersionAsync("1.0"), "Export.Mod.BadVersion");
        await Refused(panel.SetModIdAsync("Ada Gece"), "Export.Mod.BadId");
        await Refused(panel.SetModIdAsync("rowl.gece"), "Export.Mod.BadId");
        await Refused(panel.SetModOthersAsync(true, "ada.lib 1.0 ada"), "Export.Mod.BadOthers");
        await panel.SetModNameAsync("tr", " ");
        Assert.Equal("Gece", panel.Mod!.Texts[0].Name);

        await panel.SetModOthersAsync(true, "ada.lib >=1.0, <2.0, ada.extra? ^3, can.x");
        await panel.SetModOthersAsync(false, "ece.other");
        await panel.SetModPersistentAsync(true);
        await Until(() => panel.Mod is { IsPersistent: true, Conflicts: "ece.other" }, "what was written");
        Assert.Null(panel.Notice);
        Assert.Equal("ada.lib >=1.0, <2.0, ada.extra? ^3, can.x", panel.Mod.Depends);
        // The engine reads the same.
        Assert.DoesNotContain(await shell.Services!.Project.IssuesAsync(), one => one.Code.StartsWith("mod.", StringComparison.Ordinal));
        await panel.SetModOthersAsync(true, "");
        await panel.SetModPersistentAsync(false);
        await Until(() => panel.Mod is { IsPersistent: false, Depends: "" }, "that it is gone");

        // A mod cannot change the settings of the game.
        Assert.False(panel.Changes!.HasSettings);
        await panel.SetVersionAsync("9");
        await Until(() => panel.Changes!.HasSettings, "the warning");
    });

    [Fact]
    public void A_mod_is_begun_from_a_file_unless_its_makers_mind() => Run(async () =>
    {
        var folder = Game();
        using var shell = Shell();
        async Task<string> Packed(bool onlyOwn)
        {
            Assert.True(await shell.OpenAsync(folder), shell.Notice);
            var panel = (ExportViewModel)shell.Panels!.Get(BuiltInPanels.Export);
            await Until(() => panel is { Targets.Count: > 0, IsSettled: true }, "what can be made");
            await panel.SetOnlyOwnModsAsync(onlyOwn);
            await Until(() => panel.OnlyOwnMods == onlyOwn && panel.IsSettled, "whose mods are taken");
            foreach (var one in panel.Targets.Where(one => panel.IsChosen(one) != (one.Id == "linux")))
            {
                panel.Toggle(one);
            }
            panel.Start(anyway: true);
            await Until(() => !panel.IsBusy, "the game");
            var file = Path.Combine(place, $"{onlyOwn}.rowlpkg");
            using var zip = ZipFile.OpenRead(Assert.Single(panel.Made).File);
            zip.Entries.Single(one => one.Name == "game.rowlpkg").ExtractToFile(file);
            shell.Leave();
            return file;
        }
        var copy = new ModSource(await Packed(false), "Fener", IsCopy: true);
        var home = shell.Home!;
        home.ChooseGame(copy);
        (home.Name, home.Author) = ("夜", "愛");
        await home.CreateCommand.ExecuteAsync(null);
        Assert.Null(home.Notice);
        // Nobody needs the copy any more, and letters that no id can have are no hindrance.
        Assert.False(File.Exists(copy.From));
        var panel = await Panel(shell);
        Assert.StartsWith("author.mod-", panel.Mod!.Id, StringComparison.Ordinal);
        Assert.Empty(panel.Changes!.Files);
        shell.Leave();

        var strict = new ModSource(await Packed(true), "Fener", IsCopy: true);
        home.ChooseGame(strict);
        home.Author = "Ada";
        var before = Directory.GetDirectories(shelf.Home).Length;
        await home.CreateCommand.ExecuteAsync(null);
        Assert.Equal(Words.Get("Home.ModError.not_allowed"), home.Notice);
        Assert.Equal(before, Directory.GetDirectories(shelf.Home).Length);
        Assert.True(home.IsMaking);
        home.CancelCommand.Execute(null);
        Assert.False(File.Exists(strict.From));
    });
}
