// SPDX-License-Identifier: FSL-1.1-MIT
using System.Text.Json;
using System.Text.Json.Nodes;
using Rowl.Editor.Core.Commands;

namespace Rowl.Editor.Core.Script;

/// <summary>Who says a line: a character, somebody who only has a name, or nobody.</summary>
public sealed record Teller(string? Character, string Name)
{
    public static Teller Nobody { get; } = new(null, "");

    public bool IsNobody => Character is null && Name.Length == 0;

    /// <summary>Whether it is the same person. A character may be called something else at one place.</summary>
    public bool Is(Teller other) => Character == other.Character && (Name == other.Name || (Character is not null && other.Name.Length == 0));
}

public enum PartKind
{
    Title,
    Line,

    /// <summary>What stands above the options.</summary>
    Prompt,
    Option,
    AddOption,

    /// <summary>The way to another scene when nothing else is left.</summary>
    Exit,

    /// <summary>Where the next line goes.</summary>
    End,
}

/// <summary>A row of a scene as it is written.</summary>
/// <param name="Key">Stays the same as long as the row is there.</param>
/// <param name="To">The scene that it leads to.</param>
/// <param name="When">Its condition; null if it has none.</param>
/// <param name="IsOff">It is written, but players do not see it.</param>
public sealed record ScriptPart(
    PartKind Kind, string Key, string Text, Teller Who, string Expression = "", string? To = null, string? When = null, bool IsOff = false)
{
    /// <summary>Whether it has a recorded voice.</summary>
    public bool HasVoice { get; init; }

    /// <summary>The conversation on a phone that it is a message of.</summary>
    public string? Chat { get; init; }
}

/// <summary>Something that a scene has besides its text: a picture, music.</summary>
public sealed record ScenePart(string Object, string Icon, string Name);

/// <summary>Where the box for texts is and how it looks, so that a new one can be like it.</summary>
public sealed record BoxLook(JsonObject Place, JsonObject Data);

/// <summary>
/// A scene as one text from its beginning to its end. What is changed here is changed in the JSON of the
/// scene at once, and <see cref="Commands"/> has what the engine must do for the same.
/// </summary>
public sealed class SceneScript(JsonObject scene)
{
    private const string Dialogue = "rowl.dialogue";
    private const string Choice = "rowl.choice";
    private const string Hotspot = "rowl.hotspot";
    private const string Transform = "rowl.transform";

    private readonly List<JsonObject> commands = [];
    private readonly List<JsonObject> changed = [];
    private (string Id, JsonObject Box, int At)? inserted;

    /// <summary>What an object that is new here gets from the engine, and the command that says so.</summary>
    private readonly Dictionary<JsonObject, JsonObject> made = [];

    public string Id => Text(scene, "id");

    /// <summary>What the engine has to do.</summary>
    public IReadOnlyList<JsonObject> Commands
    {
        get
        {
            foreach (var (part, told) in made)
            {
                told["data"] = part["data"]!.DeepClone();
            }
            return [.. commands, .. changed.Select(part => Set(Text(part, "id"), "/data", part["data"]!.DeepClone()))];
        }
    }

    /// <summary>All rows, in the order in which players see them.</summary>
    public IReadOnlyList<ScriptPart> Parts()
    {
        var parts = new List<ScriptPart> { new(PartKind.Title, "title", Text(scene, "title"), Teller.Nobody) };
        foreach (var line in Lines())
        {
            parts.Add(new ScriptPart(PartKind.Line, line.Key, Text(line.Json, "text"), TellerOf(line.Data, line.Json), Text(line.Json, "expression"), IsOff: line.IsOff)
            {
                HasVoice = Text(line.Json, "voice").Length > 0,
                Chat = Maybe(line.Data, "chat"),
            });
        }
        foreach (var (choice, off) in Components(Choice))
        {
            var (id, data) = (Text(choice, "id"), Data(choice));
            parts.Add(new ScriptPart(PartKind.Prompt, $"{id}/prompt", Text(data, "prompt"), Teller.Nobody, IsOff: off));
            foreach (var (option, at) in Items(data, "options").Select((option, at) => (option, at)))
            {
                parts.Add(new ScriptPart(
                    PartKind.Option, KeyOf(option, "id", id, at), Text(option, "text"), Teller.Nobody, To: Maybe(option, "to"), When: Written(option, "when"), IsOff: off));
            }
            parts.Add(new ScriptPart(PartKind.AddOption, $"{id}/add", "", Teller.Nobody));
        }
        foreach (var edge in Items(scene["flow"] as JsonObject, "next"))
        {
            parts.Add(new ScriptPart(PartKind.Exit, Text(edge, "id"), "", Teller.Nobody, To: Maybe(edge, "to"), When: Written(edge, "when")));
        }
        parts.Add(new ScriptPart(PartKind.End, "end", "", Teller.Nobody));
        return parts;
    }

