// SPDX-License-Identifier: FSL-1.1-MIT
using System.Globalization;
using System.Text.Json;
using System.Text.Json.Nodes;
using CommunityToolkit.Mvvm.ComponentModel;
using Rowl.Bridge;
using Rowl.Editor.Core.Commands;
using Rowl.Editor.Core.Models;
using Rowl.Editor.Core.Panels;
using Rowl.Editor.Core.Sound;

namespace Rowl.Editor.Core.ViewModels;

/// <summary>How a value is edited.</summary>
public enum FieldKind
{
    /// <summary>One line.</summary>
    Text,

    /// <summary>What players read: many lines, with everything a platform offers for writing.</summary>
    LongText,
    Number,
    WholeNumber,

    /// <summary>Two numbers beside each other.</summary>
    Pair,
    Switch,
    Choice,
    Color,

    /// <summary>A file, a character, a scene: chosen from a list.</summary>
    Pick,

    /// <summary>A number, a part of something such as <c>50%</c>, or a word: whatever is written becomes what it looks like.</summary>
    Loose,

    /// <summary>A value that is made of others, written as JSON.</summary>
    Json,

    /// <summary>Only a name for the fields below.</summary>
    Heading,
}

/// <param name="Value">As it is written in the project.</param>
public sealed record FieldChoice(string Value, string Name)
{
    public override string ToString() => Name;
}

/// <summary>A value with the way to it, and all that its field shows.</summary>
/// <param name="List">For an item: the way to its list; empty for all others.</param>
/// <param name="Count">How many items a list has, or the list of an item.</param>
internal sealed record FieldValue(string Path, string Label, string Name, FieldSchema Schema, JsonElement? Value, int Depth, FieldKind Kind)
{
    public bool IsOpen { get; init; }

    public string Summary { get; init; } = "";

    public string List { get; init; } = "";

    public int At { get; init; }

    public int Count { get; init; }

    /// <summary>There are more items than are shown.</summary>
    public bool HasMore { get; init; }

    public IReadOnlyList<FieldChoice> Choices { get; init; } = [];
}

/// <summary>Turns the data of a component into rows, by the descriptions of the engine alone.</summary>
/// <param name="isOpen">Whether the rows below a heading are wanted; its way, and what happens if nobody said so.</param>
internal sealed class FieldReader(ProjectOutline? outline, Func<string, bool, bool> isOpen)
{
    private static readonly string[] Curves = ["linear", "ease_in", "ease_out", "ease_in_out", "smooth_step", "hold", "back", "elastic", "bounce"];
    private static readonly string[] Filters = ["", "telephone", "underwater", "cave"];

    /// <summary>As many items are seen at once; more are asked for with <see cref="FieldViewModel.ShowAll"/>.</summary>
    internal const int MostItems = 50;

    public IEnumerable<FieldValue> Read(IReadOnlyList<FieldSchema> fields, JsonElement data, string way) =>
        fields.SelectMany(field => Read(field, data, way, "", 0));

    private IEnumerable<FieldValue> Read(FieldSchema field, JsonElement parent, string way, string before, int depth)
    {
        if (field.Type == "id")
        {
            // The identity of a value is not for authors.
            return [];
        }
        // A name can lead further inside, such as `with/slot`.
        JsonElement? at = parent;
        var path = way;
        foreach (var step in field.Name.Split('/'))
        {
            at = at is { } inside ? Of(inside, step) : null;
            path += "/" + step.Replace("~", "~0", StringComparison.Ordinal);
        }
        var value = at ?? field.Default;
        var label = field.Label is { } key ? Words.Get(key) : field.Name;
        return Read(field, value, parent, path, label, before + label, depth);
    }

