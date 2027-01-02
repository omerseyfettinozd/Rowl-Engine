// SPDX-License-Identifier: FSL-1.1-MIT
using System.Diagnostics;
using System.Text.Json.Nodes;
using Rowl.Editor.Core.Commands;
using Rowl.Editor.Core.Flow;
using Rowl.Editor.Core.Models;
using Rowl.Editor.Core.Panels;
using Rowl.Editor.Core.Services;
using Rowl.Editor.Core.Stage;
using Rowl.Editor.Core.ViewModels;
using Rowl.Tests;
using static Rowl.Editor.Core.Tests.InterfaceThread;

namespace Rowl.Editor.Core.Tests;

/// <summary>The story as a map of its scenes.</summary>
public sealed class FlowTests : IDisposable
{
    private readonly GameFolder game = new();

    private sealed class NoStore : ITextStore
    {
        public string? Read() => null;

        public void Write(string layout)
        {
        }
    }

    public FlowTests() => Words.Language = "tr";

    public void Dispose() => game.Dispose();

    /// <summary>Scenes with the numbers of those that they lead to.</summary>
    private static FlowMap Map(IReadOnlyList<int[]> ways, JsonObject? canvas = null) => new(new StoryFlow(
        "0", [new ChapterEntry("c", "Bir", "")],
        [.. ways.Select((to, at) => new FlowScene($"{at}", $"Sahne {at}", "c", "Metin", 3, [.. to.Skip(1).Select(one => new FlowOption($"{at}-{one}", "Seç", $"{one}", null))], [.. to.Take(1).Select(one => new FlowEdge($"{at}>{one}", $"{one}", null))]))],
        canvas));

    private static void NothingCovered(FlowMap map)
    {
        var columns = map.Cards.GroupBy(card => Math.Round(card.X / 10));
        Assert.All(columns, column =>
        {
            var cards = column.OrderBy(card => card.Y).ToList();
            Assert.All(cards.Zip(cards.Skip(1)), two => Assert.True(two.First.Y + two.First.Height <= two.Second.Y + 0.001, $"{two.First.Title} is over {two.Second.Title}"));
        });
    }

    [Fact]
    public void A_map_goes_from_the_left_to_the_right()
    {
        // 0 leads to 1 and 2, both to 3, and that back to 0; nobody comes to 4 and 5.
        var map = Map([[1, 2], [3], [3], [0], [5], []]);
        double X(int at) => map.Cards[at].X;
        Assert.True(X(0) < X(1) && X(1) < X(3));
        Assert.Equal(X(1), X(2));
        Assert.Equal([true, true, true, true, false, false], map.Cards.Select(card => card.IsReached));
        Assert.True(map.Cards[4].Y > map.Cards.Take(4).Max(card => card.Y + card.Height));
        NothingCovered(map);
        // Options stand above how the scene goes on by itself, and so do the scenes that they lead to.
        Assert.Same(map.Cards[2], map.Beside(map.Cards[0], PanelSide.Right));
        Assert.Same(map.Cards[1], map.Beside(map.Cards[2], PanelSide.Below));
        Assert.Null(map.Beside(map.Cards[0], PanelSide.Left));

        var (x, y) = map.Cards[0].Out(1);
        Assert.Equal(new FlowHit.OnOut(map.Cards[0], 1), map.At(x + 3, y, 8));
        Assert.Equal(new FlowHit.OnCard(map.Cards[0]), map.At(map.Cards[0].X + 50, map.Cards[0].Y + 50, 8));
        var wire = map.Wires.First(one => one.To == map.Cards[3]);
        var (onX, onY) = Curve.Of(wire).At(0.5);
        Assert.Equal(new FlowHit.OnWire(wire), map.At(onX, onY + 2, 8));
        Assert.Null(map.At(-500, -500, 8));
    }

