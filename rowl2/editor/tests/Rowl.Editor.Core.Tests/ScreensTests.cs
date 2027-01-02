// SPDX-License-Identifier: FSL-1.1-MIT
using System.Text.Json.Nodes;
using Rowl.Editor.Core.Models;
using Rowl.Editor.Core.Panels;
using Rowl.Editor.Core.Screens;
using Rowl.Editor.Core.Services;
using Rowl.Editor.Core.Stage;
using Rowl.Editor.Core.ViewModels;
using Rowl.Tests;
using static Rowl.Editor.Core.Tests.InterfaceThread;

namespace Rowl.Editor.Core.Tests;

/// <summary>The screens of the player.</summary>
public sealed class ScreensTests : IDisposable
{
    private readonly GameFolder game = new();

    private sealed class NoStore : ITextStore
    {
        public string? Read() => null;

        public void Write(string layout)
        {
        }
    }

    public ScreensTests() => Words.Language = "tr";

    public void Dispose() => game.Dispose();

    private void With(Func<ShellViewModel, ScreensViewModel, Task> test) => Run(async () =>
    {
        var registry = new PanelRegistry();
        BuiltInPanels.AddTo(registry);
        using var shell = new ShellViewModel(registry, new NoStore());
        Assert.True(await shell.OpenAsync(game.Folder), shell.Notice);
        shell.Services!.Selection.SelectScene(GameFolder.Scene);
        var screens = (ScreensViewModel)shell.Panels!.Get(BuiltInPanels.Screens);
        screens.Resize(320, 180);
        await Until(() => screens is { IsSettled: true, Drawn: > 0 }, "the first picture");
        await test(shell, screens);
    });

    private static Task Settle(ScreensViewModel screens) => Until(() => screens.IsSettled, "it is written and seen");

    private static Task<JsonNode?> Written(ShellViewModel shell, ScreensViewModel screens) => shell.Services!.Project.WrittenAsync(screens.Entry!.Id!);

    private static async Task Choose(ScreensViewModel screens, string name)
    {
        screens.Choose(screens.Entries.Single(one => one.Name == name));
        await Until(() => screens.IsSettled && screens.Entry?.Name == name && screens.Rows.Count > 0, name);
    }

    private static void Do(IReadOnlyList<Offer> offers, string name) => offers.Single(offer => offer.Name == Words.Get(name)).Run!();

    private static TreeRow Row(ScreensViewModel screens, string name) => screens.Rows.First(row => row.Name == name);

    [Fact]
    public void Every_ready_screen_is_seen_taken_and_given_back() => With(async (shell, screens) =>
    {
        Assert.Equal(28, screens.Entries.Count);
        foreach (var name in screens.Entries.Select(one => one.Name).ToList())
        {
            await Choose(screens, name);
            Assert.False(screens.IsOwn);
            Assert.NotEqual(name, screens.Title);
            Assert.Null(screens.Told);
            Assert.Empty(screens.New());
            var shown = screens.Rows.Select(row => row.Name).ToList();
            screens.Selected = screens.Rows[^1];
            Assert.Null(shell.Services!.Selection.Subject);
            await screens.TakeAsync();
            await Settle(screens);
            Assert.True(screens.IsOwn, name);
            Assert.Equal(shown, screens.Rows.Select(row => row.Name));
            Assert.Equal(screens.Rows[^1], screens.Selected);
            Assert.Equal(new Subject(screens.Entry!.Id!, screens.Selected!.Id), shell.Services.Selection.Subject);
            Do(screens.ScreenOffers(), "Screens.Back");
            await Until(() => screens.IsSettled && !screens.IsOwn, "it is as it came");
            Assert.Equal(name, screens.Entry.Name);
            Assert.Null(shell.Services.Selection.Subject);
        }
        await Choose(screens, "history");
        Do(screens.ScreenOffers(), "Screens.Drop");
        await Until(() => screens.IsSettled && screens.Entry!.Gone, "nobody can open it");
        Assert.Equal(Words.Get("Screens.Gone"), screens.Hint);
        Do(screens.ScreenOffers(), "Screens.Return");
        await Until(() => screens.IsSettled && !screens.Entry!.Gone, "it is back");
    });

