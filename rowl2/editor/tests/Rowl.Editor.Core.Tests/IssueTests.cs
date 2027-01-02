// SPDX-License-Identifier: FSL-1.1-MIT
using System.Text.Json.Nodes;
using Rowl.Editor.Core.Commands;
using Rowl.Editor.Core.Panels;
using Rowl.Editor.Core.Script;
using Rowl.Editor.Core.Screens;
using Rowl.Editor.Core.Services;
using Rowl.Editor.Core.ViewModels;
using Rowl.Tests;
using static Rowl.Editor.Core.Tests.InterfaceThread;

namespace Rowl.Editor.Core.Tests;

/// <summary>What is not right, the way there, and what the editor remembers of itself.</summary>
public sealed class IssueTests : IDisposable
{
    private const string Nobody = "00000000-0000-7000-8000-0000000000ff";
    private readonly GameFolder game = new();

    private sealed class NoStore : ITextStore
    {
        public string? Read() => null;

        public void Write(string layout)
        {
        }
    }

    public IssueTests() => Words.Language = "tr";

    public void Dispose() => game.Dispose();

    private void With(Func<ShellViewModel, IssuesViewModel, Task> test) => Run(async () =>
    {
        var registry = new PanelRegistry();
        BuiltInPanels.AddTo(registry);
        using var shell = new ShellViewModel(registry, new NoStore());
        Assert.True(await shell.OpenAsync(game.Folder), shell.Notice);
        var issues = Panel<IssuesViewModel>(shell, BuiltInPanels.Issues);
        await Until(() => issues.IsKnown, "the first look");
        await test(shell, issues);
    });

    private static T Panel<T>(ShellViewModel shell, string id)
        where T : IPanelViewModel => (T)shell.Panels!.Get(id);

    private static async Task<string> Do(ShellViewModel shell, JsonObject command)
    {
        var done = new EngineCommand(command);
        await shell.Services!.Commands.DispatchAsync(done);
        return done.Made.Count > 0 ? done.Made[0] : "";
    }

    private static Task<string> Do(ShellViewModel shell, string command) => Do(shell, (JsonObject)JsonNode.Parse(command)!);

    private static async Task<IssueRow> Found(IssuesViewModel issues, string code)
    {
        await Until(() => issues.Rows.Any(one => one.Issue.Code == code), code);
        return issues.Rows.First(one => one.Issue.Code == code);
    }

    [Fact]
    public void Everything_that_can_be_wrong_has_words_for_authors()
    {
        // The engine says them all; whoever adds one also has to say it here.
        string[] own = ["crates/core/rowl-schema/src", "crates/core/rowl-story/src", "crates/bridge/rowl-editor-core/src"];
        // What is wrong with several mods together is told to players, not to authors.
        string[] mods = ["mod.json", "mod.field", "mod.permission"];
        var texts = own.SelectMany(one => Directory.EnumerateFiles(Path.Combine(GameFolder.Engine, one), "*.rs")).Select(File.ReadAllText);
        var codes = texts.SelectMany(text => System.Text.RegularExpressions.Regex.Matches(text, "\"((?:schema|story|editor)\\.[a-z_]+)\"").Select(one => one.Groups[1].Value)).Concat(mods).Distinct().ToList();
        Assert.True(codes.Count > 30, $"{codes.Count}");
        foreach (var language in new[] { "tr", "en" })
        {
            Words.Language = language;
            Assert.Equal([], codes.Where(code => !Words.Has($"Issues.Code.{code}") && !Words.Has($"Code.Wrong.{code}")));
        }
    }

