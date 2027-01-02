// SPDX-License-Identifier: FSL-1.1-MIT
using System.Text.Json.Nodes;
using Rowl.Editor.Core.Models;
using Rowl.Editor.Core.Panels;
using Rowl.Editor.Core.Services;
using Rowl.Editor.Core.Translation;
using Rowl.Editor.Core.ViewModels;
using Rowl.Tests;
using static Rowl.Editor.Core.Tests.InterfaceThread;

namespace Rowl.Editor.Core.Tests;

/// <summary>The game in other languages, here and in the tables of translators.</summary>
public sealed class TranslationTests : IDisposable
{
    private readonly GameFolder game = new();

    private sealed class NoStore : ITextStore
    {
        public string? Read() => null;

        public void Write(string layout)
        {
        }
    }

    public TranslationTests() => Words.Language = "tr";

    public void Dispose() => game.Dispose();

    private void With(Func<ShellViewModel, TranslationsViewModel, Task> test) => Run(async () =>
    {
        var registry = new PanelRegistry();
        BuiltInPanels.AddTo(registry);
        using var shell = new ShellViewModel(registry, new NoStore());
        Assert.True(await shell.OpenAsync(game.Folder), shell.Notice);
        var desk = (TranslationsViewModel)shell.Panels!.Get(BuiltInPanels.Translations);
        await Until(() => desk.IsSettled, "the first look");
        await test(shell, desk);
    });

    private static async Task Add(TranslationsViewModel desk, params string[] languages)
    {
        foreach (var language in languages)
        {
            await desk.AddAsync(language, null);
            await Until(() => desk.IsSettled && desk.Languages.Any(one => one.Language == language), language);
        }
    }

    private static async Task<JsonNode> Written(ShellViewModel shell, string language) =>
        (await shell.Services!.Project.WrittenAsync($"file:locales/{language}.json"))!;

    private static TranslationLine Line(TranslationsViewModel desk, string kind) => desk.Lines.First(line => line.Row.Kind == kind);

    // --- Tables ---

    [Fact]
    public void A_table_comes_back_as_it_went()
    {
        string[][] rows =
        [
            ["a", "b", "c"],
            ["", "x", ""],
            ["\"q\"", " s ", "a,b;c\td"],
            ["1\r\n2\n3\r", "=1+1", "'"],
            ["\"", "\"\"", "İĞüşöç 漢字 🦉"],
        ];
        var read = Csv.Read(Csv.Write(rows));
        Assert.Equal(rows, read!.Select(row => row.ToArray()));
        Assert.Empty(Csv.Read("")!);
        Assert.Null(Csv.Read("a,\"b"));
    }

    [Theory]
    [InlineData("a;b\n1,5;\"x\"\"y\"\n")]
    [InlineData("a\tb\r\n1,5\tx\"y\r\n\r\n")]
    [InlineData("\uFEFFa,b\r\"1,5\",x\"y")]
    public void Every_program_writes_tables_in_its_own_way(string text) =>
        Assert.Equal([["a", "b"], ["1,5", "x\"y"]], Csv.Read(text)!.Select(row => row.ToArray()));

    [Fact]
    public void The_trial_language_can_be_read_and_is_longer()
    {
        var made = TrialLanguage.Of("Merhaba {coin}, <b>gel</b>!");
        Assert.Contains("{coin}", made, StringComparison.Ordinal);
        Assert.Contains("<b>ĝéļ</b>", made, StringComparison.Ordinal);
        Assert.DoesNotContain("Merhaba", made, StringComparison.Ordinal);
        Assert.True(made.Length > 30);
        Assert.Equal("[<3 ~]", TrialLanguage.Of("<3"));
    }

    // --- The desk ---

