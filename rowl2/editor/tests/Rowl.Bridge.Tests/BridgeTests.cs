// SPDX-License-Identifier: FSL-1.1-MIT
using System.Text;
using System.Text.Json;
using Rowl.Tests;

// A breakdown concerns every project of the process.
[assembly: CollectionBehavior(DisableTestParallelization = true)]

namespace Rowl.Bridge.Tests;

public sealed class BridgeTests : IDisposable
{
    private readonly GameFolder game = new();

    public void Dispose()
    {
        Engine.Shutdown();
        game.Dispose();
    }

    private static BridgeError Fails(Action work) => Assert.Throws<BridgeException>(work).Code;

    private static string Title(EngineProject project)
    {
        using var outline = JsonDocument.Parse(project.Outline());
        return outline.RootElement.GetProperty("scenes")[0].GetProperty("title").GetString()!;
    }

    [Fact]
    public void Numbers_are_the_same_on_both_sides()
    {
        var engine = Enum.GetValues<RowlStatus>().Where(status => status != RowlStatus.Ok);
        Assert.Equal(engine.Select(status => (status.ToString(), (int)status)),
            Enum.GetValues<BridgeError>().Select(error => (error.ToString(), (int)error)));
    }

    [Fact]
    public void A_project_is_read_and_changed()
    {
        using var project = EngineProject.Open(game.Folder);
        Assert.Equal("Bahçe", Title(project));
        project.Set(GameFolder.Scene, "/title", "\"Avlu\"", join: false);
        Assert.Equal("Avlu", Title(project));
        Assert.Equal((1, 0), project.Steps());
        project.Undo();
        Assert.Equal("Bahçe", Title(project));
        project.Redo();
        Assert.Equal((1, 0), project.Steps());
        Assert.Equal("[]", Encoding.UTF8.GetString(project.Problems()));
        Assert.Contains("Diyalog", Encoding.UTF8.GetString(project.Scene(GameFolder.Scene)), StringComparison.Ordinal);
        Assert.Contains("\"fields\"", Encoding.UTF8.GetString(project.Component(GameFolder.Dialogue)), StringComparison.Ordinal);
    }

    [Fact]
    public void Everything_else_is_done_with_words()
    {
        using var project = EngineProject.Open(game.Folder);
        using var done = JsonDocument.Parse(project.Run("""{"do": "add_chapter", "title": "İki \"tırnak\""}"""));
        var chapter = done.RootElement.GetProperty("made")[0].GetString();
        var asked = project.Ask($$"""{"ask": "file", "target": "{{chapter}}"}""");
        using var file = JsonDocument.Parse(asked);
        Assert.Equal("İki \"tırnak\"", file.RootElement.GetProperty("title").GetString());
    }

    [Fact]
    public void A_long_answer_gets_more_room()
    {
        using var project = EngineProject.Open(game.Folder);
        var text = new string('ş', 50_000);
        project.Set(GameFolder.Scene, "/title", JsonSerializer.Serialize(text), join: false);
        Assert.Equal(text, Title(project));
        var error = Assert.Throws<BridgeException>(() => project.Scene(text));
        Assert.Equal(BridgeError.InvalidArgument, error.Code);
        // The words of a mistake may be long too.
        error = Assert.Throws<BridgeException>(() => project.Set(GameFolder.Scene, text, "1", join: false));
        Assert.Equal(BridgeError.NotFound, error.Code);
        Assert.Contains(text, error.Message, StringComparison.Ordinal);
    }

    private const string First = $$"""{"scene": "{{GameFolder.Scene}}"}""";

    [Fact]
    public void Mistakes_have_their_numbers()
    {
        using var project = EngineProject.Open(game.Folder);
        Assert.Equal(BridgeError.InvalidJson, Fails(() => project.Set(GameFolder.Scene, "/title", "", false)));
        Assert.Equal(BridgeError.InvalidJson, Fails(() => project.Set(GameFolder.Scene, "/title", "{", false)));
        Assert.Equal(BridgeError.Refused, Fails(() => project.Set(GameFolder.Scene, "/title", null, false)));
        Assert.Equal(BridgeError.NotFound, Fails(() => project.Set("", "/title", "1", false)));
        Assert.Equal(BridgeError.InvalidArgument, Fails(() => project.Run("""{"do": "dance"}""")));
        Assert.Equal(BridgeError.InvalidJson, Fails(() => project.Ask("")));
        Assert.Equal(BridgeError.NotFound, Fails(() => project.Scene(GameFolder.Object)));
        Assert.Equal(BridgeError.Nothing, Fails(project.Undo));
        Assert.Equal(BridgeError.InvalidArgument, Fails(() => project.Snapshot(First, -1, 5, [])));
        Assert.Equal(BridgeError.BufferTooSmall, Fails(() => project.Snapshot(First, 5, 5, new byte[99])));
        Assert.Equal(BridgeError.File, Fails(() => EngineProject.Open("/nowhere/at/all")));
        project.Dispose();
        project.Dispose();
        Assert.Equal(BridgeError.InvalidHandle, Fails(() => project.Outline()));
    }

