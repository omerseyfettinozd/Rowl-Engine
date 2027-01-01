// SPDX-License-Identifier: FSL-1.1-MIT
using System.Diagnostics;
using System.Text.Json.Nodes;
using Avalonia;
using Avalonia.Controls;
using Avalonia.Headless;
using Avalonia.Headless.XUnit;
using Avalonia.Input;
using Avalonia.Threading;
using Avalonia.VisualTree;
using Rowl.Editor.Core;
using Rowl.Editor.Core.Commands;
using Rowl.Editor.Core.Models;
using Rowl.Editor.Core.Panels;
using Rowl.Editor.Core.Script;
using Rowl.Editor.Core.Services;
using Rowl.Editor.Core.Theme;
using Rowl.Editor.Core.ViewModels;
using Rowl.Editor.Core.ViewModels.Lessons;
using Rowl.Editor.Desktop;
using Rowl.Editor.UI;
using Rowl.Editor.UI.Lessons;
using Rowl.Editor.UI.Panels;

namespace Rowl.Editor.UITests;

/// <summary>The lessons, taken by somebody who does what they say.</summary>
public sealed class LessonTests : IDisposable
{
    private static EditorApp App => (EditorApp)Application.Current!;

    private readonly string place = Directory.CreateTempSubdirectory("rowl-lessons-").FullName;
    private readonly ShellViewModel shell;
    private readonly MainWindow window;
    private readonly LessonRoom room;

    public LessonTests()
    {
        ProjectSession.IsSilent = true;
        App.Settings.Change(_ => new EditorSettings());
        var registry = new PanelRegistry();
        BuiltInPanels.AddTo(registry);
        shell = new ShellViewModel(registry, new TestApp.Nowhere()) { Shelf = new ProjectShelf(Path.Combine(place, "Rowl"), Path.Combine(place, "own")) { Draw = Pictures.Save } };
        shell.Lessons = room = new LessonRoom(shell, App.Settings) { Pause = TimeSpan.FromMilliseconds(60) };
        var views = new PanelViewRegistry();
        BuiltInViews.AddTo(views, new AvaloniaEditHost());
        window = new MainWindow(shell, new MainView(shell, views, new TestApp.TestPlatform(), App.Settings, App.Look, new LanguageFolder(Path.Combine(place, "languages"))));
        window.Show();
    }

    public void Dispose()
    {
        window.Close();
        shell.Dispose();
        App.Settings.Change(_ => new EditorSettings { HidesHints = true });
        Directory.Delete(place, recursive: true);
    }

    private static async Task Until(Func<bool> reached, Func<string> what)
    {
        for (var watch = Stopwatch.StartNew(); !reached(); await Task.Delay(5))
        {
            Assert.True(watch.Elapsed < TimeSpan.FromSeconds(10), $"never happened: {what()}");
        }
    }

    private T? Named<T>(string? name = null)
        where T : Control => window.GetVisualDescendants().OfType<T>().FirstOrDefault(one => (name is null || one.Name == name) && one.IsEffectivelyVisible);

    private void Click(Visual what)
    {
        // What has not been drawn yet is not there for the mouse.
        window.UpdateLayout();
        window.CaptureRenderedFrame()?.Dispose();
        var middle = what.TranslatePoint(new Point(what.Bounds.Width / 2, what.Bounds.Height / 2), window)!.Value;
        window.MouseDown(middle, MouseButton.Left);
        window.MouseUp(middle, MouseButton.Left);
    }

    private void Look(string name)
    {
        if (Environment.GetEnvironmentVariable("ROWL_PICTURES") is { Length: > 0 } folder)
        {
            window.UpdateLayout();
            window.CaptureRenderedFrame()!.Save(Path.Combine(folder, $"{name}.png"), new Avalonia.Media.Imaging.PngBitmapEncoderOptions());
        }
    }

    // --- What somebody does in the steps ---

    private IEditorServices Services => shell.Services!;

    private Task<ProjectOutline> Outline() => Services.Project.OutlineAsync();

    private Task Do(string command) => Services.Commands.DispatchAsync(new EngineCommand((JsonObject)JsonNode.Parse(command)!));

    private async Task<(string Id, SceneScript Script)> Scene(int at = 0)
    {
        var id = (await Outline()).Scenes[at].Id;
        return (id, new SceneScript((JsonObject)(await Services.Project.WrittenAsync(id))!));
    }

    private async Task Write(Action<SceneScript> edit, int at = 0) => await Services.Commands.DispatchAsync(new ScriptCommand((await Scene(at)).Id, "write", edit));

    private static ScriptPart Line(SceneScript script) => script.Parts().First(one => one.Kind == PartKind.Line);

