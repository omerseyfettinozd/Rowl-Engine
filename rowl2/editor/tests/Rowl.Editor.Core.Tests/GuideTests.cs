// SPDX-License-Identifier: FSL-1.1-MIT
using System.Runtime.CompilerServices;
using System.Text.RegularExpressions;
using Rowl.Editor.Core.Guides;
using Rowl.Editor.Core.Panels;
using Rowl.Editor.Core.ViewModels;

namespace Rowl.Editor.Core.Tests;

public sealed partial class GuideTests : IDisposable
{
    private readonly ShellViewModel shell;

    private sealed class Nowhere : Services.ITextStore
    {
        public string? Read() => null;

        public void Write(string layout)
        {
        }
    }

    public GuideTests() => shell = Shell("tr");

    public void Dispose() => shell.Dispose();

    /// <summary>The names of the actions are those of the language that the editor began with.</summary>
    private static ShellViewModel Shell(string language)
    {
        Words.Language = language;
        var registry = new PanelRegistry();
        BuiltInPanels.AddTo(registry);
        return new ShellViewModel(registry, new Nowhere());
    }

    private static string Here([CallerFilePath] string file = "") => Path.GetDirectoryName(file)!;

    [Theory]
    [InlineData("tr")]
    [InlineData("en")]
    public void Every_name_in_the_guide_is_one_of_the_editor(string language)
    {
        using var own = Shell(language);
        var book = new GuideBook(own.Actions.Named);
        Assert.Equal(language, book.Language);
        Assert.Empty(book.Missing.Distinct());
        Assert.DoesNotContain(book.Pages, one => one.Markdown.Contains("{{Panel.", StringComparison.Ordinal) || one.Markdown.Contains("{{key:", StringComparison.Ordinal));
        foreach (var page in book.Pages)
        {
            Assert.NotEmpty(page.Blocks);
            var pieces = page.Blocks.SelectMany(one => one.Rows?.SelectMany(row => row.SelectMany(cell => cell)) ?? one.Pieces).ToList();
            Assert.All(pieces, piece => Assert.True(piece.Link is null || book.Find(piece.Link) is not null, $"{page.Id} leads to {piece.Link}"));
            // Signs that were meant to make something bold, or a link that is not one.
            Assert.All(pieces.Where(one => !one.IsCode), piece => Assert.False(piece.Text.Contains("**", StringComparison.Ordinal) || piece.Text.Contains("](", StringComparison.Ordinal) || piece.Text.Contains('`'), $"{page.Id}: {piece.Text}"));
            Assert.All(page.Blocks.Where(one => one.Rows is not null), table => Assert.All(table.Rows!, row => Assert.True(row.Count == table.Rows![0].Count, $"{page.Id}: {table.Said}")));
        }
    }

    [Fact]
    public void Both_languages_tell_the_same()
    {
        string[] Files(string language) => [.. Directory.EnumerateFiles(Path.Combine(Here(), "../../src/Rowl.Editor.Core/Guides", language), "*.md").Select(one => Path.GetFileName(one)).Order(StringComparer.Ordinal)];
        Assert.Equal(Files("tr"), Files("en"));
        foreach (var file in Files("tr"))
        {
            var (tr, en) = (GuideBook.TextOf($"tr/{file}"), GuideBook.TextOf($"en/{file}"));
            Assert.Equal(Names(tr), Names(en));
            Assert.Equal(Shape(tr), Shape(en));

            IEnumerable<string> Names(string text) => Name().Matches(text).Select(one => $"{file} {one.Value}").Order(StringComparer.Ordinal);
            // How each line begins; code may differ in its words but not in its length.
            IEnumerable<string> Shape(string text) => text.Split('\n').Select((line, at) => $"{file}:{at + 1} {Start().Match(line).Value}");
        }
    }