    [Fact]
    public void Mistakes_come_first_and_are_counted() => With(async (shell, issues) =>
    {
        Assert.Empty(issues.Rows);
        Assert.Equal("Sorun yok", issues.Empty);
        var chapter = (await shell.Services!.Project.OutlineAsync()).Chapters[0].Id;
        await Do(shell, $$"""{"do": "add_scene", "title": "Ada", "chapter": "{{chapter}}"}""");
        var alone = await Found(issues, "editor.never_seen");
        Assert.Equal(("“Ada” sahnesine giden bir yol yok", "Ada", false), (alone.Text, alone.Where, alone.IsMistake));
        Assert.Equal(0, shell.MistakeCount);
        await Do(shell, $$"""{"do": "add_component", "object": "{{GameFolder.Object}}", "component": {"type": "rowl.sprite", "data": {"image": "asset:images/yok.png"} } }""");
        var missing = await Found(issues, "editor.missing_asset");
        Assert.Equal(("“images/yok.png” dosyası projede yok", "Bahçe", true), (missing.Text, missing.Where, missing.IsMistake));
        Assert.Equal([missing, alone], issues.Rows);
        Assert.Equal(1, shell.MistakeCount);

        issues.Filter = IssueFilter.Warnings;
        Assert.Equal([alone], issues.Rows);
        Assert.Equal((2, 1, 1), (issues.CountOf(IssueFilter.All), issues.CountOf(IssueFilter.Mistakes), issues.CountOf(IssueFilter.Warnings)));
        issues.Filter = IssueFilter.Mistakes;
        await shell.UndoCommand.ExecuteAsync(null);
        await Until(() => issues.Rows.Count == 0, "that it is gone");
        Assert.Equal("Bunlardan yok", issues.Empty);
        Assert.Equal(0, shell.MistakeCount);
    });

    [Fact]
    public void A_value_is_found_in_the_inspector() => With(async (shell, issues) =>
    {
        await Do(shell, $$"""{"do": "add_component", "object": "{{GameFolder.Object}}", "component": {"type": "rowl.sprite", "data": {"image": "asset:images/yok.png"} } }""");
        var row = await Found(issues, "editor.missing_asset");
        FieldViewModel? went = null;
        var inspector = Panel<InspectorViewModel>(shell, BuiltInPanels.Inspector);
        inspector.Went += field => went = field;
        await issues.GoAsync(row);
        await Until(() => went is not null, "the field");
        Assert.Equal("/data/image", went!.Path);
        Assert.Equal(GameFolder.Object, shell.Services!.Selection.Object);
        Assert.Equal(BuiltInPanels.Inspector, shell.Desk.Now.Focus);
        Assert.Null(issues.Notice);
    });

    [Fact]
    public void A_line_is_found_where_the_story_is_written() => With(async (shell, issues) =>
    {
        const string Second = "00000000-0000-7000-8000-0000000000c2";
        await Do(shell, $$"""{"do": "set", "target": "{{GameFolder.Dialogue}}", "path": "/data/lines/1/voice", "value": "asset:audio/yok.ogg"}""");
        await issues.GoAsync(await Found(issues, "editor.missing_asset"));
        Assert.Equal(BuiltInPanels.Script, shell.Desk.Now.Focus);
        // The panel is only made now, and still knows where to go.
        var script = Panel<ScriptViewModel>(shell, BuiltInPanels.Script);
        await Until(() => script.Current?.Part.Key == Second, "the line");
    });

    [Fact]
    public void A_tag_that_players_would_see_is_told() => With(async (shell, issues) =>
    {
        const string Second = "00000000-0000-7000-8000-0000000000c2";
        await Do(shell, $$"""{"do": "set", "target": "{{GameFolder.Dialogue}}", "path": "/data/lines/1/text", "value": "<wave>Deniz</wave>"}""");
        var row = await Found(issues, "editor.tag_value");
        Assert.Equal(("“<wave>” etiketinin değeri eksik ya da yanlış; oyunda yazı olarak görünür", "Bahçe", false), (row.Text, row.Where, row.IsMistake));
        await issues.GoAsync(row);
        var script = Panel<ScriptViewModel>(shell, BuiltInPanels.Script);
        await Until(() => script.Current?.Part.Key == Second, "the line");
    });

    [Fact]
    public void A_way_that_leads_nowhere_is_found_where_it_is_written() => With(async (shell, issues) =>
    {
        game.SceneText = game.SceneText.Replace("\"objects\"", $$"""
            "flow": {"next": [{"id": "00000000-0000-7000-8000-0000000000e1", "to": "{{Nobody}}"}]}, "objects"
            """, StringComparison.Ordinal);
        await shell.ReturnAsync();
        var script = (ScriptViewModel)shell.Panels!.Get(BuiltInPanels.Script);
        await issues.GoAsync(await Found(issues, "schema.missing_target"));
        Assert.Equal(GameFolder.Scene, shell.Services!.Selection.Scene);
        Assert.Equal(BuiltInPanels.Script, shell.Desk.Now.Focus);
        await Until(() => script.Current?.Kind == PartKind.Exit, "the way");
    });

