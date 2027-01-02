// SPDX-License-Identifier: FSL-1.1-MIT
using System.Text.Json;
using System.Text.Json.Nodes;
using System.Text.RegularExpressions;
using Rowl.Editor.Core.Models;
using Rowl.Editor.Core.Script;
using Rowl.Editor.Core.Services;
using Rowl.Editor.Core.Translation;
using Panel = Rowl.Editor.Core.ViewModels.BuiltInPanels;

namespace Rowl.Editor.Core.ViewModels.Lessons;

/// <summary>
/// All lessons, in their order. A lesson has one goal and few steps; each of them is one thing to do. It
/// never does anything for the author, and only looks at what became of it, so every way there counts.
/// </summary>
public static partial class LessonBook
{
    public static IReadOnlyList<Lesson> All { get; } =
    [
        // At the end of these there is a small game that somebody else can play.
        new("first", "1", 5, LessonNeeds.None,
        [
            Look("scenes", Panel.Scenes),
            Look("write", Panel.Script),
            Look("preview", Panel.Scene),
            Look("inspector", Panel.Inspector),
            Do("name", Panel.Script, "Script.Title", (now, then) => Titles(now) != Titles(then)),
            Do("line", Panel.Script, "Script.Line", (now, then) => now.Story.Said != then.Story.Said && now.Story.Lines() > 0) with { Beside = Panel.Scene },
            Do("more", Panel.Script, "Script.End|Script.Line", (now, then) => now.Story.Lines() > then.Story.Lines()) with { Beside = Panel.Scene },
            Look("see", Panel.Scene) with { Shows = LastLine },
        ]),
        new("character", "1", 5, LessonNeeds.None,
        [
            Look("why"),
            Do("make", Panel.Characters, "Character.New", (now, then) => now.Story.Outline?.Characters.Count > then.Story.Outline?.Characters.Count),
            Do("name", Panel.Inspector, "Character.Name", (now, then) => Names(now) != Names(then)) with { Beside = Panel.Characters, Shows = Cast },
            Do("color", Panel.Inspector, "Character.Color", (now, then) => Colors(now) != Colors(then)) with { Beside = Panel.Characters, Shows = Cast },
            Do("say", Panel.Script, "Script.End", (now, then) => now.Story.Lines(spoken: true) > then.Story.Lines(spoken: true)),
            Look("see", Panel.Scene) with { Shows = Spoken },
        ]) { After = ["first"] },
        new("scenes", "1", 6, LessonNeeds.None,
        [
            Look("why"),
            Do("make", Panel.Scenes, "Scenes.New", (now, then) => Named(now) > Named(then)),
            Do("write", Panel.Script, "Script.Line|Script.End", (now, then) => now.Story.Lines() > then.Story.Lines()) with { Shows = NewScene },
            Do("return", Panel.Scenes, "FirstScene", (now, _) => now.Scene is { } scene && scene == now.Story.Start),
            Do("link", Panel.Script, "Script.End", (now, then) => now.Story.Ways > then.Story.Ways),
            Look("flow", Panel.Flow),
        ]) { Brings = [Panel.Scene], After = ["first"] },
        new("choice", "1", 6, LessonNeeds.None,
        [
            Look("why"),
            Do("add", Panel.Script, "Script.End", (now, then) => now.Story.Count("rowl.choice") > then.Story.Count("rowl.choice")),
            Do("options", Panel.Script, "Script.OptionHint|Script.AddOption", (now, then) => Written(now) >= Written(then) + 2) with { Shows = Chooses },
            Do("lead", Panel.Script, "Script.GoesOn|Script.Leads", (now, then) => Led(now) >= Led(then) + 2) with { Shows = Chooses },
            Look("flow", Panel.Flow),
        ]) { Brings = [Panel.Scene], After = ["scenes"] },
        new("play", "1", 5, LessonNeeds.None,
        [
            Do("start", null, "Play", (now, _) => now.Game.Running) with { Shows = First },
            Do("end", Panel.Game, null, (now, _) => now.Game.Over),
            Do("stop", null, "Play|Action.play-stop", (now, _) => !now.Plays),
            Do("change", Panel.Script, "Script.Line", (now, then) => now.Story.Said != then.Story.Said),
            Do("undo", null, "Undo", (now, _) => now.Story.Steps?.Redo > 0) with { Beside = Panel.Script },
            Do("redo", null, "Redo", (now, _) => now.Story.Steps?.Redo == 0) with { Beside = Panel.Script },
            Do("name", Panel.History, "MomentName|History.Name", (now, then) => now.Story.Named > then.Story.Named),
        ]) { After = ["choice"] },
        new("export", "1", 6, LessonNeeds.None,
        [
            Look("issues", Panel.Issues),
            Do("open", null, "Export|More", (now, _) => now.Desk.IsSeen(Panel.Export)),
            Look("about", Panel.Export),
            Do("make", Panel.Export, "ExportStart", (now, then) => now.Made > then.Made, isOptional: true),
            Look("give", Panel.Export),
        ]) { After = ["play"] },
        new("third", "1", 6, LessonNeeds.Character | LessonNeeds.Scenes | LessonNeeds.Choice,
        [
            Mission(
                new("option", (now, _) => now.Story.FirstOptions.Count > 2),
                new("scene", (now, _) => NewWays(now).Any(one => Said(now, one).Count() > 1)),
                new("who", (now, _) => NewWays(now).Any(one => Said(now, one).Any(line => IsNewcomer(now, line)))),
                new("played", (now, _) => now.Game.Over && NewWays(now).Any(now.Seen.Contains), Stays: true),
                new("made", (now, then) => now.Made > then.Made, Stays: true)),
        ]) { Kind = LessonKind.Mission, Place = LessonPlace.Usual, After = ["character", "scenes", "choice", "export"] },

        // A game that others would like to play.
        new("panels", "2", 5, LessonNeeds.None,
        [
            Look("why"),
            Do("go", null, "Workspaces|Places", (now, then) => now.Desk.Current != then.Desk.Current),
            Do("open", null, "AddPanel|Chooser", (now, then) => PanelsOf(now) > PanelsOf(then)),
            Do("close", null, "Panel.More", (now, then) => PanelsOf(now) < PanelsOf(then)),
            Do("find", null, "Search|More", (now, _) => now.Front == "palette"),
            Do("guide", null, "Search|More", (now, _) => now.Desk.IsSeen(Panel.Guide)),
            Do("back", null, "Workspaces|Places", (now, _) => now.Front is null && now.Desk.Current == "write"),
        ]) { Place = LessonPlace.Usual, After = ["play"] },
        new("assets", "2", 5, LessonNeeds.Images,
        [
            Look("why", Panel.Assets),
            Do("place", Panel.Assets, "Tiles", (now, then) => now.Story.Count("rowl.sprite") > then.Story.Count("rowl.sprite")),
            Do("behind", Panel.Scene, null, (now, then) => Places(now) != Places(then)) with { Shows = Picture },
            Look("see", Panel.Scene),
        ]) { Brings = [Panel.Objects], After = ["first"] },
        new("stage", "2", 6, LessonNeeds.Images,
        [
            Look("why", Panel.Scene),
            Do("add", Panel.Scene, "Scene.New", (now, then) => now.Story.Objects > then.Story.Objects),
            Do("move", Panel.Scene, null, (now, then) => Places(now) != Places(then)) with { Shows = Picture },
            Do("inspector", Panel.Inspector, "Schema.Transform.Position", (now, then) => Places(now) != Places(then)) with { Beside = Panel.Scene, Shows = Picture },
            Look("objects", Panel.Objects),
        ]) { After = ["assets"] },
        new("sound", "2", 6, LessonNeeds.Sounds,
        [
            Look("why", Panel.Sounds),
            Do("hear", Panel.Sounds, "Sound.Play|Files", (now, _) => now.Hears, isOptional: true),
            Do("music", Panel.Assets, "Tiles", (now, then) => Sounding(now) > Sounding(then)),
            Do("mix", Panel.Sounds, "Sound.Mixer|Sound.Channel.music", (now, then) => now.Story.Project != then.Story.Project),
            Do("play", null, "Play", (now, _) => now.Game.Running),
        ]) { After = ["assets"] },
        new("variables", "2", 6, LessonNeeds.Scenes | LessonNeeds.Choice,
        [
            Look("why"),
            Do("make", Panel.Variables, "Variables.New", (now, then) => Yes(now) > Yes(then)),
            Do("pick", Panel.Scene, null, (now, _) => now.Object is not null) with { Shows = Door },
            Do("set", Panel.Inspector, "Inspector.AddComponent", (now, then) => now.Story.Count("rowl.set_variables") > then.Story.Count("rowl.set_variables")) with { Shows = Box },
            Do("value", Panel.Inspector, "Schema.SetVariables.Ops.Var#|Schema.SetVariables.Ops", (now, then) => Sets(now) > Sets(then)) with { Shows = Setter },
            Ask("guess", 3, 1),
            Do("play", null, "Play", (now, _) => now.Game.Running) with { Shows = First },
            Do("watch", Panel.Game, null, (now, _) => now.Game.Variables.Any(one => one.Value is JsonValue value && value.TryGetValue(out bool isSo) && isSo)),
        ]) { After = ["choice"] },
        new("condition", "2", 7, LessonNeeds.Scenes | LessonNeeds.Choice | LessonNeeds.Variable,
        [
            Look("why"),
            Do("back", Panel.Script, "Script.End", (now, _) => now.Story.Start is { } start && SetIn(now).Any(one => LeadsTo(now, one, start))) with { Shows = WhereSet },
            Do("option", Panel.Script, "Script.AddOption", (now, then) => now.Story.FirstOptions.Count > then.Story.FirstOptions.Count) with { Shows = LastOption },
            Do("when", Panel.Script, "Block.PickCondition|Script.Insert|Script.More", (now, then) => now.Story.Guarded.Count() > then.Story.Guarded.Count()) with { Shows = LastOption },
            Ask("guess", 3, 1),
            Do("closed", null, "Play", (now, _) => now.Offers(open: false)) with { Shows = First },
            Do("open", Panel.Game, null, (now, _) => now.Offers(open: true)),
            Do("lock", Panel.Inspector, "Schema.Choice.Options.IfFalse#|Schema.Choice.Options", (now, _) => now.Story.Choices.Any(one => (string?)one["if_false"] == "locked" && !string.IsNullOrWhiteSpace((string?)one["locked_hint"]))) with { Shows = Guard },
            Look("which"),
        ]) { After = ["variables"] },
        new("repair", "2", 5, LessonNeeds.None,
        [
            Look("why", Panel.Issues),
            Do("way", Panel.Issues, "story.dead_link|schema.missing_target|editor.missing_target|Script.SceneGone", (now, _) => !now.HasIssue("story.dead_link", "schema.missing_target", "editor.missing_target")),
            Do("picture", Panel.Issues, "editor.missing_asset|Schema.Sprite.Image", (now, _) => !now.HasIssue("editor.missing_asset")),
            Do("name", Panel.Issues, "story.condition_failed|Script.When|Block.PickCondition", (now, _) => !now.HasIssue("story.condition_failed")),
            Do("play", null, "Play", (now, _) => now.Game.Running) with { Shows = First },
            Do("end", Panel.Game, null, (now, _) => now.Game.Over),
        ]) { Kind = LessonKind.Repair, Template = Template.Broken, Brings = [Panel.Script, Panel.Scene, Panel.Inspector], After = ["scenes", "condition"] },
        new("screens", "2", 6, LessonNeeds.None,
        [
            Look("why", Panel.Screens),
            Do("take", Panel.Screens, "Screens.Take", (now, then) => now.Story.Screens.Count > then.Story.Screens.Count),
            Do("pick", Panel.Screens, null, (now, _) => now.Part is { Length: > 0 }),
            Do("change", Panel.Inspector, "Part.background", (now, then) => string.Concat(now.Story.Screens.Values) != string.Concat(then.Story.Screens.Values)) with { Beside = Panel.Screens },
            Look("back", Panel.Screens, "Screens.Menu"),
        ]) { Brings = [Panel.Inspector], After = ["first"] },
        new("saves", "2", 5, LessonNeeds.None,
        [
            Look("why"),
            Do("start", null, "Play", (now, _) => now.Game.Running),
            Do("pause", Panel.Game, null, (now, _) => now.Game.Screen is "pause" or "saves"),
            Do("save", Panel.Game, null, (now, _) => now.Game.Screen == "saves"),
            Do("end", Panel.Game, null, (now, _) => now.Game.Over),
        ]) { After = ["play"] },
        new("endings", "2", 5, LessonNeeds.Scenes,
        [
            Look("why", Panel.Endings),
            Do("add", Panel.Endings, "Endings.New", (now, _) => Ends(now) > 0),
            Do("name", Panel.Inspector, "Extra.Hint", (now, _) => now.Story.Endings.Any(one => !string.IsNullOrWhiteSpace((string?)one["hint"]))) with { Shows = Ending },
            Do("play", null, "Play", (now, _) => now.Game.Running) with { Shows = First },
            Do("end", Panel.Game, null, (now, _) => now.Game.Over),
            Do("show", Panel.Game, null, (now, _) => now.Game.Screen == "endings"),
        ]) { After = ["choice"] },
        new("short", "2", 15, LessonNeeds.Scenes | LessonNeeds.Choice,
        [
            Mission(
                new("scenes", (now, _) => now.Story.PartsOf.Keys.Count(one => Said(now, one).Any()) > 2),
                new("picture", (now, _) => now.Story.Of("rowl.sprite").Any(one => !string.IsNullOrEmpty((string?)one["image"]))),
                new("music", (now, _) => now.Story.Count("rowl.music") > 0),
                new("memory", (now, _) => Sets(now) > 0 && now.Story.Conditions > 0),
                new("endings", (now, _) => Ends(now) > 1),
                new("issues", (now, _) => now.Issues?.Any(one => one.IsMistake) == false),
                new("made", (now, then) => now.Made > then.Made, Stays: true),
                new("given", null)),
        ]) { Kind = LessonKind.Mission, Place = LessonPlace.Usual, After = ["assets", "sound", "condition", "endings", "export"] },

        // From here on everybody goes where they want: these make a scene come alive.
        new("expressions", "A", 5, LessonNeeds.Character | LessonNeeds.Images,
        [
            Look("why", Panel.Characters),
            Do("make", Panel.Characters, "Character.NewExpression|Character.Expressions", (now, then) => Expressions(now) > Expressions(then)),
            Do("layer", Panel.Characters, "Character.Layers|Character.NewLayer", (now, then) => now.Story.Cast != then.Story.Cast),
            Do("use", Panel.Script, "Script.Expression", (now, then) => Faces(now) != Faces(then)) with { Shows = Faced },
        ]) { Brings = [Panel.Assets], After = ["character"] },
        new("motion", "A", 6, LessonNeeds.Images,
        [
            Look("why", Panel.Motion),
            Do("ready", Panel.Motion, "Motion.Add", (now, then) => now.Story.Count("rowl.animation") > then.Story.Count("rowl.animation")),
            Look("play", Panel.Motion, "Motion.Play"),
            Do("change", Panel.Motion, null, (now, then) => now.Story.As("rowl.animation") != then.Story.As("rowl.animation")) with { Shows = Of("rowl.animation") },
        ]) { Brings = [Panel.Objects], After = ["assets"] },
        new("alive", "A", 6, LessonNeeds.None,
        [
            Look("why", Panel.Characters),
            Do("mouth", Panel.Inspector, "Character.Talk", (now, _) => LayersWith(now, "talk") > 0) with { Beside = Panel.Characters, Shows = Layer(2) },
            Do("eyes", Panel.Inspector, "Character.Blink", (now, _) => LayersWith(now, "blink") > 0) with { Beside = Panel.Characters, Shows = Layer(1) },
            Do("quiet", Panel.Inspector, "Character.Quiet", (now, _) => now.Story.People.Any(one => Number(one["quiet"]?["scale"], 1) < 1 && Number(one["quiet"]?["opacity"], 1) < 1)) with { Beside = Panel.Characters, Shows = Layer(1) },
            Do("play", null, "Play", (now, _) => now.Game.Running) with { Shows = First },
            Do("end", Panel.Game, null, (now, _) => now.Game.Over),
        ]) { Template = Template.Alive, After = ["expressions"] },
        new("keys", "A", 7, LessonNeeds.None,
        [
            Look("why", Panel.Motion),
            Do("track", Panel.Motion, "Motion.Add#", (now, _) => Keys(now, "x").Count > 1) with { Shows = Somebody },
            Do("from", Panel.Motion, null, (now, _) => Keys(now, "x") is [{ At: 0, Value: -900 }, ..]),
            Ask("guess", 3, 1),
            Look("play", Panel.Motion, "Motion.Play"),
            Do("between", Panel.Motion, "Motion.AddKey", (now, _) => Keys(now, "x") is { Count: > 2 } keys && keys.Any(one => one.Value is not (-900 or 0))),
            Do("curve", Panel.Motion, "Schema.Animation.Tracks.Keys.Easing", (now, then) => string.Join(' ', Keys(now, "x").Select(one => one.Easing)) != string.Join(' ', Keys(then, "x").Select(one => one.Easing))),
        ]) { Template = Template.Shots, Brings = [Panel.Objects], After = ["motion"] },
        new("transition", "A", 6, LessonNeeds.None,
        [
            Look("why", Panel.Motion),
            Do("add", Panel.Motion, "Motion.Add", (now, _) => now.Story.In(LastOf(now), "rowl.transition").Any()) with { Shows = LastScene },
            Do("change", Panel.Inspector, "Schema.Transition.Effect|Schema.Transition.Duration", (now, then) => Differ(now, then, "rowl.transition", "effect") && Differ(now, then, "rowl.transition", "duration")) with { Beside = Panel.Motion, Shows = Newest("rowl.transition") },
            Do("enter", Panel.Motion, "Motion.Add#", (now, _) => now.Story.In(LastOf(now), "rowl.transform").Any(one => (string?)one["enter"]?["effect"] is not (null or "none") && Number(one["enter"]?["duration"], 0) > 0)) with { Shows = Inside },
            Do("play", null, "Play", (now, _) => now.Game.Running) with { Shows = First },
            Do("see", Panel.Game, null, (now, _) => now.Seen.Contains(LastOf(now) ?? "")),
        ]) { Template = Template.Shots, Brings = [Panel.Objects], After = ["scenes"] },
        new("camera", "A", 7, LessonNeeds.None,
        [
            Look("why", Panel.Motion),
            Do("add", Panel.Motion, "Motion.Add", (now, _) => now.Story.Count("rowl.camera") > 0) with { Shows = LastScene },
            Do("near", Panel.Inspector, "Schema.Camera.Zoom", (now, _) => now.Story.Of("rowl.camera").Any(one => Number(one["zoom"], 1) > 1)) with { Beside = Panel.Motion, Shows = Newest("rowl.camera") },
            Do("pan", Panel.Inspector, "Schema.Camera.PanDuration|Schema.Camera.Position", (now, _) => now.Story.Of("rowl.camera").Any(one => Number(one["pan_duration"], 0) > 0 && Moves(one["position"]))) with { Beside = Panel.Motion, Shows = Newest("rowl.camera") },
            Do("depth", Panel.Inspector, "Schema.Sprite.Parallax", (now, _) => now.Story.In(LastOf(now), "rowl.sprite").Any(one => one["parallax"] is JsonArray { Count: 2 } way && Number(way[0], 1) < 1)) with { Beside = Panel.Motion, Shows = Backdrop },
            Do("shake", Panel.Motion, "Motion.Add", (now, _) => now.Story.Of("rowl.camera").Any(one => Number(one["shake"]?["intensity"], 0) > 0 && Number(one["shake"]?["duration"], 0) > 0)),
            Do("play", null, "Play", (now, _) => now.Game.Running),
            Look("calm", Panel.Game),
        ]) { Template = Template.Shots, Brings = [Panel.Objects], After = ["stage"] },
        new("weather", "A", 6, LessonNeeds.None,
        [
            Do("add", Panel.Scene, "Scene.New", (now, then) => now.Story.Count("rowl.particles") > then.Story.Count("rowl.particles")),
            Do("kind", Panel.Inspector, "Schema.Particles.Kind", (now, _) => now.Story.Of("rowl.particles").Any(one => (string?)one["kind"] is not (null or "rain") && Number(one["amount"], 1) < 1)) with { Beside = Panel.Scene, Shows = Newest("rowl.particles") },
            Do("behind", Panel.Inspector, "Schema.Transform.Layer", (now, _) => IsBehind(now)) with { Beside = Panel.Scene, Shows = Newest("rowl.particles") },
            Do("own", Panel.Inspector, "Schema.Sprite.Image", (now, _) => Pictured(now)) with { Beside = Panel.Scene, Shows = Newest("rowl.particles") },
            Do("tone", Panel.Inspector, "Inspector.AddComponent", (now, _) => now.Story.In(now.Story.Start, "rowl.transition").Any()) with { Beside = Panel.Scene, Shows = Empty },
            Do("gray", Panel.Inspector, "Schema.Transition.Filter.Gray|Schema.Transition.Filter", (now, _) => now.Story.Of("rowl.transition").Any(one => Number(one["filter"]?["gray"], 0) > 0 && Number(one["vignette"]?["intensity"], 0) > 0)) with { Beside = Panel.Scene, Shows = Newest("rowl.transition") },
            Do("play", null, "Play", (now, _) => now.Game.Running) with { Shows = First },
            Look("see", Panel.Game),
        ]) { Template = Template.Shots, In = "scene", After = ["stage"] },
        new("film", "A", 7, LessonNeeds.None,
        [
            Look("why", Panel.Assets),
            Do("sheet", Panel.Assets, "Tiles", (now, then) => now.Story.Count("rowl.sprite") > then.Story.Count("rowl.sprite")) with { Shows = First },
            Do("cut", Panel.Inspector, "Schema.Sprite.Flipbook.Columns|Schema.Sprite.Flipbook", (now, _) => now.Story.Of("rowl.sprite").Any(one => Number(one["flipbook"]?["columns"], 1) == 4 && Number(one["flipbook"]?["rows"], 1) == 2)) with { Beside = Panel.Scene, Shows = Somebody },
            Do("film", Panel.Assets, "Tiles", (now, _) => now.Story.Count("rowl.video") > 0) with { Shows = Bare },
            Do("play", null, "Play", (now, _) => now.Game.Running) with { Shows = First },
            Do("skip", Panel.Game, null, (now, _) => now.Game.Over),
            Look("own"),
        ]) { Template = Template.Film, In = "scene", Brings = [Panel.Scene, Panel.Scenes], After = ["assets"] },
        new("opening", "A", 15, LessonNeeds.None,
        [
            Mission(
                new("silent", (now, _) => now.Story.Start is { } start && now.Story.PartsOf.TryGetValue(start, out var parts) && !parts.Any(part => part.Kind == PartKind.Line && part.Text.Trim().Length > 0) && now.Story.In(start, "rowl.sprite").Any()),
                new("transition", (now, _) => now.Story.In(now.Story.Start, "rowl.transition").Any(one => Number(one["duration"], 1) > 0)),
                new("camera", (now, _) => now.Story.In(now.Story.Start, "rowl.camera").Any(one => (Number(one["zoom"], 1) != 1 && Number(one["zoom_duration"], 0) > 0) || (Moves(one["position"]) && Number(one["pan_duration"], 0) > 0))),
                new("weather", (now, _) => now.Story.In(now.Story.Start, "rowl.particles").Any() || now.Story.In(now.Story.Start, "rowl.transition").Any(one => one["filter"] is JsonObject { Count: > 0 })),
                new("sound", (now, _) => now.Story.In(now.Story.Start, "rowl.ambience").Any(one => one["track"] is not null)),
                new("next", (now, _) => now.Seen.Distinct().Count() > 1, Stays: true)),
        ]) { Kind = LessonKind.Mission, Place = LessonPlace.Usual, Template = Template.Shots, After = ["transition", "camera", "weather", "sound"] },

        // Games in which one does more than read.
        new("search", "C", 6, LessonNeeds.None,
        [
            Look("why", Panel.Scene),
            Do("add", Panel.Scene, "Scene.New", (now, then) => now.Story.Spots.Count > then.Story.Spots.Count),
            Do("place", Panel.Scene, null, (now, then) => Places(now) != Places(then)) with { Shows = Spot() },
            Do("name", Panel.Inspector, "Schema.Hotspot.Text", (now, then) => SpotsWith(now, "text") > SpotsWith(then, "text")) with { Beside = Panel.Scene, Shows = Spot() },
            Do("to", Panel.Inspector, "Schema.Hotspot.To", (now, then) => SpotsWith(now, "to") > SpotsWith(then, "to")) with { Shows = Spot() },
            Do("play", null, "Play", (now, _) => now.Game.Running) with { Shows = First },
            Do("press", Panel.Game, null, (now, _) => now.Story.Spots.Any(one => now.Seen.Contains((string?)one.Data["to"] ?? ""))),
            Do("hide", Panel.Inspector, "Schema.Hotspot.Show", (now, _) => now.Story.Spots.Any(one => (string?)one.Data["show"] == "never")) with { Shows = Spot() },
            Look("aloud"),
        ]) { Template = Template.Look, In = "scene", After = ["stage"] },
        new("carry", "C", 8, LessonNeeds.None,
        [
            Do("make", Panel.Items, "Items.New", (now, then) => now.Story.Outline?.Items.Count > then.Story.Outline?.Items.Count),
            Do("name", Panel.Inspector, "Item.Name", (now, then) => Carried(now) != Carried(then)) with { Shows = Item },
            Do("gives", Panel.Inspector, "Schema.Hotspot.Gives|Schema.Hotspot.Stays", (now, _) => now.Story.Spots.Any(one => one.Data["gives"] is not null && (bool?)one.Data["stays"] == true)) with { Beside = Panel.Scene, Shows = Spot(one => one["to"] is null) },
            Do("wants", Panel.Inspector, "Schema.Hotspot.Item", (now, then) => SpotsWith(now, "item") > SpotsWith(then, "item")) with { Beside = Panel.Scene, Shows = Spot(one => one["to"] is not null) },
            Do("hint", Panel.Inspector, "Schema.Hotspot.LockedHint", (now, then) => SpotsWith(now, "locked_hint") > SpotsWith(then, "locked_hint")) with { Shows = Spot(one => one["item"] is not null) },
            Ask("guess", 3, 1),
            Do("play", null, "Play", (now, _) => now.Game.Running) with { Shows = First },
            Do("take", Panel.Game, null, (now, _) => Bag(now) > 0),
            Do("use", Panel.Game, null, (now, _) => now.Story.Spots.Any(one => one.Data["item"] is not null && now.Seen.Contains((string?)one.Data["to"] ?? ""))),
        ]) { Template = Template.Carry, After = ["search", "condition"] },
        new("map", "C", 7, LessonNeeds.None,
        [
            Look("why", Panel.Scene),
            Do("add", Panel.Scene, "Scene.New", (now, then) => now.Story.Spots.Count > then.Story.Spots.Count),
            Do("to", Panel.Inspector, "Schema.Hotspot.To", (now, then) => SpotsWith(now, "to") > SpotsWith(then, "to")) with { Beside = Panel.Scene, Shows = Spot() },
            Do("back", Panel.Script, "Script.End", (now, then) => now.Story.Ways > then.Story.Ways && now.Story.Start is { } start && now.Story.Spots.All(one => LeadsTo(now, (string?)one.Data["to"], start))) with { Shows = Astray },
            Do("when", Panel.Inspector, "Schema.Hotspot.When", (now, then) => SpotsWith(now, "when") > SpotsWith(then, "when")) with { Beside = Panel.Scene, Shows = Spot() },
            Do("lock", Panel.Inspector, "Schema.Hotspot.IfFalse", (now, _) => now.Story.Spots.Any(one => !string.IsNullOrEmpty((string?)one.Data["when"]) && (string?)one.Data["if_false"] == "locked")) with { Shows = Spot(one => !string.IsNullOrEmpty((string?)one["when"])) },
            Do("play", null, "Play", (now, _) => now.Game.Running) with { Shows = First },
            Do("all", Panel.Game, null, (now, _) => now.Story.Spots.All(one => now.Seen.Contains((string?)one.Data["to"] ?? ""))),
        ]) { Template = Template.Map, In = "scene", After = ["search", "condition"] },
        new("messages", "C", 6, LessonNeeds.None,
        [
            Do("turn", Panel.Script, "Script.Line", (now, _) => now.Story.Parts.Any(one => one.Chat is not null)) with { Beside = Panel.Scene },
            Do("me", Panel.Inspector, "Chat.Me", (now, _) => now.Story.Chats.Any(one => one["me"] is not null)) with { Beside = Panel.Scene, Shows = Chat },
            Do("write", Panel.Script, "Script.End", (now, then) => Messages(now) >= Messages(then) + 2) with { Beside = Panel.Scene, Shows = LastMessage },
            Do("picture", Panel.Inspector, "Schema.Dialogue.Lines.Picture", (now, _) => now.Story.Of("rowl.dialogue").Any(one => (one["lines"] as JsonArray)?.Any(line => line?["picture"] is not null) == true)) with { Beside = Panel.Scene, Shows = Message },
            Do("play", null, "Play", (now, _) => now.Game.Running) with { Shows = First },
            Do("answer", Panel.Game, null, (now, _) => now.Chosen > 0),
        ]) { Template = Template.Talk, After = ["choice"] },
        new("meter", "C", 8, LessonNeeds.None,
        [
            Look("why"),
            Do("make", Panel.Variables, "Variables.New", (now, then) => Numbers(now) > Numbers(then)),
            Do("add", Panel.Inspector, "Inspector.AddComponent", (now, then) => now.Story.Count("rowl.set_variables") > then.Story.Count("rowl.set_variables")) with { Shows = Helped },
            Do("value", Panel.Inspector, "Schema.SetVariables.Ops.Var#|Schema.SetVariables.Ops", (now, _) => Raises(now)) with { Shows = Setter },
            Do("take", Panel.Screens, "WhichScreen|Screens.Take", (now, _) => now.Story.Screens.ContainsKey("hud")),
            Do("part", Panel.Screens, "Screens.NewPart", (now, _) => Meters(now).Any()),
            Do("bind", Panel.Inspector, "Part.value", (now, _) => Meters(now).Any(one => ShowsNumber(now, one) && one["with"]?["to"]?.ToString() == "5")) with { Beside = Panel.Screens, Shows = Meter },
            Do("play", null, "Play", (now, _) => now.Game.Running) with { Shows = First },
            Do("watch", Panel.Game, null, (now, _) => now.Game.Variables.Any(one => one.Value is JsonValue value && value.TryGetValue(out double amount) && amount > 0)),
        ]) { Template = Template.Closer, Brings = [Panel.Scenes, Panel.Scene], After = ["variables", "screens"] },
        new("locked", "C", 15, LessonNeeds.None,
        [
            Mission(
                new("spots", (now, _) => now.Story.Spots.Count > 3),
                new("item", (now, _) => now.Story.Spots.Any(one => one.Data["gives"] is { } found && now.Story.Spots.Any(two => (string?)two.Data["item"] == (string?)found))),
                new("second", (now, _) => now.Story.Spots.Any(one => !string.IsNullOrWhiteSpace((string?)one.Data["when"])) && Sets(now) > 0),
                new("hints", (now, _) => now.Story.Spots.Where(one => one.Data["item"] is not null || !string.IsNullOrWhiteSpace((string?)one.Data["when"])).ToList() is { Count: > 1 } shut && shut.All(one => !string.IsNullOrWhiteSpace((string?)one.Data["locked_hint"])
                    // A place that hides until then says nothing.
                    && (string.IsNullOrWhiteSpace((string?)one.Data["when"]) || (string?)one.Data["if_false"] == "locked"))),
                new("out", (now, _) => now.Game.Over && now.Story.Spots.Any(one => one.Data["item"] is not null && now.Seen.Contains((string?)one.Data["to"] ?? "")), Stays: true)),
        ]) { Kind = LessonKind.Mission, Place = LessonPlace.Usual, Template = Template.Look, After = ["carry"] },

        // How a story is told.
        new("richtext", "B", 4, LessonNeeds.None,
        [
            Look("why"),
            Do("bold", Panel.Script, "Script.Line", (now, then) => now.Story.Marked("<b>") > then.Story.Marked("<b>")),
            Do("wave", Panel.Script, "Script.Line", (now, then) => now.Story.Marked("<wave speed=") > then.Story.Marked("<wave speed=")),
            Look("see", Panel.Scene),
        ]) { After = ["first"] },
        new("value", "B", 6, LessonNeeds.None,
        [
            Look("why"),
            Do("write", Panel.Script, "Script.Line", (now, _) => now.Story.Outline?.Variables.Any(one => now.Story.Said.Contains($"{{{one.Name}}}", StringComparison.Ordinal)) == true) with { Shows = First },
            Do("play", null, "Play", (now, _) => now.Game.Running) with { Shows = First },
            Look("zero", Panel.Game),
            Do("form", Panel.Script, "Script.Line", (now, _) => now.Story.Outline?.Variables.Any(one => Regex.IsMatch(now.Story.Said, $@"\{{\s*\${one.Name}\s*->.*\*\[", RegexOptions.Singleline)) == true) with { Beside = Panel.Game, Shows = First },
            Ask("guess", 3, 0),
            Do("change", Panel.Game, "GameValue-para|GameValue-money|Game.Watch", (now, _) => now.Game.Variables.Any(one => one.Value is JsonValue value && value.TryGetValue(out double number) && number != 0)),
            Look("both", Panel.Game),
        ]) { Template = Template.Purse, After = ["variables", "richtext"] },
        new("hurry", "B", 6, LessonNeeds.None,
        [
            Look("why", Panel.Script),
            Do("seconds", Panel.Inspector, "Schema.Choice.Seconds", (now, _) => now.Story.Of("rowl.choice").Any(one => Number(one["seconds"], 0) > 0)) with { Shows = Newest("rowl.choice") },
            Do("late", Panel.Inspector, "Schema.Choice.Options.Late#|Schema.Choice.Options", (now, _) => Late(now, "too").Any()) with { Shows = Newest("rowl.choice") },
            Do("play", null, "Play", (now, _) => now.Game.Running) with { Shows = First },
            Do("wait", Panel.Game, null, (now, _) => Late(now, "too").Any(now.Seen.Contains)),
            Do("hidden", Panel.Script, "Script.AddOption", (now, then) => NewWays(now).Any()) with { Shows = LastOption },
            Do("only", Panel.Inspector, "Schema.Choice.Options.Late#|Schema.Choice.Options", (now, _) => Late(now, "only").Any()) with { Shows = Newest("rowl.choice") },
            Look("fair", Panel.Script),
        ]) { Template = Template.Closer, After = ["condition"] },
        new("voice", "B", 7, LessonNeeds.None,
        [
            Look("why"),
            Do("line", Panel.Inspector, "Schema.Dialogue.Lines.Voice", (now, _) => now.Story.Parts.Any(one => one.HasVoice)) with { Shows = FirstSaid },
            Do("blip", Panel.Inspector, "Schema.Dialogue.VoiceBlip.Sound|Schema.Dialogue.VoiceBlip", (now, _) => now.Story.Of("rowl.dialogue").Any(one => one["voice_blip"] is JsonObject blip && !string.IsNullOrEmpty((string?)blip["sound"]) && Number(blip["pitch"], 1) != 1)) with { Shows = Box },
            Ask("guess", 3, 1),
            Do("duck", Panel.Sounds, "Sound.duck|Sound.Mixer", (now, then) => now.Story.Project != then.Story.Project),
            Do("play", null, "Play", (now, _) => now.Game.Running) with { Shows = First },
            Do("again", Panel.Game, null, (now, _) => now.Game.Screen == "history"),
            Look("replay", Panel.Game),
        ]) { Template = Template.Voices, After = ["sound"] },
        new("mixer", "B", 6, LessonNeeds.Sounds,
        [
            Look("why", Panel.Sounds),
            Do("ambience", Panel.Assets, "Tiles", (now, then) => now.Story.Count("rowl.ambience") > then.Story.Count("rowl.ambience")),
            Do("level", Panel.Sounds, "Sound.Mixer|Sound.Channel.ambience", (now, then) => now.Story.Project != then.Story.Project),
            Do("filter", Panel.Inspector, "Schema.Ambience.DspFilter", (now, _) => now.Story.Of("rowl.ambience").Any(one => (string?)one["dsp_filter"] == "telephone")) with { Beside = Panel.Sounds, Shows = Newest("rowl.ambience") },
            Do("scene", Panel.Sounds, "Sound.PlayScene|Sound.Mixer", (now, _) => now.Hears, isOptional: true),
            Look("red", Panel.Sounds),
        ]) { After = ["sound"] },
        new("style", "B", 7, LessonNeeds.None,
        [
            Look("why", Panel.Styles),
            Do("make", Panel.Styles, "Styles.New", (now, then) => now.Story.Styles.Count > then.Story.Styles.Count),
            Do("hover", Panel.Inspector, "Style.hover_color", (now, then) => Hovers(now) != Hovers(then)) with { Beside = Panel.Styles, Shows = Style },
            Do("here", Panel.Styles, "Tree", (now, _) => now.Story.Scenes.Any(one => IsDressed(now, one))),
            Do("play", null, "Play", (now, _) => now.Game.Running) with { Shows = First },
            Look("see", Panel.Game),
            Do("all", Panel.Styles, "Tree", (now, _) => now.Story.Scenes.All(one => IsDressed(now, one))),
            Do("font", Panel.Styles, "GameFont", (now, then) => now.Story.Project != then.Story.Project, isOptional: true),
        ]) { Template = Template.Closer, After = ["choice"] },
        new("big", "B", 8, LessonNeeds.None,
        [
            Look("why", Panel.Flow),
            Do("chapter", Panel.Scenes, "Scenes.New", (now, then) => now.Story.Outline?.Chapters.Count > then.Story.Outline?.Chapters.Count),
            Do("move", Panel.Scenes, "Tree", (now, _) => now.Story.Outline is { } all && all.Scenes.GroupBy(one => one.Chapter).Count(one => one.Count() > 1) > 1),
            Do("frame", Panel.Flow, null, (now, _) => Kept(now, "groups").Any(one => (string?)one["title"] is { Length: > 0 } title && title != Words.Get("Flow.GroupTitle"))),
            Do("keep", Panel.Flow, null, (now, then) => Kept(now, "templates").Any() && now.Story.Scenes.Count > then.Story.Scenes.Count),
            Do("exit", Panel.Script, "Script.End", (now, _) => now.Story.PartsOf.Values.Any(one => Exits(one).Count > 1)) with { Shows = Crossing },
            Do("when", Panel.Script, "Block.PickCondition|Script.More", (now, _) => now.Story.PartsOf.Values.Any(one => Exits(one) is [{ When: { } when }, .., { When: null }] && !string.IsNullOrWhiteSpace(when))) with { Shows = FirstExit },
            Ask("guess", 3, 0),
            Look("last", Panel.Flow),
        ]) { Brings = [Panel.Scene], Template = Template.Big, After = ["condition"] },
        new("template", "B", 8, LessonNeeds.None,
        [
            Look("flow", Panel.Flow),
            Do("find", Panel.Flow, "Flow.Search", (now, _) => now.Scene is { } scene && scene == Contact(now)),
            Ask("guess", 3, 1),
            Do("play", null, "Play", (now, _) => now.Game.Running) with { Shows = now => Contact(now) is { } scene && scene != now.Scene ? new(scene) : null },
            Do("choose", Panel.Game, null, (now, _) => Answers(now)),
            Look("watch", Panel.Game, "GameValue-answered|Game.Watch"),
            Do("change", Panel.Script, "Script.Line", (now, then) => now.Story.Said != then.Story.Said) with { Beside = Panel.Game, Shows = now => now.Game.Scene is { } scene && scene != now.Scene ? new(scene) : null },
            Look("home", null, "Home"),
        ]) { Template = Template.Sample, After = ["choice"] },
        new("tense", "B", 15, LessonNeeds.None,
        [
            Mission(
                new("timed", (now, _) => now.Story.Of("rowl.choice").Any(one => Number(one["seconds"], 0) > 0)),
                new("late", (now, _) => Late(now, "too", "only").Any()),
                new("text", (now, _) => now.Story.Marked("<pause") + now.Story.Marked("<shake") > 0),
                new("sounds", (now, _) => now.Story.Scenes.Any(one => Sounding(now, (string?)one["id"]) > 1))),
        ]) { Kind = LessonKind.Mission, Place = LessonPlace.Usual, Template = Template.Closer, After = ["richtext", "hurry", "mixer"] },

        // Menus, and what a player collects.
        new("prizes", "D", 8, LessonNeeds.None,
        [
            Do("add", Panel.Achievements, "Achievements.New", (now, then) => now.Story.Achievements.Count > then.Story.Achievements.Count),
            Do("text", Panel.Inspector, "Achievement.Text|Achievement.Name", (now, _) => now.Story.Achievements.Any(one => Says(one, "text") && Says(one, "name") && !((string)one["name"]!).StartsWith(Words.Get("Achievements.Called"), StringComparison.Ordinal))) with { Shows = Achievement },
            Do("when", Panel.Inspector, "Achievement.When", (now, _) => now.Story.Achievements.Any(one => Says(one, "when") && Named(now, "bool").Any(((string)one["when"]!).Contains))) with { Shows = Achievement },
            Do("more", Panel.Achievements, "Achievements.New", (now, then) => now.Story.Achievements.Count > then.Story.Achievements.Count),
            Do("count", Panel.Inspector, "Achievement.Target", (now, _) => now.Story.Achievements.Any(one => Named(now, "int").Contains((string?)one["progress"]) && Number(one["target"], 1) == 3)) with { Shows = Achievement },
            Do("secret", Panel.Inspector, "Achievement.Secret", (now, _) => now.Story.Achievements.Any(one => one["secret"]?.GetValueKind() == JsonValueKind.True)) with { Shows = Achievement },
            Do("play", null, "Play", (now, _) => now.Game.Running) with { Shows = First },
            Do("win", Panel.Game, null, (now, _) => now.Game.Over && now.Game.Variables.Any(one => one.Value?.GetValueKind() == JsonValueKind.True)),
            Do("list", Panel.Game, null, (now, _) => now.Game.Screen == "achievements"),
        ]) { Template = Template.Prize, Brings = [Panel.Scene], After = ["condition"] },
        new("gallery", "D", 7, LessonNeeds.None,
        [
            Do("pictures", Panel.Gallery, "Gallery.New", (now, _) => now.Story.Pictures.Count(Shown) > 1),
            Do("read", Panel.Inspector, "Extra.Text", (now, _) => now.Story.Pictures.Any(one => Says(one, "text"))) with { Shows = now => Newest(now, now.Story.Pictures) },
            Do("piece", Panel.MusicRoom, "MusicRoom.New", (now, _) => now.Story.Tracks.Any(one => Says(one, "track"))),
            Do("name", Panel.Inspector, "Extra.Name", (now, then) => Titled(now.Story.Tracks) != Titled(then.Story.Tracks)) with { Shows = now => Newest(now, now.Story.Tracks) },
            Ask("guess", 3, 1),
            Do("play", null, "Play", (now, _) => now.Game.Running) with { Shows = First },
            Do("end", Panel.Game, null, (now, _) => now.Game.Over),
            Do("open", Panel.Game, null, (now, _) => now.Game.Screen == "picture"),
        ]) { Template = Template.Trip, Brings = [Panel.Scene], After = ["stage", "sound"] },
        new("chapters", "D", 8, LessonNeeds.None,
        [
            Do("make", Panel.Scenes, "Scenes.New", (now, then) => now.Story.Chapters.Count > then.Story.Chapters.Count),
            Do("move", Panel.Scenes, "Tree", (now, _) => now.Story.Outline is { } all && all.Scenes.GroupBy(one => one.Chapter).Count(one => one.Count() > 1) > 1),
            Do("select", Panel.Inspector, "Extra.Selectable", (now, _) => Chosen(now).Any()) with { Beside = Panel.Scenes, Shows = Chapter },
            Do("value", Panel.Inspector, "Extra.Value#|Extra.Values", (now, _) => Carries(now).Any()) with { Beside = Panel.Scenes, Shows = Chapter },
            Do("play", null, "Play", (now, _) => now.Game.Running) with { Shows = First },
            Do("end", Panel.Game, null, (now, _) => now.Game.Over),
            Do("again", Panel.Game, null, (now, _) => !now.Game.Over && Carries(now).Any(one => now.Game.Variables.Any(held => held.Name == one.Name && held.Value?.ToString() == one.Value))),
            Look("replay", Panel.Game),
        ]) { Template = Template.Trip, Brings = [Panel.Script, Panel.Scene], After = ["variables"] },
        new("ownscreen", "D", 9, LessonNeeds.None,
        [
            Do("make", Panel.Screens, "WhichScreen", (now, _) => Own(now).Any(one => !one.StartsWith(Words.Get("Screens.NewName"), StringComparison.Ordinal))),
            Do("text", Panel.Inspector, "Part.text", (now, _) => Within(now, Own(now)).Any(one => (string?)one["type"] == "text" && Value().IsMatch((string?)one["text"] ?? ""))) with { Beside = Panel.Screens, Shows = Saying },
            Do("take", Panel.Screens, "WhichScreen|Screens.Take", (now, _) => now.Story.Screens.ContainsKey("pause")),
            Do("button", Panel.Screens, "Screens.NewPart", (now, then) => Buttons(now) > Buttons(then)) with { Shows = Pause },
            Do("opens", Panel.Inspector, "Part.screen|Part.do", (now, _) => Doors(now).Any()) with { Beside = Panel.Screens, Shows = NewButton },
            Do("hover", Panel.Inspector, "Part.Group.hover", (now, then) => Lit(now) != Lit(then)) with { Beside = Panel.Screens, Shows = NewButton },
            Do("play", null, "Play", (now, _) => now.Game.Running) with { Shows = First },
            Do("see", Panel.Game, null, (now, _) => now.Game.Screen is { } open && Own(now).Contains(open)),
        ]) { Template = Template.Trip, After = ["screens"] },
        new("fits", "D", 7, LessonNeeds.None,
        [
            Do("play", null, "Play", (now, _) => now.Game.Running) with { Shows = First },
            Do("phone", Panel.Game, "Game.Shape", (now, _) => now.Shape is > 2.1 and < 2.3),
            Do("open", Panel.Game, null, (now, _) => now.Game.Screen == "pause"),
            Do("percent", Panel.Inspector, "Part.width", (now, _) => Within(now, ["pause"]).Any(one => (string?)one["type"] == "text" && one["layout"]?["width"]?.ToString().EndsWith('%') == true)) with { Beside = Panel.Screens, Shows = now => Inside(now, "pause", one => (string?)one["type"] == "text" && one["layout"]?["width"] is not null) },
            Do("wrap", Panel.Inspector, "Part.wrap", (now, _) => Within(now, ["pause"]).Any(one => one["layout"]?["wrap"]?.GetValueKind() == JsonValueKind.True)) with { Beside = Panel.Screens, Shows = now => Inside(now, "pause", one => (string?)one["layout"]?["direction"] == "row") },
            Look("see", Panel.Game),
            Do("large", Panel.Inspector, "Part.size#", (now, _) => Within(now, ["pause"]).Any(one => one["layout"]?["width"] is not null && (string?)one["type"] == "text" && Number(one["look"]?["size"], 0) >= 40)) with { Beside = Panel.Screens, Shows = now => Inside(now, "pause", one => (string?)one["type"] == "text" && one["layout"]?["width"] is not null) },
            Do("upright", Panel.Game, "Game.Shape", (now, _) => now.Shape is > 0 and < 0.6),
            Look("bars", Panel.Game),
        ]) { Template = Template.Wide, In = "screens", Brings = [Panel.Screens], After = ["ownscreen"] },
        new("status", "D", 15, LessonNeeds.None,
        [
            Mission(
                new("screen", (now, _) => Own(now).Count > 0),
                new("value", (now, _) => Within(now, Own(now)).Any(one => ((string?)one["text"])?.Contains("{var_", StringComparison.Ordinal) == true)),
                new("when", (now, _) => Within(now, Own(now)).Any(one => ((string?)one["when"])?.Contains("var_", StringComparison.Ordinal) == true)),
                new("prizes", (now, _) => now.Story.Achievements.Count > 0 && Within(now, Own(now)).Any(one => Opens(one, "achievements"))),
                new("opens", (now, _) => Doors(now).Any()),
                new("fits", null)),
        ]) { Kind = LessonKind.Mission, Place = LessonPlace.Usual, Template = Template.Prize, After = ["prizes", "ownscreen", "fits"] },

        // Rules of their own.
        new("list", "E", 6, LessonNeeds.Scenes,
        [
            Look("why"),
            Do("make", Panel.Variables, "Variables.New", (now, then) => Lists(now) > Lists(then)),
            Do("pick", Panel.Scene, null, (now, _) => now.Object is not null),
            Do("push", Panel.Inspector, "Inspector.AddComponent", (now, then) => Pushes(now) > Pushes(then)),
            Do("play", null, "Play", (now, _) => now.Game.Running),
            Look("watch", Panel.Game, "Game.Watch"),
        ]) { After = ["variables"] },
        new("table", "E", 7, LessonNeeds.None,
        [
            Do("make", Panel.Variables, "Variables.New", (now, _) => Tables(now).Any()),
            Do("write", Panel.Inspector, "Schema.SetVariables.Ops|Inspector.AddComponent", (now, _) => Changes(now, "set_key").Any(one => !string.IsNullOrWhiteSpace((string?)one["key"]) && Number(one["value"], 0) != 0)) with { Beside = Panel.Scene, Shows = Helped },
            Do("play", null, "Play", (now, _) => now.Game.Running) with { Shows = First },
            Do("watch", Panel.Game, "Game.Watch", (now, _) => now.Game.Variables.Any(Holds)),
            Do("forever", Panel.Variables, "Variables.New", (now, _) => Counters(now).Any()),
            Do("scope", Panel.Inspector, "Variable.Scope", (now, _) => Lasting(now).Any()) with { Beside = Panel.Scenes, Shows = now => (string?)Counters(now).LastOrDefault()?["id"] is { } id && id != now.File ? new(File: id) : null },
            Do("count", Panel.Inspector, "Schema.SetVariables.Ops|Inspector.AddComponent", (now, _) => Changes(now, "add").Any(one => Number(one["value"], 0) > 0 && Lasting(now).Any(kept => (string?)kept["id"] == (string?)one["var"]))) with { Beside = Panel.Scene, Shows = Evening },
            Ask("guess", 3, 0),
            Do("again", Panel.Game, null, (now, _) => now.Game.Running && now.Game.Scene == now.Story.Start && Lasting(now).Any(kept => now.Game.Variables.Any(one => one.Name == (string?)kept["name"] && Number(one.Value, 0) > 0)) && !now.Game.Variables.Any(Holds)) with { Shows = First },
        ]) { Template = Template.Friends, Brings = [Panel.Scenes, Panel.Scene], After = ["list"] },
        new("script", "E", 6, LessonNeeds.None,
        [
            Look("why", Panel.Code),
            Do("make", Panel.Code, "Code.Add", (now, then) => now.Story.Scripts.Count > then.Story.Scripts.Count),
            Look("text", Panel.Code, "Blocks|Code.Editor"),
            Look("insert", Panel.Code, "Code.Insert"),
            Do("use", Panel.Code, "Action.menu", (now, then) => Uses(now) > Uses(then)),
        ]) { Brings = [Panel.Scene], After = ["variables"] },
        new("dice", "E", 7, LessonNeeds.None,
        [
            Ask("guess", 3, 1),
            Do("make", Panel.Code, "Code.Add", (now, then) => now.Story.Scripts.Count > then.Story.Scripts.Count),
            Do("roll", Panel.Code, "Blocks|Block.Show", (now, _) => now.Story.Codes.Any(one => Rolls().IsMatch(one.Text))),
            Do("use", Panel.Code, "Action.menu", (now, _) => RunsIn(now, "Template.Dice.Jump")) with { Beside = Panel.Scene, Shows = Titled("Template.Dice.Jump") },
            Do("when", Panel.Script, "Block.PickCondition|Script.More", (now, _) => now.Story.PartsOf.Values.Any(one => Exits(one) is [{ When: { } when }, .., { When: null }] && FourOrMore().IsMatch(when))) with { Shows = now => WayOut(now, SceneOf(now, "Template.Dice.Jump")) },
            Do("play", null, "Play", (now, _) => now.Game.Running) with { Shows = First },
            Do("again", Panel.Game, null, (now, _) => now.Seen.Count(one => one == SceneOf(now, "Template.Dice.Jump")) > 1),
            Look("lose", Panel.Flow),
        ]) { Template = Template.Dice, Brings = [Panel.Scenes, Panel.Scene], After = ["script"] },
        new("code", "E", 7, LessonNeeds.None,
        [
            Look("why", Panel.Code, "Blocks"),
            Do("text", Panel.Code, "Block.ShowCode", (now, _) => now.Settings.WritesCode),
            Ask("guess", 3, 2) with { Panel = Panel.Code, At = "Code.Editor|Blocks" },
            Do("play", Panel.Game, null, (now, _) => Saved(now) >= 6) with { Shows = First },
            Do("number", Panel.Code, "Blocks|Block.Show", (now, _) => !now.Settings.WritesCode && now.Story.Codes.Any(one => AddsFive().IsMatch(one.Text))),
            Do("limit", Panel.Code, "Code.Editor|Block.ShowCode", (now, _) => now.Settings.WritesCode && now.Story.Codes.Any(one => FromTwenty().IsMatch(one.Text))),
            Do("otherwise", Panel.Code, "Code.Editor|Block.ShowCode", (now, _) => now.Story.Codes.Any(one => Otherwise().IsMatch(one.Text))),
            Do("end", Panel.Game, null, (now, _) => Saved(now) >= 20) with { Shows = First },
        ]) { Template = Template.Jar, Brings = [Panel.Scene], After = ["script"] },
        new("moment", "E", 9, LessonNeeds.None,
        [
            Do("make", Panel.Code, "Code.Add", (now, then) => now.Story.Scripts.Count > then.Story.Scripts.Count) with { Beside = Panel.Scene },
            Do("use", Panel.Code, "Action.menu", (now, _) => RunsIn(now, "Template.Lamp.Room")) with { Beside = Panel.Scene, Shows = First },
            Do("when", Panel.Code, "Blocks|Block.Show", (now, _) => now.Story.Codes.Any(one => AtSecond().IsMatch(one.Text))) with { Beside = Panel.Scene },
            Do("fade", Panel.Code, "Blocks|Block.Show", (now, _) => now.Story.Codes.Any(one => Fades(one.Text))) with { Beside = Panel.Scene },
            Do("play", null, "Play", (now, _) => now.Game.Running) with { Shows = First },
            Do("dark", Panel.Game, null, (now, _) => now.Game.Index > 1 || now.Game.Options.Count > 0),
            Do("sound", Panel.Code, "Blocks|Block.Show", (now, _) => now.Story.Codes.Any(one => Rings().IsMatch(one.Text))) with { Beside = Panel.Scene },
            Do("choose", Panel.Game, null, (now, _) => now.Chosen > 0) with { Shows = First },
            Ask("guess", 3, 2),
        ]) { Template = Template.Lamp, Brings = [Panel.Scene], After = ["code"] },
        new("mend", "E", 8, LessonNeeds.None,
        [
            Do("name", Panel.Issues, "IssueList", (now, _) => now.HasIssue("editor.unknown_variable") == false) with { Beside = Panel.Code },
            Do("given", Panel.Code, "Action.menu", (now, _) => RunsIn(now, "Template.Mend.Door")) with { Beside = Panel.Scene, Shows = now => new(SceneOf(now, "Template.Mend.Door"), Script: Words.Get("Template.Mend.DoorScript.File")) },
            Do("play", Panel.Game, null, (now, _) => now.Game.Running && now.Game.Scene == SceneOf(now, "Template.Mend.Steps")) with { Shows = First },
            Look("log", Panel.Log),
            Do("loop", Panel.Code, "Code.Editor|Block.ShowCode", (now, _) => !now.Story.Codes.Any(one => one.Text.Contains("while", StringComparison.Ordinal) && !Steps().IsMatch(one.Text))) with { Shows = _ => new(Script: Words.Get("Template.Mend.StepsScript.File")) },
            Do("all", Panel.Game, null, (now, _) => now.Game.Running && Holds(now, "Template.Mend.Count", 5)) with { Shows = First },
            Look("keep", Panel.Code),
        ]) { Template = Template.Mend, Kind = LessonKind.Repair, Brings = [Panel.Scenes, Panel.Scene], After = ["moment"] },
        new("radio", "E", 9, LessonNeeds.None,
        [
            Do("play", null, "Play", (now, _) => now.Game.Running && now.Game.Scene == Dial(now)) with { Shows = now => Dial(now) is { } scene && scene != now.Scene ? new(scene) : null },
            Do("tune", Panel.Game, null, (now, _) => Holds(now.Game, "dial", 6)),
            Ask("guess", 3, 1),
            Look("watch", Panel.Game, "GameValue-dial|Game.Watch"),
            Look("rule", Panel.Code, "Blocks|Code.Editor") with { Shows = now => CodeIn(now, Dial(now)) },
            Do("number", Panel.Code, "Code.Editor|Block.ShowCode", (now, _) => Clear(now) is { } clear && clear != 6) with { Shows = now => CodeIn(now, Dial(now)) },
            Do("when", Panel.Script, "Script.When|Block.PickCondition|Script.More", (now, _) => Clear(now) is { } clear && clear != 6 && now.Story.PartsOf.GetValueOrDefault(Dial(now) ?? "", []).Any(one => one.When == $"dial == {clear}")) with { Shows = Listening },
            Do("end", Panel.Game, null, (now, _) => now.Game.Running && Holds(now.Game, "dial", Clear(now) ?? -1) && now.Game.Scene != Dial(now) && now.Chosen > 0) with { Shows = now => Dial(now) is { } scene && scene != now.Scene ? new(scene) : null },
        ]) { Template = Template.Sample, Brings = [Panel.Scene], After = ["script"] },
        new("letters", "E", 8, LessonNeeds.None,
        [
            Do("play", null, "Play", (now, _) => now.Game.Running && now.Game.Scene == Word(now)) with { Shows = now => Word(now) is { } scene && scene != now.Scene ? new(scene) : null },
            Do("wrong", Panel.Game, null, (now, then) => now.Chosen > then.Chosen && Holds(now.Game, "letters", 0)),
            Ask("guess", 3, 0),
            Look("rule", Panel.Code, "Blocks|Code.Editor") with { Shows = now => CodeIn(now, Word(now)) },
            Ask("which", 3, 2),
            Do("word", Panel.Code, "Code.Editor|Block.ShowCode", (now, _) => CodeOf(now, Word(now)).Contains("\"ARAVA\"", StringComparison.Ordinal)) with { Shows = now => CodeIn(now, Word(now)) },
            Do("text", Panel.Script, "Script.Line", (now, _) => now.Story.PartsOf.GetValueOrDefault(Word(now) ?? "", []).Any(one => one.Kind == PartKind.Line && one.Text.Contains("A R A V A", StringComparison.Ordinal))) with { Shows = now => Word(now) is { } scene && scene != now.Scene ? new(scene) : null },
            Do("solve", Panel.Game, null, (now, _) => now.Game.Running && now.Game.Scene is { } there && there == Spelled(now)) with { Shows = now => Word(now) is { } scene && scene != now.Scene ? new(scene) : null },
        ]) { Template = Template.Sample, Brings = [Panel.Scene], After = ["radio"] },
        new("minigame", "E", 20, LessonNeeds.None,
        [
            Mission(
                new("rule", (now, _) => now.Story.Codes.Any(one => (one.Script.Asset is null || one.Script.Uses > 0 || one.Script.IsEverywhere) && Rules().IsMatch(one.Text))),
                new("result", (now, _) => Judged(now).Any()),
                new("ways", (now, _) => now.Story.PartsOf.Values.Any(one => Forked(now, one))),
                new("retry", (now, _) => now.Story.PartsOf.Any(one => Forked(now, one.Value) && one.Value.Any(way => way.To is { } to && to != one.Key && LeadsTo(now, to, one.Key)))),
                new("both", null)),
        ]) { Kind = LessonKind.Mission, Place = LessonPlace.Usual, Template = Template.Story, After = ["moment"] },

        // Everybody can play it.
        new("translate", "F", 6, LessonNeeds.None,
        [
            Look("why", Panel.Translations),
            Do("add", Panel.Translations, "Translate.Add", (now, then) => now.Story.Translated.Languages > then.Story.Translated.Languages),
            Do("write", Panel.Translations, "Translate.BoxHint|Texts", (now, then) => now.Story.Translated.Texts > then.Story.Translated.Texts),
            Look("see", Panel.Scene),
        ]) { After = ["first"] },
        new("translator", "F", 6, LessonNeeds.None,
        [
            Look("table", Panel.Translations, "Action.menu"),
            Do("take", Panel.Translations, "Action.menu", (now, then) => now.Story.Languages.Count > then.Story.Languages.Count),
            Do("wrong", Panel.Translations, "OnlyWrong", (now, _) => now.Story.WrongTexts == 0 && now.Story.Languages.Any(one => one.Done > 0)),
            Do("old", Panel.Script, "Script.Line", (now, then) => now.Story.Languages.Any(one => !IsTrial(one) && one.Old > 0)) with { Shows = First },
            Do("still", Panel.Translations, "OnlyOld", (now, _) => now.Story.Languages.Where(one => !IsTrial(one)).All(one => one.Old == 0)),
            Do("trial", Panel.Translations, "Action.menu", (now, _) => now.Story.Languages.Any(IsTrial)),
            Do("play", Panel.Game, "Game.Language", (now, _) => now.Game.Over && now.Speaks == TrialLanguage.Code),
            Look("own", Panel.Assets),
        ]) { Template = Template.Abroad, Brings = [Panel.Scene], After = ["translate"] },
        new("everyone", "F", 7, LessonNeeds.None,
        [
            Look("ready"),
            Do("about", Panel.Inspector, "Schema.Sprite.About", (now, _) => now.Story.In(now.Story.Start, "rowl.sprite").Any(one => !string.IsNullOrWhiteSpace((string?)one["about"]))) with { Beside = Panel.Scene, Shows = Undescribed },
            Ask("guess", 3, 1),
            Do("slow", Panel.Inspector, "Schema.Animation.Speed", (now, _) => !Blinks(now).Any()) with { Beside = Panel.Scene, Shows = now => Blinks(now).FirstOrDefault() },
            Do("names", Panel.Inspector, "Schema.Hotspot.Text", (now, _) => !Nameless(now).Any()) with { Beside = Panel.Scene, Shows = now => Nameless(now).FirstOrDefault() },
            Do("sides", Panel.Script, "Script.Line", (now, then) => now.Story.Said != then.Story.Said) with { Beside = Panel.Scene, Shows = now => now.Story.Spots is [var spot, ..] ? new(spot.Where.Scene) : null },
            Do("keys", Panel.Game, null, (now, _) => now.Game.Over && now.Game.Flashes.Count == 0) with { Shows = First },
            Look("warn", Panel.Screens),
        ]) { Template = Template.Everyone, Brings = [Panel.Scene], After = ["search"] },
        new("android", "F", 7, LessonNeeds.None,
        [
            Do("icon", Panel.Export, "ExportIcon", (now, _) => OfProject(now, "icon") is not null),
            Do("version", Panel.Export, "Export.Version", (now, then) => OfProject(now, "version") != OfProject(then, "version")),
            Do("id", Panel.Export, "Export.AppId#|Export.For.android", (now, _) => OfProject(now, "app_id") is not null),
            Ask("guess", 3, 2),
            Do("make", Panel.Export, "ExportStart", (now, then) => now.Made > then.Made && now.Exported.Any(one => one is "android" or "play"), isOptional: true),
            Look("key", Panel.Export, "ExportKeepKey|ExportTakeKey"),
            Look("give", Panel.Export),
        ]) { Place = LessonPlace.Usual, After = ["export"] },
        new("update", "F", 7, LessonNeeds.None,
        [
            Look("why", Panel.Export),
            Do("old", Panel.Export, "ExportStart", (now, then) => now.Made > then.Made, isOptional: true),
            Do("fix", Panel.Script, "Script.Line", (now, then) => now.Story.Said != then.Story.Said),
            Do("version", Panel.Export, "Export.Version", (now, then) => OfProject(now, "version") != OfProject(then, "version")),
            Do("make", Panel.Export, "Export.For.update|ExportStart", (now, _) => now.Exported.Contains("update"), isOptional: true),
            Look("size", Panel.Export, "ExportMade|Export.For.update"),
        ]) { Place = LessonPlace.Usual, After = ["export"] },
        new("release", "F", 15, LessonNeeds.None,
        [
            Mission(
                new("clean", (now, _) => now.Issues?.Any(one => one.IsMistake) == false),
                new("narrow", (now, _) => now.Game.Running && now.Shape is > 0 and < 0.6, Stays: true),
                new("wide", (now, _) => now.Game.Running && now.Shape > 2.1, Stays: true),
                new("about", (now, _) => now.Story.Of("rowl.sprite").Any(one => !string.IsNullOrWhiteSpace((string?)one["about"]))),
                new("made", (now, then) => now.Made > then.Made, Stays: true),
                new("watched", null),
                new("fixed", null)),
        ]) { Kind = LessonKind.Mission, Place = LessonPlace.Usual, After = ["tryout", "everyone", "export"] },

        // Working without worries.
        new("history", "G", 5, LessonNeeds.None,
        [
            Look("why", Panel.History),
            Do("name", Panel.History, "MomentName|History.Name", (now, then) => now.Story.Named > then.Story.Named),
            Do("change", Panel.Script, "Script.Line", (now, then) => now.Story.Said != then.Story.Said),
            Do("back", Panel.History, "GoBack|MomentList", (now, then) => now.Story.Said != then.Story.Said),
            Do("one", Panel.History, "OnlyThis|MomentList", (now, then) => now.Story.Said != then.Story.Said && now.Story.Last is { Command: "back_to", Name.Length: > 0 }),
            Do("try", Panel.History, "TryOut", (now, _) => now.Story.Steps?.Trial is not null),
            Do("spoil", Panel.Script, "Script.Line", (now, then) => now.Story.Said != then.Story.Said),
            Do("drop", Panel.History, "DropTrial", (now, then) => now.Story.Steps?.Trial is null && now.Story.Said != then.Story.Said),
        ]) { After = ["play"] },
        new("tryout", "G", 5, LessonNeeds.None,
        [
            Look("why"),
            Do("mark", Panel.Script, "Script.Line", (now, _) => now.IsMarked),
            Do("start", null, "Play", (now, _) => now.Game.Running),
            Do("speed", Panel.Game, "Game.Speed", (now, then) => Math.Abs(now.Game.Speed - then.Game.Speed) > 0.01),
            Look("shape", Panel.Game, "Game.Shape"),
            Do("stop", null, "Play|Action.play-stop", (now, _) => !now.Plays),
        ]) { After = ["play"] },
        new("trace", "G", 8, LessonNeeds.None,
        [
            Do("play", Panel.Game, null, (now, _) => now.Game.Over && now.Game.Scene == SceneOf(now, "Template.Trace.Bench")) with { Shows = First },
            Do("mark", Panel.Script, "Script.Line", (now, _) => now.IsMarked) with { Shows = now => LineIn(now, "Template.Trace.Gate") },
            Do("stop", Panel.Game, null, (now, _) => now.Game.Stopped is not null && now.Game.Scene == SceneOf(now, "Template.Trace.Gate")) with { Shows = First },
            Ask("guess", 3, 1) with { Panel = Panel.Game, At = "GameValue-para|GameValue-money|Game.Watch" },
            Do("value", Panel.Game, "GameValue-para|GameValue-money|Game.Watch", (now, _) => now.Game.Scene == SceneOf(now, "Template.Trace.Train")),
            Do("fix", Panel.Inspector, "Schema.SetVariables.Ops.Op", (now, _) => now.Story.In(SceneOf(now, "Template.Trace.Road"), "rowl.set_variables").Any(one => (string?)one["ops"]?[0]?["op"] == "add" && Number(one["ops"]?[0]?["value"], 0) == 1))
                with { Beside = Panel.Scene, Shows = now => Setter(now) },
            Do("again", Panel.Game, null, (now, _) => now.Game.Over && now.Game.Scene == SceneOf(now, "Template.Trace.Train")) with { Shows = First },
        ]) { Template = Template.Trace, Kind = LessonKind.Repair, Brings = [Panel.Scenes], After = ["tryout"] },
        new("files", "G", 6, LessonNeeds.None,
        [
            Ask("guess", 3, 1),
            Do("move", Panel.Assets, "Tiles", (now, then) => Used(now) != Used(then) && now.Story.Assets.Count(one => one.Uses > 0) >= then.Story.Assets.Count(one => one.Uses > 0)) with { Beside = Panel.Scene, Shows = First },
            Do("unused", Panel.Assets, "Assets.Filter", (now, _) => now.ShowsUnused),
            Do("replace", Panel.Assets, "Tiles", (now, then) => Sizes(now) != Sizes(then), isOptional: true) with { Beside = Panel.Scene, Shows = First },
            Look("copy"),
        ]) { Template = Template.Files, After = ["assets"] },
        new("settings", "G", 4, LessonNeeds.None,
        [
            Do("open", null, "Settings|More", (now, _) => now.Front == "settings"),
            Do("theme", null, null, (now, then) => Looks(now) != Looks(then)),
            Do("close", null, "App.Close", (now, _) => now.Front is null),
            Do("own", null, "Workspace.New|Places", (now, then) => now.Desk.Workspaces.Count > then.Desk.Workspaces.Count),
        ]) { Place = LessonPlace.Own },
        new("together", "G", 8, LessonNeeds.None,
        [
            Look("why", Panel.Share),
            Do("place", Panel.Share, "ShareConnect", (now, _) => now.IsShared),
            Do("write", Panel.Script, "Script.Line", (now, then) => now.Story.Said != then.Story.Said) with { Shows = First },
            Do("send", Panel.Share, "ShareSend", (now, _) => now.IsSent),
            Ask("guess", 3, 0) with { HasFriend = true },
            Do("take", Panel.Share, "ShareTake", (now, _) => now.Story.Parts.Any(one => one.Text == LessonFriend.Line)),
            Look("both", Panel.Script, "Script.Line") with { Shows = now => now.Story.Where(one => one.Text == LessonFriend.Line) is { } there && there.Line != now.Line ? there : null },
            Look("far", Panel.Share),
        ]) { Template = Template.Together, Company = LessonCompany.Writes, After = ["history"] },
        new("clash", "G", 6, LessonNeeds.None,
        [
            Do("take", Panel.Share, "ShareTake", (now, _) => now.Clashes > 0),
            Do("mine", Panel.Share, "ShareMine", (now, _) => now.Decided.Any(one => one is JsonValue && (string?)one == "mine")),
            Do("own", Panel.Share, "ShareWritten#|ShareOwn#", (now, _) => now.Decided.Any(one => (string?)(one as JsonObject)?["value"] is { } text && !string.IsNullOrWhiteSpace(text) && !now.Story.Said.Contains(text, StringComparison.Ordinal))),
            Do("go", Panel.Share, "ShareContinue", (now, then) => now.Clashes == 0 && now.Story.Said != then.Story.Said),
            Do("send", Panel.Share, "ShareSend", (now, _) => now.IsSent),
            Look("calm", Panel.Share),
        ]) { Template = Template.Together, Kind = LessonKind.Repair, Company = LessonCompany.Clashes, Brings = [Panel.Script], After = ["together"] },

        // For games that are finished: what others add to them, and what their author sells later.
        new("mod", "H", 5, LessonNeeds.None,
        [
            Look("why"),
            Do("play", Panel.Game, null, (now, _) => now.Game.Over && now.Game.Scene == SceneOf(now, "Template.Harbour.Light")) with { Shows = First },
            Ask("guess", 3, 2),
            Look("files", Panel.Export, "ModChanges"),
            Do("change", Panel.Script, "Script.Line", (now, then) => SaidIn(now, "Template.Harbour.Light") != SaidIn(then, "Template.Harbour.Light")) with { Shows = now => LineIn(now, "Template.Harbour.Light") },
            Look("order"),
        ]) { Template = Template.Harbour, IsMod = true, Changes = Template.HarbourMod, Brings = [Panel.Scenes], After = ["export"] },
        new("makemod", "H", 9, LessonNeeds.None,
        [
            Look("why"),
            Do("scene", Panel.Scenes, "Scenes.New", (now, then) => Named(now) > Named(then)),
            Do("write", Panel.Script, "Script.Line|Script.End", (now, then) => now.Story.Lines() > then.Story.Lines()) with { Shows = Added },
            Do("way", Panel.Script, "Script.AddOption|Script.GoesOn|Script.Leads", (now, _) => now.Story.FirstOptions.Any(one => IsAdded(now, one.To))) with { Shows = LastOption },
            Do("play", Panel.Game, null, (now, _) => now.Game.Over && IsAdded(now, now.Game.Scene)) with { Shows = First },
            Do("about", Panel.Export, "Export.Mod.About", (now, _) => (now.Story.Mod?["about"] as JsonObject)?.Any(one => !string.IsNullOrWhiteSpace(ModFile.TextOf(one.Value))) == true),
            Do("make", Panel.Export, "ExportStart", (now, _) => now.Exported.Contains("mod"), isOptional: true),
            Look("give", Panel.Export, "ExportMade|ModChanges"),
        ]) { Template = Template.Harbour, IsMod = true, Brings = [Panel.Script], After = ["mod", "scenes", "choice"] },
        new("modcode", "H", 8, LessonNeeds.None,
        [
            Look("why", Panel.Code, "Code.Editor|Blocks"),
            Do("pick", Panel.Export, "ModScript|ModUnfold", (now, _) => !string.IsNullOrEmpty(ModFile.TextOf(now.Story.Mod?["script"]))),
            Do("play", Panel.Game, null, (now, _) => Dark(now)) with { Shows = First },
            Ask("guess", 3, 1),
            Do("name", Panel.Variables, null, (now, _) => Named(now, "bool").Any(one => one.EndsWith($"_{Words.Get("Template.Harbour.Dark")}", StringComparison.Ordinal))),
            Do("again", Panel.Game, null, (now, then) => Dark(now) && now.Game != then.Game) with { Shows = First },
            Look("limits"),
        ]) { Template = Template.Harbour, IsMod = true, Changes = Template.HarbourCode, Brings = [Panel.Script], After = ["makemod", "code"] },
        new("extra", "H", 6, LessonNeeds.None,
        [
            Look("why"),
            Do("when", Panel.Script, "Block.PickCondition|Block.ShowCode|Script.More", (now, _) => now.Story.Choices.Any(one => ((string?)one["when"])?.Contains("installed_mods", StringComparison.Ordinal) == true)) with { Shows = LastOption },
            Do("play", Panel.Game, null, (now, _) => now.Game.Options.Any(one => one.Hidden && now.Story.Guarded.Contains(one.Id))) with { Shows = First },
            Ask("guess", 3, 1),
            Look("sell"),
        ]) { Template = Template.HarbourWhole, After = ["makemod", "condition"] },
    ];