    [Fact]
    public void A_game_that_cannot_be_made_is_told()
    {
        using var game = new GameFolder();
        using var project = EngineProject.Open(game.Folder);
        Assert.Contains("\"running\":false", System.Text.Encoding.UTF8.GetString(project.Export("""{"export": "now"}""")), StringComparison.Ordinal);
        Assert.Contains("\"targets\":[\"update\"]", System.Text.Encoding.UTF8.GetString(project.Export("""{"export": "about", "players": "nowhere"}""")), StringComparison.Ordinal);
        Assert.Equal(BridgeError.InvalidJson, Fails(() => project.Export("{")));
        Assert.Equal(BridgeError.InvalidArgument, Fails(() => project.Export("{}")));
        project.Dispose();
        Assert.Equal(BridgeError.InvalidHandle, Fails(() => project.Export("""{"export": "now"}""")));
    }

    [Fact]
    public void A_picture_is_drawn_into_the_given_memory()
    {
        using var project = EngineProject.Open(game.Folder);
        var pixels = new byte[(64 * 36 * 4) + 4];
        project.Snapshot(First, 64, 36, pixels);
        Assert.Equal(255, pixels[3]);
        Assert.True(pixels.AsSpan(0, 64 * 36 * 4).IndexOfAnyExcept((byte)0, (byte)255) >= 0);
        Assert.Equal([0, 0, 0, 0], pixels[^4..]);
        using var about = JsonDocument.Parse(project.SnapshotAbout());
        Assert.Equal(0, about.RootElement.GetProperty("problems").GetArrayLength());
        Assert.Equal(GameFolder.Object, about.RootElement.GetProperty("objects")[0].GetProperty("id").GetString());
    }

    [Fact]
    public void The_editor_survives_a_breakdown()
    {
        var project = EngineProject.Open(game.Folder);
        using var listening = project.Subscribe(_ => { });
        var error = Assert.Throws<BridgeException>(Engine.BreakDown);
        Assert.Equal((BridgeError.Panic, "the engine broke down: on purpose"), (error.Code, error.Message));
        Assert.Equal(BridgeError.Panic, Fails(() => project.Outline()));
        Assert.Equal(BridgeError.Panic, Fails(() => EngineProject.Open(game.Folder)));
        Engine.Shutdown();
        Assert.Equal(BridgeError.InvalidHandle, Fails(() => project.Outline()));
        project.Dispose();
        using var again = EngineProject.Open(game.Folder);
        Assert.Equal("Bahçe", Title(again));
    }

    [Fact]
    public void Listeners_are_told_and_may_ask()
    {
        using var project = EngineProject.Open(game.Folder);
        var heard = new List<(EngineEvent, string)>();
        var listening = project.Subscribe(what => heard.Add((what, Title(project))));
        project.Set(GameFolder.Scene, "/title", "\"Avlu\"", join: false);
        project.Undo();
        game.SceneText = game.SceneText.Replace("Bahçe", "Dam", StringComparison.Ordinal);
        Assert.True(project.Refresh());
        Assert.False(project.Refresh());
        Assert.Equal(
            [
                (new(EngineEventKind.Changed, GameFolder.Scene), "Avlu"),
                (new(EngineEventKind.Changed, GameFolder.Scene), "Bahçe"),
                (new(EngineEventKind.Refreshed, ""), "Dam"),
            ], heard);
        listening.Dispose();
        listening.Dispose();
        project.Set(GameFolder.Scene, "/title", "\"Avlu\"", join: false);
        Assert.Equal(3, heard.Count);
    }

    [Fact]
    public void What_a_listener_throws_stays_here()
    {
        using var project = EngineProject.Open(game.Folder);
        var failed = new List<string>();
        Action<Exception> note = error => failed.Add(error.Message);
        EngineProject.ListenerFailed += note;
        using var listening = project.Subscribe(_ => throw new InvalidOperationException("on purpose"));
        project.Set(GameFolder.Scene, "/title", "\"Avlu\"", join: false);
        EngineProject.ListenerFailed -= note;
        Assert.Equal(["on purpose"], failed);
        Assert.Equal("Avlu", Title(project));
    }

    [Fact]
    public void Nobody_is_called_after_leaving()
    {
        using var project = EngineProject.Open(game.Folder);
        var stop = false;
        var writer = new Thread(() =>
        {
            for (var number = 0; !Volatile.Read(ref stop); number++)
            {
                project.Set(GameFolder.Scene, "/title", $"\"{number}\"", join: true);
            }
        });
        writer.Start();
        var late = 0;
        for (var round = 0; round < 300; round++)
        {
            var left = false;
            var listening = project.Subscribe(_ =>
            {
                Thread.SpinWait(2000);
                if (Volatile.Read(ref left))
                {
                    Interlocked.Increment(ref late);
                }
            });
            Thread.SpinWait(round * 50);
            listening.Dispose();
            Volatile.Write(ref left, true);
        }
        Volatile.Write(ref stop, true);
        writer.Join();
        Assert.Equal(0, late);
    }
}
