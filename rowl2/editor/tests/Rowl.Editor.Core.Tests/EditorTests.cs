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

    private sealed class Store : ILayoutStore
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
        var scenes = Panel<ScenesViewModel>(shell, BuiltInPanels.Scenes);
        var inspector = Panel<InspectorViewModel>(shell, BuiltInPanels.Inspector);
        await Until(() => scenes.Objects.Count == 1, "objects");
        scenes.SelectedObject = scenes.Objects[0];
        await Until(() => inspector.Components.Count == 2, "components");
        return inspector;
    }

    private static FieldViewModel Field(InspectorViewModel inspector, string label) =>
        inspector.Components.SelectMany(component => component.Fields).First(field => field.Label == label);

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
        Assert.Contains("fade", effect.Choices);
        effect.Text = "fade";
        await Until(() => game.SceneText.Contains("\"fade\"", StringComparison.Ordinal), "the effect");
        var text = game.SceneText;
        foreach (var part in new[] { "\"text_speed\": 12.5", "\"typewriter_enabled\": false", "\"layer\": 4", "\"pitch\": 2" })
        {
            Assert.Contains(part, text, StringComparison.Ordinal);
        }
        Assert.Equal(FieldKind.ReadOnly, Field(inspector, "Konum").Kind);
        Assert.DoesNotContain(inspector.Components.SelectMany(one => one.Fields), field => field.Label.Contains("kimliği", StringComparison.Ordinal));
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

    [Fact]
    public void Changes_of_other_programs_are_seen_on_return() => WithEditor(async shell =>
    {
        Words.Language = "tr";
        var line = Field(await Inspect(shell), "1. Metin");
        var scenes = Panel<ScenesViewModel>(shell, BuiltInPanels.Scenes);
        game.SceneText = game.SceneText.Replace("Merhaba.", "Selam.", StringComparison.Ordinal)
            .Replace("Bahçe", "Avlu", StringComparison.Ordinal);
        await shell.ReturnAsync();
        await Until(() => line.Text == "Selam." && scenes.Scenes[0].Title == "Avlu", "the changes");
        Assert.Equal("Avlu", scenes.SelectedScene?.Title);
        Assert.Equal(GameFolder.Object, scenes.SelectedObject?.Id);
        // What cannot be read is told.
        var issues = Panel<IssuesViewModel>(shell, BuiltInPanels.Issues);
        await Until(() => issues.IsEmpty, "no issues");
        game.SceneText = "{";
        await shell.ReturnAsync();
        await Until(() => issues.Issues.Count > 0, "an issue");
        Assert.Contains("a.scene.json", issues.Issues[0].Path, StringComparison.Ordinal);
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
        Assert.Equal(BridgeError.Panic, Assert.Throws<BridgeException>(Engine.BreakDown).Code);
        line.Text = "Sonra";
        await Until(() => line.Error is not null, "the mistake");
        Assert.Contains("yeniden başladı", shell.Notice, StringComparison.Ordinal);
        Assert.False(shell.UndoCommand.CanExecute(null));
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
        registry.Add(new PanelDescriptor("author.own", "Own", PhonePanelBehavior.ModeOnly, services =>
        {
            made.Add("own");
            return new IssuesViewModel(services);
        }));
        Assert.Throws<ArgumentException>(() => registry.Add(registry.All[0]));
        Run(async () =>
        {
            store.Text = BuiltInPanels.DefaultLayout.Move("author.own", BuiltInPanels.Scene, PanelSide.Below).Save();
            using var shell = new ShellViewModel(registry, store);
            Assert.Contains("author.own", shell.Layout.Panels);
            await shell.OpenAsync(game.Folder);
            Assert.Empty(made);
            var own = shell.Panels!.Get("author.own");
            shell.Layout = shell.Layout.Move("author.own", BuiltInPanels.Scenes, PanelSide.Inside);
            Assert.Same(own, shell.Panels.Get("author.own"));
            Assert.Throws<KeyNotFoundException>(() => shell.Panels.Get("nobody"));
        });
        Assert.Equal(["own"], made);
        // It was kept, and without the plugin the rest still stands.
        Assert.Contains("author.own", store.Text, StringComparison.Ordinal);
        var plain = new PanelRegistry();
        BuiltInPanels.AddTo(plain);
        using var next = new ShellViewModel(plain, store);
        Assert.Equal(BuiltInPanels.DefaultLayout.Panels.Order(), next.Layout.Panels.Order());
    }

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