    [Theory]
    [InlineData(1)]
    [InlineData(2)]
    [InlineData(3)]
    [InlineData(4)]
    public void Nothing_covers_anything_however_the_story_goes(int seed)
    {
        var random = new Random(seed);
        for (var round = 0; round < 40; round++)
        {
            var count = random.Next(1, 60);
            var ways = Enumerable.Range(0, count).Select(_ => Enumerable.Range(0, random.Next(4)).Select(_ => random.Next(count)).Distinct().ToArray()).ToList();
            var map = Map(ways);
            NothingCovered(map);
            Assert.All(map.Cards, card => Assert.True(double.IsFinite(card.X) && double.IsFinite(card.Y)));
            // Some have a place and stay there; the others find one.
            var places = new JsonObject();
            foreach (var card in map.Cards.Where(_ => random.Next(2) == 0))
            {
                places[card.Id] = new JsonObject { ["x"] = card.X, ["y"] = card.Y };
            }
            var other = Map(ways, new JsonObject { ["scenes"] = places });
            Assert.All(other.Cards.Where(card => card.IsPlaced), card => Assert.Equal((map.Find(card.Id)!.X, map.Find(card.Id)!.Y), (card.X, card.Y)));
            var all = other.Cards;
            foreach (var card in all.Where(card => !card.IsPlaced))
            {
                Assert.DoesNotContain(all, one => one != card && one.X < card.X + FlowCard.Width && card.X < one.X + FlowCard.Width && one.Y < card.Y + card.Height && card.Y < one.Y + one.Height);
            }
        }
    }

    [Fact]
    public void Thousands_of_scenes_are_no_problem()
    {
        const int Count = 2000;
        var random = new Random(5);
        // One long way, with others beside it.
        var ways = Enumerable.Range(0, Count).Select(at => new[] { at + 1, at + random.Next(2, 9), random.Next(Count) }.Where(to => to < Count).Distinct().ToArray()).ToList();
        _ = Map(ways);
        var watch = Stopwatch.StartNew();
        var map = Map(ways);
        for (var more = 0; more < 4 && watch.Elapsed >= TimeSpan.FromSeconds(1); more++)
        {
            // Something else took the computer; how long it takes is what it takes alone.
            watch.Restart();
            map = Map(ways);
        }
        TestContext.Current.TestOutputHelper?.WriteLine($"{Count} scenes: {watch.ElapsedMilliseconds} ms");
        Assert.True(watch.Elapsed < TimeSpan.FromSeconds(1), $"{watch.ElapsedMilliseconds} ms");
        NothingCovered(map);
        // Not one line that nobody could look at.
        var bounds = map.Bounds!;
        Assert.InRange(bounds.Width / bounds.Height, 0.05, 20);
        const int Looks = 200;
        Look();
        for (var more = 0; more < 4 && watch.Elapsed / Looks >= TimeSpan.FromMilliseconds(5); more++)
        {
            Look();
        }
        TestContext.Current.TestOutputHelper?.WriteLine($"{Looks} looks: {watch.Elapsed.TotalMilliseconds} ms");
        Assert.True(watch.Elapsed / Looks < TimeSpan.FromMilliseconds(5), $"{watch.ElapsedMilliseconds} ms");

        void Look()
        {
            watch.Restart();
            for (var look = 0; look < Looks; look++)
            {
                map.At(random.Next((int)bounds.Width), random.Next((int)bounds.Height), 8);
            }
        }
    }

    [Fact]
    public void Frames_and_notes_of_the_first_engine_are_there_too()
    {
        var canvas = JsonNode.Parse("""{"groups": [{"title": "Kule", "scenes": ["1", "2", "gone"]}, 5], "notes": [{"text": "Unutma", "x": 10, "y": -400}]}""");
        var map = Map([[1], [2], []], (JsonObject)canvas!);
        var group = Assert.Single(map.Groups);
        Assert.True(group.Area.X < map.Cards[1].X && group.Area.Right > map.Cards[2].X + FlowCard.Width);
        Assert.Equal([map.Cards[1], map.Cards[2]], map.In(group.Area));
        Assert.Equal(new FlowHit.OnGroup(group, false), map.At(group.Area.X + 60, group.Area.Y + 5, 8));
        Assert.Equal("Unutma", Assert.IsType<FlowHit.OnNote>(map.At(15, -390, 8)).Note.Text);
    }

