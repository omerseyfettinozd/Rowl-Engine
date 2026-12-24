// SPDX-License-Identifier: FSL-1.1-MIT
using System.Text.Json.Nodes;
using System.Text.RegularExpressions;
using Rowl.Editor.Core.Commands;
using Rowl.Editor.Core.Panels;
using Rowl.Editor.Core.Services;
using Rowl.Editor.Core.ViewModels;
using Rowl.Tests;
using static Rowl.Editor.Core.Tests.InterfaceThread;

namespace Rowl.Editor.Core.Tests;

/// <summary>What happened, what is different since then, and the way back.</summary>
public sealed partial class HistoryTests : IDisposable
{
    private readonly GameFolder game = new();

    private sealed class NoStore : ITextStore
    {
        public string? Read() => null;

        public void Write(string layout)
        {
        }
    }

    public HistoryTests() => Words.Language = "tr";

    public void Dispose() => game.Dispose();

    [GeneratedRegex("=> \"([a-z_]+)\",")]
    private static partial Regex Labels();

    private void With(Func<ShellViewModel, HistoryViewModel, Task> test) => Run(async () =>
    {
        var registry = new PanelRegistry();
        BuiltInPanels.AddTo(registry);
        using var shell = new ShellViewModel(registry, new NoStore());
        Assert.True(await shell.OpenAsync(game.Folder), shell.Notice);
        shell.Services!.Selection.SelectScene(GameFolder.Scene);
        var panel = (HistoryViewModel)shell.Panels!.Get(BuiltInPanels.History);
        await Until(() => panel.IsSettled, "the first look");
        await test(shell, panel);
    });

    private static async Task<string> Do(ShellViewModel shell, string command)
    {
        var done = new EngineCommand((JsonObject)JsonNode.Parse(command)!);
        await shell.Services!.Commands.DispatchAsync(done);
        return done.Made.Count > 0 ? done.Made[0] : "";
    }

    private static Task<string> Title(ShellViewModel shell, string name) =>
        Do(shell, $$"""{"do": "set", "target": "{{GameFolder.Scene}}", "path": "/title", "value": "{{name}}"}""");

    private static async Task<string> TitleNow(ShellViewModel shell) =>
        (await shell.Services!.Project.OutlineAsync()).Scenes.Single(one => one.Id == GameFolder.Scene).Title;

    private static Task Newest(HistoryViewModel panel, string text) => Until(() => panel is { IsSettled: true, Rows.Count: > 0 } && panel.Rows[0].Text == text, text);

    [Fact]
    public void Everything_that_can_be_done_has_words_for_authors()
    {
        var code = File.ReadAllText(Path.Combine(GameFolder.Engine, "crates/bridge/rowl-editor-core/src/command.rs"));
        code = code[code.IndexOf("fn label(", StringComparison.Ordinal)..code.IndexOf("fn joins(", StringComparison.Ordinal)];
        var all = Labels().Matches(code).Select(one => one.Groups[1].Value).ToList();
        Assert.True(all.Count > 30, $"{all.Count}");
        Assert.Equal([], all.Where(one => one is not ("undo" or "redo" or "point") && !Words.Has($"History.Do.{one}")));
    }

    [Fact]
    public void What_happened_is_told_the_newest_first() => With(async (shell, panel) =>
    {
        Assert.Empty(panel.Rows);
        Assert.Equal("Henüz bir şey değişmedi", panel.Empty);
        var chapter = (await shell.Services!.Project.OutlineAsync()).Chapters[0].Id;
        await Do(shell, $$"""{"do": "add_scene", "title": "Ada", "chapter": "{{chapter}}"}""");
        await Newest(panel, "Sahne eklendi");
        Assert.Equal(("Ada", "Bugün", "Plus"), (panel.Rows[0].About, panel.Rows[0].Day, panel.Rows[0].Icon));
        await panel.NameAsync("  Bölüm 1 bitti ");
        Assert.Equal("Bu anın adı artık “Bölüm 1 bitti”", panel.Notice);
        await Title(shell, "Koru");
        await Newest(panel, "Değiştirildi");
        Assert.Null(panel.Rows[1].Day);
        await shell.UndoCommand.ExecuteAsync(null);
        await Newest(panel, "Geri alındı: Değiştirildi");

        panel.Filter = HistoryFilter.Named;
        await Until(() => panel is { IsSettled: true, Rows.Count: 1 }, "the named ones");
        Assert.Equal(("Bölüm 1 bitti", "", "Flag"), (panel.Rows[0].Text, panel.Rows[0].About, panel.Rows[0].Icon));
        panel.Filter = HistoryFilter.Scene;
        await Until(() => panel is { IsSettled: true, Rows.Count: 2 }, "those of the scene");
        shell.Services.Selection.SelectScene(null);
        await Until(() => panel is { IsSettled: true, Rows.Count: 0 }, "those of no scene");
        Assert.Equal("Önce bir sahne seç", panel.Empty);
    });

