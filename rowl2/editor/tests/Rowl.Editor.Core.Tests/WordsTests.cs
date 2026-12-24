// SPDX-License-Identifier: FSL-1.1-MIT
using Rowl.Editor.Core.Panels;
using Rowl.Editor.Core.Services;
using Rowl.Editor.Core.ViewModels;
using Rowl.Tests;
using static Rowl.Editor.Core.Tests.InterfaceThread;

namespace Rowl.Editor.Core.Tests;

public sealed class WordsTests : IDisposable
{
    private readonly string folder = Path.Combine(Path.GetTempPath(), $"languages-{Guid.NewGuid():N}");

    private sealed class Store : ITextStore
    {
        public string? Text { get; private set; }

        public string? Read() => Text;

        public void Write(string layout) => Text = layout;
    }

    public void Dispose()
    {
        foreach (var own in Words.Languages.Where(one => one.IsOwn).ToList())
        {
            Words.Remove(own.Code);
        }
        Words.Language = "tr";
        if (Directory.Exists(folder))
        {
            Directory.Delete(folder, true);
        }
    }

    [Theory]
    [InlineData("tr", "tr")]
    [InlineData("tr-CY", "tr")]
    [InlineData("xx-YY", "en")]
    [InlineData("", "en")]
    public void The_nearest_language_is_used(string wanted, string used) => Assert.Equal(used, Words.Find(wanted).Code);

    [Fact]
    public void Anybody_adds_a_language()
    {
        Words.Language = "en";
        var added = Words.Add("""
            {"Language.Code": "ar", "Language.Name": "العربية", "App.Open": "فتح", "Action.workspace": "بلا رقم",
             "Settings.Percent": "{0} {1}", "Color.Code": "{broken", "Nobody.Knows": "x", "App.Undo": " "}
            """);
        Assert.Equal(("ar", "العربية", true, true), (added.Code, added.Name, added.IsRightToLeft, added.IsOwn));
        Assert.InRange(added.Done, 0.0001, 0.02);
        Words.Language = "ar-EG";
        Assert.True(Words.IsRightToLeft);
        Assert.Equal("فتح", Words.Get("App.Open"));
        // Where a gap is missing or too much, and where nothing is written, English is better.
        Assert.Equal("Go to workspace 3", Words.Get("Action.workspace", 3));
        Assert.Equal("90%", Words.Get("Settings.Percent", 90));
        Assert.Equal("Undo", Words.Get("App.Undo"));
        Words.Remove("ar");
        Assert.Equal("en", Words.Language);
    }

    [Fact]
    public void Some_words_of_a_language_are_changed()
    {
        var own = Words.Add("""{"Language.Code": "tr", "App.Undo": "Vazgeç"}""");
        Assert.Equal(("Vazgeç", "Yinele"), (Words.Get("App.Undo"), Words.Get("App.Redo")));
        Assert.Equal((1.0, true), (own.Done, own.IsOwn));
        Assert.Single(Words.Languages, one => one.Code == "tr");
        Words.Remove("tr");
        Assert.Equal("Geri al", Words.Get("App.Undo"));
    }

    [Theory]
    [InlineData("")]
    [InlineData("null")]
    [InlineData("[]")]
    [InlineData("{}")]
    [InlineData("""{"Language.Code": "../../x"}""")]
    [InlineData("""{"Language.Code": "tr", "App.Open": 3}""")]
    public void What_is_no_language_is_refused(string text)
    {
        Assert.Throws<FormatException>(() => Words.Add(text));
        Assert.False(Directory.Exists(folder));
        Assert.Throws<FormatException>(() => new LanguageFolder(folder).Add(text));
    }