    private static BoxLook Look(SceneScript script, PartKind kind = PartKind.Line) => script.Look(kind) ?? new BoxLook([], []);

    private Task AddLine(string text, Teller? who = null, int at = 0) => Write(
        script => script.InsertLine(script.Parts().LastOrDefault(one => one.Kind == PartKind.Line)?.Key, SceneScript.NewId(), who ?? Teller.Nobody, text, Look(script), "Konuşma"), at);

    private Task Say(string text) => Write(script => script.Write(Line(script).Key, text, false));

    private async Task AddToScene(string type, string data = "{}") =>
        await Do($$"""{"do": "add_object", "scene": "{{(await Outline()).Scenes[0].Id}}", "name": "Yeni", "components": [{"type": "rowl.transform", "data": {} }, {"type": "{{type}}", "data": {{data}} }]}""");

    private async Task Set(string type, string path, string json)
    {
        foreach (var scene in (await Outline()).Scenes)
        {
            var found = ((JsonArray)(await Services.Project.WrittenAsync(scene.Id))!["objects"]!)
                .SelectMany(one => (JsonArray)one!["components"]!).FirstOrDefault(one => (string?)one!["type"] == type);
            if (found is not null)
            {
                await Services.Commands.DispatchAsync(new SetFieldCommand((string)found["id"]!, path, json));
                return;
            }
        }
        Assert.Fail($"no {type}");
    }

    private async Task Key(string code)
    {
        foreach (var down in new[] { true, false })
        {
            Services.Game.Input(new JsonObject { ["input"] = "key", ["code"] = code, ["down"] = down, ["repeat"] = false });
        }
        await Task.Delay(60);
    }

    private Task PlayToTheEnd() => Play(first: false);

    /// <summary>Plays until the step is done.</summary>
    /// <param name="first">What is chosen, the first option or the last.</param>
    private async Task Play(bool first)
    {
        var (game, step) = (Services.Game, room.Step);
        await Until(() => game.State.Running, () => "the game");
        for (var watch = Stopwatch.StartNew(); watch.Elapsed < TimeSpan.FromSeconds(40) && !game.State.Over && room.Step == step && !room.IsDone;)
        {
            if (game.State.Screen is ("pause" or "saves") and var screen)
            {
                await Key("Escape");
                // Once more, before the game has told that it is closed, would open it again.
                await Until(() => game.State.Screen != screen, () => $"{screen} closes");
            }
            else if ((first ? game.State.Options.FirstOrDefault(one => one.Open) : game.State.Options.LastOrDefault(one => one.Open)) is { } option)
            {
                game.Choose(option);
                await Task.Delay(60);
            }
            else
            {
                await Key("Enter");
            }
        }
    }

    private Task Start() => Run(() => Assert.True(shell.Actions.Find("play").TryRun()));

    private static Task Run(Action what)
    {
        what();
        return Task.CompletedTask;
    }

    private Task Arrange(Func<Desk, Desk> how) => Run(() => shell.Arrange(how));

    private async Task Stop()
    {
        Services.Game.Stop();
        await Task.Delay(10);
    }

    private async Task<string> Asset(string part, string kind) => (await Services.Project.AssetsAsync()).First(one => one.Kind == kind && one.Asset.Contains(part, StringComparison.Ordinal)).Asset;

