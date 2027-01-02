// SPDX-License-Identifier: FSL-1.1-MIT
using System.Text.Json;
using System.Text.Json.Nodes;
using System.Text.RegularExpressions;
using Rowl.Editor.Core.Commands;
using Rowl.Editor.Core.Panels;
using Rowl.Editor.Core.Services;
using Rowl.Editor.Core.ViewModels;
using Rowl.Editor.Core.ViewModels.Lessons;
using static Rowl.Editor.Core.Tests.InterfaceThread;

namespace Rowl.Editor.Core.Tests;

/// <summary>Lessons see what is done, and remember how far somebody came.</summary>
public sealed partial class LessonTests : IDisposable
{
    private readonly string place = Directory.CreateTempSubdirectory("rowl-lesson-").FullName;

    private sealed class Store : ITextStore
    {
        public string? Text { get; private set; }

        public string? Read() => Text;

        public void Write(string layout) => Text = layout;
    }

    private readonly Store kept = new();

    public LessonTests()
    {
        Words.Language = "tr";
        ProjectSession.IsSilent = true;
    }

    public void Dispose() => Directory.Delete(place, recursive: true);

    private void With(Func<ShellViewModel, LessonRoom, SettingsService, Task> test, int pause = 30) => Run(async () =>
    {
        var registry = new PanelRegistry();
        BuiltInPanels.AddTo(registry);
        using var shell = new ShellViewModel(registry, new Store()) { Shelf = new ProjectShelf(Path.Combine(place, "Rowl"), Path.Combine(place, "own")) };
        var settings = new SettingsService(kept);
        var room = new LessonRoom(shell, settings) { Pause = TimeSpan.FromMilliseconds(pause) };
        shell.Lessons = room;
        await test(shell, room, settings);
    });

    [Fact]
    public void A_lesson_shows_only_what_it_needs()
    {
        foreach (var lesson in LessonBook.All.Where(one => one.Place == LessonPlace.Calm))
        {
            var desk = LessonDesk.Of(lesson)!;
            foreach (var step in lesson.Steps.Where(one => one.Panel is not null))
            {
                Assert.True(desk.Workspaces.Any(one => one.Has(step.Panel!)), $"{lesson.Id}.{step.Id}: {step.Panel} has no place");
            }
            var room = new Area(0, 0, 1180, 660);
            foreach (var one in desk.Workspaces)
            {
                Assert.True(one.Tiles!.Boxes(room).Count() <= 4, $"{lesson.Id}: {one.Id} is crowded");
                // What the player sees is large whenever it is what the step is about.
                foreach (var step in lesson.Steps.Where(step => step.Panel is BuiltInPanels.Scene or BuiltInPanels.Game && one.Has(step.Panel)))
                {
                    var seen = LessonDesk.For(desk.GoTo(one.Id).FocusOn(step.Panel!), lesson, step).Now.Tiles!.Boxes(room).First(box => box.Box.Front == step.Panel).Area;
                    Assert.True(seen.Width >= 560 && seen.Height >= 450, $"{lesson.Id}.{step.Id} in {one.Id}: {seen}");
                }
            }
        }
    }

    [Fact]
    public void A_lesson_stays_in_one_place_while_it_can() => With(async (shell, room, _) =>
    {
        foreach (var lesson in LessonBook.All.Where(one => one.Place == LessonPlace.Calm))
        {
            room.Choose(lesson);
            await room.BeginAsync();
            for (var at = 0; at < lesson.Steps.Count; at++, room.Forward())
            {
                var panel = room.Step!.Panel;
                Assert.False(room.IsElsewhere, $"{lesson.Id}.{room.Step.Id}");
                var before = shell.Desk.Current;
                // Backwards it is the same.
                if (at > 0)
                {
                    room.Back();
                    var there = shell.Desk.Current;
                    room.Forward();
                    Assert.Equal(before, shell.Desk.Current);
                    Assert.True(panel is null || there == before || !LessonDesk.Of(lesson)!.Workspaces.First(one => one.Id == there).Has(panel), $"{lesson.Id}.{room.Step.Id}: from {there} to {before}");
                }
            }
            room.Leave();
        }
    });

