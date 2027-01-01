// SPDX-License-Identifier: FSL-1.1-MIT
using System.Text.Json.Nodes;
using Rowl.Editor.Core.Commands;
using Rowl.Editor.Core.Models;
using Rowl.Editor.Core.Panels;
using Rowl.Editor.Core.Script;
using Rowl.Editor.Core.Services;
using Rowl.Editor.Core.Stage;
using Rowl.Editor.Core.ViewModels;
using static Rowl.Editor.Core.Tests.InterfaceThread;

namespace Rowl.Editor.Core.Tests;

/// <summary>What somebody does in the picture of a scene.</summary>
public sealed class SceneTests : IDisposable
{
    private readonly string folder = Directory.CreateTempSubdirectory("rowl-scene-").FullName;
    private PickList? asked;

    private sealed class NoStore : ITextStore
    {
        public string? Read() => null;

        public void Write(string layout)
        {
        }
    }

    public SceneTests() => Words.Language = "tr";

    public void Dispose() => Directory.Delete(folder, recursive: true);

    /// <summary>Opens the story that the editor brings along: a background, the keeper, and what they say.</summary>
    private void Stage(Func<ShellViewModel, SceneViewModel, Task> test) => Run(async () =>
    {
        var home = new HomeFolder(folder);
        var registry = new PanelRegistry();
        BuiltInPanels.AddTo(registry);
        using var shell = new ShellViewModel(registry, new NoStore());
        shell.Picking += list => asked = list;
        Assert.True(await shell.OpenAsync(home.Make("novel")), shell.Notice);
        // Whoever opens a project begins where the game does.
        _ = shell.Panels!.Get(BuiltInPanels.Scenes);
        var scene = (SceneViewModel)shell.Panels.Get(BuiltInPanels.Scene);
        scene.Resize(192, 108);
        await Until(() => scene.Things.Count == 3 && scene.IsSettled, "the picture");
        await test(shell, scene);
        await Settle(scene);
    });

    private sealed class HomeFolder(string folder)
    {
        public string Make(string template) => ProjectShelf.Make(Template.All.Single(one => one.Id == template), "Fener", Path.Combine(folder, "Rowl"));
    }

    private static async Task Settle(SceneViewModel scene)
    {
        await Until(() => scene.IsSettled, "rest");
        Assert.Null(scene.Notice);
    }

    /// <summary>The component of an object as it is in the file.</summary>
    private JsonNode? Data(SceneViewModel scene, string id, string type) =>
        Directory.EnumerateFiles(folder, "*.scene.json", SearchOption.AllDirectories)
            .SelectMany(file => (JsonArray)JsonNode.Parse(File.ReadAllText(file))!["objects"]!)
            .Where(item => (string?)item!["id"] == id)
            .SelectMany(item => (JsonArray)item!["components"]!)
            .SingleOrDefault(part => (string?)part!["type"] == type)?["data"];

    private static string Json(JsonNode? json) => json?.ToJsonString() ?? "";

    // --- Geometry ---

    private static Thing On(Placement place)
    {
        var middle = new Spot(place.X + (place.Width / 2), place.Y + (place.Height / 2));
        var (right, down) = (new Spot(place.Scale, 0).Turned(place.Rotation), new Spot(0, place.Scale).Turned(place.Rotation));
        double[] shown =
        [
            right.X, right.Y, down.X, down.Y,
            middle.X - (right.X * middle.X) - (down.X * middle.Y), middle.Y - (right.Y * middle.X) - (down.Y * middle.Y),
        ];
        return new Thing(new PlacedObject("a", [place.X, place.Y, place.Width, place.Height], shown, [1, 0, 0, 1, 0, 0], true, true));
    }

    private static Spot At(Thing thing, int x, int y) =>
        thing.Middle + ((thing.Corners[1] - thing.Corners[0]) * (x / 2.0)) + ((thing.Corners[3] - thing.Corners[0]) * (y / 2.0));

    private static void Same(Spot one, Spot other) => Assert.True((one - other).Length < 0.001, $"{one} is not {other}");