    /// <summary>The ways that lessons belong to, in their order.</summary>
    public static IReadOnlyList<string> Ways { get; } = [.. All.Select(one => one.Way).Distinct()];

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

    private static LessonStep Ask(string id, int count, int right) => new(id, null, null, null) { Guess = (count, right) };

    private static LessonStep Mission(params LessonGoal[] goals) => new("goal", null, null, null) { Goals = goals };

    private static LessonFocus? LineIn(LessonSight now, string scene) =>
        SceneOf(now, scene) is { } there && Said(now, there).FirstOrDefault()?.Key is { } line && now.Line != line ? new(there, Line: line) : null;

    private static string SaidIn(LessonSight now, string scene) => SceneOf(now, scene) is { } there ? string.Join('\n', Said(now, there).Select(one => one.Text)) : "";

    /// <summary>A scene that the game of a mod did not have.</summary>
    private static bool IsAdded(LessonSight now, string? scene) =>
        scene is not null && SceneOf(now, "Template.Harbour.Pier") != scene && SceneOf(now, "Template.Harbour.Wait") != scene && SceneOf(now, "Template.Harbour.Home") != scene;

    private static LessonFocus? Added(LessonSight now) => now.Story.Outline?.Scenes.LastOrDefault(one => IsAdded(now, one.Id))?.Id is { } there && there != now.Scene ? new(there) : null;