    [Fact]
    public void Texts_are_translated_one_after_the_other() => With(async (shell, desk) =>
    {
        Assert.True(desk.IsUnsaid);
        await Add(desk, "tr", "de");
        Assert.False(desk.IsUnsaid);
        Assert.Equal("Deutsch", desk.Language!.Name);
        var line = Line(desk, "line");
        desk.Choose(line);
        Assert.Equal(line.Row.Scene, shell.Services!.Selection.Scene);
        Assert.Equal(line.Row.Id, shell.Services.Selection.Line);

        var missing = desk.Count(TranslationFilter.Missing);
        desk.Filter = TranslationFilter.Missing;
        foreach (var text in new[] { "H", "Ha", "Hallo" })
        {
            desk.Write(line, "text", text);
        }
        await Until(() => desk.IsSettled && line.Row.State == "done", "it is translated");
        Assert.Equal(missing - 1, desk.Count(TranslationFilter.Missing));
        Assert.Contains(line, desk.Lines);
        Assert.Equal("Hallo", (string?)(await Written(shell, "de"))["entries"]![line.Row.Id!]!["text"]);

        string? asked = null;
        desk.Asked += what => asked = what;
        desk.Do("follow");
        Assert.Equal("write", asked);
        Assert.NotEqual(line, desk.Selected);
        Assert.DoesNotContain(line, desk.Lines);

        // All its letters were one step.
        await shell.UndoCommand.ExecuteAsync(null);
        await Until(() => desk.IsSettled && line.Row.Text.Length == 0, "it is not translated again");
    });

    [Fact]
    public void What_the_author_changes_is_looked_at_again() => With(async (shell, desk) =>
    {
        await Add(desk, "tr", "de");
        var line = Line(desk, "line");
        var own = line.Row.Own;
        desk.Write(line, "text", "Hallo");
        await Until(() => desk.IsSettled && line.Row.State == "done", "it is translated");
        await shell.Services!.Commands.DispatchAsync(new Commands.EngineCommand(new JsonObject { ["do"] = "set", ["target"] = line.Row.About, ["path"] = line.Row.At, ["value"] = "Yeni {x}" }));
        await Until(() => desk.IsSettled && line.Row.State == "old", "the original is another one");
        Assert.Equal(own, line.Row.Source);
        Assert.Equal(1, desk.Count(TranslationFilter.Old));
        Assert.Equal(1, desk.Count(TranslationFilter.Wrong));
        desk.Choose(line);
        desk.Confirm();
        await Until(() => desk.IsSettled && desk.Language!.Old == 0, "somebody has looked at it");
        Assert.Equal("Yeni {x}", (string?)(await Written(shell, "de"))["entries"]![line.Row.Id!]!["source"]);
        desk.TakeOwn();
        await Until(() => desk.IsSettled && line.Row.Wrong is null, "begun with the original");
        Assert.Equal("Yeni {x}", line.Row.Text);
    });

    [Fact]
    public void Pictures_speak_the_language_while_somebody_translates() => With(async (shell, desk) =>
    {
        await Add(desk, "tr", "de");
        var selection = shell.Services!.Selection;
        Assert.Null(selection.Language);
        desk.See(true);
        Assert.Equal("de", selection.Language);
        desk.Previews = false;
        Assert.Null(selection.Language);
        desk.Previews = true;
        desk.Go("tr");
        await Until(() => desk.IsSettled, "the own language");
        Assert.Null(selection.Language);
        Assert.All(desk.Lines, line => Assert.Equal("word", line.Row.Kind));
        desk.Go("de");
        await Until(() => desk.IsSettled, "the other one");
        desk.See(false);
        Assert.Null(selection.Language);
    });

    [Fact]
    public void A_text_without_an_id_gets_one_when_it_is_translated() => With(async (shell, desk) =>
    {
        await Add(desk, "tr", "de");
        var line = Line(desk, "line");
        var path = line.Row.At.Replace("/text", "/content_id", StringComparison.Ordinal);
        await shell.Services!.Commands.DispatchAsync(new Commands.EngineCommand(new JsonObject { ["do"] = "unset", ["target"] = line.Row.About, ["path"] = path }));
        await Until(() => desk.IsSettled && desk.Lines.Any(one => one.Row.Id is null), "no id");
        line = desk.Lines.First(one => one.Row.Id is null);
        desk.Choose(line);
        desk.Write(line, "text", "H");
        desk.Write(line, "text", "Hallo");
        await Until(() => desk.IsSettled && line.Row is { State: "done", Id: not null }, "it is translated");
        Assert.Equal(line, desk.Selected);
        Assert.Equal("Hallo", line.Row.Text);
    });