    [Fact]
    public void What_is_across_from_the_hand_stays_where_it_is()
    {
        var random = new Random(4);
        for (var turn = 0; turn < 400; turn++)
        {
            var before = new Placement(random.Next(-300, 900), random.Next(-300, 900), random.Next(60, 700), random.Next(60, 700), 0.5 + random.NextDouble(), random.Next(-180, 180));
            var (x, y) = (random.Next(-1, 2), random.Next(-1, 2));
            if ((x, y) == (0, 0))
            {
                continue;
            }
            var way = new Spot(random.Next(-200, 200), random.Next(-200, 200));
            var (keeps, scales) = (random.Next(2) == 0, random.Next(2) == 0);
            var after = before.Sized(new Grip(GripKind.Size, x, y), way, keeps, scales);
            var (old, now) = (On(before), On(after));
            Same(At(old, -x, -y), At(now, -x, -y));
            Assert.Equal(before.Rotation, after.Rotation);
            if (keeps || scales)
            {
                Assert.Equal(before.Width / before.Height, after.Width / after.Height, 6);
            }
            else if (after.Width * after.Scale > 8.01 && after.Height * after.Scale > 8.01 && x != 0 && y != 0)
            {
                Same(At(old, x, y) + way, At(now, x, y));
            }
            Assert.Equal(scales, after.Width == before.Width && after.Height == before.Height && after.Scale != before.Scale || (scales && after.Scale == before.Scale));
        }
    }

    [Fact]
    public void Quarters_are_felt_and_steps_are_kept()
    {
        var place = new Placement(0, 0, 100, 50, 1, 10);
        Assert.Equal(0, place.Turned(-8, steps: false).Rotation);
        Assert.Equal(90, place.Turned(82, steps: false).Rotation);
        Assert.Equal(17, place.Turned(7, steps: false).Rotation, 6);
        Assert.Equal(45, place.Turned(38, steps: true).Rotation);
        Assert.Equal(-170, place.Turned(180, steps: false).Rotation, 6);
        // Two fingers: the middle goes with them.
        var pinched = place.Pinched(new(30, 0), 2, 35, scales: false, turns: true);
        Same(On(place).Middle + new Spot(30, 0), On(pinched).Middle);
        Assert.Equal((200, 45), (pinched.Width, pinched.Rotation));
    }

    [Fact]
    public void Things_stop_where_others_end()
    {
        var moved = On(new Placement(100, 100, 50, 50));
        var other = new Thing(new PlacedObject("b", [300, 400, 80, 80], [1, 0, 0, 1, 0, 0], [1, 0, 0, 1, 0, 0], true, true));
        var (way, guides) = Snap.To(Box.Of(moved), new(154, 30), [other], 1000, 800, 6);
        // Its right edge is where the other one begins.
        Assert.Equal(new Spot(150, 30), way);
        Assert.Equal([new Guide(true, 300)], guides);
        (way, guides) = Snap.To(Box.Of(moved), new(-97, -103), [other], 1000, 800, 6);
        Assert.Equal(new Spot(-100, -100), way);
        Assert.Equal(2, guides.Count);
        Assert.Equal(new Spot(77, 33), Snap.To(Box.Of(moved), new(77, 33), [other], 1000, 800, 6).Way);
        Assert.True(moved.Has(new(120, 120)));
        Assert.False(moved.Has(new(99, 120)));
        Assert.True(On(new Placement(0, 0, 100, 100, 1, 45)).Has(new(50, -15)));
        Assert.False(On(new Placement(0, 0, 100, 100, 1, 45)).Has(new(5, 5)));
    }

    [Fact]
    public void Something_without_a_size_is_not_everywhere()
    {
        var nothing = new Thing(new PlacedObject("a", [50, 50, 0, 0], [1, 0, 0, 1, 0, 0], [1, 0, 0, 1, 0, 0], true, true));
        Assert.False(nothing.Has(new(50, 50)) || nothing.Has(new(400, 20)) || nothing.Covers(1920, 1080));
    }