    private void Draw(Func<ShellViewModel, FlowViewModel, Task> test) => Run(async () =>
    {
        var registry = new PanelRegistry();
        BuiltInPanels.AddTo(registry);
        using var shell = new ShellViewModel(registry, new NoStore());
        Assert.True(await shell.OpenAsync(game.Folder), shell.Notice);
        shell.Arrange(desk => desk.GoTo("flow").Open(BuiltInPanels.Flow, shell.Room));
        var flow = (FlowViewModel)shell.Panels!.Get(BuiltInPanels.Flow);
        await Until(() => flow.Map is not null && flow.Selected.Count > 0, "the map");
        await test(shell, flow);
        await Until(() => flow.IsSettled, "rest");
        Assert.Null(flow.Notice);
    });

    private static async Task<FlowCard> Added(FlowViewModel flow, string title, double x, double y, FlowCard? from = null, int way = 0)
    {
        var count = flow.Map!.Cards.Count;
        flow.AddScene(x, y, from, way);
        await Until(() => flow.IsSettled && flow.Map!.Cards.Count == count + 1 && flow.Current is not null && flow.Selected.Contains(flow.Current.Id), "the new scene");
        flow.Rename(flow.Current!, title);
        await Until(() => flow.IsSettled && flow.Current!.Title == title, "its name");
        return flow.Current!;
    }

    [Fact]
    public void A_story_is_drawn() => Draw(async (shell, flow) =>
    {
        var first = flow.Map!.Cards.Single();
        Assert.True(first.IsStart && first.IsReached);
        Assert.Equal(2, first.Lines);
        await Added(flow, "Kule", 400, 0, first, first.Ways.Count);
        var harbour = await Added(flow, "Liman", 400, 0);
        // There was something at that place already.
        Assert.True(harbour.Y >= flow.Map.Cards.Single(card => card.Title == "Kule").Y + FlowCard.Head);
        Assert.False(harbour.IsReached);
        FlowCard Card(string title) => flow.Map!.Cards.Single(card => card.Title == title);
        flow.Connect(Card("Kule"), 0, Card("Liman"));
        flow.Connect(Card("Kule"), 0, Card("Kule"));
        await Until(() => flow.IsSettled && Card("Liman").IsReached, "the way");
        Assert.Equal(["Bahçe>Kule", "Kule>Liman"], flow.Map!.Wires.Select(wire => $"{wire.From.Title}>{wire.To.Title}"));

        // Moved, lined up, painted, and all of it taken back.
        flow.Select(flow.Map!.Cards);
        Assert.Equal(3, flow.Selected.Count);
        flow.Line(LineUp.Top);
        await Until(() => flow.IsSettled && flow.Map!.Cards.All(card => card.IsPlaced && card.Y == flow.Map.Cards[0].Y), "one line");
        flow.Paint("green");
        await Until(() => flow.IsSettled && flow.Map!.Cards.All(card => card.Color == "green"), "the color");
        await shell.UndoCommand.ExecuteAsync(null);
        await Until(() => flow.IsSettled && flow.Map!.Cards.All(card => card.Color is null), "no color");
        flow.Line(LineUp.Across);
        await Until(() => flow.IsSettled, "rest");

        var wire = flow.Map!.Wires[1];
        flow.SelectWire(wire);
        Assert.Empty(flow.Selected);
        Assert.True(shell.Actions.Find("remove").TryRun());
        await Until(() => flow.IsSettled && flow.Map!.Wires.Count == 1, "no way");
        flow.SetStart(Card("Liman"));
        await Until(() => flow.IsSettled && Card("Liman").IsStart, "another beginning");
        Assert.False(Card("Bahçe").IsReached);
    });