    private IEnumerable<FieldValue> Read(FieldSchema field, JsonElement? value, JsonElement parent, string path, string label, string name, int depth)
    {
        if (field.Type == "struct" && field.Fields is { } inner)
        {
            var open = isOpen(path, value is { } own && field.Default is { } none && !JsonElement.DeepEquals(own, none));
            yield return new FieldValue(path, label, name, field, value, depth, FieldKind.Heading) { IsOpen = open };
            foreach (var one in open ? inner.SelectMany(one => Read(one, value ?? default, path, "", depth + 1)) : [])
            {
                yield return one;
            }
        }
        else if (Inner(field.Type) is { } type)
        {
            var items = value is { ValueKind: JsonValueKind.Array } list ? list.EnumerateArray().ToArray() : [];
            var open = isOpen(path, items.Length is > 0 and <= 3);
            var most = isOpen($"{path}/*", false) ? items.Length : MostItems;
            yield return new FieldValue(path, label, name, field, value, depth, FieldKind.Heading)
            {
                IsOpen = open,
                Count = items.Length,
                Summary = items.Length.ToString(CultureInfo.CurrentCulture),
                HasMore = open && items.Length > most,
            };
            for (var at = 0; open && at < Math.Min(items.Length, most); at++)
            {
                foreach (var one in Item(field, type, items[at], path, at, items.Length, depth + 1))
                {
                    yield return one;
                }
            }
        }
        else
        {
            var (kind, choices) = KindOf(field, value, parent);
            yield return new FieldValue(path, label, name, field, value, depth, kind) { Choices = choices };
        }
    }

    private IEnumerable<FieldValue> Item(FieldSchema list, string type, JsonElement value, string way, int at, int count, int depth)
    {
        var (path, number) = ($"{way}/{at}", (at + 1).ToString(CultureInfo.CurrentCulture));
        if (type != "struct" || list.Fields is not { } columns)
        {
            var schema = new FieldSchema(number, type, null, null, list.Values, list.Fields, list.Inspector);
            foreach (var one in Read(schema, value, default, path, number, number, depth))
            {
                yield return one with { List = way, At = at, Count = count };
            }
            yield break;
        }
        var open = isOpen(path, count <= 3);
        yield return new FieldValue(path, number, number, list, value, depth, FieldKind.Heading)
        {
            IsOpen = open,
            List = way,
            At = at,
            Count = count,
            Summary = Short(columns, value),
        };
        foreach (var one in open ? columns.SelectMany(column => Read(column, value, path, $"{number}. ", depth + 1)) : [])
        {
            yield return one;
        }
    }

    /// <summary>What tells an item from the others.</summary>
    private string Short(IReadOnlyList<FieldSchema> columns, JsonElement item)
    {
        var parts = new List<string>();
        foreach (var column in columns.Where(column => column.Type != "id"))
        {
            var value = Of(item, column.Name);
            var text = value is not { } own ? "" : own.ValueKind switch
            {
                JsonValueKind.String => IsPick(column.Type) ? NameOf(column.Type, own.GetString()!) : column.Type == "enum" ? NameOf(column, own.GetString()!) : own.GetString()!,
                JsonValueKind.Number => own.GetRawText(),
                _ => "",
            };
            if (text.Length > 0)
            {
                parts.Add(text);
            }
            if (column.Type == "text" && text.Length > 0 || parts.Count == 3)
            {
                break;
            }
        }
        var all = string.Join(" · ", parts).ReplaceLineEndings(" ");
        return all.Length > 80 ? all[..80] : all;
    }

    private static JsonElement? Of(JsonElement parent, string name) =>
        parent.ValueKind == JsonValueKind.Object && parent.TryGetProperty(name, out var own) ? own : null;

    private static string TextOf(JsonElement? value) => value is { ValueKind: JsonValueKind.String } text ? text.GetString()! : "";

    /// <summary>What the items of a list are.</summary>
    internal static string? Inner(string type) =>
        type.StartsWith("list<", StringComparison.Ordinal) && type.EndsWith('>') ? type[5..^1] : null;

