// SPDX-License-Identifier: FSL-1.1-MIT
using System.Text.Json.Nodes;
using Rowl.Editor.Core.Commands;
using Rowl.Editor.Core.Motion;
using Rowl.Editor.Core.Panels;
using Rowl.Editor.Core.Services;
using Rowl.Editor.Core.ViewModels;
using Rowl.Tests;
using static Rowl.Editor.Core.Tests.InterfaceThread;

namespace Rowl.Editor.Core.Tests;

/// <summary>What moves in a scene.</summary>
public sealed class MotionTests : IDisposable
{
    private readonly GameFolder game = new();

    private sealed class NoStore : ITextStore
    {
        public string? Read() => null;

        public void Write(string layout)
        {
        }
    }

    public MotionTests() => Words.Language = "tr";

    public void Dispose() => game.Dispose();

    private void With(Func<ShellViewModel, MotionViewModel, Task> test) => Run(async () =>
    {
        var registry = new PanelRegistry();
        BuiltInPanels.AddTo(registry);
        using var shell = new ShellViewModel(registry, new NoStore());
        Assert.True(await shell.OpenAsync(game.Folder), shell.Notice);
        shell.Services!.Selection.SelectScene(GameFolder.Scene);
        shell.Services!.Selection.SelectObject(GameFolder.Object);
        var motion = (MotionViewModel)shell.Panels!.Get(BuiltInPanels.Motion);
        motion.Resize(160, 90);
        await Until(() => motion is { IsSettled: true, Drawn: > 0, Groups.Count: 2 }, "the first picture");
        await test(shell, motion);
    });

    private static MotionGroup Item(MotionViewModel motion) => motion.Groups[1];

    private static Task Settle(MotionViewModel motion) => Until(() => motion.IsSettled, "it is written and seen");

    /// <summary>The keys of a track as they are in the file.</summary>
    private static async Task<string> Keys(ShellViewModel shell, int track = 0)
    {
        var scene = await shell.Services!.Project.WrittenAsync(GameFolder.Scene);
        var part = scene!["objects"]!.AsArray().SelectMany(item => item!["components"]!.AsArray()).Single(one => (string?)one!["type"] == "rowl.animation");
        return string.Join(' ', part!["data"]!["tracks"]![track]!["keys"]!.AsArray().Select(key => $"{key!["at"]}:{key["value"]}"));
    }

    [Fact]
    public void Curves_are_those_of_the_engine()
    {
        // The same numbers as in the tests of the engine.
        foreach (var (name, quarter, late) in new[]
        {
            ("linear", 0.25, 0.75), ("ease_in", 0.0625, 0.5625), ("ease_out", 0.4375, 0.9375), ("ease_in_out", 0.0625, 0.9375),
            ("smooth_step", 0.15625, 0.84375), ("hold", 0, 0),
        })
        {
            Assert.Equal(quarter, Curves.At(name, 0.25), 6);
            Assert.Equal(late, Curves.At(name, 0.75), 6);
        }
        foreach (var name in Curves.Named.Append("bezier(0.25, 0.1, 0.25, 1)"))
        {
            Assert.Equal((0, 1), (Curves.At(name, 0), Curves.At(name, 1)));
            Assert.Equal((0, 1), (Curves.At(name, double.NaN), Curves.At(name, 7)));
        }
        Assert.Equal(0.5, Curves.At("bezier(0.5, 0, 0.5, 1)", 0.5), 5);
        Assert.True(Curves.At("back", 0.7) > 1);
        Assert.Equal((0.25, 0.1, 0.25, 1), Curves.Bezier("bezier(0.25, 0.1, 0.25, 1)"));
        Assert.Null(Curves.Bezier("bezier(2, 0, 0, 1)"));
        Assert.Null(Curves.Bezier("bezier(0, 0, 1)"));
        Assert.Equal("bezier(0, -0.2, 1, 1.5)", Curves.Bezier(-1, -0.2, 3, 1.5));
    }