    [Fact]
    public void A_place_stays_under_the_hand_while_the_picture_becomes_larger()
    {
        var lens = new Lens();
        // A room of 1000 by 800 with an edge of 20, and a picture that is twice as wide as high.
        Box Now() => lens.Place(1000, 800, 2, 20);
        Assert.Equal(new Box(20, 160, 980, 640), Now());
        Assert.True(lens.IsWhole);
        var at = new Spot(260, 280);
        Spot There() => new((at.X - Now().Left) / Now().Width, (at.Y - Now().Top) / Now().Height);
        var before = There();
        lens.ZoomTo(3, Now(), at, 1000, 800);
        Assert.Equal(960 * 3, Now().Width, 1e-6);
        Assert.Equal(before.X, There().X, 1e-9);
        Assert.Equal(before.Y, There().Y, 1e-9);
        var left = Now().Left;
        lens.Move(new(-50, 0), Now());
        Assert.Equal(left - 50, Now().Left, 1e-6);
        // However far somebody pulls, some of it is seen.
        lens.Move(new(-90000, 90000), Now());
        Assert.Equal(500, Now().Right, 1e-6);
        Assert.Equal(400, Now().Top, 1e-6);
        // Steps there and back end where they began.
        lens.Fit();
        foreach (var by in new[] { 1.15, 1.15, 1.15, 1 / 1.15, 1 / 1.15, 1 / 1.15 })
        {
            lens.ZoomTo(lens.Zoom * by, Now(), at, 1000, 800);
        }
        Assert.True(lens.IsWhole);
        lens.ZoomTo(1000, Now(), at, 1000, 800);
        Assert.Equal(Lens.Most, lens.Zoom);
    }

    [Fact]
    public void Several_are_brought_into_line()
    {
        Box[] boxes = [new(0, 0, 100, 50), new(300, 40, 340, 140), new(120, 10, 200, 20)];
        double[] Across(LineUp how) => [.. LineUps.Ways(how, boxes, double.NegativeInfinity).Select(way => way.X)];
        double[] Down(LineUp how) => [.. LineUps.Ways(how, boxes, double.NegativeInfinity).Select(way => way.Y)];
        Assert.Equal([0, -300, -120], Across(LineUp.Left));
        Assert.Equal([240, 0, 140], Across(LineUp.Right));
        Assert.Equal([120, -150, 10], Across(LineUp.Middle));
        Assert.Equal([90, 0, 120], Down(LineUp.Bottom));
        Assert.Equal([0, 0, 0], Down(LineUp.Right));
        // 340 wide with 220 of things: 60 between them.
        Assert.Equal([0, 0, 40], Across(LineUp.Across));
        // Those that cover each other cover each other by the same.
        Assert.Equal([0, 5, 0], LineUps.Ways(LineUp.Across, [new(0, 0, 100, 1), new(50, 0, 150, 1), new(110, 0, 210, 1)], double.NegativeInfinity).Select(way => way.X));
    }

    // --- In a project ---