    private Dictionary<string, Func<Task>> Deeds => new()
    {
        ["first.name"] = () => Write(script => script.Write("title", "Fener", false)),
        ["first.line"] = () => Say("Fener bu gece yanmadı."),
        ["first.more"] = () => AddLine("Deniz çok sessizdi."),
        ["character.make"] = () => ((CharactersViewModel)shell.Panels!.Get(BuiltInPanels.Characters)).AddCharacterAsync(),
        ["character.name"] = async () => await Services.Commands.DispatchAsync(new SetFieldCommand((await Outline()).Characters[0].Id, "/name", "\"Nuri\"")),
        ["character.color"] = async () => await Services.Commands.DispatchAsync(new SetFieldCommand((await Outline()).Characters[0].Id, "/color", "\"#f6d98e\"")),
        ["character.say"] = async () => await AddLine("Kim var orada?", new Teller((await Outline()).Characters[0].Id, "")),
        ["scenes.make"] = async () =>
        {
            await Do($$"""{"do": "add_scene", "title": "Kıyı", "chapter": "{{(await Outline()).Chapters[0].Id}}"}""");
            // The panel opens what was made with it.
            Services.Selection.SelectScene((await Outline()).Scenes[1].Id);
        },
        ["scenes.write"] = () => AddLine("Kıyıda kimse yok.", at: 1),
        ["scenes.return"] = async () => Services.Selection.SelectScene((await Outline()).Scenes[0].Id),
        ["scenes.link"] = async () =>
        {
            var to = (await Outline()).Scenes[1].Id;
            await Write(script => script.AddExit(to, SceneScript.NewId()));
        },
        ["choice.add"] = () => Write(script => script.AddChoice(SceneScript.NewId(), SceneScript.NewId(), Look(script, PartKind.Prompt), "Seçim")),
        ["choice.options"] = async () =>
        {
            await Write(script => script.Write(script.Parts().First(one => one.Kind == PartKind.Option).Key, "Fenere çık", false));
            await Write(script => script.AddOption(null, SceneScript.NewId(), SceneScript.NewId()));
            await Write(script => script.Write(script.Parts().Last(one => one.Kind == PartKind.Option).Key, "Eve dön", false));
        },
        ["choice.lead"] = async () =>
        {
            var to = (await Outline()).Scenes[1].Id;
            await Write(script =>
            {
                foreach (var option in script.Parts().Where(one => one.Kind == PartKind.Option).ToList())
                {
                    script.Lead(option.Key, to);
                }
            });
        },
        ["play.start"] = Start,
        ["play.end"] = PlayToTheEnd,
        ["play.stop"] = Stop,
        ["play.change"] = () => Say("Bu bir hata."),
        ["play.undo"] = () => shell.UndoCommand.ExecuteAsync(null),
        ["play.redo"] = () => shell.RedoCommand.ExecuteAsync(null),
        ["play.name"] = () => Do("""{"do": "point", "name": "İlk sürüm"}"""),
        ["panels.go"] = () => Arrange(desk => desk.GoTo("flow")),
        ["panels.open"] = () => Arrange(desk => desk.Open(BuiltInPanels.Log, shell.Room)),
        ["panels.close"] = () => Arrange(desk => desk.Close(BuiltInPanels.Log)),
        ["panels.find"] = () => Run(() => shell.Actions.Find("palette").TryRun()),
        ["panels.guide"] = () => Run(() =>
        {
            window.KeyPress(Avalonia.Input.Key.Escape, RawInputModifiers.None, PhysicalKey.Escape, null);
            Assert.True(shell.Actions.Find("guide").TryRun());
        }),
        ["panels.back"] = async () =>
        {
            window.KeyPress(Avalonia.Input.Key.Escape, RawInputModifiers.None, PhysicalKey.Escape, null);
            await Arrange(desk => desk.GoTo("write"));
        },
        ["assets.place"] = async () => await AddToScene("rowl.sprite", $$"""{"image": "{{await Asset("", "image")}}"}"""),
        ["assets.behind"] = () => Set("rowl.transform", "/data/layer", "-3"),
        ["stage.add"] = async () => await AddToScene("rowl.sprite"),
        ["stage.move"] = () => Set("rowl.transform", "/data/position", "[10, 20]"),
        ["stage.inspector"] = () => Set("rowl.transform", "/data/position", "[30, 20]"),
        ["sound.hear"] = async () => Services.Sounds.Play(await Asset("night", "audio")),
        ["sound.music"] = async () => await AddToScene("rowl.music", $$"""{"track": "{{await Asset("night", "audio")}}"}"""),
        ["sound.mix"] = () => Mix("music", 0.6),
        ["sound.play"] = Start,
        ["variables.make"] = () => Do("""{"do": "add_variable", "name": "kapi_acik", "type": "bool"}"""),
        ["variables.pick"] = async () =>
        {
            var id = (await Outline()).Scenes[1].Id;
            Services.Selection.SelectScene(id);
            Services.Selection.SelectObject((string)(await Services.Project.WrittenAsync(id))!["objects"]![0]!["id"]!);
        },
        ["variables.set"] = async () => await Do($$"""{"do": "add_component", "object": "{{Services.Selection.Object}}", "component": {"type": "rowl.set_variables", "data": {} } }"""),
        ["variables.value"] = async () => await Set("rowl.set_variables", "/data/ops", $$"""[{"var": "{{(await Outline()).Variables[0].Id}}", "op": "set", "value": true}]"""),
        ["variables.play"] = Start,
        ["variables.watch"] = () => Play(first: true),
        ["condition.back"] = async () =>
        {
            var to = (await Outline()).Scenes[0].Id;
            await Write(script => script.AddExit(to, SceneScript.NewId()), at: 1);
        },
        ["condition.option"] = async () =>
        {
            await Write(script => script.AddOption(null, SceneScript.NewId(), SceneScript.NewId()));
            await Write(script => script.Write(script.Parts().Last(one => one.Kind == PartKind.Option).Key, "İçeri gir", false));
        },
        ["condition.when"] = () => Write(script => script.Condition(script.Parts().Last(one => one.Kind == PartKind.Option).Key, "kapi_acik", false)),
        ["condition.closed"] = async () =>
        {
            await Start();
            await Play(first: true);
        },
        ["condition.open"] = () => Play(first: true),
        ["condition.lock"] = async () =>
        {
            var last = (await Scene()).Script.Parts().Count(one => one.Kind == PartKind.Option) - 1;
            await Set("rowl.choice", $"/data/options/{last}/if_false", "\"locked\"");
            await Set("rowl.choice", $"/data/options/{last}/locked_hint", "\"Kapı kapalı.\"");
        },
        ["repair.way"] = async () => await Set("rowl.choice", "/data/options/1/to", $"\"{(await Outline()).Scenes.Single(one => one.Title == Words.Get("Template.Repair.Garden")).Id}\""),
        ["repair.picture"] = async () => await Set("rowl.sprite", "/data/image", $"\"{await Asset("background-1", "image")}\""),
        ["repair.name"] = async () =>
        {
            var room = (await Outline()).Scenes.Single(one => one.Title == Words.Get("Template.Repair.Room")).Id;
            await Do($$"""{"do": "set", "target": "{{room}}", "path": "/flow/next/0/when", "value": "kapi_acik"}""");
        },
        ["repair.play"] = Start,
        ["repair.end"] = PlayToTheEnd,
        ["endings.add"] = async () =>
        {
            foreach (var scene in (await Outline()).Scenes.Take(2))
            {
                await Do($$"""{"do": "add_ending", "scene": "{{scene.Id}}", "name": "{{scene.Title}}"}""");
            }
        },
        ["endings.name"] = async () => await Do($$"""{"do": "set", "target": "{{(await Outline()).Endings[0].Id}}", "path": "/hint", "value": "Kapıyı aç."}"""),
        ["endings.play"] = Start,
        ["endings.end"] = PlayToTheEnd,
        ["endings.show"] = async () =>
        {
            await Key("Escape");
            foreach (var key in new[] { "ArrowDown", "ArrowDown", "ArrowDown", "ArrowDown", "ArrowDown", "Enter" })
            {
                await Key(key);
            }
            await Until(() => Services.Game.State.Screen == "extras", () => $"the extras, not {Services.Game.State.Screen}");
            await Key("ArrowDown");
            await Key("Enter");
        },
        ["screens.take"] = () => Do("""{"do": "add_screen", "name": "title", "like": "title"}"""),
        ["screens.pick"] = async () =>
        {
            var screens = (ScreensViewModel)shell.Panels!.Get(BuiltInPanels.Screens);
            await Until(() => screens is { IsOwn: true, IsSettled: true }, () => "the screen");
            screens.Selected = screens.Rows.First(row => row.Icon == "Bolt" && row.IsOn);
        },
        ["screens.change"] = async () => await Services.Commands.DispatchAsync(new SetFieldCommand((await Services.Project.ScreensAsync()).First(one => one.Id is not null).Id!, "/root/opacity", "0.9")),
        ["saves.start"] = Start,
        ["saves.pause"] = async () =>
        {
            await Until(() => Services.Game.State.Line is not null, () => "the first line");
            await Key("Escape");
        },
        ["saves.save"] = async () =>
        {
            foreach (var key in new[] { "ArrowDown", "ArrowDown", "ArrowDown", "ArrowDown", "Enter" })
            {
                await Key(key);
            }
        },
        ["saves.end"] = PlayToTheEnd,
        ["export.open"] = () => Run(() => shell.Actions.Find("export").TryRun()),
        ["motion.ready"] = async () => await AddToScene("rowl.animation", """{"tracks": [{"id": "0193f0a0-0000-7000-8000-000000000001", "property": "opacity", "keys": [{"time": 0, "value": 0}, {"time": 1, "value": 1}]}]}"""),
        ["motion.change"] = () => Set("rowl.animation", "/data/speed", "2"),
        ["expressions.make"] = () => Expression("şaşkın"),
        ["expressions.layer"] = async () => await Do($$"""{"do": "insert", "target": "{{(await Outline()).Characters[0].Id}}", "path": "/layers", "value": {"name": "yeni"} }"""),
        ["expressions.use"] = () => Write(script => script.Express(script.Parts().First(one => one.Kind == PartKind.Line && !one.Who.IsNobody).Key, "şaşkın")),
        ["transition.add"] = () => AddToScene("rowl.transition"),
        ["transition.change"] = () => Set("rowl.transition", "/data/effect", "\"wipe\""),
        ["transition.camera"] = () => AddToScene("rowl.camera"),
        ["transition.zoom"] = () => Set("rowl.camera", "/data/zoom", "1.2"),
        ["richtext.bold"] = () => Say("Fener <b>söndü</b>."),
        ["richtext.wave"] = () => Say("<wave speed=2 amplitude=6>Deniz çağırıyor</wave>"),
        ["mixer.ambience"] = async () => await AddToScene("rowl.ambience", $$"""{"track": "{{await Asset("sea", "audio")}}"}"""),
        ["mixer.level"] = () => Mix("ambience", 0.4),
        ["mixer.scene"] = async () => Services.Sounds.PlayScene((await Outline()).Scenes[0].Id),
        ["list.make"] = () => Do("""{"do": "add_variable", "name": "canta", "type": "list<string>"}"""),
        ["list.pick"] = Pick,
        ["list.push"] = async () => await AddToScene("rowl.set_variables", $$"""{"ops": [{"var": "{{(await Outline()).Variables.First(one => one.Name == "canta").Id}}", "op": "push", "value": "fener"}]}"""),
        ["list.play"] = Start,
        ["script.make"] = () => ((CodeViewModel)shell.Panels!.Get(BuiltInPanels.Code)).AddAsync(),
        ["script.use"] = async () =>
        {
            Services.Selection.SelectScene((await Outline()).Scenes[0].Id);
            var code = (CodeViewModel)shell.Panels!.Get(BuiltInPanels.Code);
            await Until(() => code.Offers().Any(one => one.Name == Words.Get("Code.UseHere")), () => "the script can be used");
            await code.UseHereAsync();
        },
        ["history.name"] = () => Do("""{"do": "point", "name": "Sağlam"}"""),
        ["history.change"] = () => Say("Bozuk."),
        ["history.back"] = async () => await Do($$"""{"do": "back_to", "moment": {{(await Services.Project.HistoryAsync(9, named: true))[0].Moment}}}"""),
        ["translate.add"] = () => Do("""{"do": "add_language", "language": "en"}"""),
        ["translate.write"] = async () =>
        {
            var scene = (await Services.Project.WrittenAsync((await Outline()).Scenes[0].Id))!;
            var id = scene["objects"]!.AsArray().SelectMany(one => (JsonArray)one!["components"]!).Select(one => (string?)one!["data"]?["lines"]?[0]?["content_id"]).First(one => one is not null);
            await Do($$"""{"do": "translate", "language": "en", "texts": [{"id": "{{id}}", "text": "The light is out."}]}""");
        },
        ["tryout.mark"] = async () => Services.Game.ToggleStop(Line((await Scene()).Script).Key),
        ["tryout.start"] = Start,
        ["tryout.speed"] = async () =>
        {
            await Until(() => Services.Game.State.Running, () => "the game");
            Services.Game.SetSpeed(2);
        },
        ["tryout.stop"] = () =>
        {
            Services.Game.ClearStops();
            return Stop();
        },
        ["settings.open"] = () => Run(() => shell.Actions.Find("settings").TryRun()),
        ["settings.theme"] = () => Run(() => App.Settings.Change(now => now with { Theme = now.Theme == ThemeChoice.Light ? ThemeChoice.Dark : ThemeChoice.Light })),
        ["settings.close"] = () => Run(() => window.KeyPress(Avalonia.Input.Key.Escape, RawInputModifiers.None, PhysicalKey.Escape, null)),
        ["settings.own"] = () => Arrange(desk => desk.AddWorkspace("Benim")),
        ["template.play"] = Start,
        ["template.choose"] = () => Play(first: true),
        ["template.stop"] = Stop,
    };