    [Fact]
    public void A_scene_is_read_as_rows()
    {
        var scene = (JsonObject)JsonNode.Parse("""
            {"objects": [
              {"id": "a", "name": "Geçiş", "components": [
                {"id": "t", "type": "rowl.transition", "data": {"effect": "wipe", "flash": {"duration": 0.5, "intensity": 1}}},
                {"id": "c", "type": "rowl.camera", "data": {"pan_duration": 2, "shake": {"duration": 1, "intensity": 0}}}]},
              {"id": "b", "name": "Ali", "components": [
                {"id": "p", "type": "rowl.transform", "data": {"enter": {"effect": "fade", "duration": 0.4}}},
                {"id": "m", "type": "rowl.animation", "data": {"delay": 1, "speed": 2, "repeat": "again", "tracks": [
                  null, {"channel": "x", "keys": [{"at": 2, "value": 10}, {"at": 0, "value": 0}, "?"]}, {"channel": "opacity", "keys": []}]}}]},
              {"id": "d", "name": "Duran", "components": [{"id": "o", "enabled": false, "type": "rowl.animation", "data": {}}]}
            ]}
            """)!;
        var all = Timeline.Read(scene, null);
        Assert.Equal([null, "b"], all.Select(one => one.Object));
        Assert.Equal([LaneKind.Transition, LaneKind.Flash, LaneKind.Pan], all[0].Lanes.Select(lane => lane.Kind));
        Assert.Equal([1, 0.5, 2], all[0].Lanes.Select(all[0].End));
        var ali = all[1];
        Assert.Equal([LaneKind.Enter, LaneKind.Track, LaneKind.Track], ali.Lanes.Select(lane => lane.Kind));
        var track = ali.Lanes[1];
        Assert.Equal("/data/tracks/1", track.Path);
        Assert.Equal([(1, 0.0), (0, 2.0)], track.Keys.Select(key => (key.At, key.Time)));
        // It waits a second and is twice as fast.
        Assert.Equal((2, 2, 0), (ali.End(track), ali.Inner(track, 2), ali.Inner(track, 0.5)));
        Assert.Equal((5.0, true), ali.ValueSeen(track, 1.5));
        Assert.Equal((5.0, false), ali.ValueSeen(track, 2.5));
        Assert.Equal((0.0, false), ali.ValueSeen(track, 0));
        Assert.Equal((10.0, false), (ali with { Repeat = "once" }).ValueSeen(track, 9));
        Assert.Equal((7.5, false), (ali with { Repeat = "back_and_forth" }).ValueSeen(track, 2.25));
        Assert.Equal(1, ali.Lanes[2].ValueAt(3));
        Assert.Equal(["b", "d"], Timeline.Read(scene, "d").Skip(1).Select(one => one.Object));
    }

    [Fact]
    public void Keys_stay_in_order()
    {
        var (keys, at) = Timeline.With(null, 1, 5);
        (keys, at) = Timeline.With(keys, 0, 3, "back");
        Assert.Equal(0, at);
        keys[0]!["later"] = "kept";
        (keys, at) = Timeline.Moved(keys, 0, 2.00049, 7);
        Assert.Equal(1, at);
        Assert.Equal("""[{"at":1,"value":5},{"at":2,"value":7,"easing":"back","later":"kept"}]""", keys.ToJsonString());
        Assert.Equal(0, Timeline.Moved(keys, 1, -4, 7).At);
    }