    internal static bool IsPick(string type) => type == "font" || type.StartsWith("asset:", StringComparison.Ordinal) || type.StartsWith("ref:", StringComparison.Ordinal);

    private (FieldKind Kind, IReadOnlyList<FieldChoice> Choices) KindOf(FieldSchema field, JsonElement? value, JsonElement parent)
    {
        var text = TextOf(value);
        switch (field.Type)
        {
            case "text":
                return (FieldKind.LongText, []);
            case "color":
                return (FieldKind.Color, []);
            case "float":
                return (FieldKind.Number, []);
            case "int":
                return (FieldKind.WholeNumber, []);
            case "vec2":
                return (FieldKind.Pair, []);
            case "bool":
                return (FieldKind.Switch, []);
            case "enum":
                // Some of them can also be only on or off.
                return (FieldKind.Choice, Named(field.Values ?? [], value is { ValueKind: JsonValueKind.True or JsonValueKind.False } on ? on.GetRawText() : text, field));
            case "action":
                return (FieldKind.Choice, [.. (field.Values ?? []).Append(text).Distinct().Where(one => one.Length > 0).Select(one => new FieldChoice(one, Words.Get($"Do.{one}")))]);
            case "screen":
                return (FieldKind.Choice, [.. (field.Values ?? []).Append(text).Distinct().Where(one => one.Length > 0).Select(one => new FieldChoice(one, ScreensViewModel.NameOf(one)))]);
            case "size" or "sides" or "loose":
                return (FieldKind.Loose, []);
            case "any":
                return (KindOfVariable(parent, value), []);
            case "string":
                break;
            default:
                return IsPick(field.Type) ? (FieldKind.Pick, []) : (FieldKind.Json, []);
        }
        switch (field.Inspector?.Source)
        {
            case "curves" when !text.StartsWith("bezier", StringComparison.Ordinal):
                return (FieldKind.Choice, [.. Named(Curves, text), new FieldChoice("bezier(0.25, 0.1, 0.25, 1)", Words.Get("Inspector.OwnCurve"))]);
            case "filters":
                return (FieldKind.Choice, Named(Filters, text));
            case { } source when source.EndsWith(".expressions", StringComparison.Ordinal):
                // Those of the character that is named beside it.
                var who = TextOf(Of(parent, source[..^".expressions".Length]));
                var known = outline?.Characters.FirstOrDefault(one => one.Id == who)?.Expressions ?? [];
                return known.Count == 0 ? (FieldKind.Text, []) : (FieldKind.Choice,
                    [new FieldChoice("", Words.Get("Inspector.SameExpression")), .. known.Append(text).Where(one => one.Length > 0).Distinct().Select(one => new FieldChoice(one, one))]);
        }
        return (field.Inspector?.Multiline == true ? FieldKind.LongText : FieldKind.Text, []);
    }

    private static IReadOnlyList<FieldChoice> Named(IEnumerable<string> values, string now, FieldSchema? of = null) =>
        [.. values.Append(now).Distinct().Where(one => one.Length > 0 || values.Contains("")).Select(one => new FieldChoice(one, one.Length > 0 ? NameOf(of, one) : Words.Get("Value.none")))];

    /// <summary>The same value can mean something else elsewhere: a transition pushes a picture, a list gets something pushed into it.</summary>
    private static string NameOf(FieldSchema? field, string value) =>
        Words.Get(field?.Label is { } label && Words.Has($"{label}.{value}") ? $"{label}.{value}" : $"Value.{value}");

    /// <summary>A value that a variable gets is of the kind of the variable.</summary>
    private FieldKind KindOfVariable(JsonElement parent, JsonElement? value)
    {
        var id = TextOf(Of(parent, "var"));
        return outline?.Variables.FirstOrDefault(one => one.Id == id)?.Type switch
        {
            "bool" => FieldKind.Switch,
            "int" => FieldKind.WholeNumber,
            "float" => FieldKind.Number,
            "string" => FieldKind.Text,
            null when value is null or { ValueKind: JsonValueKind.String } => FieldKind.Text,
            _ => FieldKind.Json,
        };
    }