    private async Task Pick()
    {
        var scene = (await Outline()).Scenes[0].Id;
        Services.Selection.SelectScene(scene);
        Services.Selection.SelectObject((string)(await Services.Project.WrittenAsync(scene))!["objects"]![0]!["id"]!);
    }

    private Task Mix(string channel, double volume)
    {
        var sounds = (SoundsViewModel)shell.Panels!.Get(BuiltInPanels.Sounds);
        return Run(() =>
        {
            sounds.Strips.First(one => one.Channel == channel).Volume.Move(volume);
            sounds.Strips.First(one => one.Channel == channel).Volume.Leave();
        });
    }

    private async Task Expression(string name)
    {
        // For who speaks first, because that line is where it is used.
        var id = (await Scene()).Script.Parts().First(one => one.Kind == PartKind.Line && !one.Who.IsNobody).Who.Character!;
        await Services.Commands.DispatchAsync(new SetFieldCommand(id, $"/expressions/{name}", "{}"));
    }

    // One test for each size, so that they can run beside each other.
    [AvaloniaFact]
    public Task Every_lesson_can_be_taken_in_a_usual_window() => TakeAll(1400, 860);

    [AvaloniaFact]
    public Task Every_lesson_can_be_taken_in_a_small_window() => TakeAll(1280, 720);

