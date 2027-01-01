// SPDX-License-Identifier: FSL-1.1-MIT
using System.Text.Json.Nodes;
using Rowl.Editor.Core.Panels;
using Panel = Rowl.Editor.Core.ViewModels.BuiltInPanels;

namespace Rowl.Editor.Core.ViewModels.Lessons;

/// <summary>
/// All lessons, in their order. A lesson has one goal and few steps; each of them is one thing to do. It
/// never does anything for the author, and only looks at what became of it, so every way there counts.
/// </summary>
public static class LessonBook
{
    public static IReadOnlyList<Lesson> All { get; } =
    [
        // The first steps: at the end there is a small game that can be played.
        new("first", 1, 5, LessonNeeds.None,
        [
            Look("scenes", Panel.Scenes),
            Look("write", Panel.Script),
            Look("preview", Panel.Scene),
            Look("inspector", Panel.Inspector),
            Do("name", Panel.Script, "Script.Title", (now, then) => Titles(now) != Titles(then)),
            Do("line", Panel.Script, "Script.Line", (now, then) => now.Story.Said != then.Story.Said && now.Story.Lines() > 0),
            Do("more", Panel.Script, "Script.End|Script.Line", (now, then) => now.Story.Lines() > then.Story.Lines()),
            Look("see", Panel.Scene),
        ]),
        new("character", 1, 5, LessonNeeds.None,
        [
            Look("why"),
            Do("make", Panel.Characters, "Character.New", (now, then) => now.Story.Outline?.Characters.Count > then.Story.Outline?.Characters.Count),
            Do("name", Panel.Inspector, "Character.Name", (now, then) => Names(now) != Names(then)),
            Do("color", Panel.Inspector, "Character.Color", (now, then) => Colors(now) != Colors(then)),
            Do("say", Panel.Script, "Script.End", (now, then) => now.Story.Lines(spoken: true) > then.Story.Lines(spoken: true)),
            Look("see", Panel.Scene),
        ]),
        new("scenes", 1, 6, LessonNeeds.None,
        [
            Look("why"),
            Do("make", Panel.Scenes, "Scenes.New", (now, then) => now.Story.Scenes.Count > then.Story.Scenes.Count),
            Do("write", Panel.Script, "Script.Line|Script.End", (now, then) => now.Story.Lines() > then.Story.Lines()),
            Do("return", Panel.Scenes, "FirstScene", (now, _) => now.Scene is { } scene && scene == now.Story.Start),
            Do("link", Panel.Script, "Script.End", (now, then) => now.Story.Ways > then.Story.Ways),
            Look("flow", Panel.Flow),
        ]) { Brings = [Panel.Scene] },
        new("choice", 1, 6, LessonNeeds.None,
        [
            Look("why"),
            Do("add", Panel.Script, "Script.End", (now, then) => now.Story.Count("rowl.choice") > then.Story.Count("rowl.choice")),
            Do("options", Panel.Script, "Script.OptionHint|Script.AddOption", (now, then) => Written(now) >= Written(then) + 2),
            Do("lead", Panel.Script, "Script.GoesOn|Script.Leads", (now, then) => Led(now) >= Led(then) + 2),
            Look("flow", Panel.Flow),
        ]) { Brings = [Panel.Scene] },
        new("play", 1, 5, LessonNeeds.None,
        [
            Do("start", null, "Play", (now, _) => now.Game.Running),
            Do("end", Panel.Game, null, (now, _) => now.Game.Over),
            Do("stop", null, "Play|Action.play-stop", (now, _) => !now.Plays),
            Do("change", Panel.Script, "Script.Line", (now, then) => now.Story.Said != then.Story.Said),
            Do("undo", null, "Undo", (now, _) => now.Story.Steps?.Redo > 0),
            Do("redo", null, "Redo", (now, _) => now.Story.Steps?.Redo == 0),
            Do("name", Panel.History, "MomentName|History.Name", (now, then) => now.Story.Named > then.Story.Named),
        ]),
        new("panels", 1, 4, LessonNeeds.None,
        [
            Look("why"),
            Do("go", null, "Workspaces|Places", (now, then) => now.Desk.Current != then.Desk.Current),
            Do("open", null, "AddPanel|Chooser", (now, then) => PanelsOf(now) > PanelsOf(then)),
            Do("close", null, "Panel.More", (now, then) => PanelsOf(now) < PanelsOf(then)),
            Do("find", null, "Search|More", (now, _) => now.Front == "palette"),
            Do("back", null, "Workspaces|Places", (now, _) => now.Front is null && now.Desk.Current == "write"),
        ]) { Place = LessonPlace.Usual },

        // A game that others would like to play.
        new("assets", 2, 5, LessonNeeds.Images,
        [
            Look("why", Panel.Assets),
            Do("place", Panel.Assets, "Tiles", (now, then) => now.Story.Count("rowl.sprite") > then.Story.Count("rowl.sprite")),
            Do("behind", Panel.Scene, null, (now, then) => Places(now) != Places(then)),
            Look("see", Panel.Scene),
        ]) { Brings = [Panel.Objects] },
        new("stage", 2, 6, LessonNeeds.Images,
        [
            Look("why", Panel.Scene),
            Do("add", Panel.Scene, "Scene.New", (now, then) => now.Story.Objects > then.Story.Objects),
            Do("move", Panel.Scene, null, (now, then) => Places(now) != Places(then)),
            Do("inspector", Panel.Inspector, null, (now, then) => Places(now) != Places(then)),
            Look("objects", Panel.Objects),
        ]),
        new("sound", 2, 6, LessonNeeds.Sounds,
        [
            Look("why", Panel.Sounds),
            Do("hear", Panel.Sounds, "Sound.Play|Files", (now, _) => now.Hears, isOptional: true),
            Do("music", Panel.Assets, "Tiles", (now, then) => Sounding(now) > Sounding(then)),
            Do("mix", Panel.Sounds, "Sound.Mixer|Sound.Channel.music", (now, then) => now.Story.Project != then.Story.Project),
            Do("play", null, "Play", (now, _) => now.Game.Running),
        ]),
        new("variables", 2, 8, LessonNeeds.Scenes | LessonNeeds.Choice,
        [
            Look("why"),
            Do("make", Panel.Variables, "Variables.New", (now, then) => now.Story.Outline?.Variables.Count > then.Story.Outline?.Variables.Count),
            Do("pick", Panel.Scene, null, (now, _) => now.Object is not null),
            Do("set", Panel.Inspector, "Inspector.AddComponent", (now, then) => now.Story.Count("rowl.set_variables") > then.Story.Count("rowl.set_variables")),
            Do("value", Panel.Inspector, null, (now, then) => now.Story.As("rowl.set_variables") != then.Story.As("rowl.set_variables")),
            Do("when", Panel.Script, "Script.OptionHint", (now, then) => now.Story.Conditions > then.Story.Conditions),
            Do("play", null, "Play", (now, _) => now.Game.Running),
            Look("watch", Panel.Game, "Game.Watch"),
        ]),
        new("screens", 2, 6, LessonNeeds.None,
        [
            Look("why", Panel.Screens),
            Do("take", Panel.Screens, "Screens.Take", (now, then) => now.Story.Screens.Count > then.Story.Screens.Count),
            Do("change", Panel.Screens, null, (now, then) => string.Concat(now.Story.Screens.Values) != string.Concat(then.Story.Screens.Values)),
            Look("back", Panel.Screens, "Screens.Menu"),
        ]) { Brings = [Panel.Inspector] },
        new("saves", 2, 5, LessonNeeds.None,
        [
            Look("why"),
            Do("start", null, "Play", (now, _) => now.Game.Running),
            Do("pause", Panel.Game, null, (now, _) => now.Game.Screen is "pause" or "saves"),
            Do("save", Panel.Game, null, (now, _) => now.Game.Screen == "saves"),
            Do("end", Panel.Game, null, (now, _) => now.Game.Over),
        ]),
        new("export", 2, 6, LessonNeeds.None,
        [
            Look("issues", Panel.Issues),
            Do("open", null, "Export|More", (now, _) => now.Desk.IsSeen(Panel.Export)),
            Look("about", Panel.Export),
            Do("make", Panel.Export, "ExportStart", (now, then) => now.Made > then.Made, isOptional: true),
            Look("give", Panel.Export),
        ]),

        // One thing each, in any order.
        new("motion", 3, 6, LessonNeeds.Images,
        [
            Look("why", Panel.Motion),
            Do("ready", Panel.Motion, "Motion.Add", (now, then) => now.Story.Count("rowl.animation") > then.Story.Count("rowl.animation")),
            Look("play", Panel.Motion, "Motion.Play"),
            Do("change", Panel.Motion, null, (now, then) => now.Story.As("rowl.animation") != then.Story.As("rowl.animation")),
        ]) { Brings = [Panel.Objects] },
        new("expressions", 3, 5, LessonNeeds.Character | LessonNeeds.Images,
        [
            Look("why", Panel.Characters),
            Do("make", Panel.Characters, "Character.NewExpression|Character.Expressions", (now, then) => Expressions(now) > Expressions(then)),
            Do("layer", Panel.Characters, "Character.Layers|Character.NewLayer", (now, then) => now.Story.Cast != then.Story.Cast),
            Do("use", Panel.Script, "Script.Expression", (now, then) => Faces(now) != Faces(then)),
        ]) { Brings = [Panel.Assets] },
        new("transition", 3, 5, LessonNeeds.Scenes,
        [
            Look("why"),
            Do("add", Panel.Motion, "Motion.Add", (now, then) => now.Story.Count("rowl.transition") > then.Story.Count("rowl.transition")),
            Do("change", Panel.Motion, null, (now, then) => now.Story.As("rowl.transition") != then.Story.As("rowl.transition")),
            Do("camera", Panel.Motion, "Motion.Add", (now, then) => now.Story.Count("rowl.camera") > then.Story.Count("rowl.camera")),
            Do("zoom", Panel.Motion, null, (now, then) => now.Story.As("rowl.camera") != then.Story.As("rowl.camera")),
        ]) { Brings = [Panel.Objects] },
        new("richtext", 3, 4, LessonNeeds.None,
        [
            Look("why"),
            Do("bold", Panel.Script, "Script.Line", (now, then) => now.Story.Marked("<b>") > then.Story.Marked("<b>")),
            Do("wave", Panel.Script, "Script.Line", (now, then) => now.Story.Marked("<wave speed=") > then.Story.Marked("<wave speed=")),
            Look("see", Panel.Scene),
        ]),
        new("mixer", 3, 5, LessonNeeds.Sounds,
        [
            Look("why", Panel.Sounds),
            Do("ambience", Panel.Assets, "Tiles", (now, then) => now.Story.Count("rowl.ambience") > then.Story.Count("rowl.ambience")),
            Do("level", Panel.Sounds, "Sound.Mixer|Sound.Channel.ambience", (now, then) => now.Story.Project != then.Story.Project),
            Do("scene", Panel.Sounds, "Sound.PlayScene|Sound.Mixer", (now, _) => now.Hears, isOptional: true),
        ]),
        new("list", 3, 6, LessonNeeds.Scenes,
        [
            Look("why"),
            Do("make", Panel.Variables, "Variables.New", (now, then) => Lists(now) > Lists(then)),
            Do("pick", Panel.Scene, null, (now, _) => now.Object is not null),
            Do("push", Panel.Inspector, "Inspector.AddComponent", (now, then) => Pushes(now) > Pushes(then)),
            Do("play", null, "Play", (now, _) => now.Game.Running),
            Look("watch", Panel.Game, "Game.Watch"),
        ]),
        new("script", 3, 6, LessonNeeds.None,
        [
            Look("why", Panel.Code),
            Do("make", Panel.Code, "Code.Add", (now, then) => now.Story.Scripts.Count > then.Story.Scripts.Count),
            Look("text", Panel.Code, "Blocks|Code.Editor"),
            Look("insert", Panel.Code, "Code.Insert"),
            Do("use", Panel.Code, "Action.menu", (now, then) => Uses(now) > Uses(then)),
        ]) { Brings = [Panel.Scene] },
        new("history", 3, 5, LessonNeeds.None,
        [
            Look("why", Panel.History),
            Do("name", Panel.History, "MomentName|History.Name", (now, then) => now.Story.Named > then.Story.Named),
            Do("change", Panel.Script, "Script.Line", (now, then) => now.Story.Said != then.Story.Said),
            Do("back", Panel.History, "GoBack|MomentList", (now, then) => now.Story.Said != then.Story.Said),
        ]),
        new("translate", 3, 6, LessonNeeds.None,
        [
            Look("why", Panel.Translations),
            Do("add", Panel.Translations, "Translate.Add", (now, then) => now.Story.Translated.Languages > then.Story.Translated.Languages),
            Do("write", Panel.Translations, "Translate.BoxHint|Texts", (now, then) => now.Story.Translated.Texts > then.Story.Translated.Texts),
            Look("see", Panel.Scene),
        ]),
        new("tryout", 3, 5, LessonNeeds.None,
        [
            Look("why"),
            Do("mark", Panel.Script, "Script.Line", (now, _) => now.IsMarked),
            Do("start", null, "Play", (now, _) => now.Game.Running),
            Do("speed", Panel.Game, "Game.Speed", (now, then) => Math.Abs(now.Game.Speed - then.Game.Speed) > 0.01),
            Look("shape", Panel.Game, "Game.Shape"),
            Do("stop", null, "Play|Action.play-stop", (now, _) => !now.Plays),
        ]),
        new("settings", 3, 4, LessonNeeds.None,
        [
            Do("open", null, "Settings|More", (now, _) => now.Front == "settings"),
            Do("theme", null, null, (now, then) => Looks(now) != Looks(then)),
            Do("close", null, "App.Close", (now, _) => now.Front is null),
            Do("own", null, "Workspace.New|Places", (now, then) => now.Desk.Workspaces.Count > then.Desk.Workspaces.Count),
        ]) { Place = LessonPlace.Own },

        // Kinds of games.
        new("template", 4, 4, LessonNeeds.Character | LessonNeeds.Scenes | LessonNeeds.Choice,
        [
            Look("flow", Panel.Flow),
            Look("cast", Panel.Characters),
            Do("play", null, "Play", (now, _) => now.Game.Running),
            Do("end", Panel.Game, null, (now, _) => now.Game.Over),
            Do("stop", null, "Play|Action.play-stop", (now, _) => !now.Plays),
            Look("home", null, "Home"),
        ]),
    ];