    [Fact]
    public void The_author_gets_their_own_panels_back() => With(async (shell, room, _) =>
    {
        shell.Arrange(_ => new Desk(new Workspace("write", new TabsLayout(BuiltInPanels.Log))).SetApart(BuiltInPanels.Scene, new Area(0, 0, 400, 300)));
        var own = shell.Desk;
        room.Choose(Of("first"));
        Assert.Equal(own, shell.Desk);
        await room.BeginAsync();
        Assert.False(room.IsElsewhere);
        Assert.Empty(shell.Desk.Apart);
        Assert.False(shell.Desk.Now.Has(BuiltInPanels.Log));

        // Who makes a workspace meanwhile keeps it.
        shell.Arrange(desk => desk.AddWorkspace("Benim"));
        room.Leave();
        Assert.Equal(own.Current, shell.Desk.Current);
        Assert.Equal(own.Apart, shell.Desk.Apart);
        Assert.Equal(["write", "own-1"], shell.Desk.Workspaces.Select(one => one.Id));
        Assert.Equal(own.Workspaces[0], shell.Desk.Workspaces[0]);

        // And at the end of a lesson it is the same.
        own = shell.Desk;
        await room.BeginAsync();
        room.Choose(Of("choice"));
        await room.BeginAsync(Of("choice").Steps.Count - 1);
        Assert.NotEqual(own, shell.Desk);
        room.Forward();
        Assert.Equal(LessonPhase.End, room.Phase);
        Assert.Equal(own.Current, shell.Desk.Current);
        Assert.Equal(own.Workspaces, shell.Desk.Workspaces);
    });

    private static Lesson Of(string id) => LessonBook.Find(id)!;

    private static async Task Rename(ShellViewModel shell, string title)
    {
        var scene = (await shell.Services!.Project.OutlineAsync()).Scenes[0].Id;
        await shell.Services.Commands.DispatchAsync(new SetFieldCommand(scene, "/title", JsonSerializer.Serialize(title)));
    }

    [GeneratedRegex(@"\{([^}]*)\}")]
    private static partial Regex Held();

    [Theory]
    [InlineData("tr")]
    [InlineData("en")]
    public void All_lessons_have_all_their_words(string language)
    {
        Words.Language = language;
        try
        {
            Assert.Equal(LessonBook.All.Count, LessonBook.All.Select(one => one.Id).Distinct().Count());
            foreach (var lesson in LessonBook.All)
            {
                Assert.InRange(lesson.Steps.Count, lesson.Kind == LessonKind.Mission ? 1 : 4, 9);
                Assert.All(lesson.After, one => Assert.NotNull(LessonBook.Find(one)));
                Assert.Equal(lesson.Steps.Count, lesson.Steps.Select(one => one.Id).Distinct().Count());
                Assert.Equal(3, lesson.Learned.Count);
                List<string> keys = [$"Lesson.{lesson.Id}", $"Lesson.{lesson.Id}.About", $"Lesson.{lesson.Id}.Learned", $"Lesson.{lesson.Id}.Try", $"Lesson.Way.{lesson.Way}", $"Lesson.Way.{lesson.Way}.About"];
                foreach (var step in lesson.Steps)
                {
                    keys.Add($"Lesson.{lesson.Id}.{step.Id}");
                    var task = $"Lesson.{lesson.Id}.{step.Id}.Task";
                    Assert.Equal(step.Done is not null, Words.Has(task));
                    if (step.Done is not null)
                    {
                        keys.Add(task);
                    }
                    if (step.Guess is { } guess)
                    {
                        keys.AddRange([$"Lesson.{lesson.Id}.{step.Id}.Answers", $"Lesson.{lesson.Id}.{step.Id}.Why"]);
                        Assert.Equal(guess.Count, lesson.AnswersOf(step).Count);
                        Assert.InRange(guess.Right, 0, guess.Count - 1);
                    }
                    foreach (var goal in step.Goals)
                    {
                        keys.AddRange([$"Lesson.{lesson.Id}.{goal.Id}", $"Lesson.{lesson.Id}.{goal.Id}.Hint"]);
                        Assert.DoesNotMatch(@"\{[A-Z]", lesson.TextOf(goal) + lesson.HintOf(goal));
                    }
                    Assert.DoesNotMatch(@"\{[A-Z]", lesson.TextOf(step));
                    Assert.DoesNotMatch(@"\{[A-Z]", lesson.TaskOf(step) ?? "");
                }
                foreach (var key in keys)
                {
                    Assert.True(Words.Has(key), key);
                    foreach (var named in Held().Matches(Words.Get(key)).Select(one => one.Groups[1].Value).Where(one => one.Contains('.', StringComparison.Ordinal)))
                    {
                        Assert.True(Words.Has(named), $"{key}: {named}");
                    }
                }
            }
        }
        finally
        {
            Words.Language = "tr";
        }
    }