    /// <summary>The script of the mod did what it is there for.</summary>
    private static bool Dark(LessonSight now) =>
        now.Game.Running && now.Game.Variables.Any(one => one.Name.EndsWith(Words.Get("Template.Harbour.Dark"), StringComparison.Ordinal) && one.Value?.ToString() == "true");

    /// <summary>Where the files are that something uses.</summary>
    private static string Used(LessonSight now) => string.Join('\n', now.Story.Assets.Where(one => one.Uses > 0).Select(one => one.Asset));

    private static string Sizes(LessonSight now) => string.Join('\n', now.Story.Assets.Where(one => one.Uses > 0).Select(one => one.Size));

    // --- What has to be selected, so that a step shows what it is about ---

    private static LessonFocus? Cast(LessonSight now) => now.Story.Outline?.Characters is not [.., var last] || now.Story.Outline.Characters.Any(one => one.Id == now.File) ? null : new(File: last.Id);

    /// <summary>The endings that a player can come to: one without a scene never opens.</summary>
    private static int Ends(LessonSight now) => now.Story.Endings.Select(one => (string?)one["scene"]).Where(one => !string.IsNullOrEmpty(one)).Distinct().Count();

    private static LessonFocus? Ending(LessonSight now) => now.Story.Outline?.Endings is not [.., var last] || now.Story.Outline.Endings.Any(one => one.Id == now.File) ? null : new(File: last.Id);