    /// <summary>What an author calls something that is chosen.</summary>
    public string NameOf(string type, string value)
    {
        if (value.Length == 0)
        {
            return "";
        }
        var found = type switch
        {
            "ref:character" => outline?.Characters.FirstOrDefault(one => one.Id == value)?.Name,
            "ref:scene" => outline?.Scenes.FirstOrDefault(one => one.Id == value)?.Title,
            "ref:style" => outline?.Styles.FirstOrDefault(one => one.Id == value)?.Name,
            "ref:variable" => outline?.Variables.FirstOrDefault(one => one.Id == value)?.Name,
            "ref:chat" => outline?.Chats.FirstOrDefault(one => one.Id == value)?.Name,
            "ref:item" => outline?.Items.FirstOrDefault(one => one.Id == value)?.Name,
            "font" => value,
            _ => type.StartsWith("ref:", StringComparison.Ordinal) ? value : value[(value.LastIndexOfAny(['/', ':']) + 1)..],
        };
        return found ?? Words.Get("Inspector.Gone");
    }
}

/// <summary>What a field cannot do by itself.</summary>
internal interface IFieldHost
{
    IEditorServices Services { get; }

    ICommandBus Commands { get; }

    SoundRoom Sounds { get; }

    FieldReader Reader { get; }

    /// <summary>Lets somebody choose what this one has; <paramref name="take"/> is told.</summary>
    void Pick(FieldViewModel field, Action<string> take);

    /// <summary>Takes a file into the project; what it is called there, if it is of the kind of <paramref name="type"/>.</summary>
    Task<string?> ImportAsync(string path, string type);

    /// <summary>Where an asset is on the disk.</summary>
    string FileOf(string asset);

    /// <summary>Opens or closes the rows below a heading.</summary>
    void Open(string owner, string path, bool open);

    /// <summary>A new item comes here soon, and whoever asked for it wants to see it.</summary>
    void Expect(string owner, string path)
    {
    }

    /// <summary>Shows what is in the project now.</summary>
    void Read();

    /// <summary>
    /// Which reading this is; 0 for a host that throws away by itself what was read before the last change.
    /// </summary>
    int Reading => 0;

    /// <summary>Changes a list. What still waits in other rows is not sent any more.</summary>
    void Run(JsonObject command);
}

/// <summary>
/// One value that can be edited. Every change goes to the disk at once. While one is on its way only the
/// last of those behind it waits, so writing never lags.
/// </summary>
public sealed partial class FieldViewModel : ObservableObject, ILongText
{
    private readonly string owner;
    private readonly string target;
    private readonly string path;
    private readonly IFieldHost host;
    private readonly FieldSchema schema;
    private FieldValue now;
    private bool taking;
    private bool sending;
    private bool joins;
    /// <summary>The reading that had begun when the last change arrived, and may not know it.</summary>
    private int older;
    private (string? Json, string Text)? waiting;
    /// <summary>What is written in the field is nothing that could be sent.</summary>
    private bool wrong;
    /// <summary>What the project has, as far as this field knows.</summary>
    private string taken = "";

    /// <summary>What is written in the field; for a choice its value. Of a pair it is the first number.</summary>
    [ObservableProperty]
    public partial string Text { get; set; } = "";

    /// <summary>The second number of a pair.</summary>
    [ObservableProperty]
    public partial string Second { get; set; } = "";

    [ObservableProperty]
    public partial bool IsOn { get; set; }

    /// <summary>Why the value was not taken.</summary>
    [ObservableProperty]
    public partial string? Error { get; private set; }

    /// <summary>What was chosen, as authors call it, or what is inside of a heading.</summary>
    [ObservableProperty]
    public partial string Summary { get; private set; } = "";

    [ObservableProperty]
    public partial bool IsOpen { get; private set; }