    [Fact]
    public void What_a_lesson_names_is_called_as_it_is_on_the_screen()
    {
        var lesson = Of("character");
        Assert.Equal($"“{Words.Get("Character.New")}” düğmesine bas.", lesson.TaskOf(lesson.Steps[1]));
    }

    [Fact]
    public void A_lesson_goes_on_by_itself_when_something_is_done() => With(async (shell, room, settings) =>
    {
        room.Choose(Of("first"));
        Assert.Equal(LessonPhase.Welcome, room.Phase);
        await room.BeginAsync();
        Assert.Equal((LessonPhase.Steps, "scenes"), (room.Phase, room.Step!.Id));
        var story = Assert.Single(settings.Now.LessonStories);
        Assert.Equal(story, shell.Folder);
        // There is something to use in the later lessons.
        var assets = await shell.Services!.Project.AssetsAsync();
        Assert.Contains(assets, one => one.Kind == "image");
        Assert.Equal(3, assets.Count(one => one.Kind == "audio"));

        // What was done before a step began does not count for it.
        await Rename(shell, "Fener");
        for (var step = 0; step < 4; step++)
        {
            room.Forward();
        }
        Assert.Equal("name", room.Step!.Id);
        await Task.Delay(200);
        Assert.False(room.IsDone);
        await Rename(shell, "Eski fener");
        await Until(() => room.IsDone, "the name");
        await Until(() => room.Step?.Id == "line", "the next step");
        Assert.False(room.IsDone);

        // What was done stays done.
        room.Back();
        Assert.True(room.IsDone);
        await Task.Delay(100);
        Assert.Equal("name", room.Step!.Id);
    });

    [Fact]
    public void Who_still_writes_is_not_hurried() => With(async (shell, room, _) =>
    {
        room.Choose(Of("first"));
        await room.BeginAsync(4);
        await Until(() => room.Step?.Id == "name", "the step");
        // Its first sight of the story.
        await Task.Delay(150);
        for (var letter = 1; letter <= 12; letter++)
        {
            await Rename(shell, new string('a', letter));
            await Task.Delay(8);
            Assert.Equal("name", room.Step?.Id);
        }
        await Until(() => room.Step?.Id == "line", "the next step");
    }, pause: 500);

    [Fact]
    public void What_came_of_the_last_step_can_be_looked_at() => With(async (shell, room, _) =>
    {
        room.Choose(Of("panels"));
        await room.BeginAsync(Of("panels").Steps.Count - 1);
        await Until(() => room.IsDone, "the last step");
        await Task.Delay(200);
        Assert.Equal((LessonPhase.Steps, "back"), (room.Phase, room.Step?.Id));
        room.Forward();
        Assert.Equal(LessonPhase.End, room.Phase);
    });

    [Fact]
    public void What_was_folded_is_open_when_a_lesson_is_about_it() => With(async (shell, room, _) =>
    {
        room.Choose(Of("first"));
        await room.BeginAsync();
        var inspector = (InspectorViewModel)shell.Panels!.Get(BuiltInPanels.Inspector);
        shell.Services!.Selection.SelectScene((await shell.Services.Project.OutlineAsync()).Scenes[0].Id);
        await Until(() => inspector.Components.Count > 0, "the scene");
        inspector.Components[0].Toggle();
        Assert.False(inspector.Components[0].IsOpen);
        room.Forward();
        Assert.False(inspector.Components[0].IsOpen);
        room.Forward();
        room.Forward();
        Assert.Equal("inspector", room.Step!.Id);
        Assert.True(inspector.Components[0].IsOpen);
    });

