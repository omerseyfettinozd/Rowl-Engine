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

/// <summary>What the story remembers, and how what is said looks.</summary>
public sealed class StylesAndVariablesTests : IDisposable
{
    private readonly GameFolder game = new();

    private sealed class NoStore : ITextStore
    {
        public string? Read() => null;

        public void Write(string layout)
        {
        }
    }

    public StylesAndVariablesTests() => Words.Language = "tr";

    public void Dispose() => game.Dispose();

    private void With<T>(string panel, Func<ShellViewModel, T, InspectorViewModel, Task> test)
        where T : TreeViewModel => Run(async () =>
    {
        var registry = new PanelRegistry();
        BuiltInPanels.AddTo(registry);
        using var shell = new ShellViewModel(registry, new NoStore());
        Assert.True(await shell.OpenAsync(game.Folder), shell.Notice);
        shell.Services!.Selection.SelectScene(GameFolder.Scene);
        await test(shell, (T)shell.Panels!.Get(panel), (InspectorViewModel)shell.Panels.Get(BuiltInPanels.Inspector));
    });

    private static void Do(IReadOnlyList<Offer> offers, string name) => offers.Single(offer => offer.Name == Words.Get(name)).Run!();

    private static FieldViewModel Field(InspectorViewModel inspector, string label) =>
        inspector.Components.SelectMany(one => one.Fields).First(field => field.Label == Words.Get(label));

    private static async Task<string> Text(ShellViewModel shell, string id) => (await shell.Services!.Project.WrittenAsync(id))!.ToJsonString();

    private static async Task UntilAsync(Func<Task<bool>> reached, string what)
    {
        for (var tries = 0; !await reached(); tries++)
        {
            Assert.True(tries < 2000, $"never happened: {what}");
            await Task.Delay(5);
        }
    }

    [Theory]
    [InlineData("Altın sayısı", "altin_sayisi")]
    [InlineData("  Gold ", "Gold")]
    [InlineData("kapı açık mı?", "kapi_acik_mi")]
    [InlineData("2. gün", "_2_gun")]
    [InlineData("3x", "_3x")]
    [InlineData("名前", "")]
    [InlineData("?!", "")]
    public void A_name_is_one_that_scripts_can_use(string written, string expected) => Assert.Equal(expected, VariablesViewModel.NameFrom(written));