    /// <summary>It is written in the project and is not what it would be otherwise.</summary>
    [ObservableProperty]
    public partial bool CanReset { get; private set; }

    [ObservableProperty]
    public partial IReadOnlyList<FieldChoice> Choices { get; private set; } = [];

    /// <param name="owner">The card that shows it.</param>
    /// <param name="target">What its way starts at in the project.</param>
    internal FieldViewModel(string owner, string target, FieldValue value, IFieldHost host)
    {
        (this.owner, this.target, this.host, now) = (owner, target, host, value);
        (path, schema, Kind, Label, Name, Depth) = (value.Path, value.Schema, value.Kind, value.Label, value.Name, value.Depth);
        Take(value);
    }

    public string Label { get; }

    /// <summary>The label, with the number of the item that it belongs to.</summary>
    public string Name { get; }

    public int Depth { get; }

    public FieldKind Kind { get; }

    public bool IsHeading => Kind == FieldKind.Heading;

    /// <summary>A heading with items below that can be more or fewer.</summary>
    public bool IsList => IsHeading && !IsItem && FieldReader.Inner(schema.Type) is not null;

    public bool IsItem => now.List.Length > 0;

    /// <summary>Not all items of the list are seen.</summary>
    public bool HasMore => now.HasMore;

    /// <summary>Nothing need be written here.</summary>
    public bool IsOptional => schema.Inspector?.Optional == true;

    public double? Min => schema.Inspector?.Min;

    public double? Max => schema.Inspector?.Max;

    /// <summary>What can be chosen here, such as <c>asset:image</c>.</summary>
    internal string Type => schema.Type;

    internal string Path => path;

    internal string List => now.List;

    internal int Count => now.Count;

    /// <summary>What is written here says when something is so.</summary>
    public bool IsCondition => schema is { Type: "string", Name: "when" or "enabled" };

    private ConditionViewModel? condition;

    /// <summary>What is written here as blocks.</summary>
    public ConditionViewModel AsCondition()
    {
        if (condition is not null)
        {
            return condition;
        }
        condition = new ConditionViewModel(host.Services, text => Text = text, Leave, isOnScreen: schema.Label?.StartsWith("Part.", StringComparison.Ordinal) == true);
        condition.Read(Text);
        PropertyChanged += (_, what) =>
        {
            if (what.PropertyName == nameof(Text))
            {
                condition.Read(Text);
            }
        };
        return condition;
    }

    /// <summary>The author has gone somewhere else: what comes next is another step.</summary>
    public void Leave() => joins = false;

    internal bool Fits(FieldValue value) => value.Path == path && value.Label == Label && value.Name == Name
        && value.Kind == Kind && value.Depth == Depth && value.List == now.List && value.Schema.Type == schema.Type;

    /// <summary>
    /// The project has something for this field. A box tells a little later what was written in it, and nobody
    /// may take its place before that.
    /// </summary>
    public event Action? Changing;

    internal void Take(FieldValue value)
    {
        Changing?.Invoke();
        now = value;
        IsOpen = value.IsOpen;
        CanReset = value is { Value: { } own, List: "", Kind: not (FieldKind.Heading or FieldKind.LongText or FieldKind.Pick) }
            && (value.Schema.Default is { } none ? !JsonElement.DeepEquals(own, none) : IsOptional);
        if (!Choices.SequenceEqual(value.Choices))
        {
            taking = true;
            Choices = value.Choices;
            taking = false;
        }
        OnPropertyChanged(nameof(HasMore));
        if (IsHeading)
        {
            Summary = value.Summary;
            return;
        }
        // What the author is writing is newer.
        var written = Written(value);
        if (sending || Error is not null && Same(written, taken))
        {
            return;
        }
        if (older > 0 && older == host.Reading)
        {
            // This was read before the last letters arrived, and would take them away.
            host.Read();
            return;
        }
        taking = true;
        taken = written;
        IsOn = value.Value is { ValueKind: JsonValueKind.True };
        if (!Same(Together(), taken))
        {
            (Text, Second) = Kind == FieldKind.Pair && taken.Split(' ') is [var one, var other] ? (one, other) : (taken, "");
        }
        if (Kind == FieldKind.Pick)
        {
            Summary = host.Reader.NameOf(schema.Type, taken);
        }
        Error = null;
        wrong = false;
        taking = false;
    }