    public bool HasLine(string key) => Find(key) is not null;

    /// <summary>The pictures and sounds of the scene.</summary>
    public IReadOnlyList<ScenePart> Around() =>
    [
        .. from item in Items(scene, "objects")
           from part in Items(item, "components")
           let icon = Text(part, "type") switch
           {
               "rowl.sprite" => "Image",
               "rowl.music" or "rowl.ambience" => "Music",
               "rowl.video" => "Film",
               "rowl.particles" => "Snow",
               "rowl.sound" => "Sound",
               "rowl.character" => "Person",
               Hotspot => "Hotspot",
               _ => null,
           }
           where icon is not null
           select new ScenePart(Text(item, "id"), icon, Text(item, "name")),
    ];

    /// <summary>The box of the texts here, for scenes that do not have one yet.</summary>
    public BoxLook? Look(PartKind kind)
    {
        foreach (var item in Items(scene, "objects"))
        {
            var parts = Items(item, "components").ToList();
            if (parts.Find(part => Text(part, "type") == (kind == PartKind.Option ? Choice : Dialogue)) is { } box && parts.Find(part => Text(part, "type") == Transform) is { } place)
            {
                var data = (JsonObject)Data(box).DeepClone();
                foreach (var own in new[] { "lines", "speaker", "speaker_character", "options", "prompt", "prompt_content_id", "seconds", "chat" })
                {
                    data.Remove(own);
                }
                return new BoxLook((JsonObject)Data(place).DeepClone(), data);
            }
        }
        return null;
    }

    /// <summary>Writes other words into a row.</summary>
    /// <param name="join">One step with the letters before.</param>
    public void Write(string key, string text, bool join)
    {
        if (key == "title")
        {
            scene["title"] = text;
            commands.Add(Set(Id, "/title", text, join));
        }
        else if (Find(key) is { } line)
        {
            line.Json["text"] = text;
            commands.Add(Set(line.Component, $"/data/lines/{line.At}/text", text, join));
        }
        else if (FindOption(key) is { } option)
        {
            option.Json["text"] = text;
            commands.Add(Set(option.Component, $"/data/options/{option.At}/text", text, join));
        }
        else if (Components(Choice).FirstOrDefault(one => $"{Text(one.Json, "id")}/prompt" == key).Json is { } choice)
        {
            Data(choice)["prompt"] = text;
            commands.Add(Set(Text(choice, "id"), "/data/prompt", text, join));
        }
    }

    /// <summary>Writes a condition; null takes it away.</summary>
    public void Condition(string key, string? when, bool join)
    {
        if (FindOption(key) is { } option)
        {
            Put(option.Json, "when", when);
            commands.Add(Set(option.Component, $"/data/options/{option.At}/when", when, join));
        }
        else if (FindSpot(key) is { } spot)
        {
            Put(Data(spot), "when", when);
            commands.Add(Set(key, "/data/when", when, join));
        }
        else if (FindExit(key) is { } exit)
        {
            Put(exit, "when", when);
            commands.Add(Set(key, "/when", when, join));
        }
    }