    private static LessonFocus? LastLine(LessonSight now) => now.Line is null ? now.Story.Where(part => part is { Kind: PartKind.Line, Text.Length: > 0 }) : null;

    private static LessonFocus? Spoken(LessonSight now) =>
        now.Story.Parts.Any(part => part.Key == now.Line && !part.Who.IsNobody) ? null : now.Story.Where(part => part is { Kind: PartKind.Line, Who.IsNobody: false, Text.Length: > 0 });

    /// <summary>A line of somebody who has expressions.</summary>
    private static LessonFocus? Faced(LessonSight now) =>
        now.Story.Where(part => part is { Kind: PartKind.Line, Text.Length: > 0 } && now.Story.Outline?.Characters.Any(one => one.Id == part.Who.Character && one.Expressions.Count > 0) == true) ?? Spoken(now);

    private static LessonFocus? NewScene(LessonSight now) => now.Scene == now.Story.Start && now.Story.Outline?.Scenes is [_, .., var last] ? new(last.Id) : null;

    /// <summary>The game begins where the author is, so they are taken to where the story begins.</summary>
    private static LessonFocus? First(LessonSight now)
    {
        var line = now.Story.Start is { } start && now.Story.PartsOf.TryGetValue(start, out var parts) ? parts.FirstOrDefault(part => part.Kind == PartKind.Line)?.Key : null;
        return now.Scene == now.Story.Start && (now.Line is null || now.Line == line) ? null : new(now.Story.Start, Line: line);
    }

