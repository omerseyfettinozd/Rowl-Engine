// SPDX-License-Identifier: FSL-1.1-MIT
using System.Text.Json.Nodes;
using Rowl.Editor.Core.Cast;
using Rowl.Editor.Core.Commands;
using Rowl.Editor.Core.Panels;
using Rowl.Editor.Core.Services;
using Rowl.Editor.Core.ViewModels;
using Rowl.Tests;
using static Rowl.Editor.Core.Tests.InterfaceThread;

namespace Rowl.Editor.Core.Tests;

/// <summary>Characters with any number of layers and expressions.</summary>
public sealed class CharacterTests : IDisposable
{
    private static readonly byte[] Png = Convert.FromBase64String("iVBORw0KGgoAAAANSUhEUgAAAAEAAAABCAYAAAAfFcSJAAAADUlEQVR42mNk+M/wHwAEBgIApD5fRAAAAABJRU5ErkJggg==");
    private readonly GameFolder game = new();
    private readonly string outside = Directory.CreateTempSubdirectory("rowl-outside-").FullName;
    private PickList? asked;

    private sealed class NoStore : ITextStore
    {
        public string? Read() => null;

        public void Write(string layout)
        {
        }
    }

    public CharacterTests() => Words.Language = "tr";

    public void Dispose()
    {
        game.Dispose();
        Directory.Delete(outside, recursive: true);
    }

    private string Image(string name, int number)
    {
        var path = Path.Combine(outside, name);
        File.WriteAllBytes(path, [.. Png, (byte)number]);
        return path;
    }

    private void With(Func<ShellViewModel, CharactersViewModel, Task> test) => Run(async () =>
    {
        var registry = new PanelRegistry();
        BuiltInPanels.AddTo(registry);
        using var shell = new ShellViewModel(registry, new NoStore());
        shell.Picking += list => asked = list;
        Assert.True(await shell.OpenAsync(game.Folder), shell.Notice);
        shell.Services!.Selection.SelectScene(GameFolder.Scene);
        var cast = (CharactersViewModel)shell.Panels!.Get(BuiltInPanels.Characters);
        await Until(() => cast.IsSettled, "the first answer");
        await test(shell, cast);
    });

    private static Task Do(ShellViewModel shell, JsonObject command) => shell.Services!.Commands.DispatchAsync(new EngineCommand(command));

    private static string Names(CharactersViewModel cast) => string.Join('|', cast.Expressions.Skip(1).Select(one => one.Name));

    private static string Seen(CharactersViewModel cast) => string.Join('|', cast.Layers.Select(one => $"{one.Name}:{one.State}"));

    [Fact]
    public void Images_become_a_character_with_layers_and_expressions() => With(async (shell, cast) =>
    {
        await cast.ImportAsync([Image("Lale.png", 1)], CastList.Characters);
        Assert.Equal(("Lale", "Gövde:Same"), (cast.Current!.Name, Seen(cast)));
        await cast.ImportAsync([Image("yüz_sakin.png", 2), Image("saç.png", 3)], CastList.Layers);
        Assert.Equal("saç:Same|yüz sakin:Same|Gövde:Same", Seen(cast));
        // The selected layer is the one that the expressions change.
        cast.ChooseLayer(1);
        await cast.ImportAsync([Image("mutlu.png", 4), Image("kızgın.png", 5)], CastList.Expressions);
        Assert.Equal(("kızgın|mutlu", "mutlu"), (Names(cast), cast.Expression));
        Assert.Equal("saç:Same|yüz sakin:Own|Gövde:Same", Seen(cast));
        Assert.Equal(3, cast.Seen.Count);
        Assert.NotEqual(cast.Current.Looks()[1].Image, cast.Seen[1].Image);

        // It takes as many of both as anybody wants.
        var files = Enumerable.Range(0, 60).Select(number => Image($"f{number}.png", number + 10)).ToList();
        await cast.ImportAsync(files, CastList.Layers);
        await cast.ImportAsync(files, CastList.Expressions);
        Assert.Equal((63, 63), (cast.Layers.Count, cast.Expressions.Count));

        while (shell.UndoCommand.CanExecute(null))
        {
            await shell.UndoCommand.ExecuteAsync(null);
        }
        await Until(() => cast.IsSettled && cast.IsEmpty, "nothing is left");
        Assert.Empty(cast.Layers);
    });

