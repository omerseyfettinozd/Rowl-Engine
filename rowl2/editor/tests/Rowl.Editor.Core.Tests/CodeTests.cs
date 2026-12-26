// SPDX-License-Identifier: FSL-1.1-MIT
using System.Text.Json.Nodes;
using Rowl.Editor.Core.Commands;
using Rowl.Editor.Core.Panels;
using Rowl.Editor.Core.Script;
using Rowl.Editor.Core.Services;
using Rowl.Editor.Core.ViewModels;
using Rowl.Tests;
using static Rowl.Editor.Core.Tests.InterfaceThread;

namespace Rowl.Editor.Core.Tests;

/// <summary>Scripts: how they look, what can be written in them, and where they are.</summary>
public sealed class CodeTests : IDisposable
{
    private readonly GameFolder game = new();
    private PickList? asked;

    private sealed class NoStore : ITextStore
    {
        public string? Read() => null;

        public void Write(string layout)
        {
        }
    }

    public CodeTests() => Words.Language = "tr";

    public void Dispose() => game.Dispose();

    private void With(Func<ShellViewModel, CodeViewModel, Task> test) => Run(async () =>
    {
        var registry = new PanelRegistry();
        BuiltInPanels.AddTo(registry);
        using var shell = new ShellViewModel(registry, new NoStore());
        shell.Picking += list => asked = list;
        Assert.True(await shell.OpenAsync(game.Folder), shell.Notice);
        shell.Services!.Selection.SelectScene(GameFolder.Scene);
        var panel = (CodeViewModel)shell.Panels!.Get(BuiltInPanels.Code);
        await Until(() => panel.IsSettled, "the first look");
        // The blocks have tests of their own.
        panel.ShowBlocks(false);
        await test(shell, panel);
    });

    private static Task Do(ShellViewModel shell, string command) => shell.Services!.Commands.DispatchAsync(new EngineCommand((JsonObject)JsonNode.Parse(command)!));

    private static void Choose(CodeViewModel panel, string name) => panel.Offers().Single(one => one.Name == name).Run!();

    // --- What it looks like ---

    [Theory]
    [InlineData("local a = 1.5 -- bir", "local:Keyword|1.5:Number|-- bir:Comment")]
    [InlineData("--[=[ a\n]] b ]=] x()", "--[=[ a\n]] b ]=]:Comment|x:Call")]
    [InlineData("--[[ açık", "--[[ açık:Comment")]
    [InlineData("\"a\\\"b\" 'c\nend", "\"a\\\"b\":Text|'c:Text|end:Keyword")]
    [InlineData("[[a\nend]] [1]", "[[a\nend]]:Text|1:Number")]
    [InlineData("rowl.end (1) x.rowl", "rowl:Known|end:Call|1:Number")]
    [InlineData("`a{ {1}, b() }c{`d`}` or", "`a{:Text|1:Number|b:Call|}c{:Text|`d`:Text|}`:Text|or:Keyword")]
    [InlineData("} { } \\ \"", "\":Text")]
    [InlineData("a..rowl .. nil", "rowl:Known|nil:Keyword")]
    [InlineData("1..2 \"\\", "1:Number|2:Number|\"\\:Text")]
    public void Every_part_of_a_script_has_its_color(string text, string expected) =>
        Assert.Equal(expected, string.Join('|', LuauText.Read(text).Select(one => $"{text.Substring(one.At, one.Length)}:{one.Part}")));

    [Theory]
    [InlineData("function on_enter()", "    ")]
    [InlineData("  local function a(b)", "      ")]
    [InlineData("    if x then", "        ")]
    [InlineData("for i = 1, 3 do", "    ")]
    [InlineData("else", "    ")]
    [InlineData("a = {", "    ")]
    [InlineData("  rowl.on(\"line\", function()", "      ")]
    [InlineData("  a = 1", "  ")]
    [InlineData("  if a then b() end", "  ")]
    [InlineData("print(1)", "")]
    [InlineData("", "")]
    public void A_new_line_begins_where_it_belongs(string line, string indent) => Assert.Equal(indent, CodeHelp.IndentAfter(line));

