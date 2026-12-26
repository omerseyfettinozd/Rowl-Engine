// SPDX-License-Identifier: FSL-1.1-MIT
using Rowl.Bridge;
using Rowl.Editor.Core.Commands;
using Rowl.Editor.Core.Panels;
using Rowl.Editor.Core.Services;
using Rowl.Editor.Core.ViewModels;
using Rowl.Tests;
using static Rowl.Editor.Core.Tests.InterfaceThread;

// A breakdown concerns every project of the process.
[assembly: CollectionBehavior(DisableTestParallelization = true)]

namespace Rowl.Editor.Core.Tests;

public sealed class EditorTests : IDisposable
{
    private readonly GameFolder game = new();
    private readonly Store store = new();

    private sealed class Store : ITextStore
    {
        public string? Text { get; set; }

        public string? Read() => Text;

        public void Write(string layout) => Text = layout;
    }

    public void Dispose() => game.Dispose();

    /// <summary>Runs with the project open, as the window does it.</summary>
    private void WithEditor(Func<ShellViewModel, Task> test) => Run(async () =>
    {
        var registry = new PanelRegistry();
        BuiltInPanels.AddTo(registry);
        using var shell = new ShellViewModel(registry, store);
        Assert.True(await shell.OpenAsync(game.Folder), shell.Notice);
        await test(shell);
    });

    private static T Panel<T>(ShellViewModel shell, string id) => (T)shell.Panels!.Get(id);

    /// <summary>The inspector with the dialogue in it.</summary>
    private static async Task<InspectorViewModel> Inspect(ShellViewModel shell)
    {
        _ = Panel<ScenesViewModel>(shell, BuiltInPanels.Scenes);
        var objects = Panel<ObjectsViewModel>(shell, BuiltInPanels.Objects);
        var inspector = Panel<InspectorViewModel>(shell, BuiltInPanels.Inspector);
        await Until(() => objects.Rows.Count == 1, "objects");
        objects.Selected = objects.Rows[0];
        await Until(() => inspector.Components.Count == 3, "components");
        Open(inspector);
        return inspector;
    }

    private static FieldViewModel Field(InspectorViewModel inspector, string label) =>
        inspector.Components.SelectMany(component => component.Fields).First(field => field.Name == label);

    /// <summary>Opens every heading.</summary>
    private static void Open(InspectorViewModel inspector)
    {
        while (inspector.Components.SelectMany(component => component.Fields).FirstOrDefault(field => field is { IsHeading: true, IsOpen: false }) is { } closed)
        {
            closed.Toggle();
        }
    }

    [Fact]
    public void One_line_changes_and_nothing_else() => WithEditor(async shell =>
    {
        Words.Language = "tr";
        var before = game.SceneText;
        var line = Field(await Inspect(shell), "1. Metin");
        Assert.Equal((FieldKind.LongText, "Merhaba."), (line.Kind, line.Text));
        line.Text = "Günaydın \"canım\"\n🙂";
        var after = before.Replace("Merhaba.", "Günaydın \\\"canım\\\"\\n🙂", StringComparison.Ordinal);
        await Until(() => game.SceneText == after, "the file");
        await Until(() => shell.UndoCommand.CanExecute(null), "undo");
        await shell.UndoCommand.ExecuteAsync(null);
        Assert.Equal(before, game.SceneText);
        await Until(() => line.Text == "Merhaba.", "the old text");
        Assert.False(shell.UndoCommand.CanExecute(null));
        await shell.RedoCommand.ExecuteAsync(null);
        Assert.Equal(after, game.SceneText);
    });

    [Fact]
    public void Writing_is_one_step_until_the_author_goes_away() => WithEditor(async shell =>
    {
        Words.Language = "tr";
        var line = Field(await Inspect(shell), "2. Metin");
        foreach (var text in new[] { "N", "Ne", "Ne h", "Ne haber?" })
        {
            line.Text = text;
            await Task.Delay(5);
        }
        await Until(() => game.SceneText.Contains("Ne haber?", StringComparison.Ordinal), "the last letter");
        line.Leave();
        line.Text = "İyi mi?";
        await Until(() => game.SceneText.Contains("İyi mi?", StringComparison.Ordinal), "the second step");
        await Until(() => shell.UndoCommand.CanExecute(null), "undo");
        await shell.UndoCommand.ExecuteAsync(null);
        Assert.Contains("Ne haber?", game.SceneText, StringComparison.Ordinal);
        await shell.UndoCommand.ExecuteAsync(null);
        Assert.Contains("Nasılsın?", game.SceneText, StringComparison.Ordinal);
        Assert.False(shell.UndoCommand.CanExecute(null));
    });