    /// <summary>Puts a line after another one, before all others (""), or after all of them (null).</summary>
    public void InsertLine(string? after, string id, Teller who, string text, BoxLook look, string name)
    {
        var line = new JsonObject { ["content_id"] = id, ["text"] = text };
        // Many lines come one after the other when somebody pastes them.
        if (inserted is var (last, at, index) && last == after && ListOf(at, "lines") is var known && index < known.Count
            && known[index] is JsonObject same && Text(same, "content_id") == after)
        {
            known.Insert(index + 1, line);
            Tell(Data(at), line, who);
            inserted = (id, at, index + 1);
            return;
        }
        var lines = Lines().ToList();
        var there = after is null ? lines.LastOrDefault() : after.Length == 0 ? null : lines.Find(one => one.Key == after) ?? lines.LastOrDefault();
        var box = there is not null ? Component(there.Component) : Components(Dialogue).FirstOrDefault().Json;
        if (box is not null)
        {
            var place = there is null ? 0 : there.At + 1;
            ListOf(box, "lines").Insert(place, line);
            inserted = (id, box, place);
            Tell(Data(box), line, who);
            Changed(box);
            return;
        }
        Put(line, "speaker_character", who.Character);
        Put(line, "speaker", who.Name.Length > 0 ? who.Name : null);
        var data = (JsonObject)look.Data.DeepClone();
        data["lines"] = new JsonArray(line);
        AddObject(name, look.Place, Dialogue, data);
    }

    /// <summary>Makes two lines of one: what stood from <paramref name="start"/> to <paramref name="end"/> is gone.</summary>
    public void Split(string key, string id, int start, int end)
    {
        if (Find(key) is { } line)
        {
            var text = Text(line.Json, "text");
            (start, end) = (Math.Clamp(start, 0, text.Length), Math.Clamp(end, 0, text.Length));
            var next = new JsonObject { ["content_id"] = id, ["text"] = text[end..] };
            line.Json["text"] = text[..start];
            ListOf(line.Box, "lines").Insert(line.At + 1, next);
            Tell(line.Data, next, TellerOf(line.Data, line.Json));
            Changed(line.Box);
        }
    }

    /// <summary>Somebody else says a line. A face of the one before does not fit any more.</summary>
    public void Tell(string key, Teller who)
    {
        if (Find(key) is { } line && TellerOf(line.Data, line.Json) != who)
        {
            Tell(line.Data, line.Json, who);
            line.Json.Remove("expression");
            Changed(line.Box);
        }
    }

    /// <summary>From this line on, what its box says is written on a phone, or said as usual with null.</summary>
    /// <param name="id">For the box of these lines, if those before stay as they are.</param>
    public void Chat(string key, string? chat, string id, string name)
    {
        if (Find(key) is not { } line || Maybe(line.Data, "chat") == chat)
        {
            return;
        }
        if (line.At == 0)
        {
            Put(line.Data, "chat", chat);
            Changed(line.Box);
            return;
        }
        var item = (JsonObject)line.Box.Parent!.Parent!;
        var place = Items(item, "components").FirstOrDefault(part => Text(part, "type") == Transform);
        var all = ListOf(line.Box, "lines");
        var data = (JsonObject)line.Data.DeepClone();
        data["lines"] = new JsonArray([.. all.Skip(line.At).Select(one => one!.DeepClone())]);
        Put(data, "chat", chat);
        while (all.Count > line.At)
        {
            all.RemoveAt(line.At);
        }
        // Before the new box is there: no text may be in two places.
        commands.Add(Set(line.Component, "/data", line.Data.DeepClone()));
        AddObject(name, place is null ? [] : (JsonObject)Data(place).DeepClone(), Dialogue, data, id);
        if (line.IsOff)
        {
            commands.Add(Set(id, "/active", false));
        }
        // Its texts come right after those before them.
        var objects = ListIn(scene, "objects");
        var made = objects[^1]!;
        objects.RemoveAt(objects.Count - 1);
        objects.Insert(objects.IndexOf(item) + 1, made);
        commands.Add(new JsonObject { ["do"] = "move", ["id"] = id, ["into"] = Maybe(item, "parent"), ["at"] = objects.IndexOf(made) });
        Put((JsonObject)made, "parent", Maybe(item, "parent"));
        made["active"] = !line.IsOff;
    }