    [Fact]
    public void A_variable_is_made_named_changed_and_taken_away() => With<VariablesViewModel>(BuiltInPanels.Variables, async (shell, all, inspector) =>
    {
        var asked = new List<string>();
        all.Asked += asked.Add;
        var before = all.Rows.Count;
        Do(all.New(), "Value.int");
        await Until(() => asked.Contains("rename"), "it gets a name");
        var row = all.Selected!;
        Assert.Equal((Words.Get("Variables.Called.int"), Words.Get("Value.int")), (row.Name, row.Detail));
        await Until(() => inspector.IsSettled && inspector.Components.Count == 1, "its values");

        // A line that uses it has the new name, too.
        await shell.Services!.Commands.DispatchAsync(new Commands.EngineCommand(new JsonObject
        {
            ["do"] = "set",
            ["target"] = GameFolder.Dialogue,
            ["path"] = "/data/lines/0/text",
            ["value"] = $"{{{row.Name}}} altın",
        }));
        all.Rename(row, "Altın sayısı");
        await Until(() => all.Selected?.Name == "altin_sayisi", "the new name");
        Assert.Contains("{altin_sayisi} altın", (await shell.Services.Project.ComponentAsync(GameFolder.Dialogue)).Data.ToString(), StringComparison.Ordinal);
        await Until(() => inspector.IsSettled && inspector.Components[0].Title == Words.Get("Variable.Named", "altin_sayisi"), "it is seen beside it");

        // The value follows the type.
        Field(inspector, "Variable.Default").Text = "7";
        await UntilAsync(async () => (await Text(shell, row.Id)).Contains("\"default\":7", StringComparison.Ordinal), "7");
        Field(inspector, "Variable.Type").Text = "string";
        await Until(() => inspector.IsSettled && Field(inspector, "Variable.Default") is { Kind: FieldKind.Text, Text: "7" }, "a text");
        Assert.Equal(Words.Get("Value.string"), all.Selected!.Detail);
        Field(inspector, "Variable.Scope").Text = "persistent";
        await UntilAsync(async () => (await Text(shell, row.Id)).Contains("persistent", StringComparison.Ordinal), "for all saves");

        all.Do("duplicate");
        await Until(() => all.Rows.Count == before + 2 && all.Selected?.Name == "altin_sayisi_2", "another one");
        Assert.Contains("persistent", await Text(shell, all.Selected!.Id), StringComparison.Ordinal);
        all.Rename(all.Selected, "altin_sayisi");
        Assert.Equal(Words.Get("Variables.Taken", "altin_sayisi"), all.Notice);
        all.Rename(all.Selected, "??");
        Assert.Equal(Words.Get("Variables.Letters"), all.Notice);
        var second = all.Selected.Id;
        Assert.False(all.Can("move-down"));
        all.Do("move-up");
        await Until(() => all.Rows[before].Id == second, "it is before the other");
        Assert.True(all.CanDrop(all.Rows[before], all.Rows[^1], DropPlace.After));
        all.Drop(all.Rows[before], all.Rows[^1], DropPlace.After);
        await Until(() => all.Rows[^1].Id == second, "and behind it");
        all.Drop(all.Rows[^1], all.Rows[before], DropPlace.Before);
        await Until(() => all.Rows[before].Id == second, "and before it");

        // Nobody loses something without a word.
        all.Selected = all.Rows[^1];
        all.Do("remove");
        await Until(() => all.Rows.Count == before + 1 && all.Notice is not null, "it is gone");
        Assert.Equal(Words.Get("Variables.WasUsed", "altin_sayisi", 1), all.Notice);
        Assert.Null(shell.Services.Selection.Subject);
    });

    [Fact]
    public void An_achievement_is_made_and_has_all_it_needs_beside_it() => With<AchievementsViewModel>(BuiltInPanels.Achievements, async (shell, all, inspector) =>
    {
        Assert.Empty(all.Rows);
        Do(all.New(), "Achievements.New");
        await Until(() => all.Selected is not null && inspector.IsSettled && inspector.Components.Count == 2, "it is there");
        var first = all.Selected!;
        Assert.Equal(Words.Get("Achievements.Called"), first.Name);
        Assert.Equal(Words.Get("Achievement.Named", first.Name), inspector.Components[0].Title);

        // Nobody can achieve it yet, and somebody is brought to it.
        var issues = (IssuesViewModel)shell.Panels!.Get(BuiltInPanels.Issues);
        string Told() => Words.Get("Issues.Code.editor.never_achieved", first.Name);
        await Until(() => issues.Rows.Any(one => one.Text == Told()), "a warning");

        all.Rename(first, " Kumbara ");
        await Until(() => all.Selected?.Name == "Kumbara", "the new name");
        Field(inspector, "Achievement.Text").Text = "On altın topla.";
        Field(inspector, "Achievement.When").Text = "1 == 1";
        Field(inspector, "Achievement.Target").Text = "10";
        Field(inspector, "Achievement.Secret").IsOn = true;
        await UntilAsync(
            async () => await Text(shell, first.Id) is var text && text.Contains("\"when\":\"1 == 1\"", StringComparison.Ordinal)
                && text.Contains("\"target\":10", StringComparison.Ordinal) && text.Contains("\"secret\":true", StringComparison.Ordinal),
            "all of it is written");
        await Until(() => all.Selected?.Detail == Words.Get("Achievement.Secret"), "it is secret");
        await Until(() => issues.Rows.All(one => one.Issue.Code != "editor.never_achieved"), "it can be achieved");

        // What stores call it is written where the engine looks for it.
        inspector.Components[1].Toggle();
        await Until(() => inspector.Components[1].Fields.Any(field => field.Label == Words.Get("Achievement.Steam")), "the names in stores");
        Field(inspector, "Achievement.Steam").Text = "PIGGY";
        await UntilAsync(async () => (await Text(shell, first.Id)).Contains("\"platform_ids\":{\"steam\":\"PIGGY\"}", StringComparison.Ordinal), "its name in a store");

        all.Do("duplicate");
        await Until(() => all.Rows.Count == 2 && all.Selected?.Name == "Kumbara 2", "another one");
        Assert.DoesNotContain("PIGGY", await Text(shell, all.Selected!.Id), StringComparison.Ordinal);
        all.Do("move-up");
        await Until(() => all.Rows[1].Id == first.Id, "it is before the other");
        all.Do("remove");
        await Until(() => all.Rows.Count == 1 && all.Rows[0].Id == first.Id, "it is gone");
        Assert.Null(shell.Services!.Selection.Subject);
    });