    /// <summary>The first line of the story, so that the inspector shows what belongs to it.</summary>
    private static LessonFocus? FirstSaid(LessonSight now) =>
        now.Story.Start is { } start && Said(now, start).FirstOrDefault()?.Key is { } line && now.Line != line ? new(start, Line: line) : null;

    /// <summary>The newest option of the first scene: below it is where another is added.</summary>
    private static LessonFocus? LastOption(LessonSight now) => now.Story.FirstOptions is [.., var last] && last.Key != now.Line ? new(now.Story.Start, Line: last.Key) : null;

    private static LessonFocus? Chooses(LessonSight now) =>
        now.Scene is { } scene && now.Story.PartsOf.TryGetValue(scene, out var parts) && parts.Any(part => part.Kind == PartKind.Option) ? null : now.Story.Where("rowl.choice") is { } there ? new(there.Scene) : null;

    /// <summary>The scene that the first option of the first scene leads to. That is where the door opens.</summary>
    private static LessonFocus? Door(LessonSight now) => now.Story.FirstOptions.Select(one => one.To).FirstOrDefault(to => to is not null && to != now.Story.Start) is { } scene ? new(scene) : NewScene(now);

    private static LessonFocus? WhereSet(LessonSight now) => SetIn(now).Contains(now.Scene) ? null : SetIn(now).LastOrDefault() is { } scene ? new(scene) : null;

