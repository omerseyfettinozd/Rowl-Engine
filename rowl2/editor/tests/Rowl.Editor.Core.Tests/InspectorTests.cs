// SPDX-License-Identifier: FSL-1.1-MIT
using System.Text.Json;
using System.Text.Json.Nodes;
using Rowl.Editor.Core.Commands;
using Rowl.Editor.Core.Models;
using Rowl.Editor.Core.Panels;
using Rowl.Editor.Core.Services;
using Rowl.Editor.Core.ViewModels;
using Rowl.Tests;
using static Rowl.Editor.Core.Tests.InterfaceThread;

namespace Rowl.Editor.Core.Tests;

/// <summary>Everything that can be written in a project can be written in the inspector.</summary>
public sealed class InspectorTests : IDisposable
{
    private readonly GameFolder game = new();
    private PickList? asked;

    private sealed class NoStore : ITextStore
    {
        public string? Read() => null;

        public void Write(string layout)
        {
        }
    }

    public InspectorTests() => Words.Language = "tr";

    public void Dispose() => game.Dispose();

    private void With(Func<ShellViewModel, InspectorViewModel, Task> test) => Run(async () =>
    {
        var registry = new PanelRegistry();
        BuiltInPanels.AddTo(registry);
        using var shell = new ShellViewModel(registry, new NoStore());
        shell.Picking += list => asked = list;
        Assert.True(await shell.OpenAsync(game.Folder), shell.Notice);
        shell.Services!.Selection.SelectScene(GameFolder.Scene);
        await test(shell, (InspectorViewModel)shell.Panels!.Get(BuiltInPanels.Inspector));
    });

    private static IEnumerable<FieldViewModel> Fields(InspectorViewModel inspector) => inspector.Components.SelectMany(component => component.Fields);

    private static FieldViewModel Field(InspectorViewModel inspector, string name) => Fields(inspector).First(field => field.Name == name);

    private static void Open(InspectorViewModel inspector)
    {
        foreach (var closed in inspector.Components.Where(component => !component.IsOpen).ToList())
        {
            closed.Toggle();
        }
        while (Fields(inspector).FirstOrDefault(field => field is { IsHeading: true, IsOpen: false }) is { } heading)
        {
            heading.Toggle();
        }
    }

    private static Task Do(ShellViewModel shell, string command) => shell.Services!.Commands.DispatchAsync(new EngineCommand((JsonObject)JsonNode.Parse(command)!));

    private async Task Choose(string name)
    {
        await Until(() => asked is not null, "a list");
        asked!.Items.Single(one => one.Name == name).Run();
        asked = null;
    }

    [Fact]
    public void Whoever_writes_fast_loses_no_letter() => With(async (shell, inspector) =>
    {
        await Until(() => Fields(inspector).Any(), "the title of the scene");
        var title = Fields(inspector).First();
        title.Text = "";
        var written = "";
        for (var at = 0; at < 400; at++)
        {
            // What was read before a letter came may arrive after it.
            written += (char)('a' + at % 26);
            title.Text = written;
            for (var pause = at % 5; pause > 0; pause--)
            {
                await Task.Delay(1);
            }
            Assert.Equal(written, title.Text);
        }
        await Until(() => inspector.IsSettled, "all is read");
        await Task.Delay(50);
        Assert.Equal(written, title.Text);
        Assert.Equal(written, (await shell.Services!.Project.OutlineAsync()).Scenes.Single(one => one.Id == GameFolder.Scene).Title);
    });

    [Fact]
    public void Whoever_has_no_variable_yet_reads_where_to_make_one() => With(async (shell, inspector) =>
    {
        shell.Services!.Selection.SelectObject(GameFolder.Object);
        await Until(() => inspector.IsSettled && inspector.HasObject, "the object");
        await Do(shell, $$"""{"do": "add_component", "object": "{{GameFolder.Object}}", "component": {"type": "rowl.set_variables", "data": {"ops": [{}]} } }""");
        await Until(() => inspector.IsSettled && inspector.Components.Count > 1, "the component");
        Open(inspector);
        Fields(inspector).First(field => field.Path.EndsWith("/var", StringComparison.Ordinal)).Pick();
        await Until(() => asked is not null, "a list");
        Assert.Equal(Words.Get("Inspector.NoVariables"), asked!.Hint);
    });

