// SPDX-License-Identifier: FSL-1.1-MIT
using System.Text.Json.Nodes;
using Rowl.Editor.Core.Commands;
using Rowl.Editor.Core.Models;
using Rowl.Editor.Core.Panels;
using Rowl.Editor.Core.Services;
using Rowl.Editor.Core.Sound;
using Rowl.Editor.Core.ViewModels;
using Rowl.Tests;
using static Rowl.Editor.Core.Tests.InterfaceThread;

namespace Rowl.Editor.Core.Tests;

/// <summary>What the author hears, and how loud it is.</summary>
public sealed class SoundTests : IDisposable
{
    private readonly GameFolder game = new();

    private sealed class NoStore : ITextStore
    {
        public string? Read() => null;

        public void Write(string layout)
        {
        }
    }

    public SoundTests()
    {
        Words.Language = "tr";
        ProjectSession.IsSilent = true;
    }

    public void Dispose() => game.Dispose();

    private void With(Func<ShellViewModel, SoundsViewModel, Task> test) => Run(async () =>
    {
        var registry = new PanelRegistry();
        BuiltInPanels.AddTo(registry);
        using var shell = new ShellViewModel(registry, new NoStore());
        Assert.True(await shell.OpenAsync(game.Folder), shell.Notice);
        shell.Services!.Selection.SelectScene(GameFolder.Scene);
        var sounds = (SoundsViewModel)shell.Panels!.Get(BuiltInPanels.Sounds);
        await Until(() => sounds.IsSettled, "the first answer");
        await test(shell, sounds);
    });

    private static Task Do(ShellViewModel shell, string command) =>
        shell.Services!.Commands.DispatchAsync(new EngineCommand((JsonObject)JsonNode.Parse(command)!));

    private static Task Music(ShellViewModel shell, string asset) => Do(shell, $$$"""
        {"do": "add_component", "object": "{{{GameFolder.Object}}}", "component": {"type": "rowl.music", "data": {"track": "{{{asset}}}"} } }
        """);

    private static async Task<JsonNode?> Setting(ShellViewModel shell, string name)
    {
        var project = shell.Services!.Project;
        return (await project.WrittenAsync((await project.OutlineAsync()).Project!.Id))?["settings"]?[name];
    }

    [Fact]
    public void A_file_is_played_and_measured()
    {
        var (rain, bell) = (game.Sound("rain.wav", 20, 0.5), game.Sound("bell.wav", 0.3, 0.25));
        With(async (shell, sounds) =>
        {
            var room = sounds.Room;
            Assert.Equal(("bell.wav|rain.wav", bell), (string.Join('|', sounds.Files.Select(one => one.Name)), sounds.Current!.Asset));
            await Until(() => sounds.Wave is not null, "what it looks like");
            Assert.Equal((0.3, 0.25, 0.25), (sounds.Wave!.Seconds, sounds.Wave.Peak, sounds.Wave.Mean));
            Assert.InRange(sounds.Wave.Parts.Count, 50, SoundsViewModel.Parts);

            // It ends by itself, and begins from the start again.
            sounds.Toggle();
            Assert.True(room.IsPlaying);
            await Until(() => Math.Abs(room.File.Mean - 0.25) < 0.01, "how loud it is");
            await Until(() => !room.IsPlaying, "its end");
            Assert.Equal((0, null), (room.Seconds, room.Notice));
            await Until(() => room.File.Peak == 0, "silence");

            // Another panel plays another file: it is the one that is seen.
            room.Play(rain, 10);
            Assert.Equal(rain, sounds.Current.Asset);
            await Until(() => room.Seconds > 10.05 && sounds.Wave is { Seconds: 20 }, "the middle of it");
            room.Toggle(rain);
            var there = room.Seconds;
            Assert.True(!room.IsPlaying && there > 10);
            room.Toggle(rain);
            await Until(() => room.Seconds > there, "it goes on there");
            sounds.GoTo(0.1);
            await Until(() => room.Seconds is > 2 and < 5, "another place");
            room.Filter = "telephone";
            await Until(() => room.File.Mean < 0.1, "a telephone lets nothing deep through");
            Assert.Equal("", room.Speakers);
            room.Stop();
            Assert.False(room.IsPlaying);
            await Until(() => room.File.Peak == 0, "silence");

            sounds.Query = "Rai";
            Assert.Equal("rain.wav", Assert.Single(sounds.Files).Name);
        });
    }

    [Fact]
    public void The_end_begins_again_if_it_is_wanted()
    {
        var bell = game.Sound("bell.wav", 0.2, 0.25);
        With(async (_, sounds) =>
        {
            sounds.Room.Loops = true;
            sounds.Room.Play(bell);
            await Task.Delay(700);
            Assert.True(sounds.Room is { IsPlaying: true, Seconds: < 0.3 });
            sounds.Room.Loops = false;
            await Until(() => !sounds.Room.IsPlaying, "its last end");
        });
    }

    [Fact]
    public void What_cannot_be_played_is_told()
    {
        var folder = Path.Combine(game.Folder, "assets", "audio");
        Directory.CreateDirectory(folder);
        File.WriteAllText(Path.Combine(folder, "broken.wav"), "nothing");
        With(async (_, sounds) =>
        {
            await Until(() => sounds.IsBroken, "it is broken");
            Assert.Null(sounds.Wave);
            sounds.Toggle();
            await Until(() => !sounds.Room.IsPlaying, "nobody waits for it for ever");
            Assert.Equal(Words.Get("Sound.Failed"), sounds.Room.Notice);
        });
    }