    public static Lesson? Find(string id) => All.FirstOrDefault(one => one.Id == id);

    /// <summary>The first that is still to be done; null when there is none.</summary>
    public static Lesson? After(IReadOnlyDictionary<string, int> steps) => All.FirstOrDefault(one => !IsDone(one, steps));

    public static bool IsDone(Lesson lesson, IReadOnlyDictionary<string, int> steps)
    {
        ArgumentNullException.ThrowIfNull(lesson);
        ArgumentNullException.ThrowIfNull(steps);
        return steps.GetValueOrDefault(lesson.Id) >= lesson.Steps.Count;
    }

    private static LessonStep Look(string id, string? panel = null, string? at = null) => new(id, panel, at, null);

    private static LessonStep Do(string id, string? panel, string? at, Func<LessonSight, LessonSight, bool> done, bool isOptional = false) =>
        new(id, panel, at, done) { IsOptional = isOptional };

    private static string Titles(LessonSight sight) => string.Join('\n', sight.Story.Outline?.Scenes.Select(one => one.Title) ?? []);

    private static string Names(LessonSight sight) => string.Join('\n', sight.Story.Outline?.Characters.Select(one => one.Name) ?? []);

    private static string Colors(LessonSight sight) => string.Join('\n', sight.Story.Outline?.Characters.Select(one => one.Color) ?? []);