    [Fact]
    public void An_object_that_is_clicked_again_is_shown_again_after_a_variable() => With(async (shell, inspector) =>
    {
        await Do(shell, """{"do": "set", "target": "file:variables.json", "path": "/variables", "value": [{"id": "00000000-0000-7000-8000-0000000000f1", "name": "para", "type": "int", "default": 0}]}""");
        var objects = (ObjectsViewModel)shell.Panels!.Get(BuiltInPanels.Objects);
        shell.Services!.Selection.SelectObject(GameFolder.Object);
        await Until(() => inspector.IsSettled && inspector.HasObject && objects.Selected is not null, "the object");
        shell.Services.Selection.SelectSubject(new Subject("00000000-0000-7000-8000-0000000000f1"));
        await Until(() => inspector.IsSettled && !inspector.HasObject, "the variable");
        objects.Again(objects.Selected!);
        await Until(() => inspector.IsSettled && inspector.HasObject, "the object again");
    });

    /// <summary>Everything that a value may point at is offered by the name it has now.</summary>
    [Fact]
    public void What_can_be_chosen_has_its_new_name() => With(async (shell, inspector) =>
    {
        await Do(shell, """{"do": "set", "target": "file:variables.json", "path": "/variables", "value": [{"id": "00000000-0000-7000-8000-0000000000f1", "name": "para", "type": "int", "default": 0}]}""");
        var (item, chat) = (new EngineCommand((JsonObject)JsonNode.Parse("""{"do": "add_item", "name": "Yeni"}""")!), new EngineCommand((JsonObject)JsonNode.Parse("""{"do": "add_chat", "name": "Yeni"}""")!));
        await shell.Services!.Commands.DispatchAsync(item);
        await shell.Services.Commands.DispatchAsync(chat);
        var spot = new EngineCommand((JsonObject)JsonNode.Parse($$"""{"do": "add_object", "scene": "{{GameFolder.Scene}}", "name": "Yer", "components": [{"type": "rowl.hotspot", "data": {} }, {"type": "rowl.dialogue", "data": {} }, {"type": "rowl.set_variables", "data": {"ops": [{}] } }] }""")!);
        await shell.Services.Commands.DispatchAsync(spot);
        shell.Services.Selection.SelectObject(spot.Made[0]);
        await Until(() => inspector.IsSettled && inspector.HasObject, "the object");
        PickList? asked = null;
        using var listening = shell.Services.Events.Subscribe<PickAsked>(what => asked = what.List);
        foreach (var (id, type, path) in new[] { (item.Made[0], "ref:item", "/name"), (chat.Made[0], "ref:chat", "/name"), ("00000000-0000-7000-8000-0000000000f1", "ref:variable", "/name") })
        {
            await Do(shell, $$"""{"do": "set", "target": "{{id}}", "path": "{{path}}", "value": "anahtar"}""");
            await Until(() => inspector.IsSettled, "the new name");
            Open(inspector);
            asked = null;
            Fields(inspector).First(field => field.Type == type).Pick();
            await Until(() => asked is not null, type);
            Assert.Equal("anahtar", asked!.Items[0].Name);
        }
    });