    [Fact]
    public void Values_of_every_kind_are_written_as_they_are() => WithEditor(async shell =>
    {
        Words.Language = "tr";
        var inspector = await Inspect(shell);
        var speed = Field(inspector, "Yazı hızı");
        Assert.Equal((FieldKind.Number, "30"), (speed.Kind, speed.Text));
        speed.Text = "12,5";
        var letters = Field(inspector, "Harf harf yaz");
        Assert.True(letters.IsOn);
        letters.IsOn = false;
        var layer = Field(inspector, "Katman");
        layer.Text = "4";
        // Something inside of a value that was not there at all.
        Field(inspector, "Perde").Text = "2";
        var effect = Field(inspector, "Efekt");
        Assert.Contains(new FieldChoice("fade", "Belirme"), effect.Choices);
        effect.Text = "fade";
        await Until(() => game.SceneText.Contains("\"fade\"", StringComparison.Ordinal), "the effect");
        var text = game.SceneText;
        foreach (var part in new[] { "\"text_speed\": 12.5", "\"typewriter_enabled\": false", "\"layer\": 4", "\"pitch\": 2" })
        {
            Assert.Contains(part, text, StringComparison.Ordinal);
        }
        Assert.Equal((FieldKind.Pair, "40", "250"), (Field(inspector, "Konum").Kind, Field(inspector, "Konum").Text, Field(inspector, "Konum").Second));
        Assert.DoesNotContain(inspector.Components.SelectMany(one => one.Fields), field => field.Name.Contains("kimliği", StringComparison.Ordinal));
        // Nobody lost the field they were in.
        Assert.Same(speed, Field(inspector, "Yazı hızı"));
    });

    [Fact]
    public void What_does_not_fit_is_told_and_stays_in_the_field() => WithEditor(async shell =>
    {
        Words.Language = "tr";
        var inspector = await Inspect(shell);
        var before = game.SceneText;
        var speed = Field(inspector, "Yazı hızı");
        speed.Text = "hızlı";
        Assert.Equal("Bir sayı yaz", speed.Error);
        var layer = Field(inspector, "Katman");
        layer.Text = "1.5";
        Assert.Equal("Tam sayı yaz", layer.Error);
        Assert.Equal(before, game.SceneText);
        // A change elsewhere does not take away what is being written.
        Field(inspector, "Konuşan").Text = "Can";
        await Until(() => game.SceneText.Contains("\"Can\"", StringComparison.Ordinal), "the other change");
        await Task.Delay(50);
        Assert.Equal(("hızlı", "1.5"), (speed.Text, layer.Text));
        speed.Text = "-";
        speed.Text = "7";
        await Until(() => game.SceneText.Contains("\"text_speed\": 7", StringComparison.Ordinal), "the number");
        await Until(() => speed.Error is null, "no mistake");
    });

    /// <summary>The speed of the dialogue as it is written in the file, if it is there.</summary>
    private string? Speed() => game.SceneText.Split("\"text_speed\":") is [_, var rest]
        ? rest.Split(',', '}', '\n')[0].Trim() : null;

    [Fact]
    public void A_number_can_be_written_letter_by_letter() => WithEditor(async shell =>
    {
        Words.Language = "tr";
        var speed = Field(await Inspect(shell), "Yazı hızı");
        foreach (var (text, json) in new[] { ("1", "1"), ("10", "10"), ("10.", "10"), ("10.0", "10"), ("10.05", "10.05") })
        {
            speed.Text = text;
            await Until(() => Speed() == json, json);
            await Task.Delay(30);
            Assert.Equal((text, null), (speed.Text, speed.Error));
        }
        speed.Text = "1e-05";
        await Until(() => Speed() != "10.05", "a small number");
        Assert.Null(speed.Error);
    });