    [Theory]
    // The caret is at the bar; the first of the words, or nothing.
    [InlineData("va|", "var")]
    [InlineData("v|", null)]
    [InlineData("rowl.|", "var_get")]
    [InlineData("rowl.pl|", "play")]
    [InlineData("math.|", "random")]
    [InlineData("para.|", null)]
    [InlineData("moments.|", null)]
    [InlineData("-- var|", null)]
    [InlineData("rowl.var_get(\"|", "Altın para")]
    [InlineData("rowl.var_set('p|", "Altın para")]
    [InlineData("rowl.var_get(\"inst|", "installed_mods")]
    [InlineData("rowl.var_set(\"inst|", null)]
    [InlineData("rowl.var_change(\"p|", "Altın para")]
    [InlineData("rowl.var_change('gold', \"|", "push")]
    [InlineData("rowl.var_change(\"gold\", 'push', '|", null)]
    [InlineData("rowl.on(\"|", "line")]
    [InlineData("rowl.play(\"|", "audio/a.ogg")]
    [InlineData("rowl.stop(\"|", "music")]
    [InlineData("rowl.play(\"a\", {channel = \"|", "music")]
    [InlineData("print(\"va|", null)]
    [InlineData("print(\"a\") en|", "end")]
    [InlineData("end|", null)]
    [InlineData("12|", null)]
    [InlineData("local varlık = 1\nvarl|", "varlık")]
    public void The_words_that_fit_are_offered(string text, string? first)
    {
        var help = new CodeHelp(
            new Dictionary<string, IReadOnlyList<string>>
            {
                [""] = ["print"],
                ["rowl"] = ["var_get", "play"],
                ["math"] = ["random"],
                ["moments"] = ["line"],
                ["channels"] = ["music"],
                ["changes"] = ["push"],
            },
            [new CodeWord("Altın para", "")], ["audio/a.ogg"]);
        var caret = text.IndexOf('|', StringComparison.Ordinal);
        text = "local var = 1\n" + text.Remove(caret, 1);
        var words = help.At(text, caret + 14);
        Assert.Equal(first, words?.Words[0].Text);
    }

    [Fact]
    public void A_function_tells_what_belongs_in_its_brackets()
    {
        var help = new CodeHelp(new Dictionary<string, IReadOnlyList<string>>
        {
            ["rowl"] = ["play", "scene", "stop"],
            ["signatures"] = ["(sound: string) -> ()", "string"],
        }, [], []);
        string About(string name) => help.At("rowl.", 5)!.Words.Single(one => one.Text == name).About;
        Assert.StartsWith("(sound: string)\n", About("play"), StringComparison.Ordinal);
        Assert.DoesNotContain("string", About("scene"), StringComparison.Ordinal);
        Assert.DoesNotContain("\n", About("stop"), StringComparison.Ordinal);
    }

    // --- The panel ---

    [Fact]
    public void A_script_is_written_and_its_mistakes_are_found() => With(async (shell, panel) =>
    {
        Assert.Empty(panel.Scripts);
        Assert.Single(panel.Offers());
        await panel.AddAsync();
        await Until(() => panel is { IsSettled: true, Selected.Asset: "asset:scripts/betik.luau" }, "the first script");
        Assert.Contains("function on_enter()", panel.Code.Text, StringComparison.Ordinal);
        Assert.Empty(panel.Code.Mistakes);
        Assert.Equal(0, panel.Selected!.Uses);

        var steps = shell.Services!.Project;
        panel.Code.Text = "local a = 1\nrowl.var_get(\"yok\")\nrowl.uc()\n";
        await Until(() => panel.IsSettled && panel.Code.Mistakes.Count == 2, "the mistakes");
        Assert.Equal([(2, "“yok” adında bir değişken yok"), (3, "rowl.uc diye bir işlev yok")], panel.Code.Mistakes.Select(one => (one.Line, one.InWords)));
        panel.Code.Text = "local a = 1\nif a then\n";
        await Until(() => panel.IsSettled && panel.Code.Mistakes is [{ Code: "editor.script_syntax" }], "what the engine does not understand");
        Assert.StartsWith("Luau bunu anlamadı", panel.Code.Mistakes[0].InWords, StringComparison.Ordinal);
        Assert.Equal("local a = 1\nif a then\n", await steps.ScriptTextAsync("asset:scripts/betik.luau"));

        // Each of the two is a step of its own.
        Assert.True(shell.Actions.Find("undo").TryRun());
        await Until(() => panel.IsSettled && panel.Code.Text.Contains("yok", StringComparison.Ordinal), "one step back");
        Assert.True(shell.Actions.Find("undo").TryRun());
        await Until(() => panel.IsSettled && panel.Code.Text.Contains("on_enter", StringComparison.Ordinal), "both steps back");
    });