    public void Express(string key, string expression)
    {
        if (Find(key) is { } line)
        {
            Put(line.Json, "expression", expression.Length > 0 ? expression : null);
            Changed(line.Box);
        }
    }

    /// <summary>Takes a line, an option or a way out of the scene. A choice without options is none.</summary>
    public void Remove(string key)
    {
        if (Find(key) is { } line)
        {
            ListOf(line.Box, "lines").RemoveAt(line.At);
            Changed(line.Box);
        }
        else if (FindOption(key) is { } option)
        {
            ListOf(option.Box, "options").RemoveAt(option.At);
            Changed(option.Box);
            if (ListOf(option.Box, "options").Count == 0)
            {
                RemoveComponent(option.Box);
            }
        }
        else if (FindSpot(key) is { } spot)
        {
            RemoveComponent(spot);
        }
        else if (FindExit(key) is { } exit)
        {
            exit.Parent!.AsArray().Remove(exit);
            commands.Add(new JsonObject { ["do"] = "remove", ["ids"] = new JsonArray(key) });
        }
    }

    /// <summary>Puts a copy below a row.</summary>
    public void Duplicate(string key, string id, string contentId)
    {
        if (Find(key) is { } line)
        {
            var copy = line.Json.DeepClone();
            copy["content_id"] = id;
            ListOf(line.Box, "lines").Insert(line.At + 1, copy);
            Changed(line.Box);
        }
        else if (FindOption(key) is { } option)
        {
            var copy = option.Json.DeepClone();
            (copy["id"], copy["content_id"]) = (id, contentId);
            // Its other texts are other ones too; the engine gives them their ids.
            foreach (var name in copy.AsObject().Select(one => one.Key).Where(name => name.EndsWith("_content_id", StringComparison.Ordinal)).ToList())
            {
                copy.AsObject().Remove(name);
            }
            ListOf(option.Box, "options").Insert(option.At + 1, copy);
            Changed(option.Box);
        }
    }

    /// <summary>Lets a line or an option change places with the next one or the one before.</summary>
    public void Move(string key, int by)
    {
        if (Find(key) is { } line)
        {
            var lines = Lines().ToList();
            var other = lines.ElementAtOrDefault(lines.FindIndex(one => one.Key == key) + by);
            if (other is null)
            {
                return;
            }
            var who = TellerOf(line.Data, line.Json);
            ListOf(line.Box, "lines").RemoveAt(line.At);
            // In another box it comes to the near end.
            var at = other.Component == line.Component ? other.At : by > 0 ? 0 : other.At + 1;
            ListOf(other.Box, "lines").Insert(at, line.Json);
            Tell(other.Data, line.Json, who);
            Changed(line.Box);
            Changed(other.Box);
        }
        else if (FindOption(key) is { } option && ListOf(option.Box, "options") is var options && option.At + by >= 0 && option.At + by < options.Count)
        {
            options.RemoveAt(option.At);
            options.Insert(option.At + by, option.Json);
            Changed(option.Box);
        }
    }

    /// <summary>Asks the player something; there is one choice at the end of a scene.</summary>
    public void AddChoice(string id, string contentId, BoxLook look, string name)
    {
        if (!Components(Choice).Any())
        {
            var data = (JsonObject)look.Data.DeepClone();
            data["options"] = new JsonArray(Option(id, contentId));
            AddObject(name, look.Place, Choice, data);
        }
    }

    /// <summary>Puts an option after another one, or after all of them.</summary>
    public void AddOption(string? after, string id, string contentId)
    {
        var there = after is null ? null : FindOption(after);
        if ((there?.Box ?? Components(Choice).FirstOrDefault().Json) is { } box)
        {
            var options = ListOf(box, "options");
            options.Insert(there is null ? options.Count : there.At + 1, Option(id, contentId));
            Changed(box);
        }
    }