    [Fact]
    public void A_mistake_right_after_a_number_stays() => WithEditor(async shell =>
    {
        Words.Language = "tr";
        var speed = Field(await Inspect(shell), "Yazı hızı");
        speed.Text = "1";
        speed.Text = "1a";
        await Until(() => Speed() == "1", "the number");
        await Task.Delay(50);
        Assert.Equal(("1a", "Bir sayı yaz"), (speed.Text, speed.Error));
    });

    /// <summary>Holds every command back until it is let go.</summary>
    private sealed class SlowCommands(ICommandBus real) : ICommandBus
    {
        public TaskCompletionSource Go { get; } = new();

        public List<string?> Sent { get; } = [];

        public async Task DispatchAsync(IEditorCommand command)
        {
            Sent.Add(((SetFieldCommand)command).Json);
            await Go.Task;
            await real.DispatchAsync(command);
        }

        public Task UndoAsync() => real.UndoAsync();

        public Task RedoAsync() => real.RedoAsync();
    }

    [Theory]
    [InlineData(true)]
    [InlineData(false)]
    public void What_waits_is_sent_unless_it_could_meet_another_row(bool rows) => Run(async () =>
    {
        Words.Language = "tr";
        var events = new EventBus();
        using var session = await ProjectSession.OpenAsync(game.Folder, events);
        var slow = new SlowCommands(session);
        var selection = new SelectionService(events);
        using var inspector = new InspectorViewModel(new EditorServices(session, slow, events, selection));
        selection.SelectScene(GameFolder.Scene);
        selection.SelectObject(GameFolder.Object);
        await Until(() => inspector.Components.Count == 3, "components");
        var line = Field(inspector, "1. Metin");
        line.Text = "a";
        line.Text = "ab";
        if (rows)
        {
            await session.DispatchAsync(new SetFieldCommand(GameFolder.Dialogue, "/data/lines/0", null));
        }
        else
        {
            selection.SelectObject(null);
        }
        await Until(() => !inspector.Components.SelectMany(component => component.Fields).Contains(line), "other fields");
        slow.Go.SetResult();
        await Task.Delay(100);
        Assert.Equal(rows ? ["\"a\""] : ["\"a\"", "\"ab\""], slow.Sent);
    });

    [Fact]
    public void The_last_project_that_was_chosen_is_opened() => WithEditor(async shell =>
    {
        using var other = new GameFolder();
        var first = shell.OpenAsync(game.Folder);
        var second = shell.OpenAsync(other.Folder);
        Assert.False(await first);
        Assert.True(await second);
        var line = Field(await Inspect(shell), "1. Metin");
        line.Text = "Burada";
        await Until(() => other.SceneText.Contains("Burada", StringComparison.Ordinal), "the change");
        Assert.DoesNotContain("Burada", game.SceneText, StringComparison.Ordinal);
    });

    [Fact]
    public void A_breakdown_does_not_end_other_projects() => Run(async () =>
    {
        using var other = new GameFolder();
        using var one = await ProjectSession.OpenAsync(game.Folder, new EventBus());
        using var two = await ProjectSession.OpenAsync(other.Folder, new EventBus());
        Assert.Throws<BridgeException>(Engine.BreakDown);
        await Assert.ThrowsAsync<BridgeException>(one.OutlineAsync);
        await one.OutlineAsync();
        await Assert.ThrowsAsync<BridgeException>(two.OutlineAsync);
        await two.OutlineAsync();
        await one.OutlineAsync();
    });

    [Fact]
    public void Changes_of_other_programs_are_seen_on_return() => WithEditor(async shell =>
    {
        Words.Language = "tr";
        var line = Field(await Inspect(shell), "1. Metin");
        var scenes = Panel<ScenesViewModel>(shell, BuiltInPanels.Scenes);
        game.SceneText = game.SceneText.Replace("Merhaba.", "Selam.", StringComparison.Ordinal)
            .Replace("Bahçe", "Avlu", StringComparison.Ordinal);
        await shell.ReturnAsync();
        await Until(() => line.Text == "Selam." && scenes.Selected?.Name == "Avlu", "the changes");
        Assert.Equal(GameFolder.Object, Panel<ObjectsViewModel>(shell, BuiltInPanels.Objects).Selected?.Id);
        // What cannot be read is told.
        var issues = Panel<IssuesViewModel>(shell, BuiltInPanels.Issues);
        await Until(() => issues is { IsKnown: true, Rows.Count: 0 }, "no issues");
        game.SceneText = "{";
        await shell.ReturnAsync();
        await Until(() => issues.Rows.Count > 0, "an issue");
        Assert.Contains("a.scene.json", issues.Rows[0].Issue.File, StringComparison.Ordinal);
    });