    [Fact]
    public void A_track_is_made_and_its_keys_are_moved() => With(async (shell, motion) =>
    {
        Assert.Empty(Item(motion).Lanes);
        motion.AddTrack(Item(motion), "x");
        await Until(() => motion.IsSettled && (motion.Lane is not null || motion.Notice is not null), "the track");
        Assert.Null(motion.Notice);
        Assert.Equal("0:0 1:0", await Keys(shell));
        Assert.Equal(1, motion.Key);
        // Its values are below it.
        Assert.Equal(["/at", "/value", "/easing"], motion.Fields.Select(field => field.Path[field.Path.LastIndexOf('/')..]));
        motion.Fields[1].Text = "80";
        await Until(() => motion.IsSettled && Item(motion).Lanes[0].Keys[1].Value == 80, "the value");

        // While it is dragged nothing is written, and it may go past others.
        motion.GoTo(0.5);
        motion.AddKey();
        await Until(() => motion.IsSettled && Item(motion).Lanes[0].Keys.Count == 3, "a key between");
        Assert.Equal(1, motion.Key);
        Assert.Equal("0:0 0.5:40 1:80", await Keys(shell));
        var drawn = motion.Drawn;
        motion.Move(1.5);
        motion.Move(1.75);
        Assert.Equal((2, true), (motion.Key!.Value, motion.IsHeld));
        Assert.Equal([0, 1, 1.75], Item(motion).Lanes[0].Keys.Select(key => key.Time));
        await Until(() => motion.Drawn > drawn, "it is seen");
        Assert.Equal("0:0 0.5:40 1:80", await Keys(shell));
        motion.Leave(keep: false);
        await Settle(motion);
        Assert.Equal((1, false), (motion.Key!.Value, motion.IsHeld));
        Assert.Equal([0, 0.5, 1], Item(motion).Lanes[0].Keys.Select(key => key.Time));

        motion.Move(1.75, 12);
        motion.Leave(keep: true);
        await Settle(motion);
        Assert.Equal("0:0 1:80 1.75:12", await Keys(shell));
        Assert.Equal(2, motion.Key);

        // Whoever does not wait goes on with the same key, wherever it is by now.
        motion.Move(0.5);
        motion.Leave(keep: true);
        Assert.Equal(1, motion.Key);
        motion.Move(1.2);
        motion.Leave(keep: true);
        Assert.Equal(2, motion.Key);
        await Settle(motion);
        Assert.Equal("0:0 1:80 1.2:12", await Keys(shell));
        await shell.UndoCommand.ExecuteAsync(null);
        await shell.UndoCommand.ExecuteAsync(null);

        // One step back for one drag.
        await shell.UndoCommand.ExecuteAsync(null);
        await Settle(motion);
        Assert.Equal("0:0 0.5:40 1:80", await Keys(shell));
        motion.Select(motion.Lane, 0);
        motion.Do("remove");
        await Settle(motion);
        Assert.Equal("0.5:40 1:80", await Keys(shell));
        Assert.Null(motion.Key);
        motion.Do("remove");
        await Settle(motion);
        Assert.Empty(Item(motion).Lanes);
        Assert.Null(motion.Lane);
    });

    [Fact]
    public void A_ready_animation_moves_the_picture() => With(async (shell, motion) =>
    {
        byte[] last = [];
        motion.PictureReady += (width, height, pixels) => last = pixels[..(width * height * 4)].ToArray();
        async Task<byte[]> At(double time)
        {
            motion.GoTo(time);
            await Settle(motion);
            return last;
        }
        foreach (var preset in MotionPreset.All)
        {
            motion.Use(Item(motion), preset);
            await Until(() => motion.IsSettled && Item(motion).Lanes.Count == preset.Tracks.Count, preset.Id);
            Assert.Null(motion.Notice);
            Assert.Equal(preset.Repeat, Item(motion).Repeat);
        }
        // The dialogue has no image; what fades is the whole scene.
        motion.Offers(motion.Groups[0]).Single(offer => offer.Name == Words.Get("Motion.Transition")).Run!();
        await Until(() => motion.IsSettled && motion.Groups[0].Lanes.Count == 1, "a transition");
        motion.Offers(motion.Groups[0]).Single(offer => offer.Name == Words.Get("Motion.Flash")).Run!();
        await Until(() => motion.IsSettled && motion.Groups[0].Lanes.Count == 2, "a flash");
        var light = Assert.Single((await shell.Services!.Project.SceneAsync(GameFolder.Scene)).Objects, one => one.Name == Words.Get("Schema.Transition"));
        // Its settings are in the inspector, so it is what is selected now.
        await Until(() => shell.Services.Selection.Object == light.Id, "the light is selected");
        var bright = await At(0);
        Assert.NotEqual(bright, await At(5));
        Assert.Equal(bright, await At(0));

        motion.Select(motion.Groups[0].Lanes[0].Id);
        Assert.Equal("effect duration direction easing color", string.Join(' ', motion.Fields.Select(field => field.Path["/data/".Length..])));
        motion.Stretch(2.5);
        motion.Leave(keep: true);
        await Until(() => motion.IsSettled && motion.Groups[0].Lanes[0].Length == 2.5, "it is longer");
        motion.Bend(Curves.Bezier(0.1, 0, 0.9, 1));
        motion.Leave(keep: true);
        await Until(() => motion.IsSettled && motion.Easing == "bezier(0.1, 0, 0.9, 1)", "it is bent");
        motion.Remove();
        await Until(() => motion.IsSettled && motion.Groups[0].Lanes.Count == 1, "it is gone");
    });