    /// <summary>What has the component, if nothing is selected.</summary>
    private static Func<LessonSight, LessonFocus?> Of(string type) => now => now.Object is null ? now.Story.Where(type) : null;

    private static LessonFocus? Picture(LessonSight now) => Of("rowl.sprite")(now);

    private static LessonFocus? Box(LessonSight now) => Of("rowl.dialogue")(now);

    private static LessonFocus? Setter(LessonSight now) => now.Object is { } here && now.Story.Scenes.SelectMany(one => one["objects"] as JsonArray ?? []).Any(one => (string?)one?["id"] == here && (one?["components"] as JsonArray ?? []).Any(part => (string?)part?["type"] == "rowl.set_variables")) ? null : now.Story.Where("rowl.set_variables");

    private static LessonFocus? Guard(LessonSight now) => (from scene in now.Story.Scenes.OrderBy(one => (string?)one["id"] != now.Story.Start)
        from one in scene["objects"] as JsonArray ?? []
        from part in one?["components"] as JsonArray ?? []
        where (part?["data"]?["options"] as JsonArray)?.Any(option => !string.IsNullOrWhiteSpace((string?)option?["when"])) == true
        select new LessonFocus((string?)scene["id"], (string?)one?["id"])).ToList() is var all && all.Any(one => one.Object == now.Object) ? null : all.FirstOrDefault();

    /// <summary>The newest place that can be chosen, or the newest of a kind; whatever else is selected, it is about this one.</summary>
    private static Func<LessonSight, LessonFocus?> Spot(Func<JsonObject, bool>? what = null) => now =>
        now.Story.Spots.Where(one => what?.Invoke(one.Data) != false).Select(one => one.Where).ToList() is [.., var last] all && all.All(one => one.Object != now.Object) ? last : null;

    private static LessonFocus? Item(LessonSight now) => now.Story.Outline?.Items is not [.., var last] items || items.Any(one => one.Id == now.File) ? null : new(File: last.Id);

    private static LessonFocus? Chat(LessonSight now) => now.Story.Outline?.Chats is not [.., var last] chats || chats.Any(one => one.Id == now.File) ? null : new(File: last.Id);

    private static LessonFocus? LastMessage(LessonSight now) => now.Story.Where(one => one is { Kind: PartKind.Line, Chat: not null }) is { } last && last.Line != now.Line ? last : null;

    /// <summary>Any message will do for a picture.</summary>
    private static LessonFocus? Message(LessonSight now) => now.Story.Parts.Any(one => one.Key == now.Line && one.Chat is not null) ? null : LastMessage(now);

    private static LessonFocus? Meter(LessonSight now) =>
        (from screen in now.Story.Screens
         let whole = JsonNode.Parse(screen.Value)
         from part in StorySight.Inside(whole?["root"] as JsonObject)
         where (string?)part["type"] == "meter" && (string?)part["id"] != now.Part
         select new LessonFocus(File: (string?)whole?["id"], Part: (string?)part["id"])).LastOrDefault();

    /// <summary>A place from which nobody comes back.</summary>
    private static LessonFocus? Astray(LessonSight now) =>
        now.Story.Start is { } start && now.Story.Spots.Select(one => (string?)one.Data["to"]).FirstOrDefault(to => to is not null && !LeadsTo(now, to, start)) is { } lost && lost != now.Scene ? new(lost) : null;