    [Fact]
    public void Scenes_are_copied_and_taken_away() => Draw(async (shell, flow) =>
    {
        var first = flow.Map!.Cards.Single();
        var tower = await Added(flow, "Kule", 400, 0, first, first.Ways.Count);
        Assert.True(shell.Actions.Find("select-all").TryRun());
        var text = await flow.CopyAsync();
        await flow.PasteAsync(text, 1000, 1000);
        await Until(() => flow.IsSettled && flow.Map!.Cards.Count == 4 && flow.Selected.Count == 2, "copies");
        var copies = flow.Chosen.ToList();
        Assert.Equal((1000.0, 1000.0), (copies.Min(card => card.X), copies.Min(card => card.Y)));
        // The way between them leads from one copy to the other.
        Assert.Contains(flow.Map!.Wires, wire => copies.Contains(wire.From) && copies.Contains(wire.To));
        Assert.DoesNotContain(flow.Map.Wires, wire => copies.Contains(wire.From) != copies.Contains(wire.To));
        Assert.True(shell.Actions.Find("duplicate").TryRun());
        await Until(() => flow.IsSettled && flow.Map!.Cards.Count == 6 && flow.Selected.Count == 2 && !flow.Chosen.Any(card => copies.Exists(copy => copy.Id == card.Id)), "more copies");
        Assert.True(shell.Actions.Find("select-others").TryRun());
        Assert.Equal(4, flow.Selected.Count);
        flow.Select(tower.Id);
        flow.Remove();
        await Until(() => flow.IsSettled && flow.Map!.Cards.Count == 5, "one less");
        await flow.PasteAsync("bu bir metin", 0, 0);
        Assert.Equal(Words.Get("Flow.NothingToPaste"), flow.Notice);
        await shell.UndoCommand.ExecuteAsync(null);
        await Until(() => flow.IsSettled && flow.Map!.Cards.Count == 6, "all again");
        flow.Tidy();
        await Until(() => flow.IsSettled && flow.Map!.Cards.All(card => card.IsPlaced), "order");
        NothingCovered(flow.Map!);
    });

    [Fact]
    public void Scenes_are_kept_as_templates() => Draw(async (shell, flow) =>
    {
        static IReadOnlyList<Offer> Inside(IReadOnlyList<Offer> all, string name) => all.First(one => one.Name == Words.Get(name)).Inside!;
        var first = flow.Map!.Cards.Single();
        Assert.DoesNotContain(flow.Offers(null, 0, 0), one => one.Name == Words.Get("Flow.FromTemplate"));
        flow.Select(first.Id);
        flow.Offers(new FlowHit.OnCard(first), 0, 0).First(one => one.Name == Words.Get("Flow.Keep")).Run!();
        await Until(() => flow.IsSettled && flow.Map!.Templates.Count == 1, "the template");
        Assert.Equal(Words.Get("Flow.Kept", "Bahçe"), shell.Notice);
        Assert.Single(flow.Map!.Cards);

        // It stays as it was, whatever becomes of the scene.
        flow.Rename(first, "Avlu");
        await Until(() => flow.IsSettled && flow.Map!.Cards[0].Title == "Avlu", "another name");
        Inside(flow.Offers(null, 700, 300), "Flow.FromTemplate").Single(one => one.Name == "Bahçe").Run!();
        await Until(() => flow.IsSettled && flow.Map!.Cards.Count == 2, "a scene of it");
        var made = flow.Map!.Cards.Single(card => card.Id != first.Id);
        Assert.Equal(("Bahçe", 2, 700.0, 300.0), (made.Title, made.Lines, made.X, made.Y));
        // Nothing of it is a mistake, and its texts are not found as if they were in the story.
        Assert.DoesNotContain(await shell.Services!.Project.IssuesAsync(), one => one.IsMistake);
        Assert.Equal(2, (await shell.Services.Project.SearchAsync("Nasılsın", 20)).Total);

        Inside(flow.Offers(null, 0, 0), "Flow.DropTemplate").Single().Run!();
        await Until(() => flow.IsSettled && flow.Map!.Templates.Count == 0, "no template");
        await shell.UndoCommand.ExecuteAsync(null);
        await Until(() => flow.IsSettled && flow.Map!.Templates.Count == 1, "the template again");
    });

