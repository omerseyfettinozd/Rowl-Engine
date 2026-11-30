using System.Text.Json;
using System.Text.Json.Nodes;

namespace K41;

/// Arayüzden bağımsız model: egui tarafındaki model.rs'in birebir karşılığı.
public sealed record Field(string Key, string Label, string Type, double Min, double Max, string[] Options, JsonNode Default);
public sealed record Group(string Title, List<Field> Fields);

public sealed class SceneObject(string name, JsonObject values)
{
    public string Name { get; } = name;
    public JsonObject Values { get; } = values;
}

public static class Log
{
    static readonly bool On = Config.Get("trace") == "1";

    /// Yapılandırılmış günlük (K11 olay adları egui tarafıyla aynı).
    public static void Event(string target, string name, params (string Key, object? Value)[] fields)
    {
        if (!On) return;
        var o = new JsonObject { ["target"] = target, ["message"] = name };
        foreach (var (k, v) in fields) o[k] = v?.ToString();
        Console.Error.WriteLine(o.ToJsonString());
    }
}

public static class Config
{
    /// Ortam değişkeni; Android'de `setprop debug.k41.<ad>`.
    public static Func<string, string?> Provider = name => Environment.GetEnvironmentVariable("K41_" + name.ToUpperInvariant());
    public static Action<string>? Report;
    public static string? Get(string name) => Provider(name) is { Length: > 0 } v ? v : null;
}

public sealed class Doc
{
    public const int Scenes = 20;
    public const int PerScene = 50;

    public List<Group> Groups { get; } = [];
    public List<SceneObject> Objects { get; } = [];
    public int Selected { get; private set; }

    public event Action? SelectionChanged;
    /// key, kaynak (değişikliği yapan denetim kendini yenilemesin diye)
    public event Action<string, object?>? FieldChanged;

    private sealed record Edit(int Object, string Key, JsonNode? Old, JsonNode? New);
    private readonly List<Edit> _undo = [];
    private readonly List<Edit> _redo = [];

    static string Resource(string name)
    {
        using var s = typeof(Doc).Assembly.GetManifestResourceStream(name)!;
        using var r = new StreamReader(s);
        return r.ReadToEnd();
    }

    public Doc()
    {
        using var schema = JsonDocument.Parse(Resource("schema.json"));
        foreach (var g in schema.RootElement.GetProperty("groups").EnumerateArray())
        {
            var fields = new List<Field>();
            foreach (var f in g.GetProperty("fields").EnumerateArray())
            {
                fields.Add(new Field(
                    f.GetProperty("key").GetString()!,
                    f.GetProperty("label").GetString()!,
                    f.GetProperty("type").GetString()!,
                    f.TryGetProperty("min", out var min) ? min.GetDouble() : 0,
                    f.TryGetProperty("max", out var max) ? max.GetDouble() : 0,
                    f.TryGetProperty("options", out var opts) ? opts.EnumerateArray().Select(o => o.GetString()!).ToArray() : [],
                    JsonNode.Parse(f.GetProperty("default").GetRawText())!));
            }
            Groups.Add(new Group(g.GetProperty("title").GetString()!, fields));
        }
        var dialog = Resource("dialog.txt");
        // Tanı: metin uzunluğunun etkisi (setprop debug.k41.chars / K41_CHARS).
        if (int.TryParse(Config.Get("chars"), out var chars) && chars < dialog.Length) dialog = dialog[..chars];
        string[] names = ["Karakter", "Işık", "Kapı", "Ağaç", "Müzik", "Seçim", "Metin"];
        for (var i = 0; i < Scenes * PerScene; i++)
        {
            var values = new JsonObject();
            foreach (var f in Groups.SelectMany(g => g.Fields)) values[f.Key] = f.Default.DeepClone();
            values["dialog"] = $"Nesne {i}\n{dialog}";
            values["char_x"] = i * 137 % 1500;
            Objects.Add(new SceneObject($"{names[i % names.Length]} {i + 1}", values));
        }
    }

    public SceneObject Current => Objects[Selected];

    public void Select(int i)
    {
        if (i == Selected) return;
        Selected = i;
        Log.Event("rowl.editor", "selection.changed", ("object", i));
        SelectionChanged?.Invoke();
    }

    public void Set(string key, JsonNode? value, object? source = null)
    {
        var old = Current.Values[key];
        if (JsonNode.DeepEquals(old, value)) return;
        var edit = new Edit(Selected, key, old?.DeepClone(), value?.DeepClone());
        Current.Values[key] = value;
        // Aynı alana art arda yazma tek geri alma adımıdır.
        if (_undo.Count > 0 && _undo[^1].Object == Selected && _undo[^1].Key == key)
            _undo[^1] = _undo[^1] with { New = edit.New };
        else
            _undo.Add(edit);
        _redo.Clear();
        FieldChanged?.Invoke(key, source);
    }

    public void Undo() => Apply(_undo, _redo, e => e.Old);
    public void Redo() => Apply(_redo, _undo, e => e.New);

    private void Apply(List<Edit> from, List<Edit> to, Func<Edit, JsonNode?> value)
    {
        if (from.Count == 0) return;
        var e = from[^1];
        from.RemoveAt(from.Count - 1);
        Objects[e.Object].Values[e.Key] = value(e)?.DeepClone();
        to.Add(e);
        if (e.Object != Selected)
        {
            Selected = e.Object;
            SelectionChanged?.Invoke();
        }
        else FieldChanged?.Invoke(e.Key, null);
    }
}