    [Fact]
    public void A_lesson_goes_on_where_it_was_left() => With(async (shell, room, settings) =>
    {
        room.Choose(Of("first"));
        await room.BeginAsync();
        room.Forward();
        room.Forward();
        var story = shell.Folder;
        shell.Leave();
        // The author went on with something else.
        Assert.Equal((LessonPhase.None, null), (room.Phase, room.Now));
        Assert.Equal(2, new SettingsService(kept).Now.Lessons["first"]);

        room.Choose(Of("first"));
        Assert.Equal(2, room.Left);
        await room.BeginAsync(room.Left);
        Assert.Equal((story, "preview"), (shell.Folder, room.Step!.Id));
        for (var step = room.At; step < room.Now!.Steps.Count; step++)
        {
            room.Forward();
        }
        Assert.Equal(LessonPhase.End, room.Phase);
        Assert.Equal((1, "character"), (room.DoneCount, room.Next?.Id));

        // Who takes it again has still learned it.
        room.Choose(Of("first"));
        Assert.Equal(0, room.Left);
        await room.BeginAsync();
        room.Leave();
        Assert.True(room.IsLearned(Of("first")));
        Assert.Single(settings.Now.LessonStories);
    });

    /// <summary>The story of the step before, or of another project, is no measure for a step.</summary>
    [Fact]
    public void No_step_is_done_before_anybody_did_something() => With(async (shell, room, _) =>
    {
        var done = new List<string>();
        foreach (var lesson in LessonBook.All)
        {
            if (lesson.Template is not null)
            {
                // Somebody was here before: with a new project the lesson begins at its beginning.
                room.Choose(lesson);
                await room.BeginAsync();
            }
            for (var at = 0; at < lesson.Steps.Count; at++)
            {
                if (lesson.Steps[at].Done is null)
                {
                    continue;
                }
                shell.Leave();
                room.Choose(lesson);
                await room.BeginAsync(at);
                // Nobody begins within a game that does not run yet.
                Assert.Equal(lesson.Steps[at].Panel == BuiltInPanels.Game && at > 0, room.At < at);
                while (room.At < at)
                {
                    room.Forward();
                }
                for (var waited = 0; !room.IsWatching && waited < 500; waited++)
                {
                    await Task.Delay(10);
                }
                Assert.True(room.IsWatching);
                if (room.IsDone)
                {
                    done.Add($"{lesson.Id}.{lesson.Steps[at].Id}");
                }
            }
        }
        // These ask how something is, and not whether it became different.
        Assert.Equal("scenes.return play.stop play.redo panels.back translator.still tryout.stop settings.close", string.Join(' ', done));
    }, pause: 5000);

    [Fact]
    public void Who_leaves_while_the_story_opens_stays_where_they_are() => With(async (shell, room, settings) =>
    {
        room.Choose(Of("first"));
        var begins = room.BeginAsync();
        room.Leave();
        await begins;
        Assert.Equal((LessonPhase.None, null, false), (room.Phase, shell.Folder, room.IsBusy));

        // It is there for the next time.
        room.Choose(Of("first"));
        await room.BeginAsync();
        Assert.Equal(shell.Folder, Assert.Single(settings.Now.LessonStories));
    });

    [Fact]
    public void A_lesson_is_never_taken_for_the_one_before() => With(async (_, room, _) =>
    {
        room.Choose(Of("first"));
        await room.BeginAsync(Of("first").Steps.Count - 1);
        room.Forward();
        Assert.Equal(LessonPhase.End, room.Phase);
        var seen = new List<(string?, LessonPhase)>();
        room.PropertyChanged += (_, _) => seen.Add((room.Now?.Id, room.Phase));
        room.Choose(Of("character"));
        Assert.DoesNotContain(("character", LessonPhase.End), seen);
        Assert.Equal(("character", LessonPhase.Welcome), seen[^1]);
    });

