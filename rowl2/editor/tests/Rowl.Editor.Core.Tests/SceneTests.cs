// SPDX-License-Identifier: FSL-1.1-MIT
using System.Text.Json.Nodes;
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
        var (way, guides) = Snap.To(moved, new(154, 30), [moved, other], 1000, 800, 6);
        // Its right edge is where the other one begins.
        Assert.Equal(new Spot(150, 30), way);
        Assert.Equal([new Guide(true, 300)], guides);
        (way, guides) = Snap.To(moved, new(-97, -103), [moved, other], 1000, 800, 6);
        Assert.Equal(new Spot(-100, -100), way);
        Assert.Equal(2, guides.Count);
        Assert.Equal(new Spot(77, 33), Snap.To(moved, new(77, 33), [moved, other], 1000, 800, 6).Way);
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

    // --- In a project ---

    [Fact]
    public void Somebody_is_moved_and_comes_back() => Stage(async (shell, scene) =>
    {
        var keeper = scene.Things[1];
        Assert.Equal(["Bekçi"], new[] { scene.NameOf(keeper.Id) });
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