    [Theory]
    [InlineData("tr")]
    [InlineData("en")]
    public void The_guide_can_be_read_without_the_editor(string language)
    {
        using var own = Shell(language);
        var folder = Path.Combine(Here(), "../../../guide", language);
        var book = new GuideBook(own.Actions.Named);
        var bless = Environment.GetEnvironmentVariable("ROWL_BLESS") == "1";
        var contents = new GuideWriter().Block($"# {Words.Get("Panel.Guide")}");
        foreach (var group in book.Pages.GroupBy(one => one.Group))
        {
            contents.Block($"## {Words.Get($"Guide.Group.{group.Key}")}");
            foreach (var page in group)
            {
                contents.Line($"- [{page.Title}]({page.Id}.md)");
            }
            contents.Line();
        }
        var files = book.Pages.ToDictionary(one => $"{one.Id}.md", one => one.Markdown);
        files["README.md"] = contents.ToString();
        if (bless)
        {
            Directory.CreateDirectory(folder);
            foreach (var old in Directory.EnumerateFiles(folder, "*.md"))
            {
                File.Delete(old);
            }
            foreach (var (name, text) in files)
            {
                File.WriteAllText(Path.Combine(folder, name), text);
            }
        }
        Assert.Equal(files.Keys.Order(StringComparer.Ordinal), Directory.EnumerateFiles(folder).Select(one => Path.GetFileName(one)).Order(StringComparer.Ordinal));
        Assert.All(files, one => Assert.True(File.ReadAllText(Path.Combine(folder, one.Key)).ReplaceLineEndings("\n") == one.Value, $"guide/{language}/{one.Key} is old: run these tests with ROWL_BLESS=1"));
    }

    [Fact]
    public void Every_panel_has_a_page_that_helps()
    {
        var registry = new PanelRegistry();
        BuiltInPanels.AddTo(registry);
        var book = new GuideBook(shell.Actions.Named);
        Assert.All(registry.All, panel => Assert.NotNull(book.Find(GuideBook.PageOf(panel.Id))));
        Assert.All(registry.All.Where(one => one.Id != BuiltInPanels.Guide), panel => Assert.NotEqual("start", GuideBook.PageOf(panel.Id)));
    }

    [Fact]
    public void Words_are_found_where_they_stand()
    {
        var guide = new GuideViewModel(() => shell.Actions.Named) { Query = "başarım" };
        Assert.Equal(("extras", "Başarım"), (guide.Found![0].Page.Id, guide.Found[0].Heading));
        // Without the signs of the language, and in another order.
        guide.Query = "belirtec erisim";
        Assert.Equal("together", guide.Found![0].Page.Id);
        guide.Query = "rowl.var_change";
        Assert.Contains(guide.Found!, one => one.Page.Id == "ref-scripts");
        guide.Query = "zürafa";
        Assert.Empty(guide.Found!);
        guide.Query = "a";
        Assert.Null(guide.Found);
    }

    [Fact]
    public void The_way_back_leads_to_the_page_before()
    {
        var guide = new GuideViewModel(() => shell.Actions.Named);
        Assert.False(guide.BackCommand.CanExecute(null));
        Assert.True(guide.Go("sound") && !guide.Go("nowhere"));
        guide.Query = "koşul";
        var found = guide.Found![0];
        guide.Go(found.Page, found.At);
        Assert.Equal((found.Page.Id, found.At, "", null), (guide.Page.Id, guide.At, guide.Query, guide.Found));
        guide.BackCommand.Execute(null);
        Assert.Equal("sound", guide.Page.Id);
        guide.BackCommand.Execute(null);
        Assert.Equal("start", guide.Page.Id);
        Assert.False(guide.BackCommand.CanExecute(null));
    }

    [Fact]
    public void Keys_are_those_that_somebody_chose()
    {
        var guide = new GuideViewModel(() => shell.Actions.Named);
        guide.Go("test");
        var play = shell.Actions.Find("play")!;
        Assert.Contains($"`{shell.Actions.KeysOf(play)}`", guide.Page.Markdown, StringComparison.Ordinal);
        shell.Actions.Chosen = new Dictionary<string, string> { ["play"] = "Ctrl+Alt+J" };
        guide.Refresh();
        Assert.Contains("`Ctrl+Alt+J`", guide.Page.Markdown, StringComparison.Ordinal);
        Assert.Equal("test", guide.Page.Id);
    }

    [GeneratedRegex(@"\{\{[^{}]+\}\}|\([\w-]+\.md\)")]
    private static partial Regex Name();

    [GeneratedRegex(@"^(#+ |- |> |\d+\. |\||```\w*)?")]
    private static partial Regex Start();
}