    [Fact]
    public void A_picture_is_made_named_and_taken_away() => With<GalleryViewModel>(BuiltInPanels.Gallery, async (shell, all, inspector) =>
    {
        Do(all.New(), "Gallery.New");
        await Until(() => all.Selected is not null && inspector.IsSettled && inspector.Components.Count == 2, "it is there");
        var first = all.Selected!;
        Assert.Equal(Words.Get("Gallery.Named", Words.Get("Gallery.Called")), inspector.Components[0].Title);
        Assert.Equal([Words.Get("Extra.Name"), Words.Get("Extra.Images"), Words.Get("Extra.Text")], inspector.Components[0].Fields.Select(field => field.Label));
        Field(inspector, "Extra.Name").Text = "Sahil";
        await Until(() => all.Selected?.Name == "Sahil", "its name");
        all.Do("duplicate");
        await Until(() => all.Rows.Count == 2 && all.Selected?.Name == "Sahil 2", "another one");
        all.Do("remove");
        await Until(() => all.Rows.Count == 1 && all.Rows[0].Id == first.Id, "it is gone");
    });

    [Fact]
    public void Music_of_the_story_is_offered_for_the_music_room() => With<MusicRoomViewModel>(BuiltInPanels.MusicRoom, async (shell, all, inspector) =>
    {
        var folder = Path.Combine(shell.Services!.Project.Folder!, "assets", "audio");
        Directory.CreateDirectory(folder);
        await File.WriteAllBytesAsync(Path.Combine(folder, "deniz_sesi.ogg"), "OggS"u8.ToArray());
        await File.WriteAllBytesAsync(Path.Combine(folder, "kimse.ogg"), "OggS"u8.ToArray());
        await shell.Services!.Commands.DispatchAsync(new EngineCommand(new JsonObject { ["do"] = "add_object", ["scene"] = GameFolder.Scene, ["name"] = "Müzik", ["components"] = new JsonArray(new JsonObject { ["type"] = "rowl.music", ["data"] = new JsonObject { ["track"] = "asset:audio/deniz_sesi.ogg" } }) }));
        await Until(() => all.New().Count == 2, "an offer");
        var offer = Assert.Single(all.New()[1].Inside!);
        Assert.Equal("deniz_sesi.ogg", offer.Name);
        offer.Run!();
        await Until(() => all.Selected?.Name == "Deniz sesi" && inspector.IsSettled && inspector.Components.Count == 2, "it is there");
        Assert.Equal("asset:audio/deniz_sesi.ogg", Assert.Single((await shell.Services.Project.OutlineAsync()).Tracks).Track);
        await Until(() => all.New().Count == 1, "it is not offered again");
    });