    [Fact]
    public void A_long_history_comes_in_pieces() => With(async (shell, panel) =>
    {
        for (var turn = 0; turn < 130; turn++)
        {
            await Title(shell, $"Ad {turn}");
        }
        await Until(() => panel is { IsSettled: true, Rows.Count: 100, HasMore: true }, "the newest");
        panel.ShowMore();
        await Until(() => panel is { IsSettled: true, Rows.Count: 130, HasMore: false }, "all of them");
    });

    [Fact]
    public void Only_one_scene_goes_back() => With(async (shell, panel) =>
    {
        var services = shell.Services!;
        await panel.NameAsync("ilk");
        await Do(shell, $$"""{"do": "set", "target": "{{GameFolder.Dialogue}}", "path": "/data/lines/1/text", "value": "Hoşça kal."}""");
        await Title(shell, "Koru");
        await Do(shell, """{"do": "add_variable", "name": "altin", "type": "int"}""");
        await Newest(panel, "Değişken eklendi");
        var pictures = 0;
        panel.PictureReady += (width, height, pixels) => pictures += width == 480 && height == 270 && pixels.Length == 480 * 270 * 4 ? 1 : 0;
        panel.Selected = panel.Rows.Single(one => one.IsNamed);
        await Until(() => panel.Things is not null && pictures > 0, "what is different");
        // What is seen comes first.
        Assert.Equal(["Koru", "Değişkenler"], panel.Things!.Select(one => one.Name));
        Assert.Equal(["Değişti", "Sonradan eklendi"], panel.Things!.Select(one => one.State));
        var scene = panel.Things![0];
        Assert.Equal(scene, panel.Open);
        Assert.Equal(new ChangeRow("Diyalog · Diyalog · Satırlar 2 · Metin", "changed", "Nasılsın?", "Hoşça kal."), scene.Changes.Single(one => one.Now == "Hoşça kal."));
        Assert.Equal(new ChangeRow("Başlık", "changed", "Bahçe", "Koru"), scene.Changes.Single(one => one.Now == "Koru"));
        Assert.Equal((0, true), (scene.More, scene.CanGoBack));
        Assert.False(panel.Things![1].CanGoBack);
        await panel.BackAsync(panel.Things![1]);
        Assert.Single((await services.Project.OutlineAsync()).Variables);

        await panel.BackAsync(scene);
        Assert.Equal("“Koru” o anki hâline döndü. Geri alabilirsin.", panel.Notice);
        Assert.Equal("Bahçe", await TitleNow(shell));
        Assert.Single((await services.Project.OutlineAsync()).Variables);
        await Until(() => panel is { IsSettled: true, Things.Count: 1 }, "the rest");
        await shell.UndoCommand.ExecuteAsync(null);
        Assert.Equal("Koru", await TitleNow(shell));

        // What belongs to one moment is not there for another one.
        await Newest(panel, "Geri alındı: Eski hâline döndü");
        var first = panel.Selected;
        panel.Selected = panel.Rows[0];
        Assert.Null(panel.Things);
        Assert.Null(panel.Open);
        await Until(() => panel.Things is { Count: 0 }, "nothing since the newest");
        panel.Selected = panel.Rows.Single(one => one.IsNamed);
        Assert.Equal(first!.Moment.Moment, panel.Selected.Moment.Moment);

        // And all of the project.
        await Until(() => panel is { IsSettled: true, Things.Count: 2 }, "both again");
        await panel.BackAsync();
        Assert.Equal("Bahçe", await TitleNow(shell));
        Assert.Empty((await services.Project.OutlineAsync()).Variables);
        await Until(() => panel is { IsSettled: true, Things.Count: 0 }, "nothing");
        Assert.Equal("Eski hâline döndü", panel.Rows[0].Text);
    });

    [Fact]
    public void A_scene_that_was_removed_comes_back() => With(async (shell, panel) =>
    {
        await panel.NameAsync("ilk");
        await Do(shell, $$"""{"do": "remove", "ids": ["{{GameFolder.Scene}}"]}""");
        await Newest(panel, "Silindi");
        panel.Selected = panel.Rows.Single(one => one.IsNamed);
        await Until(() => panel.Things is not null, "what is different");
        var scene = panel.Things!.Single(one => one.File.Kind == "scene");
        Assert.Equal(("Bahçe", "Silindi"), (scene.Name, scene.State));
        await panel.BackAsync(scene);
        Assert.Equal("Bahçe", await TitleNow(shell));
    });

    [Fact]
    public void Something_is_tried_and_dropped() => With(async (shell, panel) =>
    {
        await panel.TryAsync();
        Assert.True(panel.IsTrying);
        await Title(shell, "Deneme");
        await panel.DropAsync();
        Assert.False(panel.IsTrying);
        Assert.Equal("Bahçe", await TitleNow(shell));
        await panel.TryAsync();
        await Title(shell, "Deneme");
        await panel.KeepAsync();
        Assert.False(panel.IsTrying);
        Assert.Equal("Deneme", await TitleNow(shell));
    });

    [Fact]
    public void Saving_gives_the_moment_a_name() => With((shell, panel) =>
    {
        Assert.True(shell.Actions.All.Single(one => one.Id == "point").TryRun());
        Assert.True(panel.IsNaming);
        Assert.Equal(BuiltInPanels.History, shell.Desk.Now.Focus);
        return Task.CompletedTask;
    });
}