    [AvaloniaFact]
    public Task Every_lesson_can_be_taken_on_a_phone() => TakeAll(390, 780);

    private async Task TakeAll(double width, double height)
    {
        (window.Width, window.Height) = (width, height);
        window.UpdateLayout();
        var layer = window.GetVisualDescendants().OfType<LessonLayer>().Single();
        var deeds = Deeds;
        List<string> wrong = [];
        // Somebody who works on a few lessons need not wait for all.
        var only = Environment.GetEnvironmentVariable("ROWL_LESSONS")?.Split(' ');
        foreach (var lesson in LessonBook.All.Where(one => only is null || only.Contains(one.Id)))
        {
            room.Choose(lesson);
            window.UpdateLayout();
            await Until(() => Named<LessonDialog>() is { Phase: LessonPhase.Welcome }, () => $"{lesson.Id} begins");
            if (lesson.Id is "first")
            {
                Look($"lesson-welcome-{width}");
            }
            Click(Named<Button>("LessonGo")!);
            await Until(() => room.Phase == LessonPhase.Steps || room.Now is null, () => $"{lesson.Id} is open: {shell.Notice}");
            Assert.True(room.Now is not null, $"{lesson.Id}: {shell.Notice}");
            Services.Selection.SelectObject(null);
            foreach (var step in lesson.Steps)
            {
                var name = $"{lesson.Id}.{step.Id}";
                await Until(() => room.Step == step, () => $"{name}, instead of {room.Step?.Id}");
                await Task.Delay(130);
                window.UpdateLayout();
                // A long panel is moved to what is wanted, and that takes a moment.
                for (var look = 0; look < 10 && step.At is not null && layer.Ring is null && room.Front is null; look++)
                {
                    await Task.Delay(100);
                    window.UpdateLayout();
                }
                Dispatcher.UIThread.RunJobs();
                if (Named<Button>("LessonShow") is { } show)
                {
                    // A game that stops at a mark shows its line; the lesson knows the way back.
                    Click(show);
                    await Task.Delay(130);
                    window.UpdateLayout();
                }
                // What is far down in a panel is brought to where it is seen, which takes a moment.
                for (var wait = 0; wait < 10 && step.At is not null && Named<LessonLayer>()!.Ring is null && room.Front is null; wait++)
                {
                    await Task.Delay(60);
                    window.UpdateLayout();
                }
                Look($"lesson-{width}-{name}");
                Check(layer, step, name, wrong);
                if (step.Guess is { } guess)
                {
                    Click(Named<Button>($"Answer{(guess.Right + 1) % guess.Count}")!);
                    await Until(() => room.Answer is not null, () => $"{name} is answered");
                    window.UpdateLayout();
                    Look($"lesson-{width}-{name}-why");
                    Check(layer, step, name, wrong);
                }
                if (step.Goals.Count > 0)
                {
                    await Accomplish(lesson, step, name, width, wrong);
                    continue;
                }
                if (step.Done is null || (step.IsOptional && !deeds.ContainsKey(name)))
                {
                    Click(Named<Button>("LessonForward")!);
                    continue;
                }
                await Until(() => room.IsWatching, () => $"{name} is watched");
                Assert.False(room.IsDone, $"{name} is done before anything was done");
                Assert.True(deeds.ContainsKey(name), $"nobody knows how {name} is done");
                try
                {
                    await deeds[name]();
                    await Until(() => room.Step != step || room.IsDone, () => name);
                    if (step == lesson.Steps[^1])
                    {
                        // The end comes when the author wants it to.
                        window.UpdateLayout();
                        Click(Named<Button>("LessonForward")!);
                    }
                }
                catch (Exception error) when (error is Xunit.Sdk.XunitException or Rowl.Bridge.BridgeException)
                {
                    wrong.Add($"{name}: {error.Message}, {Services.Game.State}");
                    room.Forward();
                }
            }
            await Until(() => Named<LessonDialog>() is { Phase: LessonPhase.End }, () => $"{lesson.Id} ends");
            if (lesson.Id is "first")
            {
                Look($"lesson-end-{width}");
            }
            Assert.True(room.IsLearned(lesson));
            Services.Game.Stop();
            room.Leave();
            Assert.Null(Named<LessonDialog>());
        }
        Assert.Equal(LessonBook.All.Count, room.DoneCount);
        Assert.True(wrong.Count == 0, string.Join('\n', wrong));
    }