    /// <summary>Lets an option or a way out lead to a scene; an option may lead to none.</summary>
    public void Lead(string key, string? to)
    {
        if (to == Id)
        {
            return;
        }
        if (FindOption(key) is { } option)
        {
            Put(option.Json, "to", to);
            Changed(option.Box);
        }
        else if (FindSpot(key) is { } spot)
        {
            Put(Data(spot), "to", to);
            commands.Add(Set(key, "/data/to", to));
        }
        else if (FindExit(key) is { } exit && to is not null)
        {
            exit["to"] = to;
            commands.Add(Set(key, "/to", to));
        }
    }

    /// <summary>The scene goes on with another one.</summary>
    public void AddExit(string to, string id)
    {
        if (to != Id)
        {
            if (scene["flow"] is not JsonObject flow)
            {
                scene["flow"] = flow = [];
            }
            ListIn(flow, "next").Add(new JsonObject { ["id"] = id, ["to"] = to });
            commands.Add(new JsonObject { ["do"] = "link", ["id"] = id, ["from"] = Id, ["to"] = to });
        }
    }

    /// <summary>Lets the engine do something more in the same step, before what has to be written here.</summary>
    public void Also(JsonObject command) => commands.Add(command);

    /// <summary>Who says a line: it says so itself, or else its box does.</summary>
    private static Teller TellerOf(JsonObject data, JsonObject line) => Own(line) is { IsNobody: false } own ? own : Own(data);

    private static Teller Own(JsonObject json) => new(Maybe(json, "speaker_character"), Text(json, "speaker"));

    private static void Tell(JsonObject data, JsonObject line, Teller who)
    {
        line.Remove("speaker_character");
        line.Remove("speaker");
        var all = Own(data);
        if (all == who)
        {
            return;
        }
        if (who.IsNobody)
        {
            // Nobody cannot be written at a line, so from now on the others say who it is themselves.
            foreach (var other in Items(data, "lines").Where(other => other != line && Own(other).IsNobody))
            {
                Name(other, all);
            }
            data.Remove("speaker_character");
            data.Remove("speaker");
        }
        Name(line, who);

        static void Name(JsonObject json, Teller who)
        {
            Put(json, "speaker_character", who.Character);
            Put(json, "speaker", who.Name.Length > 0 ? who.Name : null);
        }
    }

    private static JsonObject Option(string id, string contentId) => new() { ["id"] = id, ["content_id"] = contentId, ["text"] = "" };

    private void AddObject(string name, JsonObject place, string type, JsonObject data, string? id = null)
    {
        JsonObject Part(string kind, JsonObject own) => new() { ["type"] = kind, ["data"] = own.DeepClone() };
        var told = Part(type, data);
        commands.Add(new JsonObject
        {
            ["do"] = "add_object",
            ["id"] = id,
            ["scene"] = Id,
            ["name"] = name,
            ["components"] = new JsonArray(Part(Transform, place), told),
        });
        JsonObject Whole(string kind, JsonObject own) => new()
        {
            ["id"] = NewId(),
            ["type"] = kind,
            ["enabled"] = true,
            ["data"] = own.DeepClone(),
        };
        var part = Whole(type, data);
        made.Add(part, told);
        ListIn(scene, "objects").Add(new JsonObject
        {
            ["id"] = id ?? NewId(),
            ["name"] = name,
            ["active"] = true,
            ["components"] = new JsonArray(Whole(Transform, place), part),
        });
    }

    private void RemoveComponent(JsonObject component)
    {
        changed.Remove(component);
        var parts = component.Parent!.AsArray();
        var item = (JsonObject)parts.Parent!;
        // An object that only was the place of it goes too.
        var all = parts.All(part => part == component || Text((JsonObject)part!, "type") == Transform);
        var gone = all ? item : component;
        commands.Add(new JsonObject { ["do"] = "remove", ["ids"] = new JsonArray(Text(gone, "id")) });
        gone.Parent!.AsArray().Remove(gone);
    }

    public static string NewId() => Guid.CreateVersion7().ToString();

    private void Changed(JsonObject component)
    {
        if (!made.ContainsKey(component) && !changed.Contains(component))
        {
            changed.Add(component);
        }
    }

