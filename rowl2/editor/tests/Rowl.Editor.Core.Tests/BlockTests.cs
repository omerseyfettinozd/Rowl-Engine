// SPDX-License-Identifier: FSL-1.1-MIT
using System.Text.Json.Nodes;
using Rowl.Editor.Core.Blocks;
using Rowl.Editor.Core.Commands;
using Rowl.Editor.Core.Panels;
using Rowl.Editor.Core.Services;
using Rowl.Editor.Core.ViewModels;
using Rowl.Tests;
using static Rowl.Editor.Core.Tests.InterfaceThread;

namespace Rowl.Editor.Core.Tests;

/// <summary>Scripts and conditions as blocks: what they say, and what comes of changing them.</summary>
public sealed class BlockTests : IDisposable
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

    public BlockTests() => Words.Language = "tr";

    public void Dispose() => game.Dispose();

    private static readonly BlockFacts Facts = new(
        [new("altin", "int", "Kesedeki para"), new("acik", "bool", ""), new("ad", "string", ""), new("canta", "list<string>", ""), new("sevgi", "map<string,int>", "")],
        new Dictionary<string, IReadOnlyList<string>> { ["channels"] = ["sound", "music"] }, ["audio/kapı.ogg"], ["Lamba"],
        [new("sprite.opacity", "Resim: Opaklık", "float"), new("transform.position", "Yerleşim: Konum", "vec2")]);

    private void With(Func<ShellViewModel, CodeViewModel, Task> test) => Run(async () =>
    {
        var registry = new PanelRegistry();
        BuiltInPanels.AddTo(registry);
        using var shell = new ShellViewModel(registry, new NoStore()) { Settings = new SettingsService(new NoStore()) };
        shell.Picking += list => asked = list;
        Assert.True(await shell.OpenAsync(game.Folder), shell.Notice);
        shell.Services!.Selection.SelectScene(GameFolder.Scene);
        foreach (var (name, type) in new[] { ("gold", "int"), ("met", "bool"), ("bag", "list<string>") })
        {
            await shell.Services.Commands.DispatchAsync(new EngineCommand(new JsonObject { ["do"] = "add_variable", ["name"] = name, ["type"] = type }));
        }
        var panel = (CodeViewModel)shell.Panels!.Get(BuiltInPanels.Code);
        await Until(() => panel.IsSettled, "the first look");
        await test(shell, panel);
    });

    /// <summary>A script with this text, seen as blocks.</summary>
    private static async Task<BlocksViewModel> Script(CodeViewModel panel, string text)
    {
        await panel.AddAsync();
        await Until(() => panel is { IsSettled: true, Selected: not null }, "a script");
        panel.Code.Text = text;
        await Until(() => panel.IsSettled && panel.Code.Text == text, "its text");
        return panel.Blocks;
    }

    private static async Task<BlockSheet> Read(ShellViewModel shell, string text) =>
        BlockSheet.OfScript((await shell.Services!.Project.BlocksAsync(text)).Blocks!);

    private static string Seen(BlockSheet sheet) => string.Join('\n', sheet.Rows().Select(row => new string(' ', row.Depth) + row.Text));

    private static string Seen(BlocksViewModel blocks) => string.Join('\n', blocks.Lines.Select(line => new string(' ', line.Row.Depth) + line.Row.Text));

    private async Task Pick(string name)
    {
        await Until(() => asked is not null, "a list");
        var item = asked!.Items.FirstOrDefault(one => one.Name == name);
        Assert.True(item is not null, $"{name} is not among {string.Join(", ", asked.Items.Select(one => one.Name))}");
        asked = null;
        item.Run();
    }

    // --- What they say ---

    [Fact]
    public void Blocks_are_sentences_in_the_language_of_the_author() => With(async (shell, _) =>
    {
        const string Text = """
            -- neden
            function on_line(line)
                if line == 3 and (rowl.var_get("met") or not rowl.var_get("gold")) then
                    rowl.var_change("gold", "add", 5)
                    rowl.play("audio/a/kapı.ogg", {channel = "music", gain = 0.5})
                elseif has(rowl.var_get("bag"), "key") then
                else
                    rowl.set("Lamba", "sprite.opacity", 0, 1.5, "ease_in")
                end
                for i = 1, 3 do
                    local x = -i * math.random(1, 6)
                    x = #rowl.var_get("bag")
                    mine(x, {1, 2})
                end
                for _, one in rowl.var_get("bag") do
                    return
                end
            end
            x += 1
            """;
        var sheet = await Read(shell, Text);
        Assert.Equal("""
            neden
            Her satırda, satır no: line
             Eğer line = 3 ve met veya gold değilse
              gold artır: 5
              Ses çal: kapı.ogg kanal: Müzik ses düzeyi: 0.5
             Değilse ve bag içinde key varsa
              Buraya bir şey ekle…
             Değilse
              Lamba nesnesinde Resim: Opaklık şu olsun: 0 1.5 saniyede geçiş: Yavaş başla
             3 kez yap, sayaç: i
              x adıyla eksi i × 1 ile 6 arasında rastgele sayı değerini tut
              x artık bag içindekilerin sayısı olsun
              mine ( x , [ 1 , 2 ] )
             bag içindeki her one için, sırası: _
              Burada bitir
            x += 1
            Ekle…
            """, Seen(sheet));
        // Nothing was changed, so nothing is.
        Assert.Equal(Text, (await shell.Services!.Project.TextOfBlocksAsync(sheet.Json!, Text)).Text.TrimEnd());
        Words.Language = "en";
        Assert.Contains("With every line, line no.: line\n If line = 3 and met or not gold\n  gold add 5\n", Seen(sheet), StringComparison.Ordinal);
    });

    // --- What can be chosen ---

    private static BlockSheet Condition(string? json = null) => BlockSheet.OfCondition(json is null ? null : JsonNode.Parse(json));

    private static void Choose(BlockSheet sheet, string at, string name, string query = "")
    {
        var all = sheet.Choices(at, Facts, query);
        Assert.True(all.Any(one => one.Name == name), $"{name} is not among {string.Join(", ", all.Select(one => one.Name))}");
        all.First(one => one.Name == name).Run();
    }

    private static string Says(BlockSheet sheet) => BlockText.Say(sheet.Condition());

    [Theory]
    [InlineData("altin", "altin ≥ 1")]
    [InlineData("acik", "acik")]
    [InlineData("ad", "ad =")]
    [InlineData("canta", "canta içinde varsa")]
    [InlineData("sevgi", "sevgi içindekilerin sayısı ≥ 1")]
    public void A_variable_brings_the_question_that_fits_it(string name, string says)
    {
        var sheet = Condition();
        Assert.Equal("koşul seç…", Says(sheet));
        Choose(sheet, "/value", name);
        Assert.Equal(says, Says(sheet));
        Assert.False(sheet.HasHoles);
    }

    [Fact]
    public void The_number_of_a_line_is_compared_and_words_come_last_for_a_number() => With(async (shell, _) =>
    {
        var sheet = await Read(shell, "function on_line(line)\n    if met then\n        rowl.var_set(\"gold\", 1)\n    end\nend\n");
        Choose(sheet, "/blocks/0/do/0/cases/0/when", "line");
        Assert.Contains("line = 1", Seen(sheet), StringComparison.Ordinal);
        Assert.Equal(["Rastgele sayı", "“rast”"], sheet.Choices("/blocks/0/do/0/cases/0/do/0/of/1", Facts, "rast").Where(one => one.Name.Contains("rast", StringComparison.OrdinalIgnoreCase)).Select(one => one.Name));
    });

    [Fact]
    public void Conditions_are_put_together_and_taken_apart()
    {
        var sheet = Condition();
        Choose(sheet, "/value", "altin");
        Assert.True(sheet.Write("/value/right", "10"));
        Assert.False(sheet.Write("/value/right", "on"));
        Choose(sheet, "/value/op", "<");
        Choose(sheet, "/value", "… ve bir koşul daha");
        Assert.True(sheet.HasHoles);
        Choose(sheet, "/value/of/1", "acik");
        Choose(sheet, "/value/of/1", "Tersini sor");
        Assert.Equal("altin < 10 ve acik değilse", Says(sheet));
        Choose(sheet, "/value/kind", "veya");
        Choose(sheet, "/value/of/-", "ad");
        Assert.True(sheet.Write("/value/of/2/right", "Ada \"x\""));
        Assert.Equal("altin < 10 veya acik değilse veya ad = Ada \"x\"", Says(sheet));
        Choose(sheet, "/value/of/1", "Tersini sorma");
        Choose(sheet, "/value/of/0", "Bunu kaldır");
        Choose(sheet, "/value/of/1", "Bunu kaldır");
        // One alone is no list of conditions any more.
        Assert.Equal("""{"kind":"variable","name":"acik"}""", sheet.Json!.ToJsonString());
        Choose(sheet, "/value", "Karşılaştırma");
        Choose(sheet, "/value/left", "altin");
        Assert.Equal("altin = 0", Says(sheet));
        Choose(sheet, "/value/left", "ad");
        Assert.Equal("ad =", Says(sheet));
        Choose(sheet, "/value/right", "7", "7");
        Choose(sheet, "/value/left", "Hesap");
        Assert.Equal("ad + 1 = 7", Says(sheet));
        Choose(sheet, "/value/left", "Yalnız şu kalsın: ad");
        Assert.Equal("ad = 7", Says(sheet));
        Choose(sheet, "/value", "Bunu kaldır");
        Assert.Null(sheet.Json);
    }

    [Fact]
    public void What_happens_to_a_variable_fits_its_type()
    {
        var sheet = BlockSheet.OfScript([]);
        JsonNode? made = null;
        void Add(string name) => sheet.ToAdd("/blocks", block => made = sheet.Insert("/blocks", 9, block)).Single(one => one.Name == name).Run();
        string Row() => sheet.Rows()[0].Text;
        Add("Değişken değiştir");
        Assert.Equal("değişken seç… artır: 1", Row());
        Choose(sheet, "/blocks/0/of/0", "altin");
        Assert.True(sheet.Write("/blocks/0/of/2", "-2,5"));
        Assert.Equal("altin artır: -2.5", Row());
        Choose(sheet, "/blocks/0/how", "azalt:");
        Choose(sheet, "/blocks/0/how", "şu olsun:");
        Assert.Equal("altin şu olsun: -2.5", Row());
        Assert.Equal("rowl.var_set", (string?)made!["name"]);
        Choose(sheet, "/blocks/0/of/0", "acik");
        Assert.Equal("acik şu olsun: doğru", Row());
        Choose(sheet, "/blocks/0/how", "tersine dönsün");
        Assert.Equal("acik tersine dönsün", Row());
        Choose(sheet, "/blocks/0/of/0", "canta");
        Assert.Equal("canta içine koy:", Row());
        Choose(sheet, "/blocks/0/of/0", "sevgi");
        Assert.Equal("sevgi içine koy:", Row().Replace("yaz:", "koy:", StringComparison.Ordinal)[..16]);
        Choose(sheet, "/blocks/0/how", "içine yaz:");
        Assert.True(sheet.Write("/blocks/0/of/3", "ada"));
        Assert.Contains("adı: ada", Row(), StringComparison.Ordinal);
        Choose(sheet, "/blocks/0/how", "içinden çıkar:");
        Assert.Equal("sevgi içinden çıkar: ada", Row());
        Choose(sheet, "/blocks/0/how", "içine yaz:");
        Assert.Contains("adı: ada", Row(), StringComparison.Ordinal);
        Assert.Same(made, sheet.Rows()[0].Node);

        Add("Nesneyi değiştir");
        Choose(sheet, "/blocks/1/of/0", "Lamba");
        Choose(sheet, "/blocks/1/of/1", "Yerleşim: Konum");
        Choose(sheet, "/blocks/1/of/-", "Sayı");
        Choose(sheet, "/blocks/1/of/-", "Yavaş bitir");
        Assert.Equal("Lamba nesnesinde Yerleşim: Konum şu olsun: [ 0 , 0 ] 0 saniyede geçiş: Yavaş bitir", sheet.Rows()[1].Text);
        Assert.DoesNotContain(sheet.Rows()[1].Parts, part => part is BlockMore);
        Choose(sheet, "/blocks/1/of/4", "Bunu kaldır");

        Add("Ses çal");
        Choose(sheet, "/blocks/2/of/0", "audio/kapı.ogg");
        Choose(sheet, "/blocks/2/of/-", "Adlı değerler");
        Choose(sheet, "/blocks/2/of/1/fields/-", "tekrar:");
        Choose(sheet, "/blocks/2/of/1/fields/-", "kanal:");
        Choose(sheet, "/blocks/2/of/1/fields/1/value", "Efekt");
        Choose(sheet, "/blocks/2/of/1/fields/0/value", "Bunu kaldır");
        Assert.Equal("Ses çal: kapı.ogg kanal: Efekt", sheet.Rows()[2].Text);
    }

    [Fact]
    public void Names_of_the_script_are_offered_where_they_are_known() => With(async (shell, _) =>
    {
        var sheet = await Read(shell, "local top = 1\nfunction mine(a)\n    local b = 1\n    for i = 1, 2 do\n        f(1)\n    end\n    local c = 2\nend\n");
        Assert.Equal(["top", "a", "b", "i"], sheet.NamesAt("/blocks/1/do/1/do/0/of/0"));
        Assert.Equal(["top", "a", "b"], sheet.NamesAt("/blocks/1/do/1/count"));
        Assert.Contains(sheet.ToAdd("/blocks/1/do/1/do", _ => { }), one => one.Name == "mine işlevini çağır");
        Assert.DoesNotContain(sheet.ToAdd("/blocks/1/do", _ => { }), one => one.Name == "Sahneye girince");
        Assert.False(sheet.Write("/blocks/1/name", "end"));
        Assert.True(sheet.Write("/blocks/1/name", "mine"));
        sheet.Insert("/blocks", 9, JsonNode.Parse("""{"kind": "on", "name": "other", "params": [], "do": [{"kind": "local", "name": "t", "value": {"kind": "table", "fields": [{"name": "channel", "value": {"kind": "text", "value": ""}}]}}]}""")!);
        Assert.False(sheet.Write("/blocks/2/name", "mine"), "one of them would never run");
        // Only a sound has channels.
        Assert.Contains(sheet.Choices("/blocks/2/do/0/value/fields/0/value", Facts), one => one.Name == "Sayı");
        Assert.False(sheet.Write("/blocks/1/params", "a, a"));
        Assert.True(sheet.Write("/blocks/1/params", "a, b2"));
        Assert.False(sheet.Write("/blocks/1/do/0/name", "2b"));
    });

    // --- Moving ---

    [Fact]
    public void A_block_goes_into_others_and_out_again() => With(async (shell, _) =>
    {
        var sheet = await Read(shell, "function a()\n    f()\n    if x then\n    elseif y then\n        g()\n    else\n    end\nend\nfunction b() end\n");
        BlockRow Row(string text) => sheet.Rows().First(row => row.Text.StartsWith(text, StringComparison.Ordinal));
        string Way(string text) => Row(text).At;
        var seen = new List<string>();
        while (sheet.Step(Row("f ("), isUp: false))
        {
            seen.Add(Way("f ("));
        }
        Assert.Equal(["/blocks/0/do/0/cases/0/do/0", "/blocks/0/do/0/cases/1/do/0", "/blocks/0/do/0/cases/1/do/1", "/blocks/0/do/0/otherwise/0", "/blocks/0/do/1", "/blocks/1", "/blocks/1/do/0", "/blocks/2"], seen);
        while (sheet.Step(Row("f ("), isUp: true))
        {
            seen.Add(Way("f ("));
        }
        Assert.Equal("/blocks/0", seen[^1]);
        Assert.Equal(17, seen.Count);
        // Functions stay beside each other, and nothing goes into itself.
        Assert.True(sheet.Step(Row("b işlevi"), isUp: true));
        Assert.Equal("/blocks/1", Way("b işlevi"));
        Assert.False(BlockSheet.CanMove(Row("b işlevi"), "/blocks/2/do"));
        Assert.False(BlockSheet.CanMove(Row("Eğer"), Row("Eğer").Body));
        Assert.True(sheet.Step(Row("Değilse ve y"), isUp: true));
        Assert.Equal("Eğer y", Row("Eğer").Text);
        Assert.NotNull(sheet.AddCase(Row("Eğer"), isOtherwise: false));
        Assert.Null(sheet.AddCase(Row("Eğer"), isOtherwise: true));
        sheet.Remove(sheet.Rows().First(row => row.Kind == "otherwise"));
        Assert.False(sheet.HasOtherwise(Row("Eğer")));
        Assert.Equal(3, sheet.Rows().Count(row => row.Kind is "if" or "case"));
    });

    /// <summary>Whatever somebody does with blocks, a script comes of it that says the same when it is read again.</summary>
    [Fact]
    public void Anything_that_can_be_done_makes_a_script() => With(async (shell, _) =>
    {
        const string Start = "-- a\nfunction on_line(line)\n    if line > 2 then\n        rowl.var_set(\"gold\", 3)\n    else\n        rowl.play(\"a.ogg\")\n    end\nend\nfunction mine(a, b)\n    x = a .. b\nend\n";
        var project = shell.Services!.Project;
        for (var seed = 0; seed < 40; seed++)
        {
            var random = new Random(seed);
            var (sheet, text) = (await Read(shell, Start), Start);
            for (var step = 0; step < 40; step++)
            {
                var rows = sheet.Rows();
                var row = rows[random.Next(rows.Count)];
                var did = $"seed {seed}, step {step}: ";
                switch (random.Next(7))
                {
                    case 0 or 1:
                        var (body, at) = BlockSheet.Spot(row) ?? (row.Body, 0);
                        var blocks = sheet.ToAdd(body, block => sheet.Insert(body, at, block));
                        var block = blocks[random.Next(blocks.Count)];
                        did += $"add {block.Name}";
                        block.Run();
                        break;
                    case 2:
                        did += $"step {row.At}";
                        sheet.Step(row, random.Next(2) == 0);
                        break;
                    case 3 when random.Next(3) == 0:
                        did += $"remove {row.At}";
                        sheet.Remove(row);
                        break;
                    default:
                        var parts = Flat(row.Parts).Where(part => part is BlockPick or BlockMore or BlockGroup or BlockBox { HasList: true }).ToList();
                        if (parts.Count > 0)
                        {
                            var part = parts[random.Next(parts.Count)];
                            var choices = sheet.Choices(part.At, Facts, random.Next(3) == 0 ? "5" : "");
                            if (choices.Count > 0)
                            {
                                var choice = choices[random.Next(choices.Count)];
                                did += $"{part.At}: {choice.Name}";
                                choice.Run();
                            }
                        }
                        break;
                }
                var written = await project.TextOfBlocksAsync(sheet.Json!, text);
                Assert.False(written.Wrong!.Any(one => one.IsBroken), $"{did}\n{written.Text}");
                text = written.Text;
                var again = await Read(shell, text);
                Assert.True(text == (await project.TextOfBlocksAsync(again.Json!, text)).Text, $"{did}\n{text}");
                Assert.Equal(sheet.Rows().Count(one => !one.IsAdd && one.Kind is "on" or "if" or "repeat" or "each" or "case"), again.Rows().Count(one => !one.IsAdd && one.Kind is "on" or "if" or "repeat" or "each" or "case"));
            }
        }
        static IEnumerable<BlockPart> Flat(IEnumerable<BlockPart> parts) => parts.SelectMany(part => part is BlockGroup group ? Flat(group.Parts).Prepend(group) : [part]);
    });

    // --- The panel ---

    [Fact]
    public void A_script_is_made_of_blocks_step_by_step() => With(async (shell, panel) =>
    {
        var blocks = await Script(panel, "");
        Assert.True(panel.ShowsBlocks);
        Assert.Equal("Ekle…", Seen(blocks));
        blocks.Add(blocks.Lines[0], isInside: false);
        await Pick("Sahneye girince");
        Assert.Equal("Sahneye girince\n Buraya bir şey ekle…\nEkle…", Seen(blocks));
        blocks.Add(blocks.Selected!, isInside: true);
        await Pick("Değişken değiştir");
        var line = blocks.Selected!;
        Assert.Equal("değişken seç… artır: 1", line.Row.Text);
        await blocks.PickAsync(line.Row.At + "/of/0", "");
        await Pick("gold");
        // Writing does not make the row anew: somebody is in it.
        var changes = 0;
        line.Changed += () => changes++;
        Assert.True(blocks.Write("/blocks/0/do/0/of/2", "1"));
        Assert.True(blocks.Write("/blocks/0/do/0/of/2", "12"));
        Assert.False(blocks.Write("/blocks/0/do/0/of/2", "12a"));
        Assert.Same(line, blocks.Selected);
        Assert.True(changes >= 2);
        await Until(() => panel.IsSettled, "the text");
        Assert.Equal("function on_enter()\n    rowl.var_change(\"gold\", \"add\", 12)\nend\n", panel.Code.Text);
        Assert.Equal(panel.Code.Text, await shell.Services!.Project.ScriptTextAsync(panel.Selected!.About));
        Assert.Same(line, blocks.Selected);
        Assert.Null(blocks.Notice);
        Assert.False(blocks.IsSimple, "many scenes can use a file");

        Assert.True(shell.Actions.Find("undo").TryRun());
        await Until(() => panel.IsSettled && Seen(blocks).Contains("artır: 1\n", StringComparison.Ordinal), "one step back");
        Assert.Same(line, blocks.Selected);
        Assert.True(shell.Actions.Find("redo").TryRun());
        await Until(() => panel.IsSettled && Seen(blocks).Contains("artır: 12\n", StringComparison.Ordinal), "and again");
    });

    [Fact]
    public void Rows_are_closed_moved_copied_and_taken_away() => With(async (_, panel) =>
    {
        var blocks = await Script(panel, "function on_enter()\n    f()\n    if a then\n        g()\n    end\nend\n");
        await Until(() => blocks.Lines.Count == 5, "the blocks");
        blocks.Toggle(blocks.Lines[2]);
        Assert.Equal(4, blocks.Lines.Count);
        blocks.Selected = blocks.Lines[2];
        Assert.True(blocks.Can("move-up"));
        blocks.Do("move-up");
        Assert.Equal("Eğer a", blocks.Lines[1].Row.Text);
        Assert.False(blocks.Lines[1].IsOpen);
        Assert.Same(blocks.Lines[1], blocks.Selected);
        var copy = await blocks.CopyAsync(blocks.Selected!);
        Assert.Equal("if a then\n    g()\nend\n", copy);
        // The end of what is closed is the same to the engine and to the author.
        await Until(() => panel.IsSettled, "the text");
        Assert.False(blocks.Lines[1].IsOpen);
        Assert.Equal("function on_enter()\n    if a then\n        g()\n    end\n    f()\nend\n", panel.Code.Text);

        blocks.Selected = blocks.Lines[2];
        await blocks.PasteAsync(copy);
        Assert.Equal("Eğer a", blocks.Selected!.Row.Text);
        Assert.Equal("/blocks/0/do/2", blocks.Selected.Row.At);
        await blocks.PasteAsync("if a then");
        Assert.NotNull(blocks.Notice);
        await blocks.PasteAsync("function late()\nend");
        Assert.Equal("/blocks/1", blocks.Selected.Row.At);
        blocks.Do("remove");
        Assert.True(BlocksViewModel.CanDrop(blocks.Lines[1], blocks.Lines[^1], DropPlace.Before));
        blocks.Drop(blocks.Lines[1], blocks.Lines[^1], DropPlace.Before);
        await Until(() => panel.IsSettled, "all of it");
        Assert.Equal("function on_enter()\n    f()\n    if a then\n        g()\n    end\nend\nif a then\n    g()\nend\n", panel.Code.Text);
    });

    [Fact]
    public void Text_and_blocks_are_the_same_script() => With(async (shell, panel) =>
    {
        var blocks = await Script(panel, "function on_enter()\n    rowl.var_get(\"yok\")\n\n    if a then\n        rowl.uc()\n    end\nend\n");
        await Until(() => panel.IsSettled && panel.Code.Mistakes.Count == 2, "the mistakes");
        Assert.Equal([1, 3], blocks.Lines.Index().Where(one => one.Item.Mistake is not null).Select(one => one.Index));
        blocks.Toggle(blocks.Lines[0]);
        var entered = 0;
        blocks.Entered += () => entered++;
        panel.GoTo(5);
        Assert.Equal("rowl.uc ( )", blocks.Selected!.Row.Text);
        Assert.Equal(1, entered);

        panel.ShowBlocks(false);
        Assert.True(shell.Settings!.Now.WritesCode);
        panel.Code.Text = "function on_enter()\n";
        panel.ShowBlocks(true);
        await Until(() => panel.IsSettled, "what is not right");
        Assert.Equal(1, blocks.Broken?.Line);
        Assert.Empty(blocks.Lines);
        Assert.False(blocks.Can("remove"));
        // Where it is broken only the text can help.
        panel.GoTo(1);
        Assert.False(panel.ShowsBlocks);
        panel.Code.Text = "-- a\nrowl.play(\"a.ogg\")\n";
        panel.ShowBlocks(true);
        await Until(() => panel.IsSettled && blocks.Lines.Count == 3, "blocks again");

        // What would break the whole script waits until it is right.
        Assert.True(blocks.Write("/blocks/0/text", "b"));
        blocks.Add(blocks.Lines[1], isInside: false);
        await Pick("Kod");
        Assert.True(blocks.Write("/blocks/2/text", "x = "));
        await Until(() => panel.IsSettled && blocks.Notice is not null, "that it is not kept");
        Assert.DoesNotContain("x =", panel.Code.Text, StringComparison.Ordinal);
        Assert.Equal("x = ", ((BlockBox)blocks.Lines[2].Row.Parts[0]).Text);
        Assert.True(blocks.Write("/blocks/2/text", "x = 2"));
        await Until(() => panel.IsSettled && blocks.Notice is null, "that it is");
        Assert.Equal("-- b\nrowl.play(\"a.ogg\")\nx = 2\n", panel.Code.Text);
    });

    [Fact]
    public void A_scene_does_simple_things_without_a_script() => With(async (shell, panel) =>
    {
        var commands = shell.Services!.Commands;
        await commands.DispatchAsync(new EngineCommand(new JsonObject
        {
            ["do"] = "add_object", ["scene"] = GameFolder.Scene, ["name"] = "Sayaç",
            ["components"] = new JsonArray(new JsonObject { ["type"] = "rowl.script", ["data"] = new JsonObject { ["code"] = "function on_enter()\n    rowl.var_change(\"gold\", \"add\", 5)\nend\n" } }),
        }));
        await Until(() => panel is { IsSettled: true, Selected.Asset: null, Blocks.IsSimple: true }, "the script of the scene");
        await panel.Blocks.MakeSimpleAsync();
        await Until(() => panel is { IsSettled: true, Selected: null }, "no script");
        var item = (await shell.Services.Project.SceneAsync(GameFolder.Scene)).Objects.Single(one => one.Name == "Sayaç");
        Assert.Contains(item.Components, one => one.Type == "rowl.set_variables");
        Assert.DoesNotContain(item.Components, one => one.Type == "rowl.script");
    });

    [Fact]
    public void A_screen_has_names_of_its_own_for_variables() => With(async (shell, _) =>
    {
        var written = new List<string>();
        var condition = new ConditionViewModel(shell.Services!, written.Add, () => { }, isOnScreen: true);
        condition.Read("");
        await Until(() => condition.IsSettled, "that there is none");
        await condition.PickAsync("/value", "");
        await Pick("var_gold");
        await Until(() => condition.IsSettled, "its text");
        Assert.Equal(["var_gold >= 1"], written);
    });

    [Fact]
    public void A_condition_is_written_when_it_is_whole() => With(async (shell, _) =>
    {
        var (written, left) = (new List<string>(), 0);
        var condition = new ConditionViewModel(shell.Services!, written.Add, () => left++);
        condition.Read("");
        await Until(() => condition.IsSettled, "that there is none");
        await condition.PickAsync("/value", "");
        await Pick("gold");
        await Until(() => condition.IsSettled, "its text");
        await condition.PickAsync("/value", "");
        await Pick("… ve bir koşul daha");
        await Until(() => condition.IsSettled, "a look");
        Assert.Equal(["gold >= 1"], written);
        Assert.NotNull(condition.Notice);
        await condition.PickAsync("/value/of/1", "");
        await Pick("met");
        await Until(() => condition.IsSettled, "the whole");
        Assert.Equal(["gold >= 1", "gold >= 1 and met"], written);
        Assert.Null(condition.Notice);
        Assert.False(condition.IsScript);

        condition.Read("math.max(gold, 1) > 2");
        await Until(() => condition.IsSettled, "another");
        Assert.True(condition.IsScript);
        condition.Read("gold >");
        await Until(() => condition.IsSettled, "a broken one");
        Assert.Null(condition.Parts);
        Assert.NotNull(condition.Broken);
        condition.Read("met");
        await Until(() => condition.IsSettled, "a good one");
        Assert.Equal("met", BlockText.Say(condition.Parts!));
        Assert.True(left >= 3);
    });
}