    [Fact]
    public void Who_begins_in_the_middle_gets_a_story_with_what_is_needed() => With(async (shell, room, settings) =>
    {
        room.Choose(Of("first"));
        await room.BeginAsync();
        var first = shell.Folder;
        room.Choose(Of("variables"));
        await room.BeginAsync();
        Assert.Equal(LessonPhase.Steps, room.Phase);
        Assert.NotEqual(first, shell.Folder);
        Assert.Equal([first!, shell.Folder!], settings.Now.LessonStories);
        Assert.True((await StorySight.OfAsync(shell.Services!.Project)).Has(LessonNeeds.Choice | LessonNeeds.Scenes | LessonNeeds.Character | LessonNeeds.Sounds));
        // And the first story again for what it is enough for.
        room.Choose(Of("character"));
        await room.BeginAsync();
        Assert.Equal(first, shell.Folder);

        // A story that is gone is made again.
        room.Leave();
        shell.Leave();
        foreach (var folder in settings.Now.LessonStories)
        {
            Directory.Delete(folder, recursive: true);
        }
        room.Choose(Of("first"));
        await room.BeginAsync();
        Assert.Equal(LessonPhase.Steps, room.Phase);
        Assert.Single(settings.Now.LessonStories);
    });

    /// <summary>What the steps before have done is not in the new project.</summary>
    [Fact]
    public void A_lesson_whose_project_is_gone_begins_again() => With(async (shell, room, settings) =>
    {
        room.Choose(Of("everyone"));
        await room.BeginAsync();
        var first = shell.Folder!;
        room.Leave();
        shell.Leave();
        room.Choose(Of("everyone"));
        await room.BeginAsync(3);
        Assert.Equal((first, 3), (shell.Folder, room.At));

        room.Leave();
        shell.Leave();
        Directory.Delete(first, recursive: true);
        room.Choose(Of("everyone"));
        await room.BeginAsync(3);
        Assert.Equal((LessonPhase.Steps, 0), (room.Phase, room.At));
        Assert.Equal(shell.Folder, settings.Now.LessonProjects["everyone"]);
    });

    [Fact]
    public void A_panel_tells_once_what_it_is_for() => With(async (shell, room, settings) =>
    {
        var hints = new PanelHints(shell, settings, room);
        hints.Begin();
        Assert.True(await shell.OpenAsync(ProjectShelf.Make(Template.All[0], "Deneme", place)), shell.Notice);
        // What was there from the beginning was not opened by the author.
        Assert.Null(hints.Panel);
        shell.Arrange(desk => desk.GoTo("flow"));
        Assert.Equal(BuiltInPanels.Flow, hints.Panel);
        Assert.Equal(Words.Get("Hint.flow"), PanelHints.TextOf(hints.Panel!));
        shell.Arrange(desk => desk.GoTo("write"));
        Assert.Null(hints.Panel);
        shell.Arrange(desk => desk.GoTo("flow"));
        Assert.Null(hints.Panel);

        // Lessons tell it themselves.
        room.Choose(Of("character"));
        shell.Arrange(desk => desk.GoTo("cast"));
        Assert.Null(hints.Panel);
        room.Leave();

        shell.Arrange(desk => desk.GoTo("sound"));
        Assert.Equal(BuiltInPanels.Sounds, hints.Panel);
        hints.TurnOff();
        Assert.Null(hints.Panel);
        shell.Arrange(desk => desk.GoTo("motion"));
        Assert.Null(hints.Panel);

        // Whoever wants them again gets all of them.
        new AppearancePage(settings, () => default) { Hints = true }.Refresh();
        Assert.Empty(settings.Now.SeenHints);
        shell.Arrange(desk => desk.GoTo("screens"));
        Assert.Equal(BuiltInPanels.Screens, hints.Panel);
        hints.End();
    });

    [Fact]
    public void Every_panel_has_something_to_tell()
    {
        var registry = new PanelRegistry();
        BuiltInPanels.AddTo(registry);
        Assert.All(registry.All, panel => Assert.True(Words.Has($"Hint.{panel.Id.Split('.')[^1]}"), panel.Id));
    }
}