    /// <summary>What was not sent yet is not sent any more.</summary>
    internal void Cancel() => waiting = null;

    /// <summary>Another item comes to its place: what is written here belongs to the one before.</summary>
    internal void Forget()
    {
        (waiting, wrong, Error) = (null, false, null);
    }

    internal bool IsIn(string target, string list) => target == this.target && path.StartsWith(list + "/", StringComparison.Ordinal);

    /// <summary>Puts an asset here that was dragged to it.</summary>
    public void Take(string asset)
    {
        var value = schema.Type == "font" ? FontNames.Of(asset) : asset;
        Send(Quoted(value), value);
    }

    /// <summary>The kind of assets that can be put here; null if none can.</summary>
    public string? Takes() => Kind != FieldKind.Pick ? null : schema.Type == "font" ? "font" : schema.Type.StartsWith("asset:", StringComparison.Ordinal) ? schema.Type["asset:".Length..] : null;

    /// <summary>Whether an asset of this kind can be put here.</summary>
    public bool Takes(string? kind) => Takes() is { } own && (own == kind || AssetEntry.Fits(kind, schema.Type));

    /// <summary>The sound that is chosen here, and where it is heard.</summary>
    public (SoundRoom Room, string Asset)? Sound => Takes() == "audio" && Text.StartsWith("asset:", StringComparison.Ordinal) ? (host.Sounds, Text) : null;

    /// <summary>The image that is chosen here, as a file.</summary>
    public string? Picture => Takes() == "image" && Text.StartsWith("asset:", StringComparison.Ordinal) && !AssetEntry.IsFilm(Text) ? host.FileOf(Text) : null;

    /// <summary>Takes a file into the project and puts it here.</summary>
    public async Task TakeFileAsync(string file)
    {
        if (await host.ImportAsync(file, schema.Type) is { } asset)
        {
            Take(asset);
        }
    }

    // --- What its buttons do ---

    /// <summary>Lets somebody choose a file, a character, a scene.</summary>
    public void Pick() => host.Pick(this, chosen =>
    {
        if (chosen.Length > 0)
        {
            Send(Quoted(chosen), chosen);
        }
        else
        {
            Clear();
        }
    });

    /// <summary>Nothing is chosen then.</summary>
    public void Clear() => Send(schema.Type == "font" ? null : "null", "");

    /// <summary>Takes the value away, so that it is what it would be without.</summary>
    public void Reset()
    {
        if (CanReset)
        {
            Leave();
            wrong = false;
            Error = null;
            Send(null, "");
            Leave();
        }
    }

    public void Toggle()
    {
        if (!IsOpen)
        {
            // What was opened at the lower end is there to be seen.
            host.Expect(owner, path);
        }
        host.Open(owner, path, !IsOpen);
    }

    /// <summary>Shows also the items that were too many at first.</summary>
    public void ShowAll() => host.Open(owner, $"{path}/*", true);

    /// <summary>One more item behind the others.</summary>
    public void Add()
    {
        JsonNode? value = FieldReader.Inner(schema.Type) switch
        {
            "struct" => new JsonObject(),
            "string" or "text" => "",
            "color" => "#ffffff",
            "int" or "float" => 0,
            "bool" => false,
            "vec2" => new JsonArray(0, 0),
            "enum" => schema.Values is [var first, ..] ? first : null,
            _ => null,
        };
        host.Open(owner, path, true);
        host.Open(owner, $"{path}/{now.Count}", true);
        host.Expect(owner, $"{path}/{now.Count}");
        host.Run(new JsonObject { ["do"] = "insert", ["target"] = target, ["path"] = path, ["value"] = value });
    }