    [Fact]
    public void An_ending_is_made_of_a_scene_where_the_story_ends() => With<EndingsViewModel>(BuiltInPanels.Endings, async (shell, all, inspector) =>
    {
        await Until(() => all.New().Count == 2, "an offer");
        var count = all.New()[1].Inside!.Count;
        var offer = all.New()[1].Inside![0];
        offer.Run!();
        await Until(() => all.Selected?.Name == offer.Name && inspector.IsSettled && inspector.Components.Count == 2, "it is there");
        Assert.Equal(Words.Get("Endings.Named", offer.Name), inspector.Components[0].Title);
        Assert.Equal(offer.Name, Field(inspector, "Extra.Scene").Summary);
        Assert.DoesNotContain(inspector.Components[1].Fields, field => field.Label == Words.Get("Extra.Always"));
        await Until(() => (all.New() is [_, var more] ? more.Inside!.Count : 0) == count - 1, "it is not offered again");
        Field(inspector, "Extra.Scene").Clear();
        await UntilAsync(async () => Assert.Single((await shell.Services!.Project.OutlineAsync()).Endings).Scene is null, "no scene");
        await UntilAsync(async () => (await shell.Services!.Project.IssuesAsync()).Any(one => one.Code == "editor.no_ending"), "it is told");
    });

    [Fact]
    public void A_chapter_can_be_chosen_by_players() => With<ScenesViewModel>(BuiltInPanels.Scenes, async (shell, all, inspector) =>
    {
        await shell.Services!.Commands.DispatchAsync(new EngineCommand(new JsonObject { ["do"] = "add_variable", ["name"] = "para", ["type"] = "int" }));
        await Until(() => all.Rows.Count > 1, "the scenes");
        var chapter = all.Rows[0];
        all.Selected = chapter;
        await Until(() => inspector.IsSettled && inspector.Components.Count == 1 && inspector.Components[0].Title == Words.Get("Scenes.ChapterNamed", chapter.Name), "the chapter");
        Assert.Equal(chapter.Id, all.Selected?.Id);
        Field(inspector, "Extra.Selectable").IsOn = true;
        await Until(() => inspector.IsSettled && inspector.Components.Count == 2, "more to say about it");
        Field(inspector, "Extra.Values").Add();
        await Until(() => inspector.IsSettled && inspector.Components[0].Fields.Any(field => field.Label == Words.Get("Extra.Var")), "a value");
        var variable = (await shell.Services.Project.OutlineAsync()).Variables.Single(one => one.Name == "para").Id;
        await shell.Services.Commands.DispatchAsync(new EngineCommand(new JsonObject { ["do"] = "set", ["target"] = chapter.Id, ["path"] = "/values/0/var", ["value"] = variable }));
        await Until(() => inspector.IsSettled && Field(inspector, "Extra.Value").Kind == FieldKind.WholeNumber, "a number");
        Field(inspector, "Extra.Value").Text = "7";
        await UntilAsync(async () => (await Text(shell, chapter.Id)).Contains("\"value\":7", StringComparison.Ordinal), "it is written");
        Assert.True((await shell.Services.Project.OutlineAsync()).Chapters.Single(one => one.Id == chapter.Id).Selectable);
        // Its scenes are as near as before.
        all.Selected = all.Rows[1];
        await Until(() => shell.Services.Selection.Subject is null && inspector.IsSettled && inspector.Components.All(one => one.Title != Words.Get("Scenes.ChapterNamed", chapter.Name)), "the scene");
    });

    [Fact]
    public void A_chat_is_made_named_and_taken_away() => With<ChatsViewModel>(BuiltInPanels.Chats, async (shell, all, inspector) =>
    {
        Do(all.New(), "Chats.New");
        await Until(() => all.Selected is not null && inspector.IsSettled && inspector.Components.Count == 1, "it is there");
        var first = all.Selected!;
        Assert.Equal(Words.Get("Chat.Named", Words.Get("Chats.Called")), inspector.Components[0].Title);
        Assert.Equal([Words.Get("Chat.Name"), Words.Get("Chat.Icon"), Words.Get("Chat.Me")], inspector.Components[0].Fields.Select(field => field.Label));
        Field(inspector, "Chat.Name").Text = "Ada";
        await Until(() => all.Selected?.Name == "Ada", "its name");
        all.Do("duplicate");
        await Until(() => all.Rows.Count == 2 && all.Selected?.Name == "Ada 2", "another one");
        all.Do("remove");
        await Until(() => all.Rows.Count == 1 && all.Rows[0].Id == first.Id, "it is gone");
    });

