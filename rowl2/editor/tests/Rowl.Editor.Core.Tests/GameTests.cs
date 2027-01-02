// SPDX-License-Identifier: FSL-1.1-MIT
using System.Text.Json.Nodes;
using Rowl.Editor.Core.Commands;
using Rowl.Editor.Core.Models;
using Rowl.Editor.Core.Panels;
using Rowl.Editor.Core.Script;
using Rowl.Editor.Core.Services;
using Rowl.Editor.Core.ViewModels;
using static Rowl.Editor.Core.Tests.InterfaceThread;

namespace Rowl.Editor.Core.Tests;

/// <summary>The game that the author plays in the editor.</summary>
public sealed class GameTests : IDisposable
{
    private readonly string place = Directory.CreateTempSubdirectory("rowl-game-").FullName;

    private sealed class NoStore : ITextStore
    {
        public string? Read() => null;

        public void Write(string layout)
        {
        }
    }

    /// <summary>The game "choice", with a variable and what is said in its first scene.</summary>
    private sealed record Table(ShellViewModel Shell, GameViewModel Panel, ProjectOutline Outline, string Scene, IReadOnlyList<ScriptRow> Rows)
    {
        public IReadOnlyList<ScriptRow> Lines => [.. Rows.Where(row => row.Kind == PartKind.Line)];

        public Task Is(string? line) => Until(() => Panel.State.Line == line && Panel.State.Running, $"{line}");

        public Task Do(string command) => Shell.Services!.Commands.DispatchAsync(new EngineCommand((JsonObject)JsonNode.Parse(command)!));
    }

    public GameTests()
    {
        Words.Language = "tr";
        ProjectSession.IsSilent = true;
    }

    public void Dispose() => Directory.Delete(place, recursive: true);

    private void With(Func<Table, Task> test) => Run(async () =>
    {
        var registry = new PanelRegistry();
        BuiltInPanels.AddTo(registry);
        using var shell = new ShellViewModel(registry, new NoStore());
        Assert.True(await shell.OpenAsync(ProjectShelf.Make(Template.All.Single(one => one.Id == "choice"), "Fener", place)), shell.Notice);
        await shell.Services!.Commands.DispatchAsync(new EngineCommand(new JsonObject { ["do"] = "add_variable", ["name"] = "altin", ["type"] = "int" }));
        await shell.Services.Commands.DispatchAsync(new EngineCommand(new JsonObject { ["do"] = "add_variable", ["name"] = "isim", ["type"] = "string" }));
        var outline = await shell.Services.Project.OutlineAsync();
        var scene = outline.Project!.StartScene!;
        shell.Services.Selection.SelectScene(scene);
        var script = (ScriptViewModel)shell.Panels!.Get(BuiltInPanels.Script);
        await Until(() => script.Rows.Any(row => row.Kind == PartKind.Option), "the scene");
        var first = script.Rows.First(row => row.Kind == PartKind.Line);
        script.Enter(first, first.Text.Length, first.Text.Length);
        script.Rows[script.Rows.IndexOf(first) + 1].Text = "Uzaktan bir ses geldi.";
        script.Left(script.Rows[script.Rows.IndexOf(first) + 1]);
        await Until(() => script.IsSettled, "the second line");
        var table = new Table(shell, (GameViewModel)shell.Panels.Get(BuiltInPanels.Game), outline, scene, script.Rows);
        await test(table);
    });

    [Fact]
    public void An_author_plays_from_the_line_they_are_at() => With(async table =>
    {
        var (shell, panel) = (table.Shell, table.Panel);
        var lines = table.Lines;
        Assert.True(lines.Count >= 2);
        shell.Services!.Selection.SelectLine(lines[1].Part.Key);
        Assert.True(shell.Actions.Find("play").TryRun());
        Assert.True(shell.Desk.Now.Has(BuiltInPanels.Game));
        await table.Is(lines[1].Part.Key);
        await Until(() => panel.Says == lines[1].Text, "what is said");
        Assert.Contains(table.Outline.Scenes.Single(one => one.Id == table.Scene).Title, panel.Where, StringComparison.Ordinal);
        Assert.True(((ScriptViewModel)shell.Panels!.Get(BuiltInPanels.Script)).IsPlayed(lines[1]));

        // The same key holds it, and lets it go on.
        Assert.True(shell.Actions.Find("play").TryRun());
        await Until(() => panel.State.IsStill, "the pause");
        Assert.True(shell.Actions.Find("play").TryRun());
        await Until(() => !panel.State.IsStill, "the end of the pause");

        Assert.True(shell.Actions.Find("play-stop").TryRun());
        Assert.False(panel.State.Running);
        Assert.False(shell.Actions.Find("play-stop").CanRun());
        Assert.Equal("", panel.Where);
    });

    [Fact]
    public void A_game_begins_with_its_title_for_a_player() => With(async table =>
    {
        Assert.True(table.Shell.Actions.Find("play-start").TryRun());
        await Until(() => table.Panel.State is { Running: true, Screen: not null }, "the title");
        Assert.Null(table.Panel.State.Scene);
        Assert.NotEqual("", table.Panel.Where);
        await table.Panel.GoAsync();
        Assert.Equal(table.Scene, table.Shell.Services!.Selection.Scene);
    });