    [Fact]
    public void Parts_are_added_moved_copied_and_taken_away() => With(async (shell, screens) =>
    {
        await Choose(screens, "pause");
        await screens.TakeAsync();
        await Settle(screens);
        var root = screens.Rows[0];
        async Task<string[]> Names() => [.. new ScreenSheet((JsonObject)(await Written(shell, screens))!).Parts.Select(part => part.Id)];
        var before = await Names();
        var asked = new List<string>();
        screens.Asked += asked.Add;

        var button = screens.Rows.First(row => row.Icon == "Bolt");
        screens.Selected = button;
        Do(screens.New(), "Part.Kind.button");
        await Until(() => asked.Count > 0, "it wants a name");
        Assert.Equal(["rename"], asked);
        var made = screens.Selected!;
        Assert.Equal((Words.Get("Part.New.button"), button.Parent), (made.Name, made.Parent));
        Assert.Equal(screens.Rows.IndexOf(button) + 1, screens.Rows.IndexOf(made));
        var sheet = new ScreenSheet((JsonObject)(await Written(shell, screens))!);
        Assert.Equal(sheet.Find(button.Id)!.Written["look"]!.ToJsonString(), sheet.Find(made.Id)!.Written["look"]!.ToJsonString());
        screens.Rename(made, "Haritayı aç");
        await Until(() => screens.IsSettled && screens.Rows.Any(row => row.Name == "Haritayı aç"), "its name");

        // Up before the other one, into the whole screen, and back.
        screens.Do("move-up");
        await Until(() => screens.IsSettled && screens.Rows.IndexOf(screens.Selected!) < screens.Rows.IndexOf(screens.Rows.First(row => row.Id == button.Id)), "further up");
        screens.Do("move-down");
        await Until(() => screens.IsSettled && screens.Rows.IndexOf(screens.Selected!) > screens.Rows.IndexOf(screens.Rows.First(row => row.Id == button.Id)), "and down");
        Assert.True(screens.CanDrop(screens.Selected!, root, DropPlace.Inside));
        Assert.False(screens.CanDrop(root, screens.Selected!, DropPlace.Inside));
        Assert.False(screens.CanDrop(screens.Selected!, root, DropPlace.After));
        Assert.False(screens.CanDrop(button, screens.Selected!, DropPlace.Inside));
        screens.Drop(screens.Selected!, root, DropPlace.Inside);
        await Until(() => screens.IsSettled && screens.Selected?.Parent == root.Id, "it is outside of the others");
        Assert.Equal(made.Id, screens.Selected!.Id);

        screens.Do("duplicate");
        await Until(() => screens.IsSettled && screens.Rows.Count(row => row.Name == "Haritayı aç") == 2, "two of them");
        var copied = await screens.CopyAsync();
        screens.Do("remove");
        await Until(() => screens.IsSettled && screens.Rows.Count(row => row.Name == "Haritayı aç") == 1, "one of them");
        Assert.NotNull(screens.Selected);
        await screens.PasteAsync(copied);
        await Until(() => screens.IsSettled && screens.Rows.Count(row => row.Name == "Haritayı aç") == 2, "again");
        await screens.PasteAsync("etwas");
        Assert.Equal(Words.Get("Scene.NothingToPaste"), screens.Notice);

        while (shell.UndoCommand.CanExecute(null) && (await Names()).Length != before.Length)
        {
            await shell.Services!.Commands.UndoAsync();
        }
        Assert.Equal(before, await Names());
        // The whole of it stays.
        screens.Selected = screens.Rows[0];
        Assert.False(screens.Can("remove") || screens.Can("duplicate") || screens.Can("move-up"));
    });