    [Fact]
    public void A_language_is_translated_kept_and_found_at_the_next_start()
    {
        Words.Language = "tr";
        var (name, text) = LanguagePage.Template;
        Assert.Equal("rowl-tr.json", name);
        Assert.Contains("\"App.Undo\": \"Geri al\"", text, StringComparison.Ordinal);
        var languages = new LanguageFolder(folder);
        languages.Load();
        languages.Add(text.Replace("\"tr\"", "\"az\"", StringComparison.Ordinal).Replace("Türkçe", "Azərbaycanca", StringComparison.Ordinal));
        Assert.Equal(1.0, Words.Find("az").Done);
        Words.Remove("az");
        File.WriteAllText(Path.Combine(folder, "bad.json"), "{");
        File.Move(Path.Combine(folder, "az.json"), Path.Combine(folder, "mine.json"));
        languages.Load();
        Assert.Equal("Azərbaycanca", Words.Find("az").Name);
        languages.Remove("az");
        languages.Load();
        Assert.Equal("en", Words.Find("az").Code);
    }

    [Fact]
    public void A_language_that_cannot_be_kept_is_not_used()
    {
        File.WriteAllText(folder, "a file is where the folder should be");
        try
        {
            Assert.ThrowsAny<IOException>(() => new LanguageFolder(folder).Add("""{"Language.Code": "de"}"""));
            Assert.Equal("en", Words.Find("de").Code);
        }
        finally
        {
            File.Delete(folder);
        }
    }

    [Fact]
    public void The_language_is_chosen_in_the_settings()
    {
        var service = new SettingsService(new Store());
        using var settings = new SettingsViewModel(service, () => (false, false), new ActionRegistry(), new LanguageFolder(folder));
        var page = settings.Pages.OfType<LanguagePage>().Single();
        Assert.Null(page.Language!.Code);
        page.Add("{}");
        Assert.NotNull(page.Notice);
        page.Add("""{"Language.Code": "de", "Language.Name": "Deutsch", "App.Open": "Öffnen"}""");
        Assert.Contains("Deutsch", page.Notice, StringComparison.Ordinal);
        var german = page.Languages.Single(one => one.Code == "de");
        Assert.True(german.CanRemove && german.Detail.Length > 0);
        page.Language = german;
        page.Language = null;
        Assert.Equal("de", service.Now.Language);
        page.RemoveCommand.Execute("de");
        Assert.Null(service.Now.Language);
        Assert.DoesNotContain(page.Languages, one => one.Code == "de");
        Assert.Null(page.Language!.Code);
    }

    [Theory]
    [InlineData("IŞIK", "isik")]
    [InlineData("ılık İğne", "ilik igne")]
    [InlineData("Façade ÉTÉ", "facade ete")]
    public void Letters_are_found_without_their_signs(string text, string folded) => Assert.Equal(folded, Words.Fold(text));

    [Fact]
    public void Keys_are_chosen_and_do_one_thing_each()
    {
        var actions = new ActionRegistry();
        actions.Add(new EditorAction("a", "Geri al", "Ctrl+Z", () => { }, () => true));
        actions.Add(new EditorAction("b", "Yinele", "Ctrl+Y|Ctrl+Shift+Z", () => { }, () => true));
        var store = new Store();
        var service = new SettingsService(store);
        string Keys(string id) => actions.KeysOf(actions.Find(id));
        using (var settings = new SettingsViewModel(service, () => (false, false), actions, new LanguageFolder(folder)))
        {
            var page = settings.Pages.OfType<KeysPage>().Single();
            Assert.False(page.ResetCommand.CanExecute(null));
            page.Rows[0].Choose("Ctrl+Y");
            Assert.Equal(("Ctrl+Y", "Ctrl+Shift+Z"), (Keys("a"), Keys("b")));
            Assert.Contains("Yinele", page.Notice, StringComparison.Ordinal);
            Assert.True(page.Rows[1].IsChosen);
            // It gets back only what is free.
            page.Rows[1].ResetCommand.Execute(null);
            Assert.Equal("Ctrl+Shift+Z", Keys("b"));
            page.Rows[0].Choose("");
            Assert.Equal("", Keys("a"));
            page.Rows[1].ResetCommand.Execute(null);
            Assert.Equal("Ctrl+Y|Ctrl+Shift+Z", Keys("b"));
            Assert.False(page.Rows[1].IsChosen);
            page.Query = "geri";
            Assert.Equal("Geri al", page.Rows.Single().Name);
            page.Query = "shift z";
            Assert.Equal("Yinele", page.Rows.Single().Name);
        }
        var again = EditorSettings.Load(store.Text);
        Assert.Equal([new("a", "")], again.Keys);
        Assert.Empty(EditorSettings.Load("""{"keys": null, "theme": "Neon", "scale": 1.5}""").Keys);
        Assert.Equal(1.5, EditorSettings.Load("""{"keys": null, "theme": "Neon", "scale": 1.5}""").Scale);
    }