    [Fact]
    public void The_mixer_is_heard_at_once_and_written_when_it_is_let_go()
    {
        var rain = game.Sound("rain.wav", 60, 0.5);
        With(async (shell, sounds) =>
        {
            var room = sounds.Room;
            sounds.ToggleScene();
            await Until(() => room.Scene is null && room.Notice is not null, "nothing plays there");
            await Music(shell, rain);
            sounds.ToggleScene();
            Assert.Equal(GameFolder.Scene, room.Scene);
            async Task Loud(double level) => await Until(() => Math.Abs(room.Of("music").Mean - level) < 0.01, $"the music at {level}");
            await Loud(0.5);
            Assert.Null(room.Notice);

            var music = sounds.Strips[0];
            music.Volume.Move(0.5);
            await Loud(0.25);
            Assert.Null(await Setting(shell, "volume_music"));
            music.Volume.Leave();
            await Until(() => sounds.IsSettled && music.Volume.IsOwn, "it is written");
            Assert.Equal(0.5, (double?)await Setting(shell, "volume_music"));
            Assert.False(music.Volume.IsMoving);

            // Muting is only for whoever listens now.
            music.IsMuted = true;
            await Loud(0);
            music.IsMuted = false;
            sounds.Strips[1].IsAlone = true;
            await Loud(0);
            music.IsAlone = true;
            await Loud(0.25);
            (music.IsAlone, sounds.Strips[1].IsAlone) = (false, false);
            Assert.Equal(0.5, (double?)await Setting(shell, "volume_music"));

            // Everything together is as loud as that and the main volume.
            sounds.Strips[^1].Volume.Move(0.5);
            await Until(() => Math.Abs(room.Of("all").Mean - 0.125) < 0.01, "all of it");
            sounds.Strips[^1].Volume.Leave();

            // What was taken back is heard again too.
            await Until(() => sounds.IsSettled && sounds.Strips[^1].Volume.IsOwn, "it is written");
            await shell.UndoCommand.ExecuteAsync(null);
            await shell.UndoCommand.ExecuteAsync(null);
            await Until(() => sounds.IsSettled && music.Volume is { IsOwn: false, Value: 1 }, "as usual");
            await Loud(0.5);

            // Somebody who plays a file does not hear the scene below it.
            room.Play(rain);
            Assert.Null(room.Scene);
            await Loud(0);
            await Until(() => Math.Abs(room.File.Mean - 0.5) < 0.01, "the file as it is");
        });
    }

    [Fact]
    public void Speech_makes_the_music_quieter_as_the_author_wants() => With(async (shell, sounds) =>
    {
        var (to, down) = (sounds.Duck[0], sounds.Duck[1]);
        Assert.Equal((0.5, 0.15, 0.5), (to.Value, down.Value, sounds.Duck[2].Value));
        to.Move(0.2);
        to.Leave();
        down.Move(9);
        down.Leave();
        await Until(() => sounds.IsSettled && to.IsOwn && down.IsOwn, "both are written");
        Assert.Equal((0.2, 3.0), ((double?)await Setting(shell, "duck"), (double?)await Setting(shell, "duck_down")));
        to.Clear();
        await Until(() => sounds.IsSettled && !to.IsOwn, "as usual");
        Assert.Equal((0.5, null), (to.Value, await Setting(shell, "duck")));
        to.Clear();
        to.Leave();
        Assert.True(sounds.IsSettled);
    });

    [Fact]
    public void Files_come_in_and_other_panels_play_them() => With(async (shell, sounds) =>
    {
        Assert.True(sounds.IsEmpty);
        var outside = Directory.CreateTempSubdirectory("rowl-outside-").FullName;
        try
        {
            using var other = new GameFolder();
            other.Sound("gök.wav", 5, 0.5);
            var file = Path.Combine(outside, "gök.wav");
            File.Move(Path.Combine(other.Folder, "assets", "audio", "gök.wav"), file);
            await sounds.ImportAsync([file]);
        }
        finally
        {
            Directory.Delete(outside, recursive: true);
        }
        await Until(() => sounds is { IsSettled: true, IsEmpty: false, Wave: not null }, "it is there");
        var asset = sounds.Current!.Asset;

        var assets = (AssetsViewModel)shell.Panels!.Get(BuiltInPanels.Assets);
        var tile = new AssetTile(asset, "gök.wav", "audio", 0, 0);
        Assert.True(assets.Hear(tile));
        Assert.True(sounds.Room.IsPlaying);
        Assert.True(assets.Hear(tile));
        Assert.False(sounds.Room.IsPlaying);
        Assert.False(assets.Hear(tile with { Kind = "image" }));

        await Music(shell, asset);
        shell.Services!.Selection.SelectObject(GameFolder.Object);
        var inspector = (InspectorViewModel)shell.Panels.Get(BuiltInPanels.Inspector);
        await Until(() => inspector.Components.SelectMany(one => one.Fields).Any(field => field.Sound is not null), "the field with it");
        var (room, heard) = inspector.Components.SelectMany(one => one.Fields).Select(field => field.Sound).First(one => one is not null)!.Value;
        Assert.Equal((sounds.Room, asset), (room, heard));
    });

    [Fact]
    public void Decibels_are_what_everybody_calls_them()
    {
        Assert.Equal(0, Level.Decibels(1));
        Assert.Equal(-6.02, Level.Decibels(0.5), 2);
        Assert.Equal((Level.Quietest, Level.Quietest), (Level.Decibels(0), Level.Decibels(0.00001)));
        Assert.False(new Level(1, 1, 0, 0).IsTooLoud);
        Assert.True(new Level(0, 1.01, 0, 0).IsTooLoud);
    }
}