    [Fact]
    public void Every_value_of_every_component_can_be_changed() => With(async (shell, inspector) =>
    {
        // Something to choose for every kind of thing that can be chosen.
        await Do(shell, """{"do": "add_file", "kind": "character", "name": "Kedi", "data": {"expressions": {"mutlu": null, "kızgın": null}}}""");
        await Do(shell, """{"do": "add_file", "kind": "style", "name": "Kutu"}""");
        await Do(shell, """{"do": "set", "target": "file:variables.json", "path": "/variables", "value": [{"id": "00000000-0000-7000-8000-0000000000f1", "name": "para", "type": "int", "default": 0}]}""");
        await Do(shell, """{"do": "add_item", "name": "Anahtar"}""");
        await Do(shell, """{"do": "add_chat", "name": "Ada"}""");
        await Do(shell, """{"do": "add_track", "name": "Tema"}""");
        await Do(shell, """{"do": "write_script", "asset": "asset:scripts/a.luau", "text": "return 1"}""");
        foreach (var (file, bytes) in new[] { ("images/a.png", "iVBORw0KGgoAAAANSUhEUgAAAAEAAAABCAYAAAAfFcSJAAAADUlEQVR42mNk+M9QDwADhgGAWjR9awAAAABJRU5ErkJggg=="), ("audio/a.ogg", "T2dnUw==") })
        {
            var path = Path.Combine(game.Folder, "assets", file);
            Directory.CreateDirectory(Path.GetDirectoryName(path)!);
            await File.WriteAllBytesAsync(path, Convert.FromBase64String(bytes));
        }
        await shell.ReturnAsync();
        var kinds = await shell.Services!.Project.TypesAsync();
        var item = new EngineCommand((JsonObject)JsonNode.Parse($$"""{"do": "add_object", "scene": "{{GameFolder.Scene}}", "name": "Hepsi"}""")!);
        // The scene itself offers what belongs to all of it, and never a second one of it.
        shell.Services.Selection.SelectScene(GameFolder.Scene);
        shell.Services.Selection.SelectObject(null);
        await Until(() => inspector.IsSettled && inspector.HasScene, "the scene");
        Assert.Equal(["Geçiş", "Kamera"], inspector.New().Select(one => one.Name).Order());
        foreach (var _ in new[] { 1, 2 })
        {
            inspector.New().Single(one => one.Name == "Kamera").Run!();
            await Until(() => inspector.IsSettled && inspector.Components.Any(one => one.Title == "Kamera"), "the camera");
            shell.Services.Selection.SelectObject(null);
            await Until(() => inspector.IsSettled && inspector.HasScene, "the scene again");
        }
        var written = (await shell.Services.Project.WrittenAsync(GameFolder.Scene))!.ToJsonString();
        Assert.Single(System.Text.RegularExpressions.Regex.Matches(written, "rowl.camera"));
        await shell.Services.Commands.DispatchAsync(item);
        shell.Services.Selection.SelectObject(item.Made[0]);
        await Until(() => inspector.IsSettled && inspector.HasObject, "the object");
        FieldViewModel? shown = null;
        inspector.Came += (first, _) => shown = first;
        while (inspector.New() is { Count: > 0 } groups)
        {
            var count = inspector.Components.Count;
            shown = null;
            groups[0].Inside![0].Run!();
            await Until(() => inspector.Components.Count > count && inspector.IsSettled, "one more component");
            // It is brought into view, wherever it stands.
            Assert.True(shown is null ? inspector.Components[^1].Fields.Count == 0 : inspector.Components.Any(one => one.Fields.Contains(shown)));
        }
        Assert.Equal(kinds.Count, inspector.Components.Count(one => one.IsPart));
        // Every list gets an item, and the lists in it too.
        Open(inspector);
        while (Fields(inspector).FirstOrDefault(field => field is { IsList: true, Summary: "0" }) is { } empty)
        {
            empty.Add();
            await Until(() => empty.Summary == "1" && inspector.IsSettled, $"an item in {empty.Name}");
            Open(inspector);
        }

        var done = new HashSet<(string, string)>();
        while (Fields(inspector).FirstOrDefault(one => !one.IsHeading && !done.Contains((inspector.Components.First(part => part.Fields.Contains(one)).Id, one.Path))) is { } field)
        {
            var part = inspector.Components.First(one => one.Fields.Contains(field));
            done.Add((part.Id, field.Path));
            string? expected;
            switch (field.Kind)
            {
                case FieldKind.Switch:
                    expected = field.IsOn ? "false" : "true";
                    field.IsOn = !field.IsOn;
                    break;
                case FieldKind.Number or FieldKind.WholeNumber:
                    string Json(double number) => number.ToString(System.Globalization.CultureInfo.InvariantCulture);
                    expected = field.Max is not { } most ? "3" : field.Text == Json(most) ? Json(field.Min ?? 0) : Json(most);
                    field.Text = expected;
                    break;
                case FieldKind.Pair:
                    (field.Text, field.Second) = ("7", "-2.5");
                    expected = "[7,-2.5]";
                    break;
                case FieldKind.Color:
                    field.Text = "#123456";
                    expected = "\"#123456\"";
                    break;
                case FieldKind.Choice:
                    var other = field.Choices.First(one => one.Value != field.Text && one.Value.Length > 0).Value;
                    field.Text = other;
                    expected = JsonValue.Create(other).ToJsonString();
                    break;
                case FieldKind.Pick:
                    field.Pick();
                    await Until(() => asked is not null, field.Name);
                    asked!.Items[0].Run();
                    asked = null;
                    await Until(() => field.Summary.Length > 0, "what was chosen");
                    expected = JsonValue.Create(field.Text).ToJsonString();
                    break;
                default:
                    Assert.True(field.Kind is FieldKind.Text or FieldKind.LongText, $"{part.Title}: {field.Name} is {field.Kind}");
                    field.Text = "değer";
                    expected = JsonValue.Create("değer").ToJsonString();
                    break;
            }
            await Until(() => inspector.IsSettled, "rest");
            var data = await shell.Services.Project.WrittenAsync(part.Id);
            JsonNode? At() => field.Path.Split('/').Skip(1).Aggregate(data, (now, step) => now is JsonArray list ? list[int.Parse(step, null)] : now?[step]);
            for (var watch = 0; watch < 200 && At()?.ToJsonString() != expected; watch++)
            {
                await Task.Delay(5);
                data = await shell.Services.Project.WrittenAsync(part.Id);
            }
            Assert.True(JsonNode.DeepEquals(JsonNode.Parse(expected!), At()), $"{part.Title}: {field.Name} is {At()?.ToJsonString()} and not {expected}, {field.Error}");
            Assert.Null(field.Error);
        }
        // All that the engine describes was there.
        static int Count(IReadOnlyList<FieldSchema>? all) => (all ?? []).Sum(one => one.Type == "id" ? 0 : one.Type is "struct" or "list<struct>" ? Count(one.Fields) : 1);
        Assert.Equal(kinds.Sum(kind => Count(kind.Fields)), done.Count - 3);
        Assert.DoesNotContain(await shell.Services.Project.IssuesAsync(), one => one.Severity == "error");
    });