    [Fact]
    public void A_new_name_is_known_where_somebody_speaks() => With(async (shell, cast) =>
    {
        await cast.AddCharacterAsync();
        Assert.Equal("Yeni karakter", cast.NameToWrite);
        await cast.RenameAsync("Lale");
        await cast.AddExpressionAsync();
        await cast.RenameAsync("mutlu");
        await cast.AddLayerAsync();
        await cast.RenameAsync("yüz/ağız");
        Assert.Equal(("mutlu", "mutlu", "yüz/ağız:Same"), (cast.Expression, Names(cast), Seen(cast)));
        cast.TakeImage("asset:images/yok.png");
        await Until(() => cast.IsSettled && cast.Layers[0].State == LayerState.Own, "the image in this expression only");
        Assert.Empty(cast.Current!.Looks());

        var line = new EngineCommand(new JsonObject
        {
            ["do"] = "add_object",
            ["scene"] = GameFolder.Scene,
            ["name"] = "Konuşma",
            ["components"] = JsonNode.Parse("""[{"type": "rowl.dialogue", "data": {"speaker_character": "WHO", "lines": [{"text": "A", "expression": "mutlu"}]}}]""".Replace("WHO", cast.Current.Id, StringComparison.Ordinal)),
        });
        await shell.Services!.Commands.DispatchAsync(line);
        cast.List = CastList.Expressions;
        await cast.RenameAsync("a, b");
        Assert.Equal(("Ad boş olamaz, ifade adında virgül olamaz.", "mutlu"), (cast.Notice, cast.Expression));
        await cast.RenameAsync("neşeli");
        Assert.Equal(("neşeli", "neşeli"), (cast.Expression, Names(cast)));
        async Task<string?> Asks() => (await shell.Services!.Project.WrittenAsync(line.Made[0]))!["components"]!.AsArray()
            .First(one => (string?)one!["type"] == "rowl.dialogue")!["data"]!["lines"]![0]!["expression"]?.ToString();
        Assert.Equal("neşeli", await Asks());
        cast.Offers().Single(one => one.Name == "Nerede kullanılıyor").Run!();
        await Until(() => asked is not null, "the places");
        Assert.Equal("Konuşma", Assert.Single(asked!.Items).Detail);

        cast.Do("duplicate");
        await Until(() => cast.IsSettled && cast.Expression == "neşeli 2", "a copy");
        Assert.Equal("yüz/ağız:Own", Seen(cast));
        cast.ChooseExpression("neşeli");
        cast.Do("remove");
        await Until(() => cast.IsSettled && Names(cast) == "neşeli 2", "it is gone");
        Assert.Equal(("", ""), (await Asks(), cast.Expression));
        cast.List = CastList.Characters;
        cast.Do("remove");
        await Until(() => cast.IsSettled && cast.IsEmpty, "nobody is left");
    });

    [Fact]
    public void The_inspector_shows_what_is_selected_of_a_character() => With(async (shell, cast) =>
    {
        await cast.ImportAsync([Image("Lale.png", 1)], CastList.Characters);
        await cast.ImportAsync([Image("yüz.png", 2)], CastList.Layers);
        await cast.ImportAsync([Image("mutlu.png", 4)], CastList.Expressions);
        var inspector = (InspectorViewModel)shell.Panels!.Get(BuiltInPanels.Inspector);
        cast.ChooseLayer(1);
        await Until(() => inspector.Components is [{ Title: "mutlu · yüz" }, { Title: "Karakter" }], "both cards");
        FieldViewModel Field(int card, string name) => inspector.Components[card].Fields.First(field => field.Name == name);
        async Task<JsonNode> Written() => (await shell.Services!.Project.WrittenAsync(cast.Current!.Id))!;
        Field(0, "Opaklık").Text = "0,5";
        await Until(() => cast.IsSettled && cast.Seen[1].Opacity == 0.5, "it is seen at once");
        var own = (await Written())["expressions"]!["mutlu"]!["yüz"]!;
        Assert.Equal("asset:images/mutlu.png", (string?)own["image"]);

        // A layer that is as always gets values of its own as soon as somebody changes one here.
        cast.ChooseLayer(0);
        await Until(() => inspector.Components[0].Title == "mutlu · Gövde", "the other layer");
        Field(0, "Kaydırma").Second = "12";
        await Until(() => cast.IsSettled && cast.Seen[0].Y == 12, "only here");
        Assert.Equal(0, cast.Current!.Looks()[0].Y);
        Assert.Equal("asset:images/Lale.png", cast.Seen[0].Image, ignoreCase: true);
        Field(0, "Ağız kareleri").Add();
        await Until(() => inspector.IsSettled && Field(0, "Ağız kareleri").Summary == "1", "a picture of the mouth");

        Field(1, "Konuşurken").Toggle();
        var scale = inspector.Components[1].Fields.First(field => field.Name == "Büyüklük");
        scale.Text = "1.1";
        await Until(() => cast.IsSettled && cast.Current!.Speaking.Scale == 1.1, "larger while speaking");
        cast.Mode = CastMode.Speaking;
        Assert.Equal(1.1, cast.Manner.Scale);
        Field(1, "Ad").Text = "Lale Hanım";
        await Until(() => cast.IsSettled && cast.Current!.Name == "Lale Hanım", "another name");
        Assert.Equal("mutlu", cast.Expression);

        foreach (var (offer, state) in new[] { ("“mutlu” ifadesinde gizle", LayerState.Hidden), ("Her zamanki gibi olsun", LayerState.Same) })
        {
            cast.List = CastList.Layers;
            cast.Offers().Single(one => one.Name == offer).Run!();
            await Until(() => cast.IsSettled && cast.Layers[1].State == state, offer);
        }
        cast.Do("move-up");
        await Until(() => cast.IsSettled && Seen(cast) == "Gövde:Same|yüz:Own" && cast.Layer == 1, "the body is in front and still selected");

        // Whoever goes on with the scene sees that again.
        shell.Services!.Selection.SelectObject(null);
        await Until(() => inspector.Components is [{ Title: "Sahne" }], "the scene");
    });