    [Fact]
    public void It_goes_line_by_line_and_stops_where_it_is_marked() => With(async table =>
    {
        var (shell, panel, lines) = (table.Shell, table.Panel, table.Lines);
        await panel.Room.StartAsync(table.Scene, null);
        await table.Is(lines[0].Part.Key);
        shell.Services!.Selection.SelectLine(lines[1].Part.Key);
        Assert.True(shell.Actions.Find("play-mark").TryRun());
        Assert.True(panel.Room.StopsAt(lines[1].Part.Key));
        var script = (ScriptViewModel)shell.Panels!.Get(BuiltInPanels.Script);
        Assert.True(script.Stops(lines[1]));
        Assert.False(script.Stops(lines[0]));
        shell.Services.Selection.SelectLine(lines[0].Part.Key);

        // The player goes on, once with the letters and once with the line.
        for (var turn = 0; turn < 2 && panel.State.Line != lines[1].Part.Key; turn++)
        {
            foreach (var down in new[] { true, false })
            {
                panel.Room.Input(new JsonObject { ["input"] = "key", ["code"] = "Space", ["down"] = down });
            }
            await Task.Delay(200);
        }
        await Until(() => panel.State.Stopped == lines[1].Part.Key, "the mark");
        Assert.True(panel.State.IsStill);
        await Until(() => shell.Services.Selection.Line == lines[1].Part.Key, "the author is brought there");

        Assert.True(shell.Actions.Find("play-back").TryRun());
        await table.Is(lines[0].Part.Key);
        panel.Room.ClearStops();
        Assert.False(script.Stops(lines[1]));
        Assert.True(shell.Actions.Find("play-step").TryRun());
        await table.Is(lines[1].Part.Key);
        Assert.Null(panel.State.Stopped);
    });

    [Fact]
    public void Options_are_taken_and_variables_written() => With(async table =>
    {
        var (panel, rows) = (table.Panel, table.Rows);
        var asks = rows.Single(row => row.Kind == PartKind.Prompt).Part.Key.Split('/')[0];
        var options = rows.Where(row => row.Kind == PartKind.Option).ToList();
        await panel.Room.StartAsync(table.Scene, asks);
        await Until(() => panel.Options.Count == options.Count, "the options");
        Assert.Equal(options.Select(one => one.Text), panel.Options.Select(one => one.Text));
        Assert.Equal(asks, panel.State.Component);

        var gold = panel.Variables.Single(one => one.Name == "altin");
        Assert.Equal("0", gold.Text);
        Assert.False(panel.Write(gold, "çok"));
        Assert.NotNull(panel.Notice);
        Assert.True(panel.Write(gold, "7"));
        Assert.Null(panel.Notice);
        await Until(() => gold is { Text: "7", IsNew: true }, "the new value");
        var name = panel.Variables.Single(one => one.Name == "isim");
        Assert.True(panel.Write(name, "12"));
        await Until(() => name.Text == "12" && name.Value!.GetValueKind() == System.Text.Json.JsonValueKind.String, "a text of digits");

        panel.Room.Choose(panel.Options[1].Option);
        await Until(() => panel.State.Scene == options[1].Part.To, "where the option leads");
        Assert.Empty(panel.Options);
        await Until(() => !gold.IsNew, "the story has gone on");

        // Another start has the defaults, unless the author wants the last ones.
        await panel.Room.StartAsync(table.Scene, null);
        await Until(() => gold.Text == "0" || panel.Variables.Single(one => one.Name == "altin").Text == "0", "the default");
        Assert.True(panel.Write(panel.Variables.Single(one => one.Name == "altin"), "5"));
        await Until(() => panel.Variables.Single(one => one.Name == "altin").Text == "5", "five");
        panel.Room.KeepsValues = true;
        await panel.Room.StartAsync(table.Scene, null);
        Assert.Equal("5", panel.Variables.Single(one => one.Name == "altin").Text);
    });

    [Fact]
    public void What_all_saves_share_stays_until_the_author_resets_it() => With(async table =>
    {
        var panel = table.Panel;
        await table.Do("""{"do": "add_variable", "name": "bitti", "type": "int"}""");
        var id = (await table.Shell.Services!.Project.OutlineAsync()).Variables.Single(one => one.Name == "bitti").Id;
        await panel.Room.StartAsync(table.Scene, null);
        Assert.False(panel.Room.HasLasting);
        await table.Do($$"""{"do": "set", "target": "{{id}}", "path": "/scope", "value": "persistent"}""");
        string Ends() => panel.Variables.Single(one => one.Name == "bitti").Text;
        await panel.Room.StartAsync(table.Scene, null);
        await Until(() => panel.Room.HasLasting && Ends() == "0", "the first game");
        Assert.True(panel.Write(panel.Variables.Single(one => one.Name == "bitti"), "3"));
        await Until(() => Ends() == "3", "three");
        panel.Room.Stop();
        await panel.Room.StartAsync(table.Scene, null);
        Assert.Equal("3", Ends());
        panel.Room.Stop();
        panel.Room.Forget();
        await panel.Room.StartAsync(table.Scene, null);
        Assert.Equal("0", Ends());
    });