    [Fact]
    public void What_is_written_stays_when_somebody_goes_on() => With(async (shell, desk) =>
    {
        await Add(desk, "tr", "de", "fr");
        desk.Go("de");
        await Until(() => desk.IsSettled && desk.Lines.Any(line => line.Row.Kind == "line"), "the texts");
        var line = Line(desk, "line");
        var path = line.Row.At.Replace("/text", "/content_id", StringComparison.Ordinal);
        await shell.Services!.Commands.DispatchAsync(new Commands.EngineCommand(new JsonObject { ["do"] = "unset", ["target"] = line.Row.About, ["path"] = path }));
        await Until(() => desk.IsSettled && desk.Lines.Any(one => one.Row.Id is null), "no id");
        line = desk.Lines.First(one => one.Row.Id is null);
        // At once in another language, before it has an id.
        desk.Write(line, "text", "Hallo");
        desk.Go("fr");
        Assert.Empty(desk.Lines);
        await Until(() => desk.IsSettled && desk.Lines.Count > 0, "the other one");
        Assert.Equal("Hallo", (string?)(await Written(shell, "de"))["entries"]![line.Row.Id!]!["text"]);
        Assert.DoesNotContain(desk.Lines, one => one.Said == "Hallo");

        // An answer that was asked for before does not take letters away.
        line = Line(desk, "line");
        shell.Services.Events.Publish(new ProjectChanged(null));
        for (var letters = 1; letters <= 30; letters++)
        {
            desk.Write(line, "text", new string('a', letters));
            await Task.Delay(15);
            Assert.Equal(letters, line.Row.Text.Length);
        }
        await Until(() => desk.IsSettled && line.Row.State == "done", "all of it");
        Assert.Equal(30, line.Row.Text.Length);
    });

    [Fact]
    public void A_language_is_hidden_and_taken_away() => With(async (_, desk) =>
    {
        await Add(desk, "tr", "de");
        desk.Offers().Single(offer => offer.Name == Words.Get("Translate.Hide")).Run!();
        await Until(() => desk.IsSettled && !desk.Language!.IsShown, "players do not see it");
        desk.Offers().Single(offer => offer.Name == Words.Get("Translate.Show")).Run!();
        await Until(() => desk.IsSettled && desk.Language!.IsShown, "players see it");
        desk.Offers()[^1].Run!();
        await Until(() => desk.IsSettled && desk.Languages.Count == 1, "it is gone");
        Assert.True(desk.Language!.IsFirst);
    });

    [Fact]
    public void Any_language_can_be_chosen() => With(async (shell, desk) =>
    {
        PickList? list = null;
        shell.Picking += what => list = what;
        desk.AskForLanguage();
        Assert.Equal(Words.Get("Translate.PickFirst"), list!.Hint);
        list.Query = "türk";
        list.Items[0].Run();
        await Until(() => desk.IsSettled && desk.Languages is [{ Language: "tr", IsFirst: true }], "the language of the story");
        desk.AskForLanguage();
        // What people here call it, or what it calls itself.
        list.Query = "deutsch";
        Assert.Equal("de", list.Items[0].Detail);
        list.Query = "tlh Klingonca";
        list.Items.Single().Run();
        await Until(() => desk.IsSettled && desk.Language is { Language: "tlh", Name: "Klingonca" }, "one that somebody made up");
        list.Query = "türk";
        Assert.DoesNotContain(list.Items, item => item.Detail == "tr");
    });

    [Fact]
    public void The_trial_language_shows_every_text() => With(async (_, desk) =>
    {
        await desk.TryAsync();
        Assert.Equal(Words.Get("Translate.FirstMissing"), desk.Notice);
        await Add(desk, "tr");
        await desk.TryAsync();
        await Until(() => desk.IsSettled && desk.Language!.Language == TrialLanguage.Code, "it is there");
        Assert.Equal((0, 0, false), (desk.Language!.Missing, desk.Language.Old, desk.Language.IsShown));
        Assert.All(desk.Lines, line => Assert.StartsWith("[", line.Said, StringComparison.Ordinal));
        await desk.TryAsync();
        await Until(() => desk.IsSettled, "once more");
        Assert.Equal(2, desk.Languages.Count);
    });