    /// <summary>What can be done with an item of a list.</summary>
    public IReadOnlyList<Offer> Offers()
    {
        if (!IsItem)
        {
            return [];
        }
        var (at, all) = (now.At, new List<Offer>());
        Offer Moved(string icon, string name, int to) => new(icon, Words.Get(name), "", () => host.Run(
            new JsonObject { ["do"] = "reorder", ["target"] = target, ["path"] = now.List, ["from"] = at, ["to"] = to }));
        if (at > 0)
        {
            all.Add(Moved("Up", "Inspector.ItemUp", at - 1));
        }
        if (at + 1 < now.Count)
        {
            all.Add(Moved("Down", "Inspector.ItemDown", at + 1));
        }
        all.Add(new Offer("Trash", Words.Get("Action.remove"), "", RemoveItem, IsDanger: true));
        return all;
    }

    public void RemoveItem() => host.Run(new JsonObject { ["do"] = "unset", ["target"] = target, ["path"] = path });

    // --- What is written in it ---

    private string Together() => Kind == FieldKind.Pair ? $"{Text} {Second}" : Text;

    /// <summary>Authors may write a number in another way than the project does, such as 10.0 on the way to 10.05.</summary>
    private bool Same(string one, string other) => one == other
        || Kind is FieldKind.Number or FieldKind.WholeNumber && Number(one) is { } number && number == Number(other)
        || Kind == FieldKind.Pair && Pair(one) is { } pair && pair == Pair(other);

    private string Written(FieldValue value) => value.Value switch
    {
        null or { ValueKind: JsonValueKind.Null or JsonValueKind.Undefined } => Kind == FieldKind.Pair ? "0 0" : "",
        { ValueKind: JsonValueKind.String } text when Kind != FieldKind.Json => text.GetString()!,
        { ValueKind: JsonValueKind.Array } pair when Kind == FieldKind.Pair => string.Join(' ', pair.EnumerateArray().Select(one => one.GetRawText())),
        { ValueKind: JsonValueKind.Array } sides when schema.Type == "sides" =>
            string.Join(' ', sides.EnumerateArray().Select(one => one.ValueKind == JsonValueKind.String ? one.GetString() : one.GetRawText())),
        { } other => other.GetRawText(),
    };

    partial void OnSecondChanged(string value) => Changed();

    partial void OnTextChanged(string value) => Changed();

    private void Changed()
    {
        if (taking || Kind is FieldKind.Switch or FieldKind.Pick or FieldKind.Heading)
        {
            return;
        }
        if (IsOptional && string.IsNullOrWhiteSpace(Text))
        {
            // It is what it would be without.
            Error = null;
            Send(null, "");
            return;
        }
        switch (Kind)
        {
            case FieldKind.Loose when Loose(Text) is { } loose:
                Send(loose, Text);
                break;
            case FieldKind.Loose:
                Refuse(Words.Get(schema.Type == "sides" ? "Error.NotSides" : "Error.NotASize"));
                break;
            case FieldKind.Number or FieldKind.WholeNumber when Number(Text) is { } number:
                var size = double.Parse(number, CultureInfo.InvariantCulture);
                if (size < Min || size > Max)
                {
                    Refuse(Max is null ? Words.Get("Error.TooSmall", Min!) : Min is null ? Words.Get("Error.TooLarge", Max) : Words.Get("Error.NotBetween", Min, Max));
                    break;
                }
                Send(number, number);
                break;
            case FieldKind.Number:
                Refuse(Words.Get("Error.NotANumber"));
                break;
            case FieldKind.WholeNumber:
                Refuse(Words.Get("Error.NotAWholeNumber"));
                break;
            case FieldKind.Pair when Pair(Together()) is { } pair:
                Send($"[{pair.Replace(' ', ',')}]", pair);
                break;
            case FieldKind.Pair:
                Refuse(Words.Get("Error.NotANumber"));
                break;
            case FieldKind.Json when Json(Text) is { } json:
                Send(json, Text);
                break;
            case FieldKind.Json:
                Refuse(Words.Get("Error.NotAValue"));
                break;
            default:
                Send(Quoted(Text), Text);
                break;
        }
    }