    [Fact]
    public void Several_go_together_and_come_back_together() => Stage(async (shell, scene) =>
    {
        var (back, keeper, box) = (scene.Things[0], scene.Things[1], scene.Things[2]);
        string Place(Thing one) => Json(Data(scene, one.Id, "rowl.transform"));
        var before = (Place(keeper), Place(box));
        scene.Select(keeper.Id);
        scene.Toggle(box.Id);
        Assert.Equal([keeper.Id, box.Id], scene.Chosen.Select(one => one.Id));
        Assert.Equal(box.Id, scene.Selected!.Id);
        // A box of texts cannot be turned, so neither can they.
        Assert.All(scene.Grips, grip => Assert.True(grip is { Kind: GripKind.Size, IsCorner: true }));
        Assert.Equal(4, scene.Grips.Count);

        Assert.True(scene.Begin(Grip.Move, new(1300, 600)));
        scene.Drag(new(1200, 560), 0, other: false);
        scene.End();
        await Settle(scene);
        Assert.Equal(keeper.Left - 100, scene.Chosen[0].Left, 0.6);
        Assert.Equal(keeper.Top - 40, scene.Chosen[0].Top, 0.6);
        Assert.Equal(box.Left - 100, scene.Chosen[1].Left, 0.6);
        Assert.Equal(box.Top - 40, scene.Chosen[1].Top, 0.6);
        async Task Back()
        {
            await shell.UndoCommand.ExecuteAsync(null);
            await Until(() => scene.IsSettled && Math.Abs(scene.Chosen[0].Left - keeper.Left) < 0.01, "the old place");
            Assert.Equal(before, (Place(keeper), Place(box)));
        }
        await Back();

        // Steps with the keys are one step back, also with several.
        for (var step = 0; step < 4; step++)
        {
            scene.Nudge(5, 0);
        }
        await Settle(scene);
        Assert.Equal(keeper.Left + 20, scene.Chosen[0].Left, 0.6);
        Assert.Equal(box.Left + 20, scene.Chosen[1].Left, 0.6);
        await Back();
        Assert.False(shell.UndoCommand.CanExecute(null));

        // Half as large around the corner across from the hand.
        var around = Box.Around(scene.Chosen);
        Assert.True(scene.Begin(new Grip(GripKind.Size, 1, 1), new(around.Right, around.Bottom)));
        scene.Drag(around.Middle, 0, other: false);
        scene.End();
        await Settle(scene);
        var now = Box.Around(scene.Chosen);
        Assert.Equal(around.Left, now.Left, 1.0);
        Assert.Equal(around.Top, now.Top, 1.0);
        Assert.Equal(around.Width / 2, now.Width, 2.0);
        Assert.Equal(around.Height / 2, now.Height, 2.0);
        await Back();

        scene.Line(LineUp.Left);
        await Settle(scene);
        Assert.Equal(scene.Chosen[0].Left, scene.Chosen[1].Left, 0.6);

        // What is in a box; the background only if somebody means everything.
        scene.SelectIn(new(0, 0, 1920, 1080), more: false);
        Assert.Equal([keeper.Id, box.Id], scene.Chosen.Select(one => one.Id));
        scene.Do("select-all");
        Assert.Equal([back.Id, keeper.Id, box.Id], scene.Chosen.Select(one => one.Id));
        Assert.False(scene.Can("move-up"));
        scene.Select(keeper.Id);
        scene.Toggle(back.Id);
        scene.Do("duplicate");
        await Until(() => scene.IsSettled && scene.Things.Count == 5 && scene.Chosen.Count == 2, "copies");
        Assert.DoesNotContain(keeper.Id, scene.Selection);
        scene.Do("remove");
        await Until(() => scene.IsSettled && scene.Things.Count == 3, "gone");
        Assert.Empty(scene.Selection);
    });

    [Fact]
    public void Several_are_turned_as_one_picture() => Stage(async (shell, scene) =>
    {
        var keeper = scene.Things[1];
        scene.Select(keeper.Id);
        scene.Do("duplicate");
        await Until(() => scene.IsSettled && scene.Things.Count == 4 && scene.Selected?.Id != keeper.Id, "a copy");
        scene.Nudge(-400, 0);
        await Settle(scene);
        scene.Toggle(keeper.Id);
        var before = scene.Chosen;
        var around = Box.Around(before).Middle;
        Assert.Contains(Grip.Turn, scene.Grips);
        Assert.True(scene.Begin(Grip.Turn, around + new Spot(0, -300)));
        scene.Drag(around + new Spot(300, 0), 0, other: false);
        scene.End();
        await Settle(scene);
        foreach (var was in before)
        {
            var now = scene.Things.Single(one => one.Id == was.Id);
            var goal = around + (was.Middle - around).Turned(90);
            Assert.Equal(goal.X, now.Middle.X, 1.0);
            Assert.Equal(goal.Y, now.Middle.Y, 1.0);
            Assert.Equal(90, (now.Corners[1] - now.Corners[0]).Angle, 0.01);
        }

        // What is locked stays, and nobody takes hold of a box that it is in.
        double Left(string id) => scene.Things.Single(one => one.Id == id).Left;
        var other = before.Single(one => one.Id != keeper.Id).Id;
        await shell.Services!.Commands.DispatchAsync(new EngineCommand(new JsonObject { ["do"] = "set", ["target"] = keeper.Id, ["path"] = "/locked", ["value"] = true }));
        await Until(() => scene.IsLocked(keeper.Id) && scene.IsSettled, "locked");
        Assert.Empty(scene.Grips);
        var (stays, goes) = (Left(keeper.Id), Left(other));
        scene.Nudge(10, 0);
        await Settle(scene);
        Assert.Equal(stays, Left(keeper.Id), 0.01);
        Assert.Equal(goes + 10, Left(other), 0.6);
    });