    [Fact]
    public void A_mistake_in_a_script_leads_to_its_line() => With(async (shell, issues) =>
    {
        await Do(shell, """{"do": "write_script", "asset": "asset:scripts/a.luau", "text": "local a = 1\nif a the\n"}""");
        await issues.GoAsync(await Found(issues, "editor.script_syntax"));
        Assert.Equal(new ScriptPlace("asset:scripts/a.luau", 2), shell.Services!.Selection.Script);
        Assert.Equal(BuiltInPanels.Code, shell.Desk.Now.Focus);
        var inside = await Do(shell, $$"""{"do": "add_component", "object": "{{GameFolder.Object}}", "component": {"type": "rowl.script", "data": {"code": "\nrowl.yok()"} } }""");
        var row = await Found(issues, "editor.unknown_function");
        Assert.Equal("Bahçe, 2. satır", row.Where);
        await issues.GoAsync(row);
        var place = shell.Services.Selection.Script!;
        Assert.Equal(2, place.Line);
        Assert.NotEqual("asset:scripts/a.luau", place.About);
        Assert.True(inside.Length == 0 || inside == place.About);
    });

    [Fact]
    public void Things_with_a_panel_of_their_own_are_found_there() => With(async (shell, issues) =>
    {
        var services = shell.Services!;
        var person = await Do(shell, """{"do": "add_file", "kind": "character", "name": "Ali", "data": {"layers": [{"image": "asset:images/ali.png"}]}}""");
        await Do(shell, """{"do": "add_file", "kind": "character", "name": "Ada", "data": {}}""");
        await issues.GoAsync(await Found(issues, "editor.missing_asset"));
        Assert.Equal(BuiltInPanels.Characters, shell.Desk.Now.Focus);
        var characters = Panel<CharactersViewModel>(shell, BuiltInPanels.Characters);
        await Until(() => characters.Current?.Id == person, "the character");

        // Panels that are open already go there too.
        var coin = await Do(shell, """{"do": "add_variable", "name": "altin", "type": "int"}""");
        var iron = await Do(shell, """{"do": "add_variable", "name": "demir", "type": "int"}""");
        var variables = Panel<VariablesViewModel>(shell, BuiltInPanels.Variables);
        await Until(() => variables.Rows.Count == 2, "the variables");
        variables.Query = "demir";
        foreach (var id in new[] { coin, iron })
        {
            Assert.True(await Places.GoAsync(services, new Places.Spot("variables.json", id, "", null, null)));
            Assert.Equal(id, variables.Selected?.Id);
            Assert.Equal(id, services.Selection.Subject?.Id);
        }
        var style = await Do(shell, """{"do": "add_file", "kind": "style", "name": "Mektup", "data": {}}""");
        await Do(shell, """{"do": "add_file", "kind": "style", "name": "Alt", "data": {}}""");
        Assert.True(await Places.GoAsync(services, new Places.Spot("styles/x.json", style, "", null, null)));
        var styles = Panel<StylesViewModel>(shell, BuiltInPanels.Styles);
        await Until(() => styles.Selected?.Id == style, "the style");
        var project = (await services.Project.OutlineAsync()).Project!.Id;
        Assert.True(await Places.GoAsync(services, new Places.Spot("project.rowl.json", project, "/screens/preferences", null, null)));
        var screens = Panel<ScreensViewModel>(shell, BuiltInPanels.Screens);
        await Until(() => screens.Entry?.Name == "preferences", "the screen");

        // A part that says something wrong is selected, and nobody is asked for its name.
        var own = await Do(shell, """{"do": "add_screen", "name": "Harita"}""");
        var part = ScreenSheet.NewId();
        var root = new JsonObject
        {
            ["id"] = ScreenSheet.NewId(), ["type"] = "box",
            ["children"] = new JsonArray(new JsonObject { ["id"] = part, ["type"] = "text", ["text"] = "{altin}" }),
        };
        await Do(shell, new JsonObject { ["do"] = "set", ["target"] = own, ["path"] = "/root", ["value"] = root }.ToJsonString());
        var asked = 0;
        screens.Asked += _ => asked++;
        await issues.GoAsync(await Found(issues, "editor.story_name"));
        await Until(() => screens.Selected?.Id == part, "the part");
        Assert.Equal(0, asked);
    });