    [Fact]
    public void A_part_is_moved_and_sized_in_the_picture() => With(async (shell, screens) =>
    {
        await Choose(screens, "talk");
        await screens.TakeAsync();
        await Settle(screens);
        async Task<JsonObject> Layout() => (JsonObject)new ScreenSheet((JsonObject)(await Written(shell, screens))!).Find(screens.Selected!.Id)!.Written["layout"]!;
        // The game is 640 wide and the screen 1920: one pixel is three steps.
        var options = screens.Areas.Single(area => area.Rows.Count == 0 && area.Area[2] == 640 && area.Area[1] is > 13 and < 14);
        screens.Select(options);
        Assert.True(screens.CanMove);
        Assert.True(screens.Begin(Grip.Move, new Spot(100, 180)));
        screens.Drag(new Spot(100, 160));
        await Until(() => screens.Areas.First(area => area.Part == options.Part).Area[1] < 0, "it follows");
        Assert.Equal(40, (int)(await Layout())["top"]!);
        screens.End();
        await Until(() => screens.IsSettled && screens.Areas.First(area => area.Part == options.Part).Area[1] < 0, "it stays");
        Assert.Equal((-20, 396, 0, 0), ((int)(await Layout())["top"]!, (int)(await Layout())["bottom"]!, (int)(await Layout())["left"]!, (int)(await Layout())["right"]!));
        screens.Nudge(0, 1);
        screens.Nudge(0, 1);
        screens.Nudge(0, 3);
        await Until(() => screens.IsSettled && Math.Abs(screens.Areas.First(area => area.Part == options.Part).Area[1] + 5) < 0.1, "a little");

        // Parts of what is around stay parts of it.
        var box = screens.Areas.First(area => area.Rows.Count == 0 && area.Area[0] == 32);
        screens.Select(box);
        Assert.True(screens.Begin(Grip.Move, default));
        screens.Drag(new Spot(64, -36));
        screens.End();
        await Until(() => screens.IsSettled, "it is written");
        Assert.Equal(("15%", "-5%", "15%"), ((string?)(await Layout())["left"], (string?)(await Layout())["right"], (string?)(await Layout())["bottom"]));
        screens.Select(box);
        Assert.True(screens.Begin(new Grip(GripKind.Size, 1, 1), default));
        screens.Drag(new Spot(-64, 0));
        screens.Cancel();
        await Settle(screens);
        Assert.Equal("-5%", (string?)(await Layout())["right"]);

        // One of three options: all of them are as wide.
        var option = screens.Areas.First(area => area.Rows is [1]);
        screens.Select(option);
        Assert.Equal(option, screens.SelectedArea);
        Assert.False(screens.CanMove || screens.Begin(Grip.Move, default));
        Assert.True(screens.Begin(new Grip(GripKind.Size, 1), default));
        screens.Drag(new Spot(20, 7));
        screens.End();
        await Settle(screens);
        Assert.Equal((620, 64), ((int)(await Layout())["width"]!, (int)(await Layout())["min_height"]!));
        Assert.Null((await Layout())["height"]);

        // It is taken out of the row where it stands, and goes back.
        Do(screens.Offers(), "Screens.Free");
        await Until(() => screens.IsSettled && screens.CanMove, "it is free");
        Assert.Equal(((1920 - 620) / 2, true), ((int)(await Layout())["left"]!, (await Layout()).ContainsKey("top")));
        Do(screens.Offers(), "Screens.InRow");
        await Until(() => screens.IsSettled && !screens.CanMove, "it is in the row");
        Assert.False((await Layout()).ContainsKey("left"));

        // What scrolls would hide it, so it leaves that and stays where and as large as it is seen.
        await Choose(screens, "title");
        await screens.TakeAsync();
        await Settle(screens);
        var start = screens.Rows.First(row => row.Icon == "Bolt" && row.IsOn);
        screens.Selected = start;
        var before = screens.SelectedArea!.Area;
        Do(screens.Offers(), "Screens.Free");
        await Until(() => screens.IsSettled && screens.CanMove && screens.SelectedArea is not null, "it is outside");
        Assert.Equal(screens.Rows[0].Id, screens.Selected!.Parent);
        Assert.All(screens.SelectedArea!.Area.Zip(before), one => Assert.Equal(one.Second, one.First, 0.5));
        Assert.Equal(screens.SelectedArea.Area, screens.SelectedArea.Seen);
    });