    [Fact]
    public void Time_goes_on_and_ends() => With(async (shell, motion) =>
    {
        motion.AddTrack(Item(motion), "opacity");
        await Until(() => motion.IsSettled && (motion.Lane is not null || motion.Notice is not null), "the track");
        Assert.Null(motion.Notice);
        Assert.Equal(2, motion.Length);
        motion.Step(1);
        Assert.Equal(1, motion.Time);
        motion.Step(1);
        motion.Step(1);
        Assert.Equal(2, motion.Time);
        motion.Step(-1);
        Assert.Equal(1, motion.Time);
        motion.Loops = false;
        motion.GoTo(1.9);
        var drawn = motion.Drawn;
        motion.Play();
        Assert.True(motion.IsPlaying);
        await Until(() => !motion.IsPlaying && motion.IsSettled, "the end");
        Assert.Equal(2, motion.Time);
        Assert.True(motion.Drawn > drawn + 1, $"{motion.Drawn - drawn} pictures");
        // From the beginning again, and over and over.
        motion.Loops = true;
        motion.Play();
        Assert.InRange(motion.Time, 0, 0.5);
        motion.GoTo(1.95);
        await Until(() => motion.Time < 1, "it begins again");
        Assert.True(motion.IsPlaying);
        shell.Services!.Selection.SelectScene(null);
        Assert.False(motion.IsPlaying);
        await Settle(motion);
        Assert.Empty(motion.Groups);
    });

    [Fact]
    public void A_scene_comes_out_of_the_one_before() => With(async (shell, motion) =>
    {
        var project = shell.Services!.Project;
        var other = (await project.FlowAsync()).Scenes.FirstOrDefault(one => one.Next.Any(way => way.To == GameFolder.Scene));
        if (other is null)
        {
            var add = new EngineCommand((JsonObject)JsonNode.Parse($$"""{"do": "add_scene", "chapter": "{{(await project.OutlineAsync()).Chapters[0].Id}}", "title": "Önce"}""")!);
            await shell.Services.Commands.DispatchAsync(add);
            await shell.Services.Commands.DispatchAsync(new EngineCommand((JsonObject)JsonNode.Parse($$"""{"do": "link", "from": "{{add.Made[0]}}", "to": "{{GameFolder.Scene}}"}""")!));
        }
        shell.Services.Selection.SelectScene(null);
        shell.Services.Selection.SelectScene(GameFolder.Scene);
        await Until(() => motion.Before is not null && motion.IsSettled, "the scene before");
        Assert.Contains(motion.Ways, way => way.Id == motion.Before);
        // One that is gone is forgotten.
        await shell.Services.Commands.DispatchAsync(new EngineCommand(new JsonObject { ["do"] = "remove", ["ids"] = new JsonArray(motion.Before) }));
        await Until(() => motion.Before is null && motion.IsSettled, "nothing before");
        Assert.Null(motion.Notice);
    });
}