    [Fact]
    public void A_picture_is_drawn_only_when_something_changed() => WithEditor(async shell =>
    {
        Words.Language = "tr";
        var inspector = await Inspect(shell);
        var scene = Panel<SceneViewModel>(shell, BuiltInPanels.Scene);
        var (width, height, hash) = (0, 0, 0L);
        scene.PictureReady += (wide, high, pixels) =>
        {
            (width, height) = (wide, high);
            var sum = new HashCode();
            sum.AddBytes(pixels.Span);
            hash = sum.ToHashCode();
        };
        scene.Resize(320, 180);
        await Until(() => scene.Drawn == 1, "the first picture");
        Assert.Equal((320, 180), (width, height));
        Assert.Null(scene.Notice);
        scene.Resize(320, 180);
        await Task.Delay(100);
        Assert.Equal(1, scene.Drawn);
        var first = hash;
        Field(inspector, "1. Metin").Text = "Güle güle.";
        await Until(() => scene.Drawn == 2, "the second picture");
        Assert.NotEqual(first, hash);
        // Many at once become few pictures, and the last one shows the last size.
        for (var size = 100; size <= 200; size++)
        {
            scene.Resize(size, 100);
        }
        await Until(() => width == 200, "the last size");
        Assert.InRange(scene.Drawn, 3, 5);
    });

    [Fact]
    public void The_editor_survives_a_breakdown_of_the_engine() => WithEditor(async shell =>
    {
        Words.Language = "tr";
        var inspector = await Inspect(shell);
        var line = Field(inspector, "1. Metin");
        line.Text = "Önce";
        await Until(() => shell.UndoCommand.CanExecute(null), "undo");
        for (var tries = 0; tries < 20 && line.Error is null; tries++)
        {
            Assert.Equal(BridgeError.Panic, Assert.Throws<BridgeException>(Engine.BreakDown).Code);
            // Another panel may ask something just now, and hears of it instead.
            var text = $"Sonra {tries}";
            line.Text = text;
            await Until(() => line.Error is not null || game.SceneText.Contains(text, StringComparison.Ordinal), "an answer");
        }
        Assert.NotNull(line.Error);
        Assert.Contains("yeniden başladı", shell.Notice, StringComparison.Ordinal);
        // The steps are on the disk, so they are still there.
        Assert.True(shell.UndoCommand.CanExecute(null));
        line.Text = "Daha sonra";
        await Until(() => game.SceneText.Contains("Daha sonra", StringComparison.Ordinal), "the next change");
        await Until(() => line.Error is null, "no mistake");
    });

    [Fact]
    public void A_folder_that_is_no_project_changes_nothing() => WithEditor(async shell =>
    {
        var panels = shell.Panels;
        Assert.False(await shell.OpenAsync(Path.GetTempPath()));
        Assert.NotNull(shell.Notice);
        Assert.Same(panels, shell.Panels);
        Assert.StartsWith("Oyun", shell.Title, StringComparison.Ordinal);
        // Another one, or the same again: everything is new.
        Assert.True(await shell.OpenAsync(game.Folder));
        Assert.NotSame(panels, shell.Panels);
        await Inspect(shell);
    });