    [Fact]
    public void The_inspector_has_all_values_of_a_part() => With(async (shell, screens) =>
    {
        var inspector = (InspectorViewModel)shell.Panels!.Get(BuiltInPanels.Inspector);
        await Choose(screens, "title");
        await screens.TakeAsync();
        await Settle(screens);
        FieldViewModel Field(string card, string label) => inspector.Components.Single(one => one.Title == Words.Get($"Part.Group.{card}")).Fields.Single(one => one.Label == Words.Get($"Part.{label}"));
        async Task<JsonObject> Now() => new ScreenSheet((JsonObject)(await Written(shell, screens))!).Find(screens.Selected!.Id)!.Written;
        async Task Seen() => await Until(() => screens.IsSettled && inspector.IsSettled, "it is seen");

        screens.Selected = screens.Rows.First(row => row.Icon == "Bolt" && row.Name == "Load");
        await Until(() => inspector.IsSettled && inspector.Components.Any(one => one.Title == Words.Get("Part.Group.does")), "its values");
        Assert.Equal("open", Field("does", "do").Text);
        Assert.Equal(FieldKind.Choice, Field("does", "screen").Kind);
        Assert.Contains(Field("does", "screen").Choices, one => one is { Value: "saves", Name: "Kayıtlar" });
        // What the other screen has for itself can be given to it.
        var mode = inspector.Components.Single(one => one.Title == Words.Get("Part.Group.does")).Fields.Single(one => one.Label == "mode");
        Assert.Equal("load", mode.Text);
        Assert.Contains(inspector.Components.Single(one => one.Title == Words.Get("Part.Group.does")).Fields, one => one.Label == "per_page");
        mode.Text = "save";
        await Seen();
        Assert.Equal("save", (string?)(await Now())["with"]!["mode"]);

        inspector.Components.Where(one => !one.IsOpen).ToList().ForEach(one => one.Toggle());
        var padding = Field("inside", "padding");
        padding.Text = "10 5%";
        await Seen();
        Assert.Equal("[10,\"5%\"]", (await Now())["layout"]!["padding"]!.ToJsonString());
        padding.Text = "1 2 3";
        Assert.Equal(Words.Get("Error.NotSides"), padding.Error);
        padding.Text = "7";
        await Seen();
        Assert.Equal("7", (await Now())["layout"]!["padding"]!.ToJsonString());
        var width = Field("place", "width");
        width.Text = "yarım";
        Assert.Equal(Words.Get("Error.NotASize"), width.Error);
        width.Text = "50%";
        await Until(() => screens.IsSettled && inspector.IsSettled && width.CanReset, "half of it");
        Assert.Equal("50%", (string?)(await Now())["layout"]!["width"]);
        // Nothing written is no value.
        width.Text = "";
        await Until(() => screens.IsSettled && inspector.IsSettled && !width.CanReset, "as it was");
        Assert.Null(width.Error);
        Assert.False(((JsonObject)(await Now())["layout"]!).ContainsKey("width"));
        Field("hover", "color").Text = "#ff0000";
        Field("when", "when").Text = "has_saves and not playing";
        await Seen();
        Assert.Equal("#ff0000", (string?)(await Now())["look"]!["hover"]!["color"]);
        await Until(() => screens.States().Any(one => one.Name == Words.Get("State.playing")), "it asks for that too");

        // Without a part it is the screen.
        screens.Select(null);
        await Until(() => inspector.IsSettled && inspector.Components is [{ Title: "Ekran: Başlık" }], "the screen");
    });

    [Fact]
    public void States_of_the_game_can_be_tried() => With(async (shell, screens) =>
    {
        await Choose(screens, "saves");
        var mode = screens.States().Single(one => one.Name == Words.Get("State.mode"));
        Assert.Equal(["load", "save"], mode.Inside!.Select(one => one.Name));
        Assert.False(screens.Rows.First(one => one.Name == "Save").IsOn);
        mode.Inside![1].Run!();
        await Until(() => screens.IsSettled && screens.Rows.First(one => one.Name == "Save").IsOn, "somebody saves");
        Do(screens.States(), "Screens.UsualState");
        await Until(() => screens.IsSettled && !screens.Rows.First(one => one.Name == "Save").IsOn, "as it is usually");
        Do(screens.States(), "State.has_problem");
        await Until(() => screens.IsSettled && screens.Values["has_problem"]!.GetValue<bool>(), "something went wrong");
        // Two slots look as if somebody had saved.
        Assert.Equal([false, false, true], screens.Values["slots"]!.AsArray().Take(3).Select(slot => slot!["empty"]!.GetValue<bool>()));
        // What is there for each entry has the name of the first.
        Assert.Contains(screens.Rows, one => one.Name == $"1. {Words.Get("Usual.Scene", 1)}");
        await Choose(screens, "talk");
        Assert.Contains(screens.Rows, one => one.Name == Words.Get("Screens.Each", Words.Get("Usual.Option", 1)));
    });