    [Fact]
    public void A_table_goes_to_a_translator_and_back_without_loss() => With(async (shell, desk) =>
    {
        await Add(desk, "tr", "de");
        var strange = "„Hallo“, \"du\";\n\t=1+1 {x} <b>ß</b> 漢字 ";
        var line = Line(desk, "line");
        var word = Line(desk, "word");
        desk.Write(line, "text", strange);
        desk.Write(line, "speaker", "Ayşe, \"die\"");
        desk.Write(word, "text", "Los!");
        await Until(() => desk.IsSettled && word.Row.State == "done", "both are written");
        var before = (await Written(shell, "de")).ToJsonString();
        var (name, table) = (await desk.ExportAsync())!.Value;
        Assert.EndsWith("-de.csv", name, StringComparison.Ordinal);

        // Nothing is different, so nothing happens.
        await desk.ImportAsync(table);
        Assert.Equal(Words.Get("Translate.Taken", 0), desk.Notice);
        Assert.Equal(before, (await Written(shell, "de")).ToJsonString());

        // It makes the language anew, whichever is open.
        desk.Offers()[^1].Run!();
        await Until(() => desk.IsSettled && desk.Languages.Count == 1, "it is gone");
        await desk.ImportAsync(table);
        await Until(() => desk.IsSettled && desk.Language!.Language == "de", "it is there again");
        Assert.True(JsonNode.DeepEquals(JsonNode.Parse(before), await Written(shell, "de")), (await Written(shell, "de")).ToJsonString());

        // What the author has written since, and texts that are gone.
        line = desk.Lines.First(one => one.Row.Id == line.Row.Id);
        var sheet = $"content_id;source_text;translated_text\r\n{line.Row.Id!.ToUpperInvariant()};Eski;Neu\r\n{Guid.NewGuid()};x;y\r\n";
        await desk.ImportAsync(sheet);
        await Until(() => desk.IsSettled && line.Row.State == "old", "it was made of something else");
        Assert.Equal(("Neu", "Eski"), (line.Row.Text, line.Row.Source));
        foreach (var other in new[] { "", "a,b\n1,2", "content_id,\"" })
        {
            await desk.ImportAsync(other);
            Assert.Equal(Words.Get("Translate.NoTable"), desk.Notice);
        }
    });

    [Fact]
    public void A_table_in_the_project_is_taken_from_there() => With(async (shell, desk) =>
    {
        await Add(desk, "tr", "de");
        var line = Line(desk, "line");
        desk.Write(line, "text", "Hallo");
        await Until(() => desk.IsSettled && line.Row.State == "done", "it is written");
        var table = (await desk.ExportAsync())!.Value.Item2;
        int Here() => desk.Offers().Count(one => one.Name.StartsWith(Words.Get("Translate.Here"), StringComparison.Ordinal));
        Assert.Equal(0, Here());

        await File.WriteAllTextAsync(Path.Combine(shell.Folder!, "from-the-translator.csv"), table.Replace("Hallo", "Guten Tag", StringComparison.Ordinal));
        Assert.Equal(1, Here());
        desk.Offers().Single(one => one.Name.EndsWith(": from-the-translator.csv", StringComparison.Ordinal)).Run!();
        await Until(() => desk.IsSettled && desk.Lines.First(one => one.Row.Id == line.Row.Id).Row.Text == "Guten Tag", "what the translator wrote");
    });

    [Fact]
    public void Another_filter_lets_go_of_a_line_that_it_does_not_show() => With(async (_, desk) =>
    {
        await Add(desk, "tr", "de");
        var line = Line(desk, "line");
        desk.Choose(line);
        desk.Filter = TranslationFilter.Missing;
        Assert.Same(line, desk.Selected);
        desk.Filter = TranslationFilter.Wrong;
        Assert.Null(desk.Selected);
    });
}