    [Fact]
    public void One_chapter_is_brought_forward() => Draw(async (shell, flow) =>
    {
        var first = flow.Map!.Cards.Single();
        // With one chapter there is nothing to choose.
        Assert.DoesNotContain(flow.Offers(null, 0, 0), one => one.Name == Words.Get("Flow.Chapter"));
        var chapter = new EngineCommand(new JsonObject { ["do"] = "add_chapter", ["title"] = "Deniz" });
        await shell.Services!.Commands.DispatchAsync(chapter);
        await shell.Services.Commands.DispatchAsync(new EngineCommand(new JsonObject { ["do"] = "add_scene", ["title"] = "Liman", ["chapter"] = chapter.Made[0] }));
        await Until(() => flow.IsSettled && flow.Map!.Cards.Count == 2, "a scene in another chapter");
        var harbour = flow.Map!.Cards.Single(card => card.Title == "Liman");
        flow.Offers(null, 0, 0).First(one => one.Name == Words.Get("Flow.Chapter")).Inside!.Single(one => one.Name == "Deniz").Run!();
        Assert.Equal((harbour.ChapterId, true, true, false), (flow.Chapter, flow.IsSifted, flow.Fits(harbour), flow.Fits(first)));
        flow.FindNext();
        Assert.Equal(harbour.Id, flow.Current!.Id);
        // What is looked for is looked for in it.
        flow.Query = "bahçe";
        Assert.False(flow.Fits(first) || flow.Fits(harbour));
        flow.Show(null);
        Assert.True(flow.Fits(first));
        flow.Query = "deniz";
        Assert.True(flow.Fits(harbour) && !flow.Fits(first));
        flow.Select(first.Id);
        flow.Paint("green");
        await Until(() => flow.IsSettled && flow.Map!.Find(first.Id)!.Color == "green", "the color");
        flow.Query = "yeşil";
        Assert.True(flow.Fits(flow.Map!.Find(first.Id)!) && !flow.Fits(flow.Map.Find(harbour.Id)!));

        // A chapter that is gone hides nothing.
        flow.Query = "";
        flow.Show(harbour.ChapterId);
        await shell.Services.Commands.DispatchAsync(new EngineCommand(new JsonObject { ["do"] = "remove", ["ids"] = new JsonArray(harbour.ChapterId) }));
        await Until(() => flow.IsSettled && flow.Map!.Cards.Count == 1, "no chapter");
        Assert.False(flow.IsSifted);
    });

    [Fact]
    public void Scenes_in_a_frame_stay_where_they_are() => Draw(async (_, flow) =>
    {
        var card = flow.Map!.Cards.Single();
        Assert.False(card.IsPlaced);
        flow.Select(card.Id);
        flow.AddGroup(0, 0);
        await Until(() => flow.IsSettled && flow.Map!.Groups.Count == 1, "a frame");
        Assert.True(flow.Map!.Cards.Single().IsPlaced);
        Assert.Single(flow.Map.In(flow.Map.Groups[0].Area));
    });

    [Fact]
    public void Frames_take_along_what_is_in_them() => Draw(async (shell, flow) =>
    {
        var first = flow.Map!.Cards.Single();
        await Added(flow, "Kule", 900, 0, first, first.Ways.Count);
        flow.Select(first.Id);
        Assert.True(shell.Actions.Find("rename").CanRun());
        flow.AddGroup(0, 0);
        flow.AddNote(0, 500);
        await Until(() => flow.IsSettled && flow.Map!.Groups.Count == 1 && flow.Map.Notes.Count == 1, "a frame and a note");
        var group = flow.Map!.Groups[0];
        var inside = flow.Map.In(group.Area).ToList();
        var card = Assert.Single(inside);
        var (x, y) = (card.X, card.Y);
        (card.X, card.Y) = (x + 50, y + 60);
        flow.Frame(group, group.Area with { X = group.Area.X + 50, Y = group.Area.Y + 60 }, inside);
        flow.Write(group, "Ada");
        flow.Write(flow.Map.Notes[0], "Rüzgâr");
        flow.Paint(flow.Map.Notes[0], "red");
        await Until(() => flow.IsSettled && flow.Map!.Notes[0].Color == "red", "the color");
        Assert.Equal((x + 50, y + 60), (flow.Map!.Find(first.Id)!.X, flow.Map.Find(first.Id)!.Y));
        Assert.Equal(("Ada", "Rüzgâr"), (flow.Map.Groups[0].Title, flow.Map.Notes[0].Text));
        flow.Remove(flow.Map.Groups[0]);
        await Until(() => flow.IsSettled && flow.Map!.Groups.Count == 0, "no frame");
        Assert.Equal(2, flow.Map!.Cards.Count);
        flow.IsWriting = true;
        Assert.False(shell.Actions.Find("copy").TryRun());
        flow.IsWriting = false;
        flow.Open(flow.Map.Cards[1]);
        Assert.Equal((BuiltInPanels.Script, flow.Map.Cards[1].Id), (shell.Desk.Now.Focus, shell.Services!.Selection.Scene));
    });
}