    [Fact]
    public void Somebody_is_moved_and_comes_back() => Stage(async (shell, scene) =>
    {
        var keeper = scene.Things[1];
        Assert.Equal(["Karakter"], new[] { scene.NameOf(keeper.Id) });
        Assert.True(scene.Things[0].Covers(1920, 1080));
        scene.Select(keeper.Id);
        var before = Json(Data(scene, keeper.Id, "rowl.transform"));
        Assert.True(scene.Begin(Grip.Move, new(1300, 600)));
        scene.Drag(new(1200, 590), 0, other: false);
        scene.Drag(new(1100, 580), 0, other: false);
        await Until(() => Math.Abs(scene.Selected!.Left - (keeper.Left - 200)) < 1, "the picture while it is moved");
        // Only the picture knows of it until then.
        Assert.Equal(before, Json(Data(scene, keeper.Id, "rowl.transform")));
        scene.End();
        await Settle(scene);
        Assert.Equal("[880,160]", Json(Data(scene, keeper.Id, "rowl.transform")!["position"]));
        Assert.Equal("1", Json(Data(scene, keeper.Id, "rowl.transform")!["layer"]));
        await shell.UndoCommand.ExecuteAsync(null);
        await Until(() => scene.IsSettled && Math.Abs(scene.Selected!.Left - keeper.Left) < 0.01, "the old place");
        Assert.Equal(before, Json(Data(scene, keeper.Id, "rowl.transform")));

        // Who changes their mind changes nothing.
        scene.Begin(Grip.Turn, new(1440, 100));
        scene.Drag(new(1600, 300), 0, other: false);
        scene.Cancel();
        await Settle(scene);
        Assert.Equal(before, Json(Data(scene, keeper.Id, "rowl.transform")));
        Assert.False(shell.UndoCommand.CanExecute(null));
    });

    [Fact]
    public void Steps_with_the_keys_are_one_step_back() => Stage(async (shell, scene) =>
    {
        scene.Step(1);
        scene.Step(1);
        var keeper = scene.Selected!;
        for (var step = 0; step < 5; step++)
        {
            scene.Nudge(10, 0);
            await Settle(scene);
        }
        Assert.Equal("[1130,180]", Json(Data(scene, keeper.Id, "rowl.transform")!["position"]));
        await shell.UndoCommand.ExecuteAsync(null);
        await Until(() => scene.IsSettled && Math.Abs(scene.Selected!.Left - keeper.Left) < 0.01, "the first place");
        Assert.False(shell.UndoCommand.CanExecute(null));

        // Nobody has to wait for the picture.
        for (var step = 0; step < 20; step++)
        {
            scene.Nudge(1, 0);
        }
        await Settle(scene);
        Assert.Equal("[1100,180]", Json(Data(scene, keeper.Id, "rowl.transform")!["position"]));
        await shell.UndoCommand.ExecuteAsync(null);
        await Until(() => scene.IsSettled && Math.Abs(scene.Selected!.Left - keeper.Left) < 0.01, "the first place again");

        scene.Align(-1);
        await Settle(scene);
        Assert.Equal((-1, "[0,180]"), (scene.Side, Json(Data(scene, keeper.Id, "rowl.transform")!["position"])));
        scene.Align(0);
        await Settle(scene);
        Assert.Equal((0, "[600,180]"), (scene.Side, Json(Data(scene, keeper.Id, "rowl.transform")!["position"])));
        scene.Fill();
        await Settle(scene);
        var all = Data(scene, keeper.Id, "rowl.transform")!;
        Assert.Equal(("[0,0]", $"[{scene.Game.Width},{scene.Game.Height}]"), (Json(all["position"]), Json(all["size"])));
    });

    [Fact]
    public void The_box_of_the_texts_gets_another_size() => Stage(async (_, scene) =>
    {
        var box = scene.Things[^1];
        scene.Select(box.Id);
        // It cannot be turned, and every edge can be moved.
        Assert.Equal(8, scene.Grips.Count);
        Assert.DoesNotContain(Grip.Turn, scene.Grips);
        scene.Begin(new Grip(GripKind.Size, 1, 0), new(box.Right, 900));
        scene.Drag(new(box.Right - 400, 950), 0, other: false);
        scene.End();
        await Settle(scene);
        Assert.Equal("[1200,220]", Json(Data(scene, box.Id, "rowl.transform")!["size"]));
        Assert.Equal("[160,800]", Json(Data(scene, box.Id, "rowl.transform")!["position"]));
        Assert.Equal(1360, scene.Selected!.Right, 0.5);
    });