    /// <summary>What is said in the scene that the first option leads to.</summary>
    private static LessonFocus? Helped(LessonSight now)
    {
        var scene = now.Story.FirstOptions.Select(one => one.To).FirstOrDefault();
        return scene is null || (now.Scene == scene && now.Object is not null) ? null
            : new(scene, (string?)(now.Story.Scenes.FirstOrDefault(one => (string?)one["id"] == scene)?["objects"] as JsonArray ?? [])
                .FirstOrDefault(one => (one?["components"] as JsonArray ?? []).Any(part => (string?)part?["type"] == "rowl.dialogue"))?["id"]);
    }

    /// <summary>A layer of the first character: what is on top has the highest number.</summary>
    private static Func<LessonSight, LessonFocus?> Layer(int at) => now =>
        (string?)now.Story.People.FirstOrDefault(one => one["layers"] is JsonArray layers && layers.Count > at)?["id"] is { } who && now.Part != $"/layers/{at}" ? new(File: who, Part: $"/layers/{at}") : null;

    private static string? LastOf(LessonSight now) => now.Story.Outline?.Scenes is [_, .., var last] ? last.Id : null;

    private static LessonFocus? LastScene(LessonSight now) => LastOf(now) is { } last && last != now.Scene ? new(last) : null;

    /// <summary>The newest of a kind, whatever else is selected.</summary>
    private static Func<LessonSight, LessonFocus?> Newest(string type) => now => now.Story.Where(type) is { } there && there.Object != now.Object ? there : null;

    /// <summary>Somebody who stands in the scene: the topmost picture that does not fill it.</summary>
    private static LessonFocus? Seen(LessonSight now, string? scene, bool fills) =>
        (from one in now.Story.Scenes.FirstOrDefault(one => (string?)one["id"] == scene)?["objects"] as JsonArray ?? []
         let parts = one?["components"] as JsonArray ?? []
         where parts.Any(part => (string?)part?["type"] == "rowl.sprite")
             && parts.Any(part => (string?)part?["type"] == "rowl.transform" && part["data"]?["size"] is JsonArray { Count: 2 } size && Number(size[0], 0) >= 1900 == fills)
         select new LessonFocus(scene, Object: (string?)one?["id"])).LastOrDefault() is { } there && there.Object != now.Object ? there : null;

    private static LessonFocus? Somebody(LessonSight now) => Seen(now, now.Story.Start, false);

    private static LessonFocus? Inside(LessonSight now) => Seen(now, LastOf(now), false);

    private static LessonFocus? Backdrop(LessonSight now) => Seen(now, LastOf(now), true);

    /// <summary>The first scene with nothing selected in it.</summary>
    private static LessonFocus? Empty(LessonSight now) => now.Scene == now.Story.Start && now.Object is null ? null : new(now.Story.Start);

    /// <summary>A scene that has nothing in it yet.</summary>
    private static LessonFocus? Bare(LessonSight now) =>
        (string?)now.Story.Scenes.FirstOrDefault(one => one["objects"] is null or JsonArray { Count: 0 })?["id"] is { } bare && bare != now.Scene ? new(bare) : null;

    // --- Scripts ---

    /// <summary>A scene of a lesson's own project, by the word that it is called.</summary>
    private static string? SceneOf(LessonSight now, string word) => now.Story.Outline?.Scenes.FirstOrDefault(one => one.Title == Words.Get(word))?.Id;

    private static Func<LessonSight, LessonFocus?> Titled(string word) => now => SceneOf(now, word) is { } scene && scene != now.Scene ? new(scene) : null;

    /// <summary>The last scene, and what is said in it.</summary>
    private static LessonFocus? Evening(LessonSight now) => now.Scene == LastOf(now) && now.Object is not null ? null : now.Story.Where("rowl.dialogue") is { } last ? last : null;

    private static bool RunsIn(LessonSight now, string word) =>
        now.Story.In(SceneOf(now, word), "rowl.script").Any(one => !string.IsNullOrEmpty((string?)one["file"]) || !string.IsNullOrWhiteSpace((string?)one["code"]));

    /// <summary>What components do with variables, those of one kind.</summary>
    private static IEnumerable<JsonObject> Changes(LessonSight now, string how) =>
        now.Story.Of("rowl.set_variables").SelectMany(one => one["ops"] as JsonArray ?? []).OfType<JsonObject>().Where(one => (string?)one["op"] == how);

    private static IEnumerable<JsonObject> Tables(LessonSight now) =>
        now.Story.Variables.Where(one => ((string?)one["type"])?.StartsWith("map<", StringComparison.Ordinal) == true && ((string?)one["type"])!.EndsWith("int>", StringComparison.Ordinal)
            && (string?)one["name"] is { } name && name != Words.Get("Variables.Called.map"));

    /// <summary>Numbers that the author gave a name.</summary>
    private static IEnumerable<JsonObject> Counters(LessonSight now) =>
        now.Story.Variables.Where(one => (string?)one["type"] is "int" or "float" && (string?)one["name"] != Words.Get($"Variables.Called.{(string?)one["type"]}"));

    /// <summary>Those that a new game does not take back.</summary>
    private static IEnumerable<JsonObject> Lasting(LessonSight now) => Counters(now).Where(one => (string?)one["scope"] == "persistent");

    /// <summary>A table with something in it.</summary>
    private static bool Holds(GameVariable one) => one.Value is JsonObject { Count: > 0 };

    private static bool Holds(GameState game, string name, double value) => game.Variables.Any(one => one.Name == name && Number(one.Value, double.NaN) == value);

    private static bool IsTrial(GameLanguage language) => language.Language == TrialLanguage.Code;

    /// <summary>What the file of the project says itself, as a text.</summary>
    private static string? OfProject(LessonSight now, string field) => now.Story.Project.Length > 0 ? (string?)JsonNode.Parse(now.Story.Project)?[field] : null;

    /// <summary>The last picture of the first scene, which nobody has described.</summary>
    private static LessonFocus? Undescribed(LessonSight now) => Objects(now, "rowl.sprite").LastOrDefault(one => one.Where.Scene == now.Story.Start).Where;

    /// <summary>Lights that come and go more than three times in a second.</summary>
    private static IEnumerable<LessonFocus> Blinks(LessonSight now) =>
        from one in Objects(now, "rowl.animation")
        where (string?)one.Data["repeat"] is "again" or "back_and_forth"
        from track in one.Data["tracks"] as JsonArray ?? []
        where (string?)track?["channel"] == "opacity"
        let keys = (track["keys"] as JsonArray ?? []).Select(key => (At: (double?)key?["at"] ?? 0, Value: (double?)key?["value"] ?? 0)).ToList()
        where keys.Count > 1 && keys.Max(key => key.Value) - keys.Min(key => key.Value) >= 0.1
        let lasts = keys.Max(key => key.At) * ((string?)one.Data["repeat"] == "back_and_forth" ? 2 : 1)
        where lasts > 0 && ((double?)one.Data["speed"] ?? 1) / lasts > 3
        select one.Where;

    private static IEnumerable<LessonFocus> Nameless(LessonSight now) => now.Story.Spots.Where(one => string.IsNullOrWhiteSpace((string?)one.Data["text"])).Select(one => one.Where);

    private static IEnumerable<(LessonFocus Where, JsonObject Data)> Objects(LessonSight now, string type) =>
        from scene in now.Story.Scenes
        from one in scene["objects"] as JsonArray ?? []
        from part in one?["components"] as JsonArray ?? []
        where (string?)part?["type"] == type
        select (new LessonFocus((string?)scene["id"], Object: (string?)one?["id"]), part["data"] as JsonObject ?? []);

    private static bool Holds(LessonSight now, string word, double value) => Holds(now.Game, Words.Get(word), value);

    /// <summary>How much is in the jar of the game that is played.</summary>
    private static double Saved(LessonSight now) =>
        now.Game.Variables.FirstOrDefault(one => one.Name == Words.Get("Template.Jar.Money")) is { } money ? Number(money.Value, 0) : 0;

    /// <summary>The scene of the sample game in which a radio is tuned, and the one in which a word is spelled.</summary>
    private static string? Dial(LessonSight now) => WithCode(now, "\"dial\"");

    /// <summary>The last option of the radio, whose condition is only there when somebody is at it.</summary>
    private static LessonFocus? Listening(LessonSight now) =>
        Dial(now) is { } scene && now.Story.PartsOf.GetValueOrDefault(scene, []).LastOrDefault(one => one.Kind == PartKind.Option) is { } last && last.Key != now.Line ? new(scene, Line: last.Key) : null;

    private static string? Word(LessonSight now) => WithCode(now, "\"letters\"");

    /// <summary>Where it goes on when the word is there; the letters are forgotten at once.</summary>
    private static string? Spelled(LessonSight now) => Exits(now.Story.PartsOf.GetValueOrDefault(Word(now) ?? "") ?? []).FirstOrDefault(one => one.When is not null)?.To;

    private static string? WithCode(LessonSight now, string what) =>
        now.Story.Codes.FirstOrDefault(one => one.Script.Scene is not null && one.Text.Contains(what, StringComparison.Ordinal)).Script?.Scene;

    private static string CodeOf(LessonSight now, string? scene) => now.Story.Codes.FirstOrDefault(one => scene is not null && one.Script.Scene == scene).Text ?? "";

    private static LessonFocus? CodeIn(LessonSight now, string? scene) =>
        now.Story.Codes.FirstOrDefault(one => scene is not null && one.Script.Scene == scene).Script is { } script ? new(scene, Script: script.About) : null;

    /// <summary>Where on the dial somebody can be heard, as the script has it.</summary>
    private static int? Clear(LessonSight now) => Tuned().Match(CodeOf(now, Dial(now))) is { Success: true } found ? int.Parse(found.Groups[1].Value, System.Globalization.CultureInfo.InvariantCulture) : null;

    private static bool Fades(string text) =>
        Dims().Match(text) is { Success: true } found && double.Parse(found.Groups[1].Value, System.Globalization.CultureInfo.InvariantCulture) is > 1 and < 2;

    /// <summary>Variables that a script writes and a way asks for.</summary>
    private static IEnumerable<string> Judged(LessonSight now) =>
        from one in now.Story.Variables
        let name = (string?)one["name"] ?? ""
        where name.Length > 0 && now.Story.Codes.Any(code => Regex.IsMatch(code.Text, $@"rowl\.var_(set|change)\(""{Regex.Escape(name)}"""))
            && now.Story.Parts.Any(part => part.To is not null && part.When is { } when && Regex.IsMatch(when, $@"\b{Regex.Escape(name)}\b"))
        select name;

    /// <summary>The result decides where it goes on.</summary>
    private static bool Forked(LessonSight now, IReadOnlyList<ScriptPart> scene) =>
        scene.Where(one => one.To is not null).Select(one => one.To).Distinct().Count() > 1 && Judged(now).Any(name => scene.Any(one => one.To is not null && one.When?.Contains(name, StringComparison.Ordinal) == true));

    // The dice, and everything else that a script can say in more than one way.
    [GeneratedRegex(@"rowl\.var_(?:set\(""\w+"",|change\(""\w+"",\s*""set"",)\s*math\.random\((?:1,\s*)?6\)")]
    private static partial Regex Rolls();

    [GeneratedRegex(@"\w+\s*(>=\s*4|>\s*3)\b")]
    private static partial Regex FourOrMore();

    [GeneratedRegex(@"rowl\.var_change\(""\w+"",\s*""add"",\s*5\)")]
    private static partial Regex AddsFive();

    [GeneratedRegex(@">=\s*20\b")]
    private static partial Regex FromTwenty();

    [GeneratedRegex(@"\belse\b\s*rowl\.var_(set|change)\(""\w+"",\s*(""set"",\s*)?""[^""]+""")]
    private static partial Regex Otherwise();

    [GeneratedRegex(@"function on_line\((\w+)\)[\s\S]*?\bif\b\s*\(?\s*\1\s*==\s*2\b")]
    private static partial Regex AtSecond();

    [GeneratedRegex(@"\bif\b[^\n]*==\s*2\b[\s\S]*?rowl\.set\(""[^""]+"",\s*""(?:sprite\.)?opacity"",\s*0,\s*([\d.]+)")]
    private static partial Regex Dims();

    [GeneratedRegex(@"function on_choice\([^)]*\)\s*(--[^\n]*\s*)*rowl\.play\(""[^""]+""")]
    private static partial Regex Rings();

    [GeneratedRegex(@"\b(\w+)\s*(=\s*\1\s*\+\s*1|\+=\s*1)\b")]
    private static partial Regex Steps();

    [GeneratedRegex(@"\bdial\s*-\s*(\d)\b")]
    private static partial Regex Tuned();

    [GeneratedRegex(@"function on_(enter|line|choice|exit)\([\s\S]*\bif\b[\s\S]*rowl\.var_(set|change)\(|function on_(enter|line|choice|exit)\([\s\S]*rowl\.var_(set|change)\([\s\S]*(\bif\b|math\.random)")]
    private static partial Regex Rules();

    // --- What the steps ask for ---

    private static double Number(JsonNode? value, double none) => value is JsonValue number && number.TryGetValue(out double it) ? it : none;

    private static bool Moves(JsonNode? way) => way is JsonArray both && both.Any(one => Number(one, 0) != 0);

    /// <summary>Layers of characters with more than one picture for something that they do.</summary>
    private static int LayersWith(LessonSight now, string pictures) =>
        now.Story.People.SelectMany(one => one["layers"] as JsonArray ?? []).Count(one => (one?[pictures] as JsonArray)?.Count(image => !string.IsNullOrEmpty((string?)image)) > (pictures == "talk" ? 1 : 0));

    private static List<(double At, double Value, string Easing)> Keys(LessonSight now, string channel) =>
        [.. from one in now.Story.Of("rowl.animation")
            from track in one["tracks"] as JsonArray ?? []
            where (string?)track?["channel"] == channel
            from key in track["keys"] as JsonArray ?? []
            select (Number(key?["at"], 0), Number(key?["value"], 0), (string?)key?["easing"] ?? "linear")];

    private static bool Differ(LessonSight now, LessonSight then, string type, string field)
    {
        string All(LessonSight sight) => string.Join(' ', sight.Story.Of(type).Select(one => one[field]?.ToJsonString()));
        return All(now) != All(then);
    }