    [Fact]
    public void What_is_written_while_the_engine_is_busy_stays() => With(async (_, panel) =>
    {
        await panel.AddAsync();
        await Until(() => panel is { IsSettled: true, Selected: not null }, "a script");
        var text = "";
        foreach (var letter in "local uzun = 'bir şeyler yazılıyor' -- ve sürüyor")
        {
            panel.Code.Text = text += letter;
            await Task.Delay(letter == ' ' ? 40 : 1);
            Assert.Equal(text, panel.Code.Text);
        }
        await Until(() => panel.IsSettled, "a rest");
        Assert.Equal(text, panel.Code.Text);
        Assert.Empty(panel.Code.Mistakes);
    });

    [Fact]
    public void What_is_still_being_written_goes_with_the_file() => With(async (shell, panel) =>
    {
        // One is there already that nobody has told the panel about.
        await Do(shell, """{"do": "write_script", "asset": "asset:scripts/betik.luau", "text": "-- eski"}""");
        await panel.AddAsync();
        await Until(() => panel is { IsSettled: true, Selected.Asset: "asset:scripts/betik-2.luau" }, "another name");
        panel.Code.Text = "-- a";
        panel.Code.Text = "-- ab";
        await panel.RenameAsync("yeni");
        await Until(() => panel is { IsSettled: true, Selected.Asset: "asset:scripts/yeni.luau" }, "the new name");
        Assert.Equal("-- ab", panel.Code.Text);
        panel.Code.Text = "-- abc";
        panel.Code.Text = "-- abcd";
        Choose(panel, "“yeni” betiğini sil");
        await Until(() => panel is { IsSettled: true, Selected.Asset: "asset:scripts/betik.luau" }, "only the old one");
        Assert.Equal("-- eski", panel.Code.Text);
        Assert.Single(await shell.Services!.Project.ScriptsAsync());

        // What the engine does not take is not lost.
        panel.Code.Text = "-- yeni\n";
        await Until(() => panel.IsSettled, "it is written");
        File.Delete(Path.Combine(game.Folder, "assets", "scripts", "betik.luau"));
        panel.Go("asset:scripts/yok.luau");
        await Until(() => panel.IsSettled, "that is not there");
        Assert.NotNull(panel.Selected);
    });