    [Fact]
    public void Characters_keep_their_shape_and_change_their_face() => Stage(async (_, scene) =>
    {
        var keeper = scene.Things[1];
        scene.Select(keeper.Id);
        Assert.Equal(5, scene.Grips.Count);
        scene.Begin(new Grip(GripKind.Size, -1, -1), new(keeper.Left, keeper.Top));
        scene.Drag(new(keeper.Left + 360, keeper.Top + 450), 0, other: true);
        scene.End();
        await Settle(scene);
        Assert.Equal("[360,450]", Json(Data(scene, keeper.Id, "rowl.transform")!["size"]));
        Assert.Equal("[1440,630]", Json(Data(scene, keeper.Id, "rowl.transform")!["position"]));

        // At the second line they look worried, and they stay so until another face is asked for.
        Assert.Equal((0, "sakin"), (scene.Moment, scene.Expression));
        scene.GoTo(1);
        await Settle(scene);
        Assert.Equal("endişeli", scene.Expression);
        scene.Express("kızgın");
        await Until(() => scene.IsSettled && scene.Expression == "kızgın", "another face");
        var says = Data(scene, scene.Things[^1].Id, "rowl.dialogue")!;
        Assert.Equal("kızgın", (string?)says["lines"]![1]!["expression"]);
    });

    [Fact]
    public void The_line_that_is_written_is_seen() => Stage(async (shell, scene) =>
    {
        var script = (ScriptViewModel)shell.Panels!.Get(BuiltInPanels.Script);
        await Until(() => script.Rows.Count > 3, "the text");
        var pictures = new List<int>();
        scene.PictureReady += (_, _, pixels) =>
        {
            var sum = new HashCode();
            sum.AddBytes(pixels.Span);
            pictures.Add(sum.ToHashCode());
        };
        script.Current = script.Rows[3];
        await Until(() => scene.Moment == 2 && scene.IsSettled, "the third line");
        script.Current = script.Rows[1];
        await Until(() => scene.Moment == 0 && scene.IsSettled, "the first line");
        Assert.NotEqual(pictures[0], pictures[^1]);

        // The small pictures come when nothing else is to be done.
        var small = 0;
        foreach (var moment in scene.Moments)
        {
            scene.WantSmall(moment.Key, 32, 18, pixels => small += pixels.Length);
        }
        await Until(() => small == scene.Moments.Count * 32 * 18 * 4, "the small pictures");
    });

    [Fact]
    public void A_place_to_click_is_put_into_the_picture() => Stage(async (shell, scene) =>
    {
        var before = scene.Things.Count;
        Assert.Empty(scene.Spots);
        scene.New().Single(one => one.Icon == "Hotspot").Run!();
        await Until(() => scene.IsSettled && scene.Things.Count == before + 1 && scene.Selected is not null, "a place");
        var place = Assert.Single(scene.Spots);
        Assert.Equal(place.Id, scene.Selected!.Id);
        // It has no image, and still it can be taken hold of.
        Assert.Equal((768, 378, 384, 324), (Math.Round(place.Left), Math.Round(place.Top), Math.Round(place.Area.Width), Math.Round(place.Area.Height)));
        Assert.Contains(place, scene.At(place.Middle));
        Assert.True(scene.Grips.Count >= 8);
        // The map of the story shows it as a way that can be drawn to a scene.
        var id = shell.Services!.Selection.Scene!;
        var flow = await shell.Services!.Project.FlowAsync();
        var option = Assert.Single(flow.Scenes.Single(one => one.Id == id).Options, one => one.To is null && string.IsNullOrEmpty(one.Text));
        var other = flow.Scenes.First(one => one.Id != id).Id;
        var written = (JsonObject)(await shell.Services!.Project.WrittenAsync(id))!;
        var script = new SceneScript(written);
        script.Lead(option.Id, other);
        script.Condition(option.Id, "true", join: false);
        Assert.Contains(script.Around(), one => one.Icon == "Hotspot");
        Assert.Equal((other, "true"), (Data()["to"]!.GetValue<string>(), Data()["when"]!.GetValue<string>()));
        script.Remove(option.Id);
        Assert.DoesNotContain(script.Around(), one => one.Icon == "Hotspot");

        JsonObject Data() => written["objects"]!.AsArray().SelectMany(item => item!["components"]!.AsArray())
            .Single(part => part!["id"]!.GetValue<string>() == option.Id)!["data"]!.AsObject();
    });