    private void Refuse(string why)
    {
        waiting = null;
        wrong = true;
        Error = why;
    }

    partial void OnIsOnChanged(bool value)
    {
        if (!taking && Kind == FieldKind.Switch)
        {
            Send(value ? "true" : "false", value ? "true" : "false");
        }
    }

    private static string Quoted(string text) => JsonValue.Create(text).ToJsonString();

    private static string? Json(string text)
    {
        try
        {
            return JsonNode.Parse(text)?.ToJsonString() ?? "null";
        }
        catch (JsonException)
        {
            return null;
        }
    }

    /// <summary>What somebody wrote as JSON; null if it cannot stand here.</summary>
    private string? Loose(string text)
    {
        text = text.Trim();
        if (schema.Type == "loose")
        {
            return text is "true" or "false" ? text : Fraction(text) ?? Quoted(text);
        }
        var sizes = text.Split(' ', StringSplitOptions.RemoveEmptyEntries).Select(Size).ToList();
        return sizes.Contains(null) ? null
            : sizes.Count == 1 ? sizes[0]
            : schema.Type == "sides" && sizes.Count is 2 or 4 ? $"[{string.Join(',', sizes)}]" : null;
    }

    private static string? Size(string text) => text.EndsWith('%') ? Fraction(text[..^1]) is { } part ? Quoted($"{part}%") : null : Fraction(text);

    private static string? Pair(string text) =>
        text.Split(' ', StringSplitOptions.RemoveEmptyEntries) is [var one, var other] && Fraction(one) is { } x && Fraction(other) is { } y ? $"{x} {y}" : null;

    private static string? Fraction(string text)
    {
        const NumberStyles Style = NumberStyles.AllowLeadingSign
            | NumberStyles.AllowDecimalPoint | NumberStyles.AllowExponent;
        return double.TryParse(text.Trim().Replace(',', '.'), Style, CultureInfo.InvariantCulture, out var number) && double.IsFinite(number)
            ? number.ToString("R", CultureInfo.InvariantCulture).Replace("E+", "e", StringComparison.Ordinal) : null;
    }

    /// <summary>A number as JSON has it. Authors may write a comma, whatever language they use.</summary>
    private string? Number(string text) => Kind != FieldKind.WholeNumber ? Fraction(text)
        : long.TryParse(text.Trim(), NumberStyles.AllowLeadingSign, CultureInfo.InvariantCulture, out var whole)
            ? whole.ToString(CultureInfo.InvariantCulture) : null;

    private async void Send(string? json, string text)
    {
        wrong = false;
        waiting = (json, text);
        if (sending)
        {
            return;
        }
        sending = true;
        var unset = false;
        while (waiting is { } next)
        {
            waiting = null;
            try
            {
                unset = next.Json is null;
                var step = new SetFieldCommand(target, path, next.Json, joins && !unset);
                // Somebody may leave the field while this is on its way, and that counts.
                joins = Kind is not (FieldKind.Switch or FieldKind.Choice or FieldKind.Pick) && !unset;
                await host.Commands.DispatchAsync(step);
                taken = next.Text;
                Error = wrong ? Error : null;
            }
            catch (BridgeException error)
            {
                joins = false;
                Error = wrong ? Error : Mistakes.InWords(error);
            }
            catch (ObjectDisposedException)
            {
                waiting = null;
            }
        }
        sending = false;
        older = host.Reading;
        if ((unset || Kind == FieldKind.Pick) && Error is null)
        {
            // Only the project knows what it is now.
            host.Read();
        }
    }
}