    [Fact]
    public void Everything_is_found_in_one_list() => Run(async () =>
    {
        using var game = new GameFolder();
        var registry = new PanelRegistry();
        BuiltInPanels.AddTo(registry);
        using var shell = new ShellViewModel(registry, new Store());
        var empty = new PaletteList(shell);
        Assert.Contains(empty.Items, item => item.Name == "Editör ayarları");
        Assert.DoesNotContain(empty.Items, item => item.Name == "Denetçi");
        await shell.OpenAsync(game.Folder);
        var list = new PaletteList(shell);
        await list.Loading;
        Assert.Equal("Bahçe", list.Items[0].Name);
        list.Query = "DENETCI";
        Assert.Equal("Denetçi", list.Selected!.Name);
        list.Query = "tam ekr";
        list.Selected!.Run();
        Assert.NotNull(shell.Desk.Now.Full);
        shell.Arrange(desk => desk.LeaveFull());

        list.Query = "merhaba";
        Assert.Null(list.Selected);
        await Until(() => list.Items.Count == 1, "the line of the dialogue");
        Assert.StartsWith("Merhaba.", list.Selected!.Name, StringComparison.Ordinal);
        list.Selected.Run();
        await Until(() => shell.Services!.Selection.Object == GameFolder.Object, "the object");
        Assert.Equal(BuiltInPanels.Inspector, shell.Desk.Now.Focus);

        list.Query = "";
        list.Step(-1);
        Assert.Equal(list.Items[^1], list.Selected);
        list.Step(1);
        Assert.Equal(list.Items[0], list.Selected);
        list.Step(8);
        list.Step(-8);
        Assert.Equal(list.Items[0], list.Selected);
        list.Step(-8);
        Assert.Equal(list.Items[0], list.Selected);
        list.Step(int.MaxValue / 2);
        Assert.Equal(list.Items[^1], list.Selected);
        list.Query = "qqq";
        list.Step(1);
        Assert.Null(list.Selected);
    });

    [Fact]
    public void Another_language_is_spoken_at_once_and_the_project_stays_open() => Run(async () =>
    {
        using var game = new GameFolder();
        var registry = new PanelRegistry();
        BuiltInPanels.AddTo(registry);
        using var shell = new ShellViewModel(registry, new Store());
        await shell.OpenAsync(game.Folder);
        var (services, panels) = (shell.Services, shell.Panels);
        services!.Selection.SelectScene(GameFolder.Scene);
        Words.Add("""{"Language.Code": "he", "App.Title": "רואל", "Action.undo": "בטל"}""");
        Words.Language = "he";
        shell.Speak();
        Assert.Equal("Oyun — רואל", shell.Title);
        Assert.Equal("בטל", shell.Actions.Find("undo").Name);
        Assert.Same(services, shell.Services);
        Assert.NotSame(panels, shell.Panels);
        Assert.Equal(GameFolder.Scene, services.Selection.Scene);
        // The left one is on the right now.
        shell.Room = new Area(0, 0, 1200, 800);
        shell.Arrange(desk => desk.FocusOn(BuiltInPanels.Scenes));
        Assert.False(shell.Actions.Find("focus-right").CanRun());
        Assert.True(shell.Actions.Find("focus-left").TryRun());
        Assert.Equal(BuiltInPanels.Script, shell.Desk.Now.Focus);
    });
}
