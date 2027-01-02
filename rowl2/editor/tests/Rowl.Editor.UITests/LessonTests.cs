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
using Rowl.Editor.Core.Translation;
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

    /// <summary>The card goes along while a panel brings what is wanted to where it is seen. Nobody presses a button that still moves.</summary>
    private async Task Stands(string name)
    {
        Point? Place()
        {
            window.UpdateLayout();
            return Named<Button>(name)?.TranslatePoint(default, window);
        }
        var (last, since) = (Place(), Stopwatch.StartNew());
        // The card looks ten times in a second where it has to be.
        await Until(() =>
        {
            if (Place() is var now && now != last)
            {
                last = now;
                since.Restart();
            }
            return last is not null && since.ElapsedMilliseconds > 250;
        }, () => $"{name} stands still");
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

    private Task Translate(string language, string id, string text) =>
        Do(new JsonObject { ["do"] = "translate", ["language"] = language, ["texts"] = new JsonArray(new JsonObject { ["id"] = id, ["text"] = text }) }.ToJsonString());

    private async Task OfProject(string field, string value) => await Do($$"""{"do": "set", "target": "{{(await Outline()).Project!.Id}}", "path": "/{{field}}", "value": "{{value}}"}""");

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

    private ShareViewModel Share => (ShareViewModel)shell.Panels!.Get(BuiltInPanels.Share);

    private CodeViewModel Codes() => (CodeViewModel)shell.Panels!.Get(BuiltInPanels.Code);

    private Task NewCode() => Codes().AddAsync();

    /// <summary>Writes the script that was made last.</summary>
    private async Task Code(string text)
    {
        await Until(() => Codes().Selected?.Asset is not null, () => "the new script");
        await Do(new JsonObject { ["do"] = "write_script", ["asset"] = Codes().Selected!.Asset, ["text"] = text + "\n" }.ToJsonString());
    }

    /// <summary>Writes something else into the script that has <paramref name="what"/> in it.</summary>
    private async Task Code(string what, string before, string after)
    {
        foreach (var script in await Services.Project.ScriptsAsync())
        {
            var text = await Services.Project.ScriptTextAsync(script.About);
            if (!text.Contains(what, StringComparison.Ordinal))
            {
                continue;
            }
            Assert.Contains(before, text, StringComparison.Ordinal);
            text = text.Replace(before, after, StringComparison.Ordinal);
            await (script.Asset is { } asset
                ? Do(new JsonObject { ["do"] = "write_script", ["asset"] = asset, ["text"] = text }.ToJsonString())
                : Services.Commands.DispatchAsync(new SetFieldCommand(script.Id!, "/data/code", JsonValue.Create(text).ToJsonString())));
            return;
        }
        Assert.Fail($"no script with {what}");
    }

    /// <summary>Gives a scene the script that is chosen, or another one.</summary>
    private async Task UseIn(string title, string? file = null)
    {
        Services.Selection.SelectScene(await Called(title));
        if (file is not null)
        {
            Codes().Go(Words.Get(file));
        }
        await Until(() => Codes().Selected is { } script && (file is null || script.Asset == Words.Get(file)) && Codes().Offers().Any(one => one.Name == Words.Get("Code.UseHere")), () => "the script can be used");
        await Codes().UseHereAsync();
    }

    private async Task<string> Variable(string name) => (await Outline()).Variables.Single(one => one.Name == name).Id;

    /// <summary>A scene changes a variable.</summary>
    private async Task Change(string title, string variable, string how) =>
        await Do($$"""{"do": "add_object", "scene": "{{await Called(title)}}", "name": "Yeni", "components": [{"type": "rowl.set_variables", "data": {"ops": [{"var": "{{await Variable(variable)}}"{{how}} }]} }]}""");

    /// <summary>Chooses these options, one after the other, and goes on in between.</summary>
    private async Task Choose(params int[] places)
    {
        var game = Services.Game;
        foreach (var place in places)
        {
            for (var watch = Stopwatch.StartNew(); game.State.Options.Count == 0;)
            {
                Assert.True(watch.Elapsed < TimeSpan.FromSeconds(20), $"nothing is asked: {game.State}");
                await Key("Enter");
            }
            game.Choose(game.State.Options[place]);
            await Until(() => game.State.Options.Count == 0, () => "it goes on");
        }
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
        ["endings.show"] = () => Extras("endings"),
        ["prizes.add"] = () => Do("""{"do": "add_achievement", "name": "Yeni başarım"}"""),
        ["prizes.text"] = async () =>
        {
            await Achieve(0, "/name", "\"Açık kapı\"");
            await Achieve(0, "/text", "\"Kapıyı açtın.\"");
        },
        ["prizes.when"] = () => Achieve(0, "/when", $"\"{Words.Get("Template.Door.Variable")}\""),
        ["prizes.more"] = () => Do("""{"do": "add_achievement", "name": "Bahçıvan"}"""),
        ["prizes.count"] = async () =>
        {
            await Achieve(1, "/progress", $"\"{Words.Get("Template.Prize.Times")}\"");
            await Achieve(1, "/target", "3");
        },
        ["prizes.secret"] = () => Achieve(1, "/secret", "true"),
        ["prizes.play"] = Start,
        ["prizes.win"] = PlayToTheEnd,
        ["prizes.list"] = () => Extras("achievements"),
        ["gallery.pictures"] = async () =>
        {
            foreach (var image in new[] { "background-1", "background-2" })
            {
                await Do($$"""{"do": "add_picture", "name": "{{image}}", "images": ["{{await Asset(image, "image")}}"]}""");
            }
        },
        ["gallery.read"] = async () => await Services.Commands.DispatchAsync(new SetFieldCommand((await Outline()).Pictures[0].Id, "/text", "\"Yola çıktığım sabah.\"")),
        ["gallery.piece"] = async () => await Do($$"""{"do": "add_track", "name": "night", "track": "{{await Asset("night", "audio")}}"}"""),
        ["gallery.name"] = async () => await Services.Commands.DispatchAsync(new SetFieldCommand((await Outline()).Tracks[0].Id, "/name", "\"Gece\"")),
        ["gallery.play"] = Start,
        ["gallery.end"] = PlayToTheEnd,
        ["gallery.open"] = async () =>
        {
            await Extras("gallery");
            await Key("ArrowDown");
            await Key("Enter");
        },
        ["chapters.make"] = () => Do("""{"do": "add_chapter", "title": "Dönüş"}"""),
        ["chapters.move"] = async () =>
        {
            var into = (await Outline()).Chapters[^1].Id;
            foreach (var title in new[] { "Hill", "Home" })
            {
                await Do($$"""{"do": "move", "id": "{{await Called($"Template.Trip.{title}")}}", "into": "{{into}}"}""");
            }
        },
        ["chapters.select"] = async () => await Services.Commands.DispatchAsync(new SetFieldCommand((await Outline()).Chapters[^1].Id, "/selectable", "true")),
        ["chapters.value"] = async () =>
        {
            var outline = await Outline();
            await Services.Commands.DispatchAsync(new SetFieldCommand(outline.Chapters[^1].Id, "/values", $$"""[{"var": "{{outline.Variables[0].Id}}", "value": 3}]"""));
        },
        ["chapters.play"] = Start,
        ["chapters.end"] = PlayToTheEnd,
        ["chapters.again"] = async () =>
        {
            await Extras("chapters");
            await Key("ArrowDown");
            await Key("ArrowRight");
            await Key("Enter");
        },
        ["ownscreen.make"] = async () =>
        {
            var screens = (ScreensViewModel)shell.Panels!.Get(BuiltInPanels.Screens);
            await screens.AddScreenAsync();
            await screens.RenameScreenAsync("Hakkında");
        },
        ["ownscreen.text"] = () => OfPart("Hakkında", "text", "text", "{title}, sürüm {version}"),
        ["ownscreen.take"] = () => Do("""{"do": "add_screen", "name": "pause", "like": "pause"}"""),
        ["ownscreen.button"] = async () =>
        {
            var screens = (ScreensViewModel)shell.Panels!.Get(BuiltInPanels.Screens);
            await Until(() => screens is { IsOwn: true, IsSettled: true, Selected: not null }, () => "the box with the buttons");
            screens.New().Single(one => one.Name == Words.Get("Part.Kind.button")).Run!();
        },
        ["ownscreen.opens"] = async () =>
        {
            await OfPart("pause", "button", "text", "Hakkında");
            await OfPart("pause", "button", "with", new JsonObject { ["screen"] = "Hakkında" });
            await OfPart("pause", "button", "do", "open");
        },
        ["ownscreen.hover"] = () => OfPart("pause", "button", "look/hover/background", "#ffcc00"),
        ["ownscreen.play"] = Start,
        ["ownscreen.see"] = async () =>
        {
            await Until(() => Services.Game.State.Line is not null, () => "the first line");
            await Key("Escape");
            await Key("ArrowDown");
            await Key("ArrowUp");
            await Key("Enter");
        },
        ["fits.play"] = Start,
        ["fits.phone"] = () => Run(() => ((GameViewModel)shell.Panels!.Get(BuiltInPanels.Game)).SetShape("Phone")),
        ["fits.open"] = async () =>
        {
            await Until(() => Services.Game.State.Line is not null, () => "the first line");
            await Key("Escape");
        },
        ["fits.percent"] = () => OfPart("pause", "text", "layout/width", "90%"),
        ["fits.wrap"] = () => OfPart("pause", "box", "layout/wrap", true),
        ["fits.large"] = () => OfPart("pause", "text", "look/size", 40),
        ["fits.upright"] = () => Run(() => ((GameViewModel)shell.Panels!.Get(BuiltInPanels.Game)).SetShape("PhoneHigh")),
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
        ["alive.mouth"] = () => OfFirst("/layers/2/talk", """["asset:images/mouth-open.png", "asset:images/mouth-shut.png"]"""),
        ["alive.eyes"] = () => OfFirst("/layers/1/blink", """["asset:images/eyes-shut.png"]"""),
        ["alive.quiet"] = () => OfFirst("/quiet", """{"scale": 0.95, "opacity": 0.7}"""),
        ["alive.play"] = Start,
        ["alive.end"] = PlayToTheEnd,
        ["keys.track"] = () => Run(() => Offer("Template.Ada", "Value.x")),
        ["keys.from"] = () => Set("rowl.animation", "/data/tracks/0/keys/0/value", "-900"),
        ["keys.between"] = () => Run(() =>
        {
            var motion = (MotionViewModel)shell.Panels!.Get(BuiltInPanels.Motion);
            motion.GoTo(0.5);
            motion.AddKey();
        }),
        ["keys.curve"] = () => Set("rowl.animation", "/data/tracks/0/keys/1/easing", "\"ease_out\""),
        ["transition.add"] = () => Run(() => Offer("Motion.Scene", "Motion.Transition")),
        ["transition.change"] = async () =>
        {
            await Set("rowl.transition", "/data/effect", "\"wipe\"");
            await Set("rowl.transition", "/data/duration", "2");
        },
        ["transition.enter"] = () => Run(() => Offer("Template.Ada", "Motion.Enter")),
        ["transition.play"] = Start,
        ["transition.see"] = PlayToTheEnd,
        ["camera.add"] = () => Run(() => Offer("Motion.Scene", "Motion.Zoom")),
        ["camera.near"] = () => Set("rowl.camera", "/data/zoom", "1.3"),
        ["camera.pan"] = async () =>
        {
            await Set("rowl.camera", "/data/position", "[250, 0]");
            await Set("rowl.camera", "/data/pan_duration", "2");
        },
        ["camera.depth"] = async () => await Do($$"""{"do": "set", "target": "{{await Part("Template.Room", "rowl.sprite")}}", "path": "/data/parallax", "value": [0.5, 1]}"""),
        ["camera.shake"] = () => Run(() => Offer("Motion.Scene", "Motion.Shake")),
        ["camera.play"] = Start,
        ["weather.add"] = () => Run(() => ((SceneViewModel)shell.Panels!.Get(BuiltInPanels.Scene)).New().Single(one => one.Name == Words.Get("Scene.NewParticles")).Run!()),
        ["weather.kind"] = async () =>
        {
            await Set("rowl.particles", "/data/kind", "\"leaves\"");
            await Set("rowl.particles", "/data/amount", "0.5");
        },
        ["weather.behind"] = () => OfLast("rowl.transform", "/data/layer", "1"),
        ["weather.own"] = () => OfLast("rowl.sprite", "/data/image", "\"asset:images/leaf.png\""),
        ["weather.tone"] = () => AddToScene("rowl.transition"),
        ["weather.gray"] = async () =>
        {
            await Set("rowl.transition", "/data/filter", """{"gray": 0.6}""");
            await Set("rowl.transition", "/data/vignette", """{"intensity": 0.6}""");
        },
        ["weather.play"] = Start,
        ["film.sheet"] = async () => await Do($$"""{"do": "add_object", "scene": "{{(await Outline()).Project!.StartScene}}", "name": "fire", "components": [{"type": "rowl.transform", "data": {"position": [448, 284], "size": [1024, 512]} }, {"type": "rowl.sprite", "data": {"image": "asset:images/fire.png"} }]}"""),
        ["film.cut"] = () => OfLast("rowl.sprite", "/data/flipbook", """{"columns": 4, "rows": 2}"""),
        ["film.film"] = async () => await Do($$"""{"do": "add_object", "scene": "{{await Called("Template.Film.Film")}}", "name": "Film", "components": [{"type": "rowl.transform", "data": {"size": [1920, 1080]} }, {"type": "rowl.sprite", "data": {"image": "asset:videos/sunrise.webm"} }, {"type": "rowl.video", "data": {} }]}"""),
        ["film.play"] = Start,
        ["film.skip"] = PlayToTheEnd,
        ["search.add"] = () => AddSpot("{}"),
        ["search.place"] = () => OfLast("rowl.transform", "/data/position", "[300, 300]"),
        ["search.name"] = () => OfLast("rowl.hotspot", "/data/text", "\"Çiçeğe bak\""),
        ["search.to"] = async () => await OfLast("rowl.hotspot", "/data/to", $"\"{await Called("Template.Plant")}\""),
        ["search.play"] = Start,
        ["search.press"] = () => Press(1),
        ["search.hide"] = () => OfLast("rowl.hotspot", "/data/show", "\"never\""),
        ["carry.make"] = () => Do("""{"do": "add_item", "name": "Yeni eşya"}"""),
        ["carry.name"] = async () => await Services.Commands.DispatchAsync(new SetFieldCommand((await Outline()).Items[0].Id, "/name", "\"Anahtar\"")),
        ["carry.gives"] = async () =>
        {
            await Set("rowl.hotspot", "/data/gives", $"\"{(await Outline()).Items[0].Id}\"");
            await Set("rowl.hotspot", "/data/stays", "true");
        },
        ["carry.wants"] = async () => await OfLast("rowl.hotspot", "/data/item", $"\"{(await Outline()).Items[0].Id}\""),
        ["carry.hint"] = () => OfLast("rowl.hotspot", "/data/locked_hint", "\"Kilitli.\""),
        ["carry.play"] = Start,
        ["carry.take"] = () => Press(1),
        ["carry.use"] = async () =>
        {
            await Key("KeyI");
            await Until(() => Services.Game.State.Screen == "bag", () => "the bag");
            // The first one marks it, the second one takes it.
            await Key("Enter");
            await Key("Enter");
            await Until(() => Services.Game.State.Screen != "bag", () => "the bag closes");
            await Key("Digit1");
        },
        ["map.add"] = () => AddSpot("""{"show": "always"}"""),
        ["map.to"] = async () => await OfLast("rowl.hotspot", "/data/to", $"\"{await Called("Template.Map.Three")}\""),
        ["map.back"] = async () =>
        {
            var (outline, home) = (await Outline(), await Called("Template.Map.Map"));
            await Write(script => script.AddExit(home, SceneScript.NewId()), at: outline.Scenes.ToList().FindIndex(one => one.Title == Words.Get("Template.Map.Three")));
        },
        ["map.when"] = async () => await OfLast("rowl.hotspot", "/data/when", $"\"{(await Outline()).Variables[0].Name}\""),
        ["map.lock"] = () => OfLast("rowl.hotspot", "/data/if_false", "\"locked\""),
        ["map.play"] = Start,
        ["map.all"] = async () =>
        {
            foreach (var place in new[] { 1, 2, 3 })
            {
                await Press(place);
                await Until(() => Services.Game.State.Scene != Services.Selection.Scene || room.IsDone, () => $"place {place}");
                await Task.Delay(300);
            }
        },
        ["messages.turn"] = async () =>
        {
            await Do("""{"do": "add_chat", "name": "Kişi"}""");
            var chat = (await Outline()).Chats[0].Id;
            await Write(script => script.Chat(Line(script).Key, chat, SceneScript.NewId(), "Mesajlar"), at: await At("Template.Messages"));
        },
        ["messages.me"] = async () => await Services.Commands.DispatchAsync(new SetFieldCommand((await Outline()).Chats[0].Id, "/me", $"\"{(await Outline()).Characters.Single(one => one.Name == Words.Get("Template.Me")).Id}\"")),
        ["messages.write"] = async () =>
        {
            var (at, outline) = (await At("Template.Messages"), await Outline());
            await AddLine("Evet.", new Teller(outline.Characters.Single(one => one.Name == Words.Get("Template.Me")).Id, ""), at);
            await AddLine("Geliyor musun?", new Teller(outline.Characters.Single(one => one.Name == Words.Get("Template.Ada")).Id, ""), at);
        },
        ["messages.picture"] = async () => await OfStart("rowl.dialogue", "/data/lines/0/picture", $"\"{await Asset("", "image")}\""),
        ["messages.play"] = Start,
        ["messages.answer"] = () => Play(first: true),
        ["meter.make"] = () => Do("""{"do": "add_variable", "name": "yakinlik", "type": "int"}"""),
        ["meter.add"] = async () => await Do($$"""{"do": "add_component", "object": "{{Services.Selection.Object}}", "component": {"type": "rowl.set_variables", "data": {} } }"""),
        ["meter.value"] = async () =>
        {
            // Without an amount nothing grows, so the lesson still waits.
            var number = (await Outline()).Variables[0].Id;
            await Set("rowl.set_variables", "/data/ops", $$"""[{"var": "{{number}}", "op": "add"}]""");
            await Task.Delay(300);
            Assert.False(room.IsDone);
            Assert.Equal("value", room.Step?.Id);
            await Set("rowl.set_variables", "/data/ops", $$"""[{"var": "{{number}}", "op": "add", "value": 1}]""");
        },
        ["meter.take"] = () => Do("""{"do": "add_screen", "name": "hud", "like": "hud"}"""),
        ["meter.part"] = async () => await Do($$"""{"do": "insert", "target": "{{await Hud()}}", "path": "/root/children", "value": {"id": "{{SceneScript.NewId()}}", "type": "meter", "with": {"value": "{time_left}", "from": 0, "to": 1}, "layout": {"left": 32, "top": 32, "width": 320, "height": 20} } }"""),
        ["meter.bind"] = async () =>
        {
            await Services.Commands.DispatchAsync(new SetFieldCommand(await Hud(), "/root/children/1/with/to", "5"));
            await Services.Commands.DispatchAsync(new SetFieldCommand(await Hud(), "/root/children/1/with/value", "\"{var_yakinlik}\""));
        },
        ["meter.play"] = Start,
        ["meter.watch"] = () => Play(first: true),
        ["richtext.bold"] = () => Say("Fener <b>söndü</b>."),
        ["richtext.wave"] = () => Say("<wave speed=2 amplitude=6>Deniz çağırıyor</wave>"),
        ["value.write"] = () => Say(Words.Get("Lesson.value.write.Sample")),
        ["value.play"] = Start,
        ["value.form"] = () => Say(Words.Get("Lesson.value.form.Sample")),
        ["value.change"] = () => Run(() => Assert.True(Rooms().Write(Rooms().Variables.Single(), "5"))),
        ["hurry.seconds"] = () => OfLast("rowl.choice", "/data/seconds", "1"),
        ["hurry.late"] = () => OfLast("rowl.choice", "/data/options/1/late", "\"too\""),
        ["hurry.play"] = Start,
        ["hurry.wait"] = Hesitate,
        ["hurry.hidden"] = async () =>
        {
            await Write(script => script.AddOption(null, SceneScript.NewId(), SceneScript.NewId()));
            await Write(script => script.Write(script.Parts().Last(one => one.Kind == PartKind.Option).Key, "Donup kaldın", false));
            var last = await Called("Template.Closer.Last");
            await Write(script => script.Lead(script.Parts().Last(one => one.Kind == PartKind.Option).Key, last));
        },
        ["hurry.only"] = () => OfLast("rowl.choice", "/data/options/2/late", "\"only\""),
        ["voice.line"] = async () => await Set("rowl.dialogue", "/data/lines/0/voice", $"\"{await Asset("hum", "audio")}\""),
        ["voice.blip"] = async () =>
        {
            await OfLast("rowl.dialogue", "/data/voice_blip/sound", $"\"{await Asset("blip", "audio")}\"");
            await OfLast("rowl.dialogue", "/data/voice_blip/pitch", "0.8");
        },
        ["voice.duck"] = () => Run(() =>
        {
            var duck = ((SoundsViewModel)shell.Panels!.Get(BuiltInPanels.Sounds)).Duck[0];
            duck.Move(0.2);
            duck.Leave();
        }),
        ["voice.play"] = Start,
        ["voice.again"] = async () =>
        {
            await Until(() => Services.Game.State.Line is not null, () => "the first line");
            await Key("Enter");
            await Key("Enter");
            await Key("KeyH");
        },
        ["mixer.filter"] = () => OfLast("rowl.ambience", "/data/dsp_filter", "\"telephone\""),
        ["style.make"] = () => Run(() => Styles().New().Single(one => one.Name == Words.Get("Styles.Like.Paper")).Run!()),
        ["style.hover"] = async () =>
        {
            var own = (await Outline()).Styles[^1].Id;
            await Until(() => Services.Selection.Subject?.Id == own, () => "the style is selected");
            await Services.Commands.DispatchAsync(new SetFieldCommand(own, "/option/hover_color", "\"#f4c95d\""));
        },
        ["style.here"] = () => Wear("Styles.UseHere"),
        ["style.play"] = Start,
        ["style.all"] = () => Wear("Styles.UseAll"),
        ["big.chapter"] = () => Do("""{"do": "add_chapter", "title": "Son"}"""),
        ["big.move"] = async () =>
        {
            var outline = await Outline();
            foreach (var title in new[] { "Village", "Forest" })
            {
                await Do($$"""{"do": "move", "id": "{{await Called($"Template.Big.{title}")}}", "into": "{{outline.Chapters[^1].Id}}"}""");
            }
        },
        ["big.frame"] = async () =>
        {
            var flow = await Map();
            flow.Select(flow.Map!.Cards.Take(2));
            flow.AddGroup(0, 0);
            await Until(() => flow.Map.Groups.Count == 1, () => "a frame");
            flow.Write(flow.Map.Groups[0], "Yolculuk");
        },
        ["big.keep"] = async () =>
        {
            var flow = await Map();
            flow.Select(flow.Map!.Cards.Take(1));
            await flow.KeepAsync();
            await Until(() => flow.Map.Templates.Count == 1, () => "a template");
            await flow.AddAsync(flow.Map.Templates[0], 0, 900);
        },
        ["big.exit"] = async () =>
        {
            var to = await Called("Template.Big.Forest");
            await Write(script => script.AddExit(to, SceneScript.NewId()), await At("Template.Big.Cross"));
        },
        ["big.when"] = async () => await Write(script => script.Condition(script.Parts().First(one => one.Kind == PartKind.Exit).Key, Words.Get("Template.Big.Variable"), false), await At("Template.Big.Cross")),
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
        ["table.make"] = () => Do("""{"do": "add_variable", "name": "puanlar", "type": "map<string,int>"}"""),
        ["table.write"] = async () => await Change("Template.Friends.WithAda", "puanlar", """, "op": "set_key", "key": "Ada", "value": 1"""),
        ["table.play"] = Start,
        ["table.watch"] = () => Play(first: true),
        ["table.forever"] = async () =>
        {
            await Stop();
            await Do("""{"do": "add_variable", "name": "bitirme_sayisi", "type": "int"}""");
        },
        ["table.scope"] = async () => await Services.Commands.DispatchAsync(new SetFieldCommand(await Variable("bitirme_sayisi"), "/scope", "\"persistent\"")),
        ["table.count"] = async () => await Change("Template.Friends.Evening", "bitirme_sayisi", """, "op": "add", "value": 1"""),
        ["table.again"] = async () =>
        {
            await Start();
            await PlayToTheEnd();
            await Stop();
            await Start();
        },
        ["dice.make"] = NewCode,
        ["dice.roll"] = () => Code($$"""function on_enter() rowl.var_set("{{Words.Get("Template.Dice.Roll")}}", math.random(1, 6)) end"""),
        ["dice.use"] = () => UseIn("Template.Dice.Jump"),
        ["dice.when"] = async () => await Write(script => script.Condition(script.Parts().First(one => one.Kind == PartKind.Exit).Key, $"{Words.Get("Template.Dice.Roll")} >= 4", false), await At("Template.Dice.Jump")),
        ["dice.play"] = Start,
        ["dice.again"] = async () =>
        {
            await Choose(0);
            await Until(() => Services.Game.State.Line is not null, () => "the jump");
            for (var back = 0; back < 5 && Services.Game.State.Options.Count == 0; back++)
            {
                Services.Game.Back();
                await Task.Delay(200);
            }
            await Choose(0);
        },
        ["code.text"] = () => Run(() => Codes().ShowBlocks(false)),
        ["code.play"] = async () =>
        {
            await Start();
            await Play(first: true);
        },
        ["code.number"] = async () =>
        {
            Codes().ShowBlocks(true);
            await Code("on_enter", "\"add\", 2", "\"add\", 5");
        },
        ["code.limit"] = async () =>
        {
            Codes().ShowBlocks(false);
            await Code("on_enter", ">= 10", ">= 20");
        },
        ["code.otherwise"] = async () => await Code("on_enter", "  end\nend", $"  else\n    rowl.var_set(\"{Words.Get("Template.Jar.State")}\", \"Daha yer var.\")\n  end\nend"),
        ["code.end"] = async () =>
        {
            await Stop();
            await Start();
            await Play(first: true);
        },
        ["moment.make"] = NewCode,
        ["moment.use"] = () => UseIn("Template.Lamp.Room"),
        ["moment.when"] = () => Code("function on_line(line)\n  if line == 2 then\n  end\nend"),
        ["moment.fade"] = () => Code("on_line", "then\n", $"then\n    rowl.set(\"{Words.Get("Template.Lamp.Lamp")}\", \"sprite.opacity\", 0, 1.5)\n"),
        ["moment.play"] = Start,
        ["moment.dark"] = PlayToTheEnd,
        ["moment.sound"] = async () =>
        {
            var bell = (await Asset("bell", "audio"))["asset:".Length..];
            await Code("on_line", "function on_line", $"function on_choice(number)\n  rowl.play(\"{bell}\")\nend\n\nfunction on_line");
        },
        ["moment.choose"] = async () =>
        {
            await Stop();
            await Start();
            await PlayToTheEnd();
        },
        ["mend.name"] = () => Code($"\"{Words.Get("Template.Mend.Typo")}\"", Words.Get("Template.Mend.Typo"), Words.Get("Template.Mend.Money")),
        ["mend.given"] = () => UseIn("Template.Mend.Door", "Template.Mend.DoorScript.File"),
        ["mend.play"] = async () =>
        {
            await Start();
            await PlayToTheEnd();
        },
        ["mend.loop"] = () => Code("while", "\"add\", 1)", "\"add\", 1)\n    i = i + 1"),
        ["mend.all"] = async () =>
        {
            await Stop();
            await Start();
            await PlayToTheEnd();
        },
        ["radio.play"] = Start,
        ["radio.tune"] = async () => await Choose(1, 1, 1, 1),
        ["radio.number"] = () => Code("\"dial\"", "dial - 6", "dial - 3"),
        ["radio.when"] = async () =>
        {
            var at = (await Outline()).Scenes.ToList().FindIndex(one => one.Id == Services.Selection.Scene);
            await Write(script => script.Condition(script.Parts().Last(one => one.Kind == PartKind.Option).Key, "dial == 3", false), at);
        },
        ["radio.end"] = async () =>
        {
            await Stop();
            await Start();
            await Choose(1, 2);
        },
        ["letters.play"] = Start,
        ["letters.wrong"] = async () => await Choose(4, 0, 2),
        ["letters.word"] = () => Code("\"letters\"", "\"VARDA\"", "\"ARAVA\""),
        ["letters.text"] = async () =>
        {
            var at = (await Outline()).Scenes.ToList().FindIndex(one => one.Id == Services.Selection.Scene);
            await Write(script => script.Write(Line(script).Key, Words.Get("Lesson.letters.text.Sample"), false), at);
        },
        ["letters.solve"] = async () =>
        {
            await Stop();
            await Start();
            await Choose(0, 3, 0, 4, 0);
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
        ["translator.take"] = () => Run(() => ((TranslationsViewModel)shell.Panels!.Get(BuiltInPanels.Translations)).Offers().Single(one => one.Name.StartsWith(Words.Get("Translate.Here"), StringComparison.Ordinal)).Run!()),
        ["translator.wrong"] = async () =>
        {
            var code = Words.Get("Template.Abroad.Code");
            var wrong = (await Services.Project.TranslationsAsync(code)).Single(one => one.Wrong is not null);
            await Translate(code, wrong.Id!, $"There are {{{Words.Get("Template.Abroad.Money")}}} coins.");
        },
        ["translator.trial"] = () => Run(() => _ = ((TranslationsViewModel)shell.Panels!.Get(BuiltInPanels.Translations)).TryAsync()),
        ["translator.play"] = async () =>
        {
            await Start();
            await Run(() => Services.Game.SetLanguage(TrialLanguage.Code));
            await PlayToTheEnd();
        },
        ["translator.old"] = () => Say("Son tren onda kalkıyor."),
        ["translator.still"] = async () =>
        {
            var code = Words.Get("Template.Abroad.Code");
            await Translate(code, (await Services.Project.TranslationsAsync(code)).Single(one => one.State == "old").Id!, "The last train leaves at ten.");
        },
        ["everyone.about"] = async () => await Do($$"""{"do": "set", "target": "{{await PartOf("Template.Everyone.Key", "rowl.sprite")}}", "path": "/data/about", "value": "Küçük bir anahtar"}"""),
        ["everyone.slow"] = () => Set("rowl.animation", "/data/speed", "0.2"),
        ["everyone.names"] = async () =>
        {
            foreach (var (name, side) in new[] { ("Template.Everyone.DoorA", "Soldaki yeşil kapı"), ("Template.Everyone.DoorB", "Sağdaki kırmızı kapı") })
            {
                await Do($$"""{"do": "set", "target": "{{await PartOf(name, "rowl.hotspot")}}", "path": "/data/text", "value": "{{side}}"}""");
            }
        },
        ["everyone.sides"] = () => Write(script => script.Write(Line(script).Key, "Soldaki yeşil kapı dışarı çıkar, sağdaki kırmızı kapı kilere iner.", false), 2),
        ["everyone.keys"] = async () =>
        {
            await Start();
            await PlayToTheEnd();
        },
        ["android.icon"] = () => OfProject("icon", "asset:images/background-1.jpg"),
        ["android.version"] = () => OfProject("version", "1.0.0"),
        ["android.id"] = () => OfProject("app_id", "com.ornek.oyun"),
        ["update.fix"] = () => Say("Yanlış düzeldi."),
        ["update.version"] = () => OfProject("version", "1.0.1"),
        ["history.one"] = async () =>
        {
            // The moment before the last one is when the line was spoiled.
            var moments = await Services.Project.HistoryAsync(9);
            await Do($$"""{"do": "back_to", "moment": {{moments[1].Moment}}, "id": "{{(await Outline()).Scenes[0].Id}}"}""");
        },
        ["history.try"] = () => Do("""{"do": "trial"}"""),
        ["history.spoil"] = () => Say("Bambaşka."),
        ["history.drop"] = () => Do("""{"do": "drop_trial"}"""),
        ["trace.play"] = async () =>
        {
            await Start();
            await PlayToTheEnd();
        },
        ["trace.mark"] = async () => Services.Game.ToggleStop(Line((await Scene(await At("Template.Trace.Gate"))).Script).Key),
        ["trace.stop"] = async () =>
        {
            await Stop();
            await Start();
            await PlayToTheEnd();
        },
        ["trace.value"] = async () =>
        {
            Services.Game.SetVariable(Words.Get("Template.Trace.Money"), 3);
            await Until(() => Services.Game.State.Variables.Any(one => one.Value?.ToString() == "3"), () => "the value");
            Services.Game.TogglePause();
            await PlayToTheEnd();
        },
        ["trace.fix"] = () => Set("rowl.set_variables", "/data/ops/0/op", "\"add\""),
        ["trace.again"] = async () =>
        {
            Services.Game.ClearStops();
            await Stop();
            await Start();
            await PlayToTheEnd();
        },
        ["files.move"] = () => Do("""{"do": "move_asset", "from": "asset:images/background-2.jpg", "to": "asset:images/oda/background-2.jpg"}"""),
        ["files.unused"] = () => Run(() => ((AssetsViewModel)shell.Panels!.Get(BuiltInPanels.Assets)).OnlyUnused = true),
        ["together.place"] = () => Share.ConnectAsync(),
        ["together.write"] = () => Say("Deniz bu sabah mor."),
        ["together.send"] = async () =>
        {
            Share.Room.Note = "İlk satır";
            await Share.SendAsync();
        },
        ["together.take"] = async () =>
        {
            await Until(() => Share.Room.Coming is { Count: 1 } && !Share.Room.IsBusy, () => "the friend has sent something");
            await Share.TakeAsync();
        },
        ["clash.take"] = () => Share.TakeAsync(),
        ["clash.mine"] = () => Run(() => Share.Choose(Share.Rows[0].Key, mine: true)),
        ["clash.own"] = () => Run(() => Share.Write(Share.Rows[1].Key, "Kumda bir şapka ve ayak izleri var.")),
        ["clash.go"] = () => Share.Room.ContinueAsync(),
        ["clash.send"] = () => Share.SendAsync(),
        ["mod.play"] = async () =>
        {
            await Start();
            await Play(first: false);
            await PlayToTheEnd();
        },
        ["mod.change"] = async () => await Write(script => script.Write(Line(script).Key, "Fenerin kapısı kilitli.", false), await At("Template.Harbour.Light")),
        ["makemod.scene"] = async () =>
        {
            await Do($$"""{"do": "add_scene", "title": "Depo", "chapter": "{{(await Outline()).Chapters[0].Id}}"}""");
            Services.Selection.SelectScene((await Outline()).Scenes.Single(one => one.Title == "Depo").Id);
        },
        ["makemod.write"] = async () => await AddLine("Sandıkların arkasında bir ışık var.", at: (await Outline()).Scenes.ToList().FindIndex(one => one.Title == "Depo")),
        ["makemod.way"] = async () =>
        {
            var to = (await Outline()).Scenes.Single(one => one.Title == "Depo").Id;
            await Write(script => script.AddOption(null, SceneScript.NewId(), SceneScript.NewId()), await At("Template.Harbour.Pier"));
            await Write(
                script =>
                {
                    var last = script.Parts().Last(one => one.Kind == PartKind.Option).Key;
                    script.Write(last, "Depoya bak", false);
                    script.Lead(last, to);
                },
                await At("Template.Harbour.Pier"));
        },
        ["makemod.play"] = async () =>
        {
            await Start();
            await Play(first: false);
            await PlayToTheEnd();
        },
        ["makemod.about"] = () => ((ExportViewModel)shell.Panels!.Get(BuiltInPanels.Export)).SetModAboutAsync("tr", "Yeni bir yer."),
        ["modcode.pick"] = () => Do($$"""{"do": "set", "target": "{{ModFile.Target}}", "path": "/script", "value": "scripts/gece.luau"}"""),
        ["modcode.play"] = Start,
        ["modcode.name"] = async () => await Do($$"""{"do": "rename_variable", "id": "{{await Variable("karanlik")}}", "to": "gece_karanlik"}"""),
        ["modcode.again"] = async () =>
        {
            await Stop();
            await Start();
        },
        ["extra.when"] = async () => await Write(script => script.Condition(script.Parts().Last(one => one.Kind == PartKind.Option).Key, "has(installed_mods, \"ada.gece\")", false), await At("Template.Harbour.Pier")),
        ["extra.play"] = async () =>
        {
            await Start();
            await Until(() => Services.Game.State.Running, () => "the game");
            for (var turn = 0; turn < 60 && Services.Game.State.Options.Count == 0; turn++)
            {
                await Key("Enter");
                await Task.Delay(50);
            }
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
        ["template.find"] = async () =>
        {
            var flow = await Map();
            flow.Query = "Üç kısa, bir uzun";
            // Others say these words as well, but only one has them for a name.
            flow.FindNext();
            Assert.Equal(flow.Query, flow.Current?.Title);
        },
        ["template.play"] = Start,
        ["template.choose"] = () => Play(first: true),
        ["template.change"] = async () =>
        {
            var (scene, outline) = (Services.Game.State.Scene, await Outline());
            await Write(script => script.Write(Line(script).Key, "Bunu ben yazdım.", false), outline.Scenes.ToList().FindIndex(one => one.Id == scene));
        },
    };

    /// <summary>The scene with this name.</summary>
    private async Task OfFirst(string path, string json) => await Services.Commands.DispatchAsync(new SetFieldCommand((await Outline()).Characters.Single(one => one.Name == Words.Get("Template.Ada")).Id, path, json));

    /// <summary>What the plus of a row in the timeline offers.</summary>
    private void Offer(string row, string what)
    {
        var motion = (MotionViewModel)shell.Panels!.Get(BuiltInPanels.Motion);
        var group = motion.Groups.Single(one => MotionViewModel.NameOf(one) == Words.Get(row));
        motion.Offers(group).Single(one => one.Name == Words.Get(what)).Run!();
    }

    /// <summary>The first component of a kind in a scene.</summary>
    private async Task<string> Part(string title, string type) => (string)((JsonArray)(await Services.Project.WrittenAsync(await Called(title)))!["objects"]!)
        .SelectMany(one => (JsonArray)one!["components"]!).First(one => (string?)one!["type"] == type)!["id"]!;

    /// <summary>A component of the object with this name, in whatever scene that is.</summary>
    private async Task<string> PartOf(string name, string type)
    {
        foreach (var scene in (await Outline()).Scenes)
        {
            if (((JsonArray)(await Services.Project.WrittenAsync(scene.Id))!["objects"]!).FirstOrDefault(one => (string?)one!["name"] == Words.Get(name)) is { } found)
            {
                return (string)((JsonArray)found["components"]!).First(one => (string?)one!["type"] == type)!["id"]!;
            }
        }
        throw new InvalidOperationException(name);
    }

    private async Task<string> Called(string title) => (await Outline()).Scenes.Single(one => one.Title == Words.Get(title)).Id;

    private async Task<int> At(string title) => (await Outline()).Scenes.ToList().FindIndex(one => one.Title == Words.Get(title));

    private async Task<string> Hud() => (await Services.Project.ScreensAsync()).Single(one => one.Name == "hud").Id!;

    /// <summary>Opens one of the lists of what the player has, when the story is over. Each lesson has only one of them.</summary>
    private async Task Extras(string screen)
    {
        await Key("Escape");
        foreach (var key in new[] { "ArrowDown", "ArrowDown", "ArrowDown", "ArrowDown", "ArrowDown", "Enter" })
        {
            await Key(key);
        }
        await Until(() => Services.Game.State.Screen == "extras", () => $"the extras, not {Services.Game.State.Screen}");
        await Key("ArrowDown");
        await Key("Enter");
        await Until(() => Services.Game.State.Screen == screen, () => $"{screen}, not {Services.Game.State.Screen}");
    }

    private async Task Achieve(int at, string path, string json) => await Services.Commands.DispatchAsync(new SetFieldCommand((await Outline()).Achievements[at].Id, path, json));

    /// <summary>Changes the last part of a kind on a screen.</summary>
    private async Task OfPart(string screen, string type, string path, JsonNode value)
    {
        var id = (await Services.Project.ScreensAsync()).Single(one => one.Name == screen).Id!;
        var root = (JsonObject)(await Services.Project.WrittenAsync(id))!["root"]!;
        var part = StorySight.Inside(root).LastOrDefault(one => (string?)one["type"] == type);
        Assert.True(part is not null, $"{room.Step?.Id}: no {type} on {screen}: {root.ToJsonString()}");
        if (room.Step?.Panel == BuiltInPanels.Inspector)
        {
            // Somebody who looks at the inspector changes what the lesson has chosen.
            await Until(() => Services.Selection.Subject?.Part == (string?)part["id"], () => $"{room.Step?.Id} has chosen {type} on {screen}, not {Services.Selection.Subject}");
        }
        await Do(new JsonObject { ["do"] = "set", ["target"] = (string?)part["id"], ["path"] = "/" + path, ["value"] = value }.ToJsonString());
    }

    private async Task AddSpot(string data) =>
        await Do($$"""{"do": "add_object", "scene": "{{(await Outline()).Project!.StartScene}}", "name": "Alan", "components": [{"type": "rowl.transform", "data": {"position": [1300, 250], "size": [360, 360]} }, {"type": "rowl.hotspot", "data": {{data}} }]}""");

    private async Task<List<JsonNode>> InStart(string type) => [.. ((JsonArray)(await Services.Project.WrittenAsync((await Outline()).Project!.StartScene!))!["objects"]!)
        .SelectMany(one => (JsonArray)one!["components"]!).Where(one => (string?)one!["type"] == type).OfType<JsonNode>()];

    private async Task OfStart(string type, string path, string json) => await Services.Commands.DispatchAsync(new SetFieldCommand((string)(await InStart(type))[0]["id"]!, path, json));

    private async Task OfLast(string type, string path, string json)
    {
        var id = (string)(await InStart(type))[^1]["id"]!;
        if (room.Step?.Panel == BuiltInPanels.Inspector)
        {
            // Somebody who looks at the inspector changes what the lesson has chosen.
            var owner = (string?)((JsonArray)(await Services.Project.WrittenAsync((await Outline()).Project!.StartScene!))!["objects"]!)
                .Single(one => ((JsonArray)one!["components"]!).Any(part => (string?)part!["id"] == id))!["id"];
            await Until(() => Services.Selection.Object == owner, () => $"{room.Step?.Id} has chosen {owner}, not {Services.Selection.Object}");
        }
        await Services.Commands.DispatchAsync(new SetFieldCommand(id, path, json));
    }

    /// <summary>Goes past the lines until the game waits for somebody to press a place, and presses it.</summary>
    private async Task Press(int place)
    {
        var (game, start, step) = (Services.Game, (await Outline()).Project!.StartScene, room.Step);
        await Until(() => game.State.Running, () => "the game");
        for (var tries = 0; tries < 40 && (game.State.Scene != start || tries < 4) && room.Step == step && !room.IsDone; tries++)
        {
            await Key("Enter");
        }
        await Key($"Digit{place}");
    }

    private async Task Pick()
    {
        var scene = (await Outline()).Scenes[0].Id;
        Services.Selection.SelectScene(scene);
        Services.Selection.SelectObject((string)(await Services.Project.WrittenAsync(scene))!["objects"]![0]!["id"]!);
    }

    private GameViewModel Rooms() => (GameViewModel)shell.Panels!.Get(BuiltInPanels.Game);

    private StylesViewModel Styles() => (StylesViewModel)shell.Panels!.Get(BuiltInPanels.Styles);

    private async Task Wear(string offer)
    {
        var styles = Styles();
        await Until(() => styles.Selected is not null, () => "a style is selected");
        styles.Offers().Single(one => one.Name == Words.Get(offer)).Run!();
    }

    private async Task<FlowViewModel> Map()
    {
        var flow = (FlowViewModel)shell.Panels!.Get(BuiltInPanels.Flow);
        await Until(() => flow.Map is { Cards.Count: > 0 }, () => "the map");
        return flow;
    }

    /// <summary>Goes on until something is asked, and then does nothing.</summary>
    private async Task Hesitate()
    {
        var (game, scene) = (Services.Game, Services.Selection.Scene);
        for (var watch = Stopwatch.StartNew(); game.State.Scene is null || game.State.Scene == scene;)
        {
            Assert.True(watch.Elapsed < TimeSpan.FromSeconds(20), "nobody waits for ever");
            await (game.State.Options.Count == 0 && game.State.Line is not null ? Key("Enter") : Task.Delay(60));
        }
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
                    await Stands("LessonForward");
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
                    if (step == lesson.Steps[^1] || (step.Panel == BuiltInPanels.Game && lesson.Steps.SkipWhile(one => one != step).ElementAt(1).Panel is { } next && next != BuiltInPanels.Game))
                    {
                        // The end comes when the author wants it to, and nobody is taken out of a game that they play.
                        Assert.True(room.IsDone);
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
        Assert.True(only is not null || LessonBook.All.Count == room.DoneCount);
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
        var asked = step.Goals.FirstOrDefault(one => one.Id == "made") ?? step.Goals[^1];
        Click(Named<Button>($"Goal-{asked.Id}")!);
        window.UpdateLayout();
        Look($"lesson-{width}-{name}-hint");
        Assert.Contains(lesson.HintOf(asked), Named<TextBlock>("LessonHint")!.Text, StringComparison.Ordinal);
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
        else if (Missions.TryGetValue(lesson.Id, out var does))
        {
            await does();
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
        Assert.Equal(open.Count == step.Goals.Count && open.All(room.Reached.Contains), room.IsDone);
        room.Forward();
    }

    private Dictionary<string, Func<Task>> Missions => new()
    {
        ["status"] = async () =>
        {
            await Do("""{"do": "add_achievement", "name": "Bahçıvan"}""");
            var screens = (ScreensViewModel)shell.Panels!.Get(BuiltInPanels.Screens);
            await screens.AddScreenAsync();
            await screens.RenameScreenAsync("Durum");
            await OfPart("Durum", "text", "text", $"{{var_{Words.Get("Template.Prize.Times")}}}");
            await OfPart("Durum", "text", "when", $"var_{Words.Get("Template.Door.Variable")}");
            await OfPart("Durum", "button", "with", new JsonObject { ["screen"] = "achievements" });
            await OfPart("Durum", "button", "do", "open");
            await Do("""{"do": "add_screen", "name": "pause", "like": "pause"}""");
            await OfPart("pause", "button", "with", new JsonObject { ["screen"] = "Durum" });
            await OfPart("pause", "button", "do", "open");
        },
        ["release"] = async () =>
        {
            await AddToScene("rowl.sprite", """{"image": "asset:images/background-1.jpg", "about": "Uzakta bir fener"}""");
            await Start();
            await Until(() => Services.Game.State.Running, () => "the game");
            var game = (GameViewModel)shell.Panels!.Get(BuiltInPanels.Game);
            foreach (var (shape, goal) in new[] { ("PhoneHigh", "narrow"), ("Phone", "wide") })
            {
                await Run(() => game.SetShape(shape));
                await Until(() => room.Reached.Contains(goal), () => goal);
            }
            await Stop();
            Click(Named<Button>("Goal-watched")!);
            Click(Named<Button>("Goal-fixed")!);
        },
        ["minigame"] = async () =>
        {
            var chapter = (await Outline()).Chapters[0].Id;
            await Do("""{"do": "add_variable", "name": "kazandi", "type": "bool"}""");
            foreach (var title in new[] { "Kazandın", "Kaybettin" })
            {
                await Do($$"""{"do": "add_scene", "title": "{{title}}", "chapter": "{{chapter}}"}""");
            }
            await NewCode();
            await Code("function on_choice(number)\n  if number == 2 then\n    rowl.var_set(\"kazandi\", true)\n  else\n    rowl.var_set(\"kazandi\", false)\n  end\nend");
            var scenes = (await Outline()).Scenes;
            Services.Selection.SelectScene(scenes[0].Id);
            await Codes().UseHereAsync();
            await Write(script => script.AddChoice(SceneScript.NewId(), SceneScript.NewId(), Look(script, PartKind.Prompt), "Seçim"));
            await Write(script => script.Write(script.Parts().Last(one => one.Kind == PartKind.Option).Key, "Makas", false));
            foreach (var said in new[] { "Taş", "Kâğıt" })
            {
                await Write(script => script.AddOption(null, SceneScript.NewId(), SceneScript.NewId()));
                await Write(script => script.Write(script.Parts().Last(one => one.Kind == PartKind.Option).Key, said, false));
            }
            await Write(script => script.AddExit(scenes[1].Id, SceneScript.NewId()));
            await Write(script => script.Condition(script.Parts().Last(one => one.Kind == PartKind.Exit).Key, "kazandi", false));
            await Write(script => script.AddExit(scenes[2].Id, SceneScript.NewId()));
            await Write(script => script.AddExit(scenes[0].Id, SceneScript.NewId()), 2);
        },
        ["tense"] = async () =>
        {
            await Set("rowl.choice", "/data/seconds", "5");
            await Set("rowl.choice", "/data/options/1/late", "\"too\"");
            await Say("Birinin <shake intensity=2>yardıma</shake> ihtiyacı var.");
            await AddToScene("rowl.ambience", $$"""{"track": "{{await Asset("sea", "audio")}}"}""");
            await AddToScene("rowl.sound", $$"""{"track": "{{await Asset("bell", "audio")}}"}""");
        },
        ["opening"] = async () =>
        {
            await Write(script => script.Write(Line(script).Key, "", false));
            await AddToScene("rowl.transition", """{"duration": 2}""");
            await AddToScene("rowl.camera", """{"zoom": 1.2, "zoom_duration": 4}""");
            await AddToScene("rowl.particles");
            await AddToScene("rowl.ambience", $$"""{"track": "{{await Asset("sea", "audio")}}"}""");
            await Until(() => room.Reached.Count == 5, () => $"opening: {string.Join(' ', room.Reached)}");
            await Start();
            await PlayToTheEnd();
        },
        ["locked"] = async () =>
        {
            await Do("""{"do": "add_item", "name": "Anahtar"}""");
            await Do("""{"do": "add_variable", "name": "cicek", "type": "bool"}""");
            var (key, plant, way) = ((await Outline()).Items[0].Id, await Called("Template.Plant"), await Called("Template.Outside"));
            await Do($$"""{"do": "add_object", "scene": "{{plant}}", "name": "Bil", "components": [{"type": "rowl.set_variables", "data": {"ops": [{"var": "{{(await Outline()).Variables.Single(one => one.Name == "cicek").Id}}", "op": "set", "value": true}]} }]}""");
            await AddSpot($$"""{"text": "Çiçek", "to": "{{plant}}"}""");
            await AddSpot($$"""{"text": "Çekmece", "gives": "{{key}}", "stays": true, "when": "cicek", "if_false": "locked", "locked_hint": "Sıkışmış."}""");
            await AddSpot($$"""{"text": "Kapı", "to": "{{way}}", "item": "{{key}}", "by_itself": true, "locked_hint": "Kilitli."}""");
            await AddSpot($$"""{"text": "Pencere", "to": "{{plant}}"}""");
            await Until(() => room.Reached.Count == 4, () => $"locked: {string.Join(' ', room.Reached)}");
            await Start();
            await Press(1);
            await Task.Delay(300);
            await Press(2);
            await Task.Delay(300);
            await Key("Digit2");
            await Until(() => Services.Game.State.Scene == way, () => $"the way out, not {Services.Game.State}");
            await PlayToTheEnd();
        },
    };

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