    [Fact]
    public void What_is_written_meanwhile_is_in_the_game() => With(async table =>
    {
        var (panel, lines) = (table.Panel, table.Lines);
        await panel.Room.StartAsync(table.Scene, lines[1].Part.Key);
        await table.Is(lines[1].Part.Key);
        var talk = panel.State.Component;
        ulong number = 0;
        byte[] pixels = [];
        await Until(() => panel.Room.Frame(ref number, ref pixels, out _, out _), "a picture");
        await table.Do("""{"do": "add_variable", "name": "yeni", "type": "bool"}""");
        await Until(() => panel.Variables.Any(one => one is { Name: "yeni", Text: "false" }), "the new variable");
        Assert.Equal(lines[1].Part.Key, panel.State.Line);
        await table.Do($$"""{"do": "set", "target": "{{talk}}", "path": "/data/lines/1/text", "value": "Başka bir söz."}""");
        await Until(() => panel.Says == "Başka bir söz.", "the new words");
        Assert.Null(panel.State.Stale);
        Assert.Equal(lines[1].Part.Key, panel.State.Line);

        // Somebody wants to hear it: it begins anew, at the same place.
        panel.Room.IsMuted = true;
        await Until(() => !panel.Room.IsStarting && panel.State.Line == lines[1].Part.Key, "the same place");
        panel.Room.SetSpeed(100);
        await Until(() => panel.State.Speed == panel.Room.Speed, "the speed");
        Assert.Equal(Playing.GameRoom.Fastest, panel.Room.Speed);
    });

    [Fact]
    public void What_is_done_while_it_begins_is_not_lost() => With(async table =>
    {
        var (room, lines) = (table.Panel.Room, table.Lines);
        var begins = room.StartAsync(table.Scene, lines[1].Part.Key);
        // The panel finds its place, and somebody is quicker than the engine.
        room.Resize(300, 200, 1);
        room.SetSpeed(2);
        // Not where it begins: there it would stand still at once, and rightly so.
        room.ToggleStop(lines[0].Part.Key);
        Assert.True(room.IsStarting);
        Assert.True(table.Shell.Actions.Find("play").TryRun());
        await begins;
        ulong number = 0;
        byte[] pixels = [];
        await Until(() => room.Frame(ref number, ref pixels, out var width, out var height) && (width, height) == (300, 200), "its size");
        await Until(() => room.State.Speed == 2, "its speed");
        Assert.False(room.State.IsStill);

        // Many moves of a hand at once, of a mouse and of a finger.
        for (var at = 0; at < 20; at++)
        {
            room.Input(new JsonObject { ["input"] = "move", ["at"] = new JsonArray(at, at), ["id"] = at / 10, ["kind"] = at < 10 ? "mouse" : "touch" });
        }

        // It stays held in another language, and begins where it was asked to even if that changes twice.
        room.TogglePause();
        await Until(() => room.State.IsStill, "the pause");
        room.SetLanguage("en");
        await Until(() => !room.IsStarting && room.State.IsStill, "the pause in the other language");
        Assert.Equal(lines[1].Part.Key, room.State.Line);
        _ = room.StartAsync(table.Scene, lines[0].Part.Key);
        room.IsMuted = !room.IsMuted;
        await Until(() => !room.IsStarting && room.State.Line == lines[0].Part.Key, "the line that was asked for");

        // The one before does not go on unseen when the next one cannot begin.
        await room.StartAsync("00000000-0000-7000-8000-0000000000ff", null);
        Assert.False(room.IsOn);
        Assert.False(room.Frame(ref number, ref pixels, out _, out _));
    });

    [Fact]
    public void A_place_that_is_gone_is_told() => With(async table =>
    {
        await table.Panel.Room.StartAsync("00000000-0000-7000-8000-0000000000ff", null);
        Assert.False(table.Panel.State.Running);
        Assert.False(table.Panel.Room.IsOn);
        Assert.NotNull(table.Panel.Notice);
        await table.Panel.Room.StartAsync(table.Scene, null);
        Assert.True(table.Panel.State.Running);
        Assert.Null(table.Panel.Notice);
        table.Shell.Leave();
    });

    [Fact]
    public void Its_picture_has_the_shape_that_the_author_wants() => With(table =>
    {
        var panel = table.Panel;
        var own = panel.Room.Shape;
        panel.SetShape("PhoneHigh");
        Assert.Equal(9.0 / 20, panel.Room.Shape);
        panel.SetShape("Own");
        Assert.Equal(own, panel.Room.Shape);
        Assert.All(GameViewModel.Shapes, one => Assert.True(Words.Has($"Game.Shape.{one.Key}")));
        return Task.CompletedTask;
    });
}