    private static int Expressions(LessonSight sight) => sight.Story.Outline?.Characters.Sum(one => one.Expressions.Count) ?? 0;

    private static string Faces(LessonSight sight) => string.Join('\n', sight.Story.Parts.Select(part => part.Expression));

    /// <summary>Options that say something.</summary>
    private static int Written(LessonSight sight) => sight.Story.Options.Count(one => one.Text.Trim().Length > 0);

    private static int Led(LessonSight sight) => sight.Story.Options.Count(one => one.To is not null);

    private static string Places(LessonSight sight) => sight.Story.As("rowl.transform");

    private static int Sounding(LessonSight sight) =>
        sight.Story.Count("rowl.music") + sight.Story.Count("rowl.sound") + sight.Story.Count("rowl.ambience");

    private static int Lists(LessonSight sight) => sight.Story.Outline?.Variables.Count(one => one.Type.StartsWith("list", StringComparison.Ordinal)) ?? 0;

    private static int Pushes(LessonSight sight) =>
        sight.Story.Of("rowl.set_variables").Sum(one => (one["ops"] as JsonArray)?.Count(what => (string?)what?["op"] == "push") ?? 0);

    private static int Uses(LessonSight sight) => sight.Story.Scripts.Sum(one => one.Uses + (one.IsEverywhere ? 1 : 0));

    private static int PanelsOf(LessonSight sight) => sight.Desk.Workspaces.Sum(one => one.Panels.Count()) + sight.Desk.Apart.Count;

    private static string Looks(LessonSight sight) =>
        $"{sight.Settings.Theme} {sight.Settings.Scale} {sight.Settings.HighContrast} {sight.Settings.LessMotion} {string.Join(' ', sight.Settings.DarkColors)} {string.Join(' ', sight.Settings.LightColors)}";
}