    [Fact]
    public void Fast_keys_and_slow_files_reach_what_was_meant() => With(async (shell, cast) =>
    {
        await cast.ImportAsync([Image("Ada.png", 1), Image("Lale.png", 2)], CastList.Characters);
        await cast.ImportAsync([Image("a.png", 3), Image("b.png", 4), Image("c.png", 5)], CastList.Layers);
        Assert.Equal("Ada", cast.Current!.Name);
        cast.ChooseLayer(0);
        cast.Do("move-up");
        cast.Do("move-up");
        await Until(() => cast.IsSettled && cast.Layer == 2 && Seen(cast) == "c:Same|Gövde:Same|b:Same|a:Same", "it went up twice");
        cast.Do("remove");
        cast.Do("remove");
        await Until(() => cast.IsSettled && cast.Layers.Count == 3, "only one is gone");
        await cast.ImportAsync([], CastList.Layers);
        Assert.Equal((3, (int?)null), (cast.Layers.Count, cast.Layer));

        // Somebody goes on to another character while the files are on their way.
        var (ada, lale) = (cast.Current.Id, cast.Characters.Single(one => one.Name == "Lale").Id);
        var coming = cast.ImportAsync([Image("mutlu.png", 6)], CastList.Expressions);
        cast.ChooseCharacter(lale);
        Assert.True(cast.IsBusy);
        await coming;
        await Until(() => cast.IsSettled, "all of it");
        Assert.Equal(("Lale", "", false), (cast.Current.Name, Names(cast), cast.IsBusy));
        cast.ChooseCharacter(ada);
        Assert.Equal("mutlu", Names(cast));
        cast.ChooseLayer(-1);
        Assert.Null(cast.Layer);

        // The scene that was selected all the time is what somebody wants to see again.
        cast.Tell();
        Assert.NotNull(shell.Services!.Selection.Subject);
        shell.Services.Selection.SelectScene(GameFolder.Scene);
        Assert.Null(shell.Services.Selection.Subject);
    });

    [Fact]
    public void Pictures_follow_each_other_as_in_the_game()
    {
        Assert.Equal("asset:a/yuru0010.png", Book.FileOf("asset:a/yuru0009.png", 1));
        Assert.Equal("asset:a1/yuru.png", Book.FileOf("asset:a1/yuru.png", 1));
        Assert.Equal("asset:a/1b-3.png", Book.FileOf("asset:a/1b-2.png", 1));
        var book = new Book(1, 1, 3, 10, "again", 0);
        IEnumerable<int> First(Book one) => Enumerable.Range(0, 6).Select(step => one.At(step / 10.0));
        Assert.Equal([0, 1, 2, 0, 1, 2], First(book));
        Assert.Equal([0, 1, 2, 2, 2, 2], First(book with { Repeat = "once" }));
        Assert.Equal([0, 1, 2, 1, 0, 1], First(book with { Repeat = "back_and_forth" }));
        Assert.Equal([1, 2, 3, 0, 1, 2], First(new Book(2, 2, 0, 10, "again", 1)));
        // Whatever stands in a file, it only looks odd.
        var odd = new CharacterSheet("a", (JsonObject)JsonNode.Parse("""{"layers": [3, {"name": 4, "image": "x", "flipbook": {"columns": -5, "count": 1e99, "fps": "a"}}, null], "expressions": {"b": 1}, "speaking": []}""")!);
        Assert.Equal(3, odd.Layers("b").Count);
        Assert.Equal(("x", (int?)null), Assert.Single(odd.Looks("c")).At(5, speaks: true));
        Assert.Equal(Manner.Plain, odd.Speaking);
    }
}