    [Fact]
    public void Items_come_go_and_change_places() => With(async (shell, inspector) =>
    {
        shell.Services!.Selection.SelectObject(GameFolder.Object);
        await Until(() => inspector.IsSettled && inspector.Components.Count == 3, "the object");
        Open(inspector);
        var lines = Fields(inspector).Single(field => field.Label == "Satırlar");
        Assert.Equal("2", lines.Summary);
        Assert.Equal("Merhaba.", Field(inspector, "1").Summary);
        Assert.Equal(["Aşağı al", "Sil"], Field(inspector, "1").Offers().Select(one => one.Name));
        Field(inspector, "1").Offers()[0].Run!();
        await Until(() => Field(inspector, "1").Summary == "Nasılsın?", "another order");
        await Until(() => Field(inspector, "2. Metin").Text == "Merhaba.", "its text");
        lines.Add();
        await Until(() => lines.Summary == "3", "one more");
        Field(inspector, "3. Metin").Text = "Son";
        await Until(() => game.SceneText.Contains("\"Son\"", StringComparison.Ordinal), "the file");
        Field(inspector, "1").RemoveItem();
        await Until(() => lines.Summary == "2" && inspector.IsSettled, "one less");
        Assert.Equal(["Merhaba.", "Son"], new[] { Field(inspector, "1. Metin").Text, Field(inspector, "2. Metin").Text });
        Assert.DoesNotContain("Nasılsın", game.SceneText, StringComparison.Ordinal);
    });

    [Fact]
    public void A_value_goes_back_to_what_it_was_at_first() => With(async (shell, inspector) =>
    {
        shell.Services!.Selection.SelectObject(GameFolder.Object);
        await Until(() => inspector.IsSettled && inspector.Components.Count == 3, "the object");
        var scale = Field(inspector, "Ölçek");
        Assert.False(scale.CanReset);
        scale.Text = "2";
        await Until(() => scale.CanReset, "another value");
        scale.Reset();
        await Until(() => scale.Text == "1" && !scale.CanReset, "the first value");
        Assert.DoesNotContain("scale", game.SceneText, StringComparison.Ordinal);
        // Too much is told and not written.
        Open(inspector);
        var pitch = Field(inspector, "Perde");
        pitch.Text = "9";
        Assert.Equal("0,25 ile 4 arasında olmalı", pitch.Error?.Replace('.', ','));
        pitch.Text = "2";
        await Until(() => pitch.Error is null, "no mistake");
    });