    [Fact]
    public void An_item_is_made_and_chosen_for_a_place() => With<ItemsViewModel>(BuiltInPanels.Items, async (shell, all, inspector) =>
    {
        Assert.Empty(all.Rows);
        Do(all.New(), "Items.New");
        await Until(() => all.Selected is not null && inspector.IsSettled && inspector.Components.Count == 1, "it is there");
        var first = all.Selected!;
        Assert.Equal(Words.Get("Item.Named", Words.Get("Items.Called")), inspector.Components[0].Title);
        // What the player carries is kept in a variable, which came with it.
        await UntilAsync(async () => (await shell.Services!.Project.OutlineAsync()).Variables.Any(one => one is { Name: "inventory", Type: "list<string>" }), "the bag");
        all.Rename(first, "Paslı anahtar");
        Field(inspector, "Item.Text").Text = "Eski.";
        Field(inspector, "Item.Key").Text = "anahtar";
        await Until(() => all.Selected is { Name: "Paslı anahtar", Detail: "anahtar" }, "its names");
        await UntilAsync(async () => (await Text(shell, first.Id)).Contains("\"text\":\"Eski.\"", StringComparison.Ordinal), "what it is");

        all.Do("duplicate");
        await Until(() => all.Rows.Count == 2 && all.Selected?.Name == "Paslı anahtar 2", "another one");
        Assert.Equal("pasli_anahtar_2", all.Selected!.Detail);
        await Until(() => inspector.IsSettled && Field(inspector, "Item.Key").Text == "pasli_anahtar_2", "its values");
        // Two with one name in conditions are the same for the game.
        Field(inspector, "Item.Key").Text = "anahtar";
        var issues = (IssuesViewModel)shell.Panels!.Get(BuiltInPanels.Issues);
        await Until(() => issues.Rows.Any(one => one.Text == Words.Get("Issues.Code.editor.same_item", "anahtar")), "a warning");
        all.Do("remove");
        await Until(() => all.Rows.Count == 1 && issues.Rows.All(one => one.Issue.Code != "editor.same_item"), "it is gone");

        // A place of the scene names it by what the author calls it.
        var outline = await shell.Services!.Project.OutlineAsync();
        var spot = new EngineCommand(new JsonObject
        {
            ["do"] = "add_object",
            ["scene"] = outline.Scenes[0].Id,
            ["name"] = "door",
            ["components"] = new JsonArray(new JsonObject { ["type"] = "rowl.hotspot", ["data"] = new JsonObject { ["item"] = first.Id } }),
        });
        await shell.Services.Commands.DispatchAsync(spot);
        shell.Services.Selection.SelectScene(outline.Scenes[0].Id);
        shell.Services.Selection.SelectObject(spot.Made[0]);
        await Until(() => inspector.IsSettled && inspector.Components.Any(one => one.Fields.Any(field => field.Label == Words.Get("Schema.Hotspot.Item"))), "the place");
        Assert.Equal("Paslı anahtar", Field(inspector, "Schema.Hotspot.Item").Summary);
    });