    [Fact]
    public void Rain_is_everywhere_and_stands_in_nobodys_way() => Stage(async (shell, scene) =>
    {
        var before = scene.Things.Count;
        var middle = new Spot(960, 200);
        var under = scene.At(middle).Select(one => one.Id).ToList();
        scene.New().Single(one => one.Icon == "Snow").Run!();
        await Until(() => scene.IsSettled && scene.Things.Count == before + 1 && scene.Selected is not null, "the rain");
        var rain = scene.Selected!;
        Assert.Equal((0, 0, 1920, 1080), (rain.Area.X, rain.Area.Y, rain.Area.Width, rain.Area.Height));
        // A click still takes what is behind it.
        Assert.Equal(under, scene.At(middle).Select(one => one.Id));
        var made = (await shell.Services!.Project.SceneAsync(shell.Services.Selection.Scene!)).Objects.Single(one => one.Id == rain.Id);
        Assert.Equal(["rowl.transform", "rowl.sprite", "rowl.particles"], made.Components.Select(one => one.Type));
        Assert.Contains(new SceneScript((JsonObject)(await shell.Services.Project.WrittenAsync(shell.Services.Selection.Scene!))!).Around(), one => one.Icon == "Snow");
    });

    [Fact]
    public void New_things_come_into_the_picture() => Stage(async (shell, scene) =>
    {
        var before = scene.Things.Count;
        scene.New().Single(one => one.Name.StartsWith("Karakter", StringComparison.Ordinal)).Run!();
        await Until(() => scene.IsSettled && scene.Things.Count == before + 1 && scene.Selected is not null, "a character");
        var twin = scene.Selected!;
        // They stand on the lower edge, in the middle, in front of the other images and behind the texts.
        Assert.Equal((0, 1080), (scene.Side, Math.Round(twin.Bottom)));
        Assert.Equal(before - 1, scene.Things.ToList().IndexOf(twin));
        Assert.True(twin.IsVisible && twin.Left > 0 && twin.Top > 0);

        scene.New()[0].Run!();
        await Until(() => asked is not null, "the images");
        Assert.NotEmpty(asked!.Items);
        asked.Query = asked.Items[^1].Name;
        asked.Items[0].Run();
        await Until(() => scene.IsSettled && scene.Things.Count == before + 2 && scene.Selected is { } now && now.Id != twin.Id, "an image");
        var image = scene.Selected!;
        Assert.True(image.Left >= -0.5 && image.Top >= -0.5 && image.Right <= 1920.5 && image.Bottom <= 1080.5);

        // Back behind the twin, and in front of it again.
        int Place(string id) => scene.Things.ToList().FindIndex(one => one.Id == id);
        Assert.True(Place(image.Id) > Place(twin.Id));
        scene.Do("move-down");
        await Until(() => scene.IsSettled && Place(image.Id) < Place(twin.Id), "behind it");
        scene.Do("move-up");
        await Until(() => scene.IsSettled && Place(image.Id) > Place(twin.Id), "in front of it");

        // A copy lies beside it, and all of it can be taken away.
        scene.Select(twin.Id);
        scene.Do("duplicate");
        await Until(() => scene.IsSettled && scene.Things.Count == before + 3 && scene.Selected is { } now && now.Id != twin.Id, "a copy");
        Assert.Equal(twin.Left + 24, scene.Selected!.Left, 0.01);
        var text = await scene.CopyAsync();
        scene.Do("remove");
        await Until(() => scene.IsSettled && scene.Things.Count == before + 2, "one less");
        Assert.Null(scene.Selected);
        await scene.PasteAsync(text);
        await Until(() => scene.IsSettled && scene.Things.Count == before + 3, "it again");
        await scene.PasteAsync("bir metin");
        Assert.Equal("Panoda yapıştırılacak nesne yok.", scene.Notice);
        await shell.UndoCommand.ExecuteAsync(null);
        await Until(() => scene.IsSettled && scene.Things.Count == before + 2, "nothing pasted");
    });
}