    [Fact]
    public void A_new_screen_is_opened_by_buttons_under_every_name() => With(async (shell, screens) =>
    {
        // What the author makes comes first, and is given a name at once.
        Assert.Equal(Words.Get("Screens.New"), screens.Screens()[0].Name);
        var asked = new List<string>();
        screens.Asked += asked.Add;
        await screens.AddScreenAsync();
        await Settle(screens);
        Assert.Equal(["rename-screen"], asked);
        Assert.Equal(Words.Get("Screens.NewName"), screens.Screens()[1].Name);
        Assert.Equal((Words.Get("Screens.NewName"), false), (screens.Entry!.Name, screens.Entry.Ready));
        Assert.Equal(3, screens.Rows.Count);
        var map = screens.Entry.Id!;
        await Choose(screens, "pause");
        await screens.TakeAsync();
        await Settle(screens);
        var part = screens.Rows.First(row => row.Icon == "Bolt").Id;
        await shell.Services!.Commands.DispatchAsync(new Commands.EngineCommand(new JsonObject
        {
            ["do"] = "many",
            ["label"] = "set",
            ["commands"] = new JsonArray(
                new JsonObject { ["do"] = "set", ["target"] = part, ["path"] = "/do", ["value"] = "open" },
                new JsonObject { ["do"] = "set", ["target"] = part, ["path"] = "/with", ["value"] = new JsonObject { ["screen"] = Words.Get("Screens.NewName") } }),
        }));
        await screens.RenameScreenAsync("Harita");
        await Settle(screens);
        Assert.Equal("pause", screens.Entry!.Name);
        screens.Choose(screens.Entries.Single(one => one.Id == map));
        await Settle(screens);
        await screens.RenameScreenAsync("title");
        Assert.Equal(Words.Get("Screens.Taken"), screens.Notice);
        await screens.RenameScreenAsync(" Harita ");
        await Until(() => screens.IsSettled && screens.Title == "Harita", "its name");
        Assert.Equal("Harita", (string?)(await shell.Services.Project.WrittenAsync(part))!["with"]!["screen"]);
        await screens.CopyScreenAsync();
        await Settle(screens);
        Assert.Equal("Harita 2", screens.Title);
        Do(screens.ScreenOffers(), "Screens.Remove");
        await Until(() => screens.IsSettled && screens.Entries.All(one => one.Name != "Harita 2"), "it is gone");
        Assert.NotNull(screens.Entry);
    });

    [Fact]
    public void Lengths_become_longer_as_they_are_written()
    {
        Assert.Equal("30", ScreenSheet.Longer(10, 20.2, 100).ToJsonString());
        Assert.Equal("30", ScreenSheet.Longer(null, 30, 100).ToJsonString());
        Assert.Equal("\"15.5%\"", ScreenSheet.Longer("10%", 11, 200).ToJsonString());
        Assert.Equal("\"10%\"", ScreenSheet.Longer("10%", 11, 0).ToJsonString());
        Assert.Equal("a {b} 3", ScreenSheet.Filled("a {b} {c}", new JsonObject { ["c"] = 3 }));
    }

    [Fact]
    public void A_meter_tells_what_it_shows() => With(async (shell, screens) =>
    {
        var inspector = (InspectorViewModel)shell.Panels!.Get(BuiltInPanels.Inspector);
        await Choose(screens, "talk");
        await screens.TakeAsync();
        await Settle(screens);
        Do(screens.New(), "Part.Kind.meter");
        await Settle(screens);
        FieldViewModel? Value() => inspector.Components.SelectMany(one => one.Fields).FirstOrDefault(one => one.Label == Words.Get("Part.value"));
        await Until(() => screens.IsSettled && inspector.IsSettled && Value() is not null, "what it shows");
        Assert.Equal("{time_left}", Value()!.Text);
        Assert.Contains(inspector.Components, one => one.Title == Words.Get("Part.Group.slides"));
        Assert.DoesNotContain(inspector.Components, one => one.Title == Words.Get("Part.Group.does"));
        Value()!.Text = "{var_sevgi}";
        await Until(() => screens.IsSettled && inspector.IsSettled, "it is written");
        var now = new ScreenSheet((JsonObject)(await Written(shell, screens))!).Find(screens.Selected!.Id)!.Written;
        Assert.Equal("{var_sevgi}", (string?)now["with"]!["value"]);
        Assert.Null(now["do"]);
    });
}