    [Fact]
    public void Panels_are_made_once_and_only_when_needed()
    {
        var made = new List<string>();
        var registry = new PanelRegistry();
        BuiltInPanels.AddTo(registry);
        registry.Add(new PanelDescriptor("author.own", "Own", "Puzzle", services =>
        {
            made.Add("own");
            return new IssuesViewModel(services);
        }));
        Assert.Throws<ArgumentException>(() => registry.Add(registry.All[0]));
        Run(async () =>
        {
            store.Text = BuiltInPanels.DefaultDesk.Open("author.own", new Area(0, 0, 1280, 720)).Save();
            using var shell = new ShellViewModel(registry, store);
            Assert.Contains("author.own", shell.Desk.Now.Panels);
            await shell.OpenAsync(game.Folder);
            Assert.Empty(made);
            var own = shell.Panels!.Get("author.own");
            shell.Arrange(desk => desk.Move("author.own", BuiltInPanels.Scenes, PanelSide.Inside));
            Assert.Same(own, shell.Panels.Get("author.own"));
            Assert.Throws<KeyNotFoundException>(() => shell.Panels.Get("nobody"));
        });
        Assert.Equal(["own"], made);
        // It was kept, and without the plugin the rest still stands.
        Assert.Contains("author.own", store.Text, StringComparison.Ordinal);
        var plain = new PanelRegistry();
        BuiltInPanels.AddTo(plain);
        using var next = new ShellViewModel(plain, store);
        Assert.Equal(BuiltInPanels.DefaultDesk.Now.Panels.Order(), next.Desk.Now.Panels.Order());
    }

    [Fact]
    public void Panels_are_moved_with_the_keyboard() => Run(async () =>
    {
        var registry = new PanelRegistry();
        BuiltInPanels.AddTo(registry);
        using var shell = new ShellViewModel(registry, store) { Room = new Area(0, 0, 1200, 800) };
        bool Do(string action) => shell.Actions.Find(action).TryRun();
        Assert.DoesNotContain(shell.Actions.All, action => action.Id is not ("palette" or "open" or "settings" or "lessons" or "guide") && action.CanRun());
        await shell.OpenAsync(game.Folder);
        Assert.Equal(BuiltInPanels.Script, shell.Desk.Now.Focus);
        Assert.True(Do("focus-left"));
        Assert.Equal(BuiltInPanels.Scenes, shell.Desk.Now.Focus);
        Assert.False(Do("focus-left"));
        Assert.True(Do("focus-right"));
        Assert.Equal(BuiltInPanels.Script, shell.Desk.Now.Focus);
        Assert.True(Do("swap-left") && Do("turn") && Do("edge-right"));
        Assert.Equal(BuiltInPanels.Script, shell.Desk.Now.Panels.First());
        Assert.True(Do("full") && !Do("focus-right") && Do("full"));
        Assert.True(Do("loose") && shell.Desk.Now.Loose.Count == 1);
        Assert.True(Do("loose") && shell.Desk.Now.Loose.Count == 0);
        Assert.True(Do("send-2") && !shell.Desk.Now.Has(BuiltInPanels.Script) && !Do("workspace-9"));
        Assert.True(Do("workspace-2"));
        Assert.Equal("flow", shell.Desk.Current);
        while (shell.Desk.Now.Focus is not null)
        {
            Assert.True(Do("close-panel"));
        }
        Assert.False(Do("close-panel") || Do("full") || Do("undo") || Do("send-1"));
        Assert.All(shell.Actions.All, action => Assert.DoesNotContain("Action.", action.Name, StringComparison.Ordinal));
        var keys = shell.Actions.All.SelectMany(action => action.Keys.Split('|', StringSplitOptions.RemoveEmptyEntries)).ToList();
        Assert.Equal(keys.Distinct(), keys);
    });

    [Fact]
    public void Everybody_on_the_list_is_told_until_they_leave()
    {
        var bus = new EventBus();
        var heard = new List<int>();
        IDisposable? second = null;
        using var first = bus.Subscribe<int>(what =>
        {
            heard.Add(what);
            second!.Dispose();
        });
        second = bus.Subscribe<int>(what => heard.Add(-what));
        bus.Publish(1);
        bus.Publish("nobody");
        Assert.Equal([1], heard);
    }

    [Fact]
    public void After_closing_nothing_is_done_any_more() => Run(async () =>
    {
        var session = await ProjectSession.OpenAsync(game.Folder, new EventBus());
        var last = session.DispatchAsync(new SetFieldCommand(GameFolder.Scene, "/title", "\"Son\""));
        session.Dispose();
        Assert.True(last.IsCompletedSuccessfully);
        Assert.Contains("\"Son\"", game.SceneText, StringComparison.Ordinal);
        await Assert.ThrowsAsync<ObjectDisposedException>(session.OutlineAsync);
    });
}