    [Fact]
    public void What_belongs_to_the_line_is_seen_with_it() => With(async (shell, inspector) =>
    {
        await Do(shell, """{"do": "add_file", "kind": "character", "name": "Kedi", "data": {"expressions": {"mutlu": null}}}""");
        await Until(() => inspector.Components is [{ Title: "Sahne" }] && inspector.IsSettled, "the scene");
        Assert.Equal("Bahçe", Field(inspector, "Başlık").Text);
        shell.Services!.Selection.SelectLine("00000000-0000-7000-8000-0000000000c2");
        await Until(() => inspector.Components is [{ Title: "Bu satır" }], "the line");
        var text = Field(inspector, "Metin");
        Assert.Equal("Nasılsın?", text.Text);
        Field(inspector, "Bu satırı söyleyen").Pick();
        await Choose("Kedi");
        await Until(() => Field(inspector, "İfade").Kind == FieldKind.Choice, "the faces of the cat");
        Field(inspector, "İfade").Text = "mutlu";
        await Until(() => game.SceneText.Contains("\"expression\": \"mutlu\"", StringComparison.Ordinal), "the file");
        Assert.Same(text, Field(inspector, "Metin"));

        // Above the object that it belongs to, and not above others.
        shell.Services.Selection.SelectObject(GameFolder.Object);
        await Until(() => inspector.IsSettled && inspector.Components.Count == 4, "all of it");
        Assert.Equal(["Bu satır", "Nesne", "Yerleşim", "Diyalog"], inspector.Components.Select(one => one.Title));
        Field(inspector, "Kilitli").IsOn = true;
        await Until(() => game.SceneText.Contains("\"locked\": true", StringComparison.Ordinal), "the lock");

        // Its components change places.
        Assert.DoesNotContain(inspector.Components[2].Offers(), one => one.Name == Words.Get("Inspector.ItemUp"));
        inspector.Components[2].Offers().Single(one => one.Name == Words.Get("Inspector.ItemDown")).Run!();
        await Until(() => inspector.IsSettled && inspector.Components[3].Title == "Yerleşim", "the other order");
        Assert.DoesNotContain(inspector.Components[3].Offers(), one => one.Name == Words.Get("Inspector.ItemDown"));
        inspector.Components[3].Offers().Single(one => one.Name == Words.Get("Inspector.ItemUp")).Run!();
        await Until(() => inspector.IsSettled && inspector.Components[3].Title == "Diyalog", "the first order");

        // A component is switched off and taken away.
        inspector.Components[3].Enable(false);
        await Until(() => !inspector.Components[3].IsEnabled, "it is off");
        inspector.Components[3].Offers()[^1].Run!();
        await Until(() => inspector.IsSettled && inspector.Components.Count == 2, "it is gone");
    });

    [Fact]
    public void Writing_elsewhere_does_not_read_everything_again() => With(async (shell, inspector) =>
    {
        shell.Services!.Selection.SelectObject(GameFolder.Object);
        await Until(() => inspector.IsSettled && inspector.Components.Count == 3, "the object");
        var other = new EngineCommand((JsonObject)JsonNode.Parse($$$"""{"do": "add_object", "scene": "{{{GameFolder.Scene}}}", "name": "Başka", "components": [{"type": "rowl.transform", "data": {}}]}""")!);
        await shell.Services.Commands.DispatchAsync(other);
        await Until(() => inspector.IsSettled, "rest");
        var own = (await shell.Services.Project.SceneAsync(GameFolder.Scene)).Objects.Single(one => one.Name == "Başka").Components[0].Id;
        await shell.Services.Commands.DispatchAsync(new SetFieldCommand(own, "/data/layer", "3"));
        Assert.True(inspector.IsSettled);
        await shell.Services.Commands.DispatchAsync(new SetFieldCommand(GameFolder.Dialogue, "/data/speaker", "\"Can\""));
        await Until(() => Field(inspector, "Konuşan").Text == "Can", "what is shown here");
    });
}
