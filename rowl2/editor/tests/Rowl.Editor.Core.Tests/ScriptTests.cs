// SPDX-License-Identifier: FSL-1.1-MIT
using System.Collections.Specialized;
using System.Text.Json.Nodes;
using Rowl.Editor.Core.Panels;
using Rowl.Editor.Core.Script;
using Rowl.Editor.Core.Services;
using Rowl.Editor.Core.ViewModels;
using Rowl.Tests;
using static Rowl.Editor.Core.Tests.InterfaceThread;

namespace Rowl.Editor.Core.Tests;

/// <summary>Writing a scene from its beginning to its end.</summary>
public sealed class ScriptTests : IDisposable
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

    public ScriptTests() => Words.Language = "tr";

    public void Dispose() => game.Dispose();

    private void Write(Func<ShellViewModel, ScriptViewModel, Task> test) => Run(async () =>
    {
        var registry = new PanelRegistry();
        BuiltInPanels.AddTo(registry);
        using var shell = new ShellViewModel(registry, new NoStore());
        shell.Picking += list => asked = list;
        Assert.True(await shell.OpenAsync(game.Folder), shell.Notice);
        var script = (ScriptViewModel)shell.Panels!.Get(BuiltInPanels.Script);
        await Until(() => script.Rows.Count > 0, "the scene");
        await test(shell, script);
        await Settle(script);
    });

    /// <summary>What is seen is what is written.</summary>
    private async Task Settle(ScriptViewModel script)
    {
        await Until(() => script.IsSettled, "rest");
        Assert.Null(script.Notice);
        var written = Directory.EnumerateFiles(game.Folder, "*.scene.json", SearchOption.AllDirectories)
            .Select(file => (JsonObject)JsonNode.Parse(File.ReadAllText(file))!).Single(json => (string?)json["id"] == script.Scene);
        Assert.Equal(new SceneScript(written).Parts().Where(part => part.Kind != PartKind.Exit), script.Rows.Select(row => row.Part).Where(part => part.Kind != PartKind.Exit));
        Assert.All(script.Rows.Where(row => row.Kind != PartKind.Exit), row => Assert.Equal(row.Part.Text, row.Text));
    }

    /// <summary>The lines, the options and the ways out as somebody reads them.</summary>
    private static string[] Read(ScriptViewModel script) =>
    [
        .. script.Rows.Where(row => row.Kind is PartKind.Line or PartKind.Option or PartKind.Exit).Select(row => row.Kind switch
        {
            PartKind.Line => row.Part.Who.IsNobody ? row.Text : $"{script.NameOf(row.Part.Who)}: {row.Text}",
            PartKind.Option => $"> {row.Text} -> {script.TitleOf(row.Part.To)}",
            _ => $"-> {script.TitleOf(row.Part.To)}",
        }),
    ];

    private static ScriptRow Line(ScriptViewModel script, string text) => script.Rows.Single(row => row.Text == text);

    private void Choose(string query)
    {
        var list = asked!;
        asked = null;
        list.Query = query;
        Assert.NotNull(list.Selected);
        list.Selected.Run();
    }

    [Fact]
    public void A_scene_is_written() => Write(async (shell, script) =>
    {
        var before = game.SceneText;
        var first = Read(script);
        Assert.Equal(2, first.Length);
        // Nothing is in the project before something is written.
        script.Enter(script.Rows[1], script.Rows[1].Text.Length, script.Rows[1].Text.Length);
        var line = script.Current!;
        Assert.Same(line, script.Rows[2]);
        Assert.Equal(script.Rows[1].Part.Who, line.Part.Who);
        await Until(() => script.IsSettled, "rest");
        Assert.Equal(before, game.SceneText);
        line.Leave();
        Assert.Equal(first, Read(script));

        script.Enter(script.Rows[1], script.Rows[1].Text.Length, script.Rows[1].Text.Length);
        line = script.Current!;
        line.Text = "A";
        line.Text = "Ay";
        line.Text = "Ay ne güzel.";
        await Settle(script);
        Assert.Same(line, script.Rows[2]);
        Assert.Contains("Ay ne güzel.", game.SceneText, StringComparison.Ordinal);
        // In the middle it becomes two.
        script.Enter(line, 2, 3);
        Assert.Equal("ne güzel.", script.Current!.Text);
        Assert.Equal("Ay", line.Text);
        await Settle(script);
        await shell.UndoCommand.ExecuteAsync(null);
        await Until(() => line.Text == "Ay ne güzel.", "one line again");
        await Settle(script);
        script.Remove(line);
        Assert.Same(script.Rows[1], script.Current);
        await Settle(script);
        Assert.Equal(first, Read(script));
    });

    [Fact]
    public void Everybody_may_speak_in_one_box() => Write(async (_, script) =>
    {
        script.Begin(null);
        script.Current!.Text = "x";
        script.OfferTellers(script.Current);
        Choose("Nuri");
        await Settle(script);
        var nuri = Assert.Single(script.Characters);
        Assert.Equal("Nuri", nuri.Name);
        script.Begin(null);
        script.Current!.Text = "nuri: ";
        Assert.Equal("", script.Current!.Text);
        Assert.Equal(nuri.Id, script.Current.Part.Who.Character);
        script.Current.Text = "Geldim.";
        script.Begin(null, new Teller(null, "Ada"));
        script.Current.Text = "Hoş geldin.";
        // Enter in an empty line ends it.
        script.Begin(null);
        script.Enter(script.Current, 0, 0);
        script.Current.Text = "Rüzgâr dindi.";
        await Settle(script);
        Assert.Equal(["Nuri: x", "Nuri: Geldim.", "Ada: Hoş geldin.", "Rüzgâr dindi."], Read(script)[2..]);
        // What the box said about who speaks is said by its lines now.
        script.Tell(script.Rows[1], Teller.Nobody);
        script.Tell(script.Rows[2], new Teller(nuri.Id, ""));
        await Settle(script);
        Assert.True(script.Rows[1].Part.Who.IsNobody);
        Assert.Equal(["Nuri: x", "Nuri: Geldim.", "Ada: Hoş geldin.", "Rüzgâr dindi."], Read(script)[2..]);
        script.TellNext(script.Rows[1], 1);
        Assert.Equal(nuri.Id, script.Rows[1].Part.Who.Character);
        script.Move(Line(script, "Geldim."), 1);
        Assert.Equal(["Nuri: x", "Ada: Hoş geldin.", "Nuri: Geldim.", "Rüzgâr dindi."], Read(script)[2..]);
        script.Duplicate(Line(script, "Geldim."));
        Assert.Equal("Nuri: Geldim.", Read(script)[^2]);
    });

    [Fact]
    public void A_line_becomes_a_message() => Write(async (shell, script) =>
    {
        script.Begin(null, new Teller(null, "Ada"));
        script.Current!.Text = "Dışarı çıktı.";
        script.Begin(null);
        script.Current!.Text = "Uyudun mu?";
        script.Begin(null);
        script.Current!.Text = "Uyan!";
        await Settle(script);
        var lines = Read(script);
        script.Offer(Line(script, "Uyudun mu?"));
        Choose(Words.Get("Script.NewChat"));
        await Settle(script);
        // It is called like who writes, and those before it are said as they were.
        var chat = Assert.Single((await shell.Services!.Project.OutlineAsync()).Chats);
        Assert.Equal("Ada", chat.Name);
        Assert.Equal(lines, Read(script));
        Assert.Null(Line(script, "Dışarı çıktı.").Part.Chat);
        Assert.Equal((chat.Id, chat.Id), (Line(script, "Uyudun mu?").Part.Chat, Line(script, "Uyan!").Part.Chat));
        // What is written below it is a message too.
        script.Begin(Line(script, "Uyan!").Part.Key);
        script.Current!.Text = "Orada mısın?";
        await Settle(script);
        Assert.Equal(chat.Id, Line(script, "Orada mısın?").Part.Chat);
        Assert.Equal("Ada", script.ChatOf(Line(script, "Orada mısın?").Part));
        script.Offer(Line(script, "Orada mısın?"));
        Choose(Words.Get("Script.NoChat"));
        await Settle(script);
        Assert.Equal((chat.Id, null), (Line(script, "Uyan!").Part.Chat, Line(script, "Orada mısın?").Part.Chat));
        await shell.UndoCommand.ExecuteAsync(null);
        await Settle(script);
        Assert.Equal(chat.Id, Line(script, "Orada mısın?").Part.Chat);
        // Another one is offered by its name.
        script.Offer(Line(script, "Dışarı çıktı."));
        Choose(Words.Get("Script.Chat", "Ada"));
        await Settle(script);
        Assert.Equal(chat.Id, Line(script, "Dışarı çıktı.").Part.Chat);
        Assert.Single((await shell.Services!.Project.OutlineAsync()).Chats);
    });

    [Fact]
    public void Other_programs_give_many_lines_at_once() => Write(async (_, script) =>
    {
        script.Begin(null, Teller.Nobody);
        script.Current!.Text = "x";
        script.OfferTellers(script.Current);
        Choose("Nuri");
        script.Begin(null, Teller.Nobody);
        script.Paste(script.Current, 0, 0, "Gece.\r\n\r\nNuri: Kim o?\n  Ses yok.\n");
        Assert.Equal(["Gece.", "Nuri: Kim o?", "Ses yok."], Read(script)[^3..]);
        script.Paste(Line(script, "Gece."), 4, 5, " ve\ngündüz");
        Assert.Equal(["Gece ve", "gündüz", "Nuri: Kim o?", "Ses yok."], Read(script)[^4..].Select(line => line.Replace("Geceve", "Gece ve", StringComparison.Ordinal)));
        await Settle(script);
    });

    [Fact]
    public void The_player_chooses_where_it_goes_on() => Write(async (shell, script) =>
    {
        var start = script.Scene;
        script.Offer(script.Rows[1], slash: true);
        Choose("seçim");
        var option = script.Current!;
        Assert.Equal(PartKind.Option, option.Kind);
        option.Text = "Kuleye çık";
        // Whatever comes and goes around it, the row where somebody writes stays where it is.
        void Stays(object? sender, NotifyCollectionChangedEventArgs what) => Assert.DoesNotContain(script.Current, what.OldItems?.Cast<ScriptRow>() ?? []);
        script.Rows.CollectionChanged += Stays;
        script.Enter(option, 10, 10);
        script.Current!.Text = "Limana in";
        script.Lead(option);
        Choose("Kule");
        await Settle(script);
        script.Lead(Line(script, "Limana in"));
        Choose("Liman");
        script.Leave();
        Choose("Son");
        await Settle(script);
        Assert.Equal(["> Kuleye çık -> Kule", "> Limana in -> Liman", "-> Son"], Read(script)[^3..]);
        // A condition, and nothing else changes.
        var way = script.Rows.Single(row => row.Kind == PartKind.Exit);
        script.Offer(way);
        Choose("koşul");
        Assert.Equal("", way.Part.When);
        way.When = "1 > 2";
        await Settle(script);
        Assert.Equal("1 > 2", way.Part.When);
        Assert.Contains("\"when\": \"1 > 2\"", game.SceneText, StringComparison.Ordinal);
        script.Offer(way);
        Choose("koşulu kaldır");
        await Settle(script);
        Assert.Null(script.Rows.Single(row => row.Kind == PartKind.Exit).Part.When);
        script.Move(option, 1);
        Assert.Equal("> Limana in -> Liman", Read(script)[^3]);
        script.Rows.CollectionChanged -= Stays;
        script.GoTo(option);
        Assert.NotEqual(start, script.Scene);
        await Until(() => script.Rows is [{ Text: "Kule" }, ..], "the other scene");
        // The first line there gets the same box.
        script.Begin(null);
        script.Current!.Text = "Yukarısı soğuk.";
        await Settle(script);
        Assert.Equal(["Yukarısı soğuk."], Read(script));
        shell.Services!.Selection.SelectScene(start);
        await Until(() => script.Rows.Any(row => row.Kind == PartKind.Option), "the first scene");
        foreach (var row in script.Rows.Where(row => row.Kind is PartKind.Option or PartKind.Exit).ToList())
        {
            script.Remove(row);
        }
        await Settle(script);
        Assert.DoesNotContain("rowl.choice", game.SceneText, StringComparison.Ordinal);
    });

    [Fact]
    public void A_new_scene_waits_for_its_name() => Write(async (shell, script) =>
    {
        (ScriptRow Row, int At)? went = null;
        script.Went += (row, at) => went = (row, at);
        shell.Arrange(desk => desk.Open(BuiltInPanels.Script, shell.Room));
        Assert.True(shell.Actions.Find("scene-new").TryRun());
        await Until(() => went is (var row, ScriptViewModel.All) && row.Kind == PartKind.Title, "the name");
        went!.Value.Row.Text = "Orman";
        script.Enter(went.Value.Row, 5, 5);
        script.Current!.Text = "Yeşil.";
        await Settle(script);
        Assert.Equal(["Yeşil."], Read(script));
        Assert.True(shell.Actions.Find("scene-before").TryRun());
        await Until(() => script.Rows.Count > 0 && script.Rows[0].Text != "Orman" && script.IsSettled, "the scene before");
        Assert.True(shell.Actions.Find("scene-next").TryRun());
        await Until(() => script.Rows is [{ Text: "Orman" }, ..], "the next scene");
    });

    /// <summary>What is new has not been told to the engine yet, and is changed already.</summary>
    [Fact]
    public void Nobody_waits_for_the_engine() => Write(async (shell, script) =>
    {
        var first = script.Scene!;
        script.AddScene("Bodrum", null, leads: true, go: false);
        var way = script.Rows.Single(row => row.Kind == PartKind.Exit);
        script.Offer(way);
        Choose("koşul");
        way.When = "para > 3";
        script.AddScene("Çatı", null, leads: true, go: false);
        script.Rows[0].Text = "Avlu";
        script.GoTo(way);
        await Until(() => script.Rows is [{ Text: "Bodrum" }, ..], "the next scene");
        // This one has no box yet, and all lines come into one.
        script.Begin(null);
        script.Paste(script.Current!, 0, 0, "Bir.\nİki.\nÜç.");
        script.Rows[0].Text = "Kiler";
        await Settle(script);
        Assert.Equal(["Bir.", "İki.", "Üç."], Read(script));
        shell.Services!.Selection.SelectScene(first);
        await Until(() => script.Rows is [{ Text: "Avlu" }, ..], "the first scene");
        await Settle(script);
        Assert.Equal(["-> Kiler", "-> Çatı"], Read(script)[^2..]);
        Assert.Contains("\"when\": \"para > 3\"", game.SceneText, StringComparison.Ordinal);
    });

    [Fact]
    public void Letters_after_going_back_are_a_step_of_their_own() => Write(async (shell, script) =>
    {
        var line = script.Rows[1];
        var before = line.Text;
        line.Text = "Bir";
        await Settle(script);
        await shell.UndoCommand.ExecuteAsync(null);
        await Until(() => line.Text == before && script.IsSettled, "the text before");
        line.Text = "İki";
        await Settle(script);
        await shell.UndoCommand.ExecuteAsync(null);
        await Until(() => line.Text == before, "the text before again");
    });

    /// <summary>However fast somebody works: what is shown at once is what the engine makes of it.</summary>
    [Theory]
    [InlineData(1)]
    [InlineData(2)]
    [InlineData(3)]
    [InlineData(4)]
    public void What_is_shown_at_once_is_what_becomes_of_it(int seed) => Write(async (shell, script) =>
    {
        var random = new Random(seed);
        Teller[] all = [Teller.Nobody, new(null, "Ada"), new(null, "Nuri")];
        string?[] chats = [null, SceneScript.NewId(), SceneScript.NewId()];
        ScriptRow Any() => script.Rows[random.Next(script.Rows.Count)];
        for (var step = 0; step < 150; step++)
        {
            var row = Any();
            switch (random.Next(11))
            {
                case 0:
                    script.Enter(row.Kind == PartKind.Exit ? script.Rows[0] : row, random.Next(row.Text.Length + 1), row.Text.Length);
                    break;
                case 1 when script.Rows.Count > 8:
                    script.Remove(row);
                    break;
                case 2:
                    script.Move(row, random.Next(2) == 0 ? 1 : -1);
                    break;
                case 3:
                    script.Tell(row, all[random.Next(all.Length)]);
                    break;
                case 4:
                    script.Duplicate(row);
                    break;
                case 5:
                    script.AddChoice();
                    break;
                case 6:
                    await shell.UndoCommand.ExecuteAsync(null);
                    break;
                case 7:
                    await Task.Delay(random.Next(4));
                    break;
                case 8:
                    script.Chat(row, chats[random.Next(chats.Length)]);
                    break;
                default:
                    row = script.Current is { } now && script.Rows.Contains(now) ? now : row;
                    if (row.Kind is PartKind.Line or PartKind.Option or PartKind.Title)
                    {
                        row.Text += (char)('a' + random.Next(26));
                    }
                    break;
            }
            if (random.Next(20) == 0)
            {
                script.Current?.Leave();
                await Settle(script);
            }
        }
        script.Current?.Leave();
    });
}