    /// <summary>Does all of a mission but what makes a file for players, which takes long and is tried elsewhere.</summary>
    private async Task Accomplish(Lesson lesson, LessonStep step, string name, double width, List<string> wrong)
    {
        var open = step.Goals.Where(one => one.Id is not "made").Select(one => one.Id).ToList();
        if (Named<WrapPanel>("LessonGoals") is null)
        {
            // There is little room, so the list is opened only when somebody wants to see it.
            Click(Named<Border>("LessonCard")!.GetVisualDescendants().OfType<Button>().First(one => ToolTip.GetTip(one) as string == Words.Get("Lesson.Unfold")));
            window.UpdateLayout();
        }
        Click(Named<Button>("Goal-made")!);
        window.UpdateLayout();
        Look($"lesson-{width}-{name}-hint");
        Assert.Contains(lesson.HintOf(step.Goals.Single(one => one.Id == "made")), Named<TextBlock>("LessonHint")!.Text, StringComparison.Ordinal);
        if (lesson.Id == "third")
        {
            await Write(script => script.AddOption(null, SceneScript.NewId(), SceneScript.NewId()));
            await Write(script => script.Write(script.Parts().Last(one => one.Kind == PartKind.Option).Key, "Bekle", false));
            await Do($$"""{"do": "add_scene", "title": "İskele", "chapter": "{{(await Outline()).Chapters[0].Id}}"}""");
            await ((CharactersViewModel)shell.Panels!.Get(BuiltInPanels.Characters)).AddCharacterAsync();
            var known = (await Outline()).Characters.Single(one => one.Name == "Nuri").Id;
            var ayla = (await Outline()).Characters.Single(one => one.Id != known).Id;
            // She comes before him in every list, although she is the newer one.
            await Services.Commands.DispatchAsync(new SetFieldCommand(ayla, "/name", "\"Ayla\""));
            var outline = await Outline();
            await Write(script => script.Lead(script.Parts().Last(one => one.Kind == PartKind.Option).Key, outline.Scenes[2].Id));
            await AddLine("Geç kaldın.", new Teller(ayla, ""), at: 2);
            await AddLine("Fırtına geliyor.", at: 2);
            await Until(() => room.Reached.Count == 3, () => $"{name}: {string.Join(' ', room.Reached)}");
            await Start();
            await PlayToTheEnd();
        }
        else
        {
            Assert.DoesNotContain("given", room.Reached);
            Click(Named<Button>("Goal-given")!);
        }
        try
        {
            await Until(() => open.All(room.Reached.Contains), () => $"{name}: only {string.Join(' ', room.Reached)}; {string.Join(", ", Services.Issues.All?.Select(one => one.InWords) ?? [])}");
        }
        catch (Xunit.Sdk.XunitException error)
        {
            wrong.Add(error.Message);
        }
        window.UpdateLayout();
        Look($"lesson-{width}-{name}-there");
        Assert.False(room.IsDone);
        room.Forward();
    }