    [Fact]
    public void A_language_that_is_not_done_is_found_in_the_translations() => With(async (shell, issues) =>
    {
        foreach (var language in new[] { "tr", "de", "fr" })
        {
            await Do(shell, $$"""{"do": "add_language", "language": "{{language}}"}""");
        }
        await Until(() => issues.Rows.Count(one => one.Issue.Code == "editor.untranslated") == 2, "both languages");
        var row = issues.Rows.Single(one => one.Issue.Language == "fr");
        Assert.Matches("^Français: çevrilmeyi bekleyen [0-9]+ metin var$", row.Text);
        Assert.False(row.IsMistake);
        await issues.GoAsync(row);
        var panel = Panel<TranslationsViewModel>(shell, BuiltInPanels.Translations);
        await Until(() => panel.Language?.Language == "fr", "the language");
    });

    [Fact]
    public void A_file_without_a_panel_is_named() => With(async (shell, issues) =>
    {
        game.SceneText = "{\n  \"format\": }";
        await shell.ReturnAsync();
        var row = await Found(issues, "schema.syntax");
        Assert.Equal("Dosya okunamıyor: yazımı bozuk", row.Text);
        Assert.Equal("chapters/c/a.scene.json, 2. satır", row.Where);
        await issues.GoAsync(row);
        Assert.Contains("chapters/c/a.scene.json", issues.Notice, StringComparison.Ordinal);
    });

    // --- What the editor remembers ---

    [Fact]
    public void What_is_done_is_seen_in_the_log()
    {
        var folder = Path.Combine(game.Folder, "..", Path.GetFileName(game.Folder) + "-activity");
        try
        {
            Assert.Null(Activity.Begin(folder));
            With(async (shell, _) =>
            {
                var log = Panel<LogViewModel>(shell, BuiltInPanels.Log);
                async Task<LogRow> Seen(Func<LogRow, bool> which)
                {
                    for (var turn = 0; turn < 200; turn++)
                    {
                        await log.ReadAsync();
                        if (log.Rows.LastOrDefault(which) is { } row)
                        {
                            return row;
                        }
                        await Task.Delay(20);
                    }
                    throw new TimeoutException();
                }

                await Do(shell, $$"""{"do": "set", "target": "{{GameFolder.Scene}}", "path": "/title", "value": "Gizli ad"}""");
                var change = await Seen(row => row.Record.Kind == "editor.action" && row.Detail.Contains("action: set", StringComparison.Ordinal));
                Assert.Equal("Değişiklik", change.Text);
                Assert.Equal(Path.GetFullPath(folder), Path.GetFullPath(log.Folder!));
                Assert.DoesNotContain(log.Rows, row => row.Record.Level == "debug" || row.Whole.Contains("Gizli", StringComparison.Ordinal));
                await Assert.ThrowsAsync<Rowl.Bridge.BridgeException>(() => Do(shell, $$"""{"do": "remove", "ids": ["{{Nobody}}"]}"""));
                var wrong = await Seen(row => row.Record.Kind == "error" && row.Record.Message?.Contains(Nobody, StringComparison.Ordinal) == true);
                Assert.True(wrong.IsWarning);
                Assert.Equal("Yapılamadı", wrong.Text);

                log.Filter = LogFilter.Mistakes;
                Assert.All(log.Rows, row => Assert.True(row.IsWarning || row.IsMistake));
                Assert.Contains(wrong, log.Rows);
                log.Filter = LogFilter.Everything;
                Assert.Contains(log.Rows, row => row.Record.Kind == "editor.question");
                log.Query = "action: set";
                Assert.Contains(change, log.Rows);
                Assert.DoesNotContain(wrong, log.Rows);
                log.Selected = change;
                Assert.StartsWith(change.Record.Time.ToString("O", System.Globalization.CultureInfo.InvariantCulture), log.Copied(), StringComparison.Ordinal);
                Assert.Contains("  action: set", log.Copied(), StringComparison.Ordinal);

                // Whoever reads is not disturbed, and hears the rest afterwards.
                log.Query = "";
                log.IsPaused = true;
                Activity.Note("info", "test.quiet");
                var count = log.Rows.Count;
                await log.ReadAsync();
                Assert.Equal(count, log.Rows.Count);
                log.IsPaused = false;
                Assert.Equal("test.quiet", (await Seen(row => row.Record.Kind == "test.quiet")).Text);
                log.Clear();
                Assert.Empty(log.Rows);
                await log.ReadAsync();
                Assert.DoesNotContain(log.Rows, row => row.Record.Kind == "test.quiet");
            });
        }
        finally
        {
            Activity.End();
            Directory.Delete(folder, recursive: true);
        }
    }
}