    [Fact]
    public void A_style_is_made_seen_and_used() => With<StylesViewModel>(BuiltInPanels.Styles, async (shell, styles, inspector) =>
    {
        byte[] last = [];
        styles.PictureReady += (_, _, pixels) => last = pixels.ToArray();
        styles.Resize(320, 180);
        await Until(() => styles.IsSettled, "all styles");
        var before = styles.Rows.Count;
        Do(styles.New(), "Styles.Like.Paper");
        await Until(() => styles.Rows.Count == before + 1 && styles is { IsSettled: true, Drawn: > 0 } && styles.Selected is not null, "a style");
        await Until(() => inspector.IsSettled && inspector.Components.Count == 7, "its cards");
        Assert.All(inspector.Components, one => Assert.DoesNotContain("Style.", one.Title, StringComparison.Ordinal));
        Assert.All(inspector.Components.SelectMany(one => one.Fields), field => Assert.NotEqual(field.Label, field.Label.ToLowerInvariant()));

        async Task<byte[]> After(Action change, string what)
        {
            var (old, drawn) = (last, styles.Drawn);
            change();
            await Until(() => styles.IsSettled && styles.Drawn > drawn, what);
            Assert.NotEqual(old, last);
            return last;
        }
        FieldViewModel Of(string card, string label) =>
            inspector.Components.Single(one => one.Title == Words.Get($"Style.Group.{card}")).Fields.First(field => field.Label == Words.Get($"Style.{label}"));
        await After(() => Of("box", "box_color").Text = "#ff0000", "a red box");
        await After(() => Of("option_ground", "background_color").Text = "#00ff00", "green options");
        await After(() => styles.Touches = true, "somebody is at it");
        var id = styles.Selected!.Id;
        Assert.Contains("\"background_color\":\"#00ff00\"", await Text(shell, id), StringComparison.Ordinal);

        // The scene looks like that afterwards.
        var told = "";
        shell.Services!.Events.Subscribe<Noticed>(what => told = what.Text);
        Do(styles.Offers(), "Styles.UseHere");
        await Until(() => told.Length > 0, "it is used");
        Assert.Null(styles.Notice);
        Assert.Contains(id, (await shell.Services!.Project.ComponentAsync(GameFolder.Dialogue)).Data.ToString(), StringComparison.Ordinal);
        styles.Rename(styles.Selected, "Mektup");
        await Until(() => styles.Selected?.Name == "Mektup", "another name");
        styles.Do("duplicate");
        await Until(() => styles.Rows.Count == before + 2 && styles.Selected?.Id != id, "another one");
        styles.Do("remove");
        await Until(() => styles.Rows.Count == before + 1, "it is gone");
        Assert.Null(shell.Services.Selection.Subject);
    });

    [Fact]
    public void The_game_gets_a_font_from_a_file() => With<StylesViewModel>(BuiltInPanels.Styles, async (shell, styles, inspector) =>
    {
        await Until(() => styles.IsSettled, "all styles");
        Assert.Null(styles.GameFont);
        var file = Path.Combine(GameFolder.Engine, "crates/systems/rowl-text/fonts/LiberationSans-Bold.ttf");
        await styles.ImportFontsAsync([file]);
        await Until(() => styles is { IsSettled: true, GameFont: not null }, "the font");
        var name = styles.GameFont!;
        Assert.DoesNotContain(".", name, StringComparison.Ordinal);
        var offers = await styles.FontsAsync();
        Assert.Equal(["", "Check", "Plus"], offers.Select(offer => offer.Icon));

        Do(styles.New(), "Styles.Like.Dark");
        await Until(() => inspector.IsSettled && inspector.Components.Count == 7, "its cards");
        var field = Field(inspector, "Style.font_family");
        Assert.Equal((FieldKind.Pick, "font"), (field.Kind, field.Takes()));
        field.Take($"asset:fonts/{name}.ttf");
        var id = styles.Selected!.Id;
        await UntilAsync(async () => (await Text(shell, id)).Contains($"\"font_family\":\"{name}\"", StringComparison.Ordinal), "the font of the style");
        await Until(() => field.Summary == name, "it is seen");
        field.Clear();
        await UntilAsync(async () => !(await Text(shell, id)).Contains("font_family", StringComparison.Ordinal), "none of its own");

        Do(offers, "Styles.EngineFont");
        await Until(() => styles is { IsSettled: true, GameFont: null }, "the font of the engine");
        await styles.ImportFontsAsync([Path.Combine(game.Folder, "project.rowl.json")]);
        Assert.NotNull(styles.Notice);
        Assert.Null(styles.GameFont);
    });
}