    [AvaloniaFact]
    public async Task Lessons_are_found_where_the_projects_are_and_in_a_list()
    {
        (window.Width, window.Height) = (1200, 860);
        window.UpdateLayout();
        Assert.Equal(Words.Get("Lesson.FirstGame"), Named<Button>("NextLesson")!.Content);
        Look("lesson-home");
        Click(Named<Button>("AllLessons")!);
        window.UpdateLayout();
        Dispatcher.UIThread.RunJobs();
        var list = Named<LessonList>()!;
        Look("lesson-list");
        // Escape closes it, and its keys open it.
        window.KeyPress(Avalonia.Input.Key.Escape, RawInputModifiers.None, PhysicalKey.Escape, null);
        Assert.Null(Named<LessonList>());
        window.KeyPress(Avalonia.Input.Key.F1, RawInputModifiers.Shift, PhysicalKey.F1, null);
        window.UpdateLayout();
        list = Named<LessonList>()!;
        Click(list.GetVisualDescendants().OfType<Button>().First(one => (Avalonia.Automation.AutomationProperties.GetName(one) ?? "").StartsWith(Words.Get("Lesson.choice"), StringComparison.Ordinal)));
        window.UpdateLayout();
        Assert.Equal("choice", Named<LessonDialog>()!.Lesson.Id);

        // Whoever leaves it here has begun nothing.
        window.KeyPress(Avalonia.Input.Key.Escape, RawInputModifiers.None, PhysicalKey.Escape, null);
        Assert.Null(Named<LessonDialog>());
        Assert.Equal(LessonPhase.None, room.Phase);
        Assert.Empty(App.Settings.Now.Lessons);
        room.IsOffered = false;
        window.UpdateLayout();
        Assert.Null(Named<LessonOffer>());
        await Task.CompletedTask;
    }