    [Fact]
    public void A_script_runs_where_somebody_wants_it() => With(async (shell, panel) =>
    {
        await panel.AddAsync();
        await Until(() => panel is { IsSettled: true, Selected: not null }, "a script");
        Choose(panel, "Açık sahnede çalıştır");
        await Until(() => panel is { IsSettled: true, Selected.Uses: 1 }, "in the scene");
        Assert.Equal("1 yerde kullanılıyor", CodeViewModel.UseOf(panel.Selected!));
        var scene = await shell.Services!.Project.SceneAsync(GameFolder.Scene);
        Assert.Contains(scene.Objects, one => one.Name == "betik" && one.Components.Any(part => part.Type == "rowl.script"));
        Choose(panel, "Her sahnede çalıştır");
        await Until(() => panel is { IsSettled: true, Selected.IsEverywhere: true }, "everywhere");
        await panel.RenameAsync("a/b");
        Assert.NotNull(panel.Notice);
        await panel.RenameAsync("sayaç");
        await Until(() => panel is { IsSettled: true, Selected: { Asset: "asset:scripts/sayaç.luau", IsEverywhere: true, Uses: > 1 } }, "the new name, everywhere");
        Choose(panel, "Artık her sahnede çalışmasın");
        await Until(() => panel is { IsSettled: true, Selected.IsEverywhere: false }, "only there");
        Choose(panel, "“sayaç” betiğini sil");
        await Until(() => panel is { IsSettled: true, Selected: not { Asset: not null } }, "it is gone");
    });

    [Fact]
    public void Code_of_a_scene_is_opened_from_the_inspector() => With(async (shell, panel) =>
    {
        var made = new EngineCommand((JsonObject)JsonNode.Parse($$$"""{"do": "add_object", "scene": "{{{GameFolder.Scene}}}", "name": "Kapı", "components": [{"type": "rowl.script", "data": {}}]}""")!);
        await shell.Services!.Commands.DispatchAsync(made);
        shell.Services.Selection.SelectObject(made.Made[0]);
        var inspector = (InspectorViewModel)shell.Panels!.Get(BuiltInPanels.Inspector);
        await Until(() => inspector.IsSettled && inspector.Components.Any(one => one.Icon == "Code"), "the component");
        void Edit() => inspector.Components.Single(one => one.Icon == "Code").Offers()[0].Run!();
        Edit();
        await Until(() => panel is { IsSettled: true, Selected.Name: "Kapı" }, "its code");
        Assert.True(shell.Desk.Now.Has(BuiltInPanels.Code));
        panel.Code.Text = "rowl.stop()";
        await Until(() => panel.IsSettled, "it is written");
        Assert.Equal("rowl.stop()", await shell.Services.Project.ScriptTextAsync(panel.Selected!.About));
        panel.Code.Text = "";
        await Until(() => panel.IsSettled, "it is empty");
        Assert.Equal("Kapı", panel.Selected?.Name);

        // A file takes its place, and is what opens then.
        await Do(shell, """{"do": "write_script", "asset": "asset:scripts/a.luau", "text": "-- a\n-- b"}""");
        await Do(shell, $$"""{"do": "set", "target": "{{panel.Selected!.About}}", "path": "/data/file", "value": "asset:scripts/a.luau"}""");
        await Until(() => inspector.IsSettled && panel is { IsSettled: true, Scripts: [{ Asset: not null }] }, "the file");
        var lines = new List<int>();
        panel.Code.Went += (line, _) => lines.Add(line);
        Edit();
        shell.Services.Selection.SelectScript(new ScriptPlace("asset:scripts/a.luau", 2));
        Assert.Equal(2, lines[^1]);
    });

    [Fact]
    public void Ready_code_is_right() => With(async (shell, panel) =>
    {
        await panel.AddAsync();
        await Until(() => panel is { IsSettled: true, Selected: not null }, "a script");
        string? inserted = null;
        panel.Code.Inserted += text => inserted = text;
        panel.Do("menu");
        asked!.Query = "zar";
        Assert.Single(asked.Items).Run();
        Assert.Equal("math.random(1, 6)", inserted);
        foreach (var one in CodeHelp.Beginnings)
        {
            Assert.DoesNotContain('_', one.About);
            var mistakes = await shell.Services!.Project.CheckScriptAsync(one.Text.Replace("if  then", "if true then", StringComparison.Ordinal));
            Assert.All(mistakes, mistake => Assert.Equal("editor.unknown_variable", mistake.Code));
        }
        // Everything that the engine has is explained.
        foreach (var name in (await shell.Services!.Project.ScriptNamesAsync())["rowl"])
        {
            Assert.True(Words.Has($"Code.Do.{name}"), name);
        }
    });
}