    private static JsonObject Set(string target, string path, JsonNode? value, bool join = false) => value is null
        ? new JsonObject { ["do"] = "unset", ["target"] = target, ["path"] = path }
        : new JsonObject { ["do"] = "set", ["target"] = target, ["path"] = path, ["value"] = value, ["join"] = join };

    /// <summary>An item of a list in a component.</summary>
    private sealed record Item(JsonObject Box, int At, JsonObject Json, string Key, bool IsOff)
    {
        public string Component => Text(Box, "id");

        public JsonObject Data => SceneScript.Data(Box);
    }

    private IEnumerable<Item> Lines() => In(Dialogue, "lines", "content_id");

    private Item? Find(string key) => Lines().FirstOrDefault(line => line.Key == key);

    private Item? FindOption(string key) => In(Choice, "options", "id").FirstOrDefault(option => option.Key == key);

    /// <summary>A place in the picture that can be chosen; it is known by its component.</summary>
    private JsonObject? FindSpot(string key) => Components(Hotspot).FirstOrDefault(one => Text(one.Json, "id") == key).Json;

    private JsonObject? FindExit(string key) => Items(scene["flow"] as JsonObject, "next").FirstOrDefault(edge => Text(edge, "id") == key);

    private IEnumerable<Item> In(string type, string list, string id) =>
        from box in Components(type)
        from item in Items(Data(box.Json), list).Select((json, at) => (Json: json, At: at))
        select new Item(box.Json, item.At, item.Json, KeyOf(item.Json, id, Text(box.Json, "id"), item.At), box.IsOff);

    private static string KeyOf(JsonObject item, string id, string component, int at) => Maybe(item, id) ?? $"{component}/{at}";

    private JsonObject? Component(string id) => Components(Dialogue).FirstOrDefault(one => Text(one.Json, "id") == id).Json;

    private IEnumerable<(JsonObject Json, bool IsOff)> Components(string type) =>
        from item in Items(scene, "objects")
        from part in Items(item, "components")
        where Text(part, "type") == type
        select (part, IsFalse(item, "active") || IsFalse(part, "enabled"));

    private static bool IsFalse(JsonObject json, string name) => json[name]?.GetValueKind() == JsonValueKind.False;

    private static JsonObject Data(JsonObject component)
    {
        if (component["data"] is not JsonObject data)
        {
            component["data"] = data = [];
        }
        return data;
    }

    private static JsonArray ListOf(JsonObject component, string name) => ListIn(Data(component), name);

    private static JsonArray ListIn(JsonObject json, string name)
    {
        if (json[name] is not JsonArray list)
        {
            json[name] = list = [];
        }
        return list;
    }

    private static IEnumerable<JsonObject> Items(JsonObject? json, string name) => (json?[name] as JsonArray)?.OfType<JsonObject>() ?? [];

    private static string Text(JsonObject json, string name) => json[name] is JsonValue value && value.TryGetValue<string>(out var text) ? text : "";

    /// <summary>Also what is empty, as long as it is there.</summary>
    private static string? Written(JsonObject json, string name) => json[name] is null ? null : Text(json, name);

    private static string? Maybe(JsonObject json, string name) => Text(json, name) is { Length: > 0 } text ? text : null;

    private static void Put(JsonObject json, string name, string? value)
    {
        if (value is null)
        {
            json.Remove(name);
        }
        else
        {
            json[name] = value;
        }
    }
}

/// <summary>Changes a scene as the text that it is. It looks at the scene as it is when its turn comes.</summary>
/// <param name="Label">What the step is called in the history.</param>
public sealed record ScriptCommand(string Scene, string Label, Action<SceneScript> Edit) : IEditorCommand
{
    public void Run(IProjectWriter project)
    {
        if (project.Written(Scene) is not JsonObject written)
        {
            return;
        }
        var script = new SceneScript(written);
        Edit(script);
        if (script.Commands is [var only] && only["join"] is not null)
        {
            project.Run(only);
        }
        else if (script.Commands is { Count: > 0 } all)
        {
            project.Run(new JsonObject { ["do"] = "many", ["label"] = Label, ["commands"] = new JsonArray([.. all]) });
        }
    }
}