    [AvaloniaFact]
    public async Task A_new_panel_tells_what_it_is_for()
    {
        (window.Width, window.Height) = (1200, 860);
        Assert.True(await shell.OpenAsync(ProjectShelf.Make(Template.All[0], "Deneme", place)), shell.Notice);
        window.UpdateLayout();
        Assert.Null(Named<Border>("HintCard"));
        shell.Arrange(desk => desk.GoTo("flow"));
        await Until(() => Named<Border>("HintCard") is not null, () => "the hint");
        await Task.Delay(130);
        Look("lesson-hint");
        Click(Named<Button>("HintClose")!);
        window.UpdateLayout();
        Assert.Null(Named<Border>("HintCard"));
        shell.Arrange(desk => desk.GoTo("sound"));
        await Until(() => Named<Border>("HintCard") is not null, () => "the next hint");
        await Task.Delay(130);
        window.UpdateLayout();
        Click(Named<Button>("HintNone")!);
        window.UpdateLayout();
        shell.Arrange(desk => desk.GoTo("motion"));
        await Task.Delay(130);
        window.UpdateLayout();
        Assert.Null(Named<Border>("HintCard"));
        Assert.True(App.Settings.Now.HidesHints);
    }

    [AvaloniaTheory]
    [InlineData(100, 100, 300, 40, 0, 0, 700, 860)]
    [InlineData(0, 0, 1400, 860, 0, 0, 1400, 860)]
    [InlineData(1150, 780, 200, 60, 700, 0, 700, 860)]
    [InlineData(600, 380, 200, 60, 0, 0, 1400, 860)]
    public void The_card_is_beside_what_it_is_about(double x, double y, double width, double height, double left, double top, double wide, double high)
    {
        var (ring, card) = (new Rect(x, y, width, height), new Size(320, 180));
        // Where somebody sees what they do is not covered either, if there is any other place.
        var beside = LessonLayer.Place(new Size(320, 180), new Size(1600, 900), new Rect(1360, 280, 190, 36), new Rect(1220, 46, 372, 846), null, new Rect(420, 46, 792, 846));
        Assert.True(beside.Right <= 420);
        var place = LessonLayer.Place(card, new Size(1400, 860), ring, new Rect(left, top, wide, high), null);
        Assert.True(new Rect(0, 0, 1400, 860).Contains(place));
        if (width < 1400)
        {
            Assert.False(place.Intersects(ring));
        }
        if (wide < 1000)
        {
            Assert.False(place.Intersects(new Rect(left, top, wide, high)));
        }
    }

    private bool IsUsual(LessonStep step) => room.Now is { Place: not LessonPlace.Calm } lesson && lesson.Steps.Contains(step);

    private void Check(LessonLayer layer, LessonStep step, string name, List<string> wrong)
    {
        var width = window.Bounds.Width;
        var card = Named<Border>("LessonCard");
        if (card is null)
        {
            wrong.Add($"{name}: no card");
            return;
        }
        var corner = card.TranslatePoint(default, layer)!.Value;
        var area = new Rect(corner, card.Bounds.Size);
        if (step.At is not null && layer.Ring is null && room.Front is null)
        {
            wrong.Add($"{name}: {step.At} is not to be seen");
        }
        if (step.Panel is { } panel && (width < 600 ? shell.Desk.Now.Focus != panel : !shell.Desk.IsSeen(panel)))
        {
            wrong.Add($"{name}: {panel} is not open");
        }
        if (width >= 600 && !IsUsual(step))
        {
            // Only what the lesson is about, and that large enough to work in.
            var boxes = window.GetVisualDescendants().OfType<BoxView>().Where(one => one.IsEffectivelyVisible).ToList();
            if (boxes.Count > 4)
            {
                wrong.Add($"{name}: {boxes.Count} panels at once: {string.Join(", ", boxes.Select(one => one.Front))}");
            }
            if (boxes.FirstOrDefault(one => one.Front == step.Panel) is { } box && (box.Bounds.Width < 250 || box.Bounds.Height < 200))
            {
                wrong.Add($"{name}: {step.Panel} is only {box.Bounds.Size}");
            }
        }
        if (layer.Ring is { } ring && ring.Intersect(area) is { Width: > 1, Height: > 1 })
        {
            wrong.Add($"{name}: the card {area} is on {ring}");
        }
        if (area.Right > window.Bounds.Width + 0.5 || area.Bottom > window.Bounds.Height + 0.5 || area.X < 0)
        {
            wrong.Add($"{name}: the card {area} is not all there");
        }
    }
}