    private static IEnumerable<(JsonObject? Place, JsonObject? Look, bool Falls)> Shown(LessonSight now) =>
        from one in now.Story.Scenes.FirstOrDefault(one => (string?)one["id"] == now.Story.Start)?["objects"] as JsonArray ?? []
        let parts = (one?["components"] as JsonArray ?? []).OfType<JsonObject>().ToLookup(part => (string?)part["type"], part => part["data"] as JsonObject)
        where parts["rowl.sprite"].Any()
        select (parts["rowl.transform"].FirstOrDefault(), parts["rowl.sprite"].First(), parts["rowl.particles"].Any());

    /// <summary>What falls is behind somebody, but not behind the background.</summary>
    private static bool IsBehind(LessonSight now)
    {
        var layers = Shown(now).ToLookup(one => one.Falls, one => Number(one.Place?["layer"], 0));
        return layers[true].Any(falls => layers[false].Any(one => one > falls) && layers[false].Any(one => one <= falls));
    }

    private static bool Pictured(LessonSight now) => Shown(now).Any(one => one.Falls && !string.IsNullOrEmpty((string?)one.Look?["image"]));


    private static int SpotsWith(LessonSight now, string field) => now.Story.Spots.Count(one => !string.IsNullOrWhiteSpace((string?)one.Data[field]));

    private static string Carried(LessonSight now) => string.Join('\n', now.Story.Outline?.Items.Select(one => one.Name) ?? []);

    /// <summary>How much the player carries.</summary>
    private static int Bag(LessonSight now) => (now.Game.Variables.FirstOrDefault(one => one.Name == "inventory")?.Value as JsonArray)?.Count ?? 0;

    /// <summary>Messages that say something.</summary>
    private static int Messages(LessonSight now) => now.Story.Parts.Count(one => one is { Kind: PartKind.Line, Chat: not null } && one.Text.Trim().Length > 0);

    private static int Numbers(LessonSight now) => now.Story.Outline?.Variables.Count(one => one.Type is "int" or "float" && !one.Name.StartsWith(Words.Get($"Variables.Called.{one.Type}"), StringComparison.Ordinal)) ?? 0;

    private static IEnumerable<JsonObject> Meters(LessonSight now) => now.Story.PartsOfScreens.Where(one => (string?)one["type"] == "meter");

    /// <summary>Whether a bar follows a number of the story. With a slip in the name it would stay empty.</summary>
    private static bool ShowsNumber(LessonSight now, JsonObject meter) =>
        now.Story.Outline?.Variables.Any(one => one.Type is "int" or "float" && meter["with"]?["value"]?.ToString().Trim() == $"{{var_{one.Name}}}") == true;

    // --- What a player collects, and screens of their own ---

    private static bool Says(JsonObject one, string field) => !string.IsNullOrWhiteSpace(one[field]?.ToString());

    private static bool Shown(JsonObject picture) => (picture["images"] as JsonArray)?.Any(one => !string.IsNullOrEmpty((string?)one)) == true;

    private static string Titled(IEnumerable<JsonObject> all) => string.Join('\n', all.Select(one => (string?)one["name"]));

    private static IEnumerable<string> Named(LessonSight now, string type) => now.Story.Outline?.Variables.Where(one => one.Type == type).Select(one => one.Name) ?? [];

    private static LessonFocus? Newest(LessonSight now, IReadOnlyList<JsonObject> all) => all is [.., var last] && (string?)last["id"] is { } id && id != now.File ? new(File: id) : null;

    private static LessonFocus? Achievement(LessonSight now) => Newest(now, now.Story.Achievements);

    /// <summary>Chapters that a player can begin with, but for the one with which the game begins anyway.</summary>
    private static IEnumerable<JsonObject> Chosen(LessonSight now) =>
        now.Story.Chapters.Where(one => one["selectable"]?.GetValueKind() == JsonValueKind.True && (string?)one["start_scene"] is { Length: > 0 } start && start != now.Story.Start);

    /// <summary>What such a chapter begins with, where it is not what the story begins with.</summary>
    private static IEnumerable<(string Name, string Value)> Carries(LessonSight now) =>
        from chapter in Chosen(now)
        from one in chapter["values"] as JsonArray ?? []
        let held = now.Story.Outline?.Variables.FirstOrDefault(held => held.Id == (string?)one?["var"])
        where held is not null && one?["value"] is not null
        select (held.Name, one["value"]!.ToString());

    private static LessonFocus? Chapter(LessonSight now) => Newest(now, now.Story.Chapters);

    /// <summary>The screens that the engine does not have.</summary>
    private static IReadOnlyList<string> Own(LessonSight now) => [.. now.Story.Screens.Keys.Where(one => !Words.Has($"Screen.{one}"))];

    private static IEnumerable<JsonObject> Within(LessonSight now, IReadOnlyList<string> screens) =>
        screens.Where(now.Story.Screens.ContainsKey).SelectMany(one => StorySight.Inside((JsonNode.Parse(now.Story.Screens[one]) as JsonObject)?["root"] as JsonObject));

    private static bool Opens(JsonObject part, string screen) => (string?)part["do"] == "open" && (string?)part["with"]?["screen"] == screen;

    /// <summary>What opens a screen of their own from another one.</summary>
    private static IEnumerable<JsonObject> Doors(LessonSight now) =>
        Own(now) is var own ? now.Story.Screens.Keys.SelectMany(from => Within(now, [from]).Where(one => own.Any(to => to != from && Opens(one, to)))) : [];

    private static int Buttons(LessonSight now) => Within(now, ["pause"]).Count(one => (string?)one["type"] == "button");

    private static string Lit(LessonSight now) => string.Join(' ', Within(now, ["pause"]).Select(one => one["look"]?["hover"]?.ToJsonString()));

    /// <summary>The last part of a screen that is so.</summary>
    private static LessonFocus? Inside(LessonSight now, string screen, Func<JsonObject, bool> which) =>
        now.Story.Screens.TryGetValue(screen, out var written) && (string?)(JsonNode.Parse(written) as JsonObject)?["id"] is { } file
            && (string?)Within(now, [screen]).LastOrDefault(which)?["id"] is { } part && part != now.Part ? new(File: file, Part: part) : null;

    private static LessonFocus? Saying(LessonSight now) => Own(now) is [.., var last] ? Inside(now, last, one => (string?)one["type"] == "text") : null;

    /// <summary>What is added comes into the list of buttons, or it would stand beside it.</summary>
    private static LessonFocus? Pause(LessonSight now) => Inside(now, "pause", one => (one["children"] as JsonArray)?.Any(part => (string?)part?["type"] == "button") == true);

    /// <summary>The button that opens their screen; until there is one, the last of their own that goes nowhere yet.</summary>
    private static LessonFocus? NewButton(LessonSight now) =>
        Inside(now, "pause", one => Own(now).Any(to => Opens(one, to))) ?? (Doors(now).Any() ? null : Inside(now, "pause", GoesNowhere));

    /// <summary>The engine's own buttons have words of the engine.</summary>
    private static bool GoesNowhere(JsonObject part) => (string?)part["type"] == "button"
        && ((string?)part["text"])?.StartsWith("{word_", StringComparison.Ordinal) != true
        && ((string?)part["do"] == "close" || ((string?)part["do"] == "open" && (string?)part["with"]?["screen"] is null or ""));

    [GeneratedRegex(@"\{(title|version|var_\w+)\}")]
    private static partial Regex Value();

    /// <summary>Where somebody comes who takes too long.</summary>
    private static IEnumerable<string> Late(LessonSight now, params string[] how) =>
        now.Story.Choices.Where(one => how.Contains((string?)one["late"])).Select(one => (string?)one["to"]).OfType<string>();

    /// <summary>The colors of options that somebody is at.</summary>
    private static string Hovers(LessonSight now) => string.Join(' ', now.Story.Styles.Select(one => (string?)one["option"]?["hover_color"]));

    private static LessonFocus? Style(LessonSight now) => now.Story.Outline?.Styles is not [.., var last] styles || styles.Any(one => one.Id == now.File) ? null : new(File: last.Id);

    /// <summary>Whether everything that is said and asked in a scene has a look of the author.</summary>
    private static bool IsDressed(LessonSight now, JsonObject scene)
    {
        var id = (string?)scene["id"];
        var all = now.Story.In(id, "rowl.dialogue").Concat(now.Story.In(id, "rowl.choice")).ToList();
        return all.Count > 0 && all.All(one => now.Story.Styles.Any(style => (string?)style["id"] == (string?)one["box_style"]));
    }

    /// <summary>What the author put onto the map, such as frames.</summary>
    private static IEnumerable<JsonObject> Kept(LessonSight now, string kind) => (now.Story.Flow?.Canvas?[kind] as JsonArray ?? []).OfType<JsonObject>();

    private static List<ScriptPart> Exits(IReadOnlyList<ScriptPart> parts) => [.. parts.Where(one => one.Kind == PartKind.Exit && one.To is not null)];

    /// <summary>The scene to which most others go on, and from which somebody goes on without being asked.</summary>
    private static string? Cross(LessonSight now) => now.Story.PartsOf.Where(one => Exits(one.Value).Count > 0).Select(one => one.Key)
        .MaxBy(id => now.Story.Parts.Count(part => part.Kind == PartKind.Exit && part.To == id));

    private static LessonFocus? Crossing(LessonSight now) => Cross(now) is { } there && there != now.Scene ? new(there) : null;

    /// <summary>The first way out of it, whose menu is only there when somebody is at it.</summary>
    private static LessonFocus? FirstExit(LessonSight now) => WayOut(now, Cross(now));

    private static LessonFocus? WayOut(LessonSight now, string? scene) =>
        scene is not null && Exits(now.Story.PartsOf.GetValueOrDefault(scene) ?? []) is [var way, ..] && way.Key != now.Line ? new(scene, Line: way.Key) : null;

    /// <summary>The scene of the sample in which somebody answers or does not.</summary>
    private static string? Contact(LessonSight now)
    {
        var answered = now.Story.Outline?.Variables.FirstOrDefault(one => one.Name == "answered")?.Id;
        var then = now.Story.Scenes.Select(one => (string?)one["id"]).FirstOrDefault(id =>
            answered is not null && now.Story.In(id, "rowl.set_variables").Any(one => (one["ops"] as JsonArray)?.Any(what => (string?)what?["var"] == answered) == true));
        return then is null ? null : now.Story.PartsOf.FirstOrDefault(one => one.Value.Any(part => part.Kind == PartKind.Option && part.To == then)).Key;
    }

    private static bool Answers(LessonSight now) => now.Game.Variables.Any(one => one.Name == "answered" && one.Value is JsonValue value && value.TryGetValue(out bool isSo) && isSo);

    private static readonly string[] Kinds = ["rowl.music", "rowl.ambience", "rowl.sound"];

    /// <summary>How many kinds of sounds a scene has.</summary>
    private static int Sounding(LessonSight now, string? scene)
    {
        var kinds = Kinds.Count(kind => now.Story.In(scene, kind).Any(one => !string.IsNullOrEmpty((string?)one["track"])));
        var isHeard = now.Story.In(scene, "rowl.dialogue").Any(one => !string.IsNullOrEmpty((string?)one["voice_blip"]?["sound"]) || !string.IsNullOrEmpty((string?)one["typewriter_sound"]))
            || (scene is not null && now.Story.PartsOf.GetValueOrDefault(scene)?.Any(part => part.HasVoice) == true);
        return kinds + (isHeard ? 1 : 0);
    }

    /// <summary>Where the options lead that came after the first two.</summary>
    private static IEnumerable<string> NewWays(LessonSight now) => now.Story.FirstOptions.Skip(2).Select(one => one.To).OfType<string>();

    /// <summary>What is said in a scene.</summary>
    private static IEnumerable<ScriptPart> Said(LessonSight now, string scene) =>
        (now.Story.PartsOf.GetValueOrDefault(scene) ?? []).Where(part => part.Kind == PartKind.Line && part.Text.Trim().Length > 0);

    /// <summary>Somebody who does not speak in the first scene. The characters come by name, so nobody can say who was there first.</summary>
    private static bool IsNewcomer(LessonSight now, ScriptPart line) =>
        line.Who.Character is { } who && now.Story.Outline?.Characters.Count > 1 && now.Story.Start is { } start && Said(now, start).All(one => one.Who.Character != who);

    /// <remarks>It is there with a name of its own before anybody wrote one, and the step would be over while they still write.</remarks>
    private static int Yes(LessonSight now) => now.Story.Outline?.Variables.Count(one => one.Type == "bool" && !one.Name.StartsWith(Words.Get("Variables.Called.bool"), StringComparison.Ordinal)) ?? 0;

    /// <summary>How many variables are really changed somewhere.</summary>
    private static int Sets(LessonSight now) =>
        now.Story.Of("rowl.set_variables").Sum(one => (one["ops"] as JsonArray)?.Count(what => !string.IsNullOrEmpty((string?)what?["var"]) && what?["value"] is JsonValue value && !(value.TryGetValue(out bool isSo) && !isSo)) ?? 0);

    /// <summary>Whether a number grows somewhere. Without an amount it would stay as it is, and the bar empty.</summary>
    private static bool Raises(LessonSight now) =>
        now.Story.Of("rowl.set_variables").Any(one => (one["ops"] as JsonArray)?.Any(what =>
            (string?)what?["op"] == "add" && !string.IsNullOrEmpty((string?)what["var"]) && what["value"] is JsonValue value && value.TryGetValue(out double amount) && amount > 0) == true);

    private static IEnumerable<string?> SetIn(LessonSight now) => now.Story.Scenes
        .Where(scene => (scene["objects"] as JsonArray ?? []).Any(one => (one?["components"] as JsonArray ?? []).Any(part => (string?)part?["type"] == "rowl.set_variables"))).Select(scene => (string?)scene["id"]);

    private static bool LeadsTo(LessonSight now, string? from, string to) =>
        from is not null && now.Story.PartsOf.GetValueOrDefault(from)?.Any(part => part.Kind is PartKind.Exit or PartKind.Option && part.To == to) == true;

    /// <summary>A new scene asks for its name; the lesson waits for it, or what is written next would become the name.</summary>
    private static int Named(LessonSight sight) => sight.Story.Outline?.Scenes.Count(one => one.Title != Words.Get("Scenes.Scene")) ?? 0;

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
