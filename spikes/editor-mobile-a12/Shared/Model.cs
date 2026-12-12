using System.Reflection;
using System.Text.Json;
using Avalonia.Media.Imaging;
using Avalonia.Threading;

namespace EditorMobile;

public sealed record ComponentInfo(string Type, string DataRaw);

public sealed class SceneObject
{
    public required string Name { get; set; }
    public bool Active { get; set; } = true;
    public List<ComponentInfo> Components { get; } = [];
}

public sealed class DialogueLine
{
    public required SceneData Scene { get; set; }
    public string Speaker { get; set; } = "";
    public string Text { get; set; } = "";
    public string ContentId { get; set; } = "";
}

public sealed class ChoiceOption
{
    public required SceneData Scene { get; set; }
    public string Label { get; set; } = "";
    public string Text { get; set; } = "";
    public string To { get; set; } = "";
    public string? When { get; set; }
    public string? LockedHint { get; set; }
}

public sealed class SceneData
{
    public string Id { get; set; } = "";
    public string Title { get; set; } = "";
    public string FileName { get; set; } = "";
    public List<SceneObject> Objects { get; } = [];
    public List<DialogueLine> Lines { get; } = [];
    public List<ChoiceOption> Choices { get; } = [];
    public string? BackgroundImage { get; set; }
}

public sealed class ProjectData
{
    public string Name { get; set; } = "";
    public List<SceneData> Scenes { get; } = [];
    public List<string> CharacterNames { get; } = [];
}

public enum SelectionKind { Dialogue, Choice, Object }

/// <summary>Current selection, shared by the phone and tablet shells.</summary>
public sealed record Selection(
    SelectionKind Kind,
    DialogueLine? Line = null,
    ChoiceOption? Choice = null,
    SceneObject? Object = null)
{
    public string Title => Kind switch
    {
        SelectionKind.Dialogue => $"Diyalog satırı — {Line!.Speaker}",
        SelectionKind.Choice => $"Seçim — {Choice!.Text}",
        _ => $"Nesne — {Object!.Name}",
    };
}

/// <summary>
/// In-memory-only editor state for the prototype. Nothing is written to disk:
/// edits live in the parsed sample data and disappear on exit.
/// </summary>
public sealed class EditorState
{
    private readonly Dictionary<string, Bitmap?> _bitmaps = new(StringComparer.OrdinalIgnoreCase);

    public required ProjectData Project { get; init; }
    public SceneData CurrentScene { get; private set; } = null!;
    public Selection? Selected { get; private set; }
    public List<string> LogLines { get; } = [];
    public List<string> History { get; } = [];
    public string ScriptText { get; init; } = "";
    public Player Player { get; } = new();

    public event Action? Changed;

    private EditorState() { }

    public void Notify() => Changed?.Invoke();

    public void AddLog(string line) => LogLines.Add(line);

    public void AddHistory(string line) => History.Add(line);

    public void Select(Selection selection, string logText)
    {
        Selected = selection;
        AddHistory(logText);
        AddLog(logText);
        Notify();
    }

    public void ClearSelection()
    {
        Selected = null;
        Notify();
    }

    public void SetScene(SceneData scene)
    {
        if (ReferenceEquals(CurrentScene, scene)) return;
        CurrentScene = scene;
        Selected = null;
        Player.Stop();
        AddLog($"Sahne açıldı: {scene.Title}");
        Notify();
    }

    public string SceneTitle(string sceneId) =>
        Project.Scenes.FirstOrDefault(s => s.Id == sceneId)?.Title ?? "?";

    /// <summary>Issues are derived, not invented: locked conditional choices.</summary>
    public IReadOnlyList<string> Issues()
    {
        var issues = new List<string>();
        foreach (var scene in Project.Scenes)
        foreach (var choice in scene.Choices)
            if (!string.IsNullOrWhiteSpace(choice.When))
                issues.Add($"{scene.Title}: koşullu seçenek \"{choice.Text}\" ({choice.When})"
                    + (string.IsNullOrWhiteSpace(choice.LockedHint) ? "" : $" — ipucu: {choice.LockedHint}"));
        return issues;
    }

    /// <summary>Distinct asset: references appearing in scene components.</summary>
    public IReadOnlyList<string> Assets()
    {
        var seen = new HashSet<string>(StringComparer.Ordinal);
        var result = new List<string>();
        foreach (var scene in Project.Scenes)
        foreach (var obj in scene.Objects)
        foreach (var component in obj.Components)
            CollectAssets(component.DataRaw, seen, result);
        return result;
    }

    private static void CollectAssets(string raw, HashSet<string> seen, List<string> result)
    {
        try
        {
            using var doc = JsonDocument.Parse(raw);
            Walk(doc.RootElement);

            void Walk(JsonElement el)
            {
                switch (el.ValueKind)
                {
                    case JsonValueKind.String:
                        var s = el.GetString();
                        if (s is not null && s.StartsWith("asset:", StringComparison.Ordinal) && seen.Add(s))
                            result.Add(s);
                        break;
                    case JsonValueKind.Object:
                        foreach (var prop in el.EnumerateObject()) Walk(prop.Value);
                        break;
                    case JsonValueKind.Array:
                        foreach (var item in el.EnumerateArray()) Walk(item);
                        break;
                }
            }
        }
        catch (JsonException) { /* component data is display-only here */ }
    }

    /// <summary>Decodes an embedded image asset once and caches the bitmap.</summary>
    public Bitmap? BitmapFor(string? assetPath)
    {
        if (string.IsNullOrWhiteSpace(assetPath)) return null;
        var key = Path.GetFileName(assetPath);
        if (_bitmaps.TryGetValue(key, out var cached)) return cached;
        Bitmap? bitmap = null;
        using (var stream = OpenEmbedded(key))
        {
            if (stream is not null)
            {
                try { bitmap = new Bitmap(stream); }
                catch (Exception) { bitmap = null; }
            }
        }
        _bitmaps[key] = bitmap;
        return bitmap;
    }

    public static EditorState LoadEmbedded()
    {
        var projectJson = ReadEmbeddedText("project.rowl.json");
        using var projectDoc = JsonDocument.Parse(projectJson!);
        var root = projectDoc.RootElement;

        var project = new ProjectData
        {
            Name = root.TryGetProperty("name", out var nameEl) ? nameEl.GetString() ?? "" : "",
        };

        var sceneEntries = new List<(string Id, string FileName)>();
        if (root.TryGetProperty("scenes", out var scenesEl))
            foreach (var s in scenesEl.EnumerateArray())
                sceneEntries.Add((
                    s.TryGetProperty("id", out var idEl) ? idEl.GetString() ?? "" : "",
                    Path.GetFileName(s.TryGetProperty("path", out var pEl) ? pEl.GetString() ?? "" : "")));

        if (root.TryGetProperty("characters", out var charsEl))
            foreach (var c in charsEl.EnumerateArray())
            {
                var file = Path.GetFileName(c.TryGetProperty("path", out var pEl) ? pEl.GetString() ?? "" : "");
                var text = ReadEmbeddedText(file);
                if (text is null) continue;
                using var doc = JsonDocument.Parse(text);
                if (doc.RootElement.TryGetProperty("name", out var nEl) && nEl.GetString() is { } charName)
                    project.CharacterNames.Add(charName);
            }

        foreach (var (id, fileName) in sceneEntries)
        {
            var text = ReadEmbeddedText(fileName);
            if (text is null) continue;
            project.Scenes.Add(ParseScene(id, fileName, text));
        }

        if (project.Scenes.Count == 0)
            throw new InvalidOperationException("Embedded sample scenes were not found.");

        var state = new EditorState
        {
            Project = project,
            CurrentScene = project.Scenes[0],
            ScriptText = ReadEmbeddedText("secim.luau") ?? "",
        };
        state.AddLog($"Örnek veri gömülü kaynaktan yüklendi (salt okunur): {project.Name}");
        var first = state.CurrentScene;
        state.AddLog($"Sahne yüklendi: {first.Title} — {first.Objects.Count} nesne, "
            + $"{first.Lines.Count} diyalog satırı, {first.Choices.Count} seçenek");
        state.AddHistory("Proje açıldı");
        state.Player.Changed += state.Notify;
        return state;
    }

    private static SceneData ParseScene(string id, string fileName, string text)
    {
        var scene = new SceneData { Id = id, FileName = fileName };
        using var doc = JsonDocument.Parse(text);
        var root = doc.RootElement;
        if (root.TryGetProperty("title", out var titleEl)) scene.Title = titleEl.GetString() ?? fileName;
        if (root.TryGetProperty("id", out var idEl2) && idEl2.GetString() is { } parsedId) scene.Id = parsedId;

        if (!root.TryGetProperty("objects", out var objectsEl)) return scene;
        foreach (var objEl in objectsEl.EnumerateArray())
        {
            var obj = new SceneObject
            {
                Name = objEl.TryGetProperty("name", out var nEl) ? nEl.GetString() ?? "" : "",
                Active = !objEl.TryGetProperty("active", out var aEl) || aEl.GetBoolean(),
            };
            if (objEl.TryGetProperty("components", out var compsEl))
                foreach (var compEl in compsEl.EnumerateArray())
                {
                    var type = compEl.TryGetProperty("type", out var tEl) ? tEl.GetString() ?? "" : "";
                    var dataRaw = compEl.TryGetProperty("data", out var dEl) ? dEl.GetRawText() : "{}";
                    obj.Components.Add(new ComponentInfo(type, dataRaw));

                    if (type == "rowl.sprite" && scene.BackgroundImage is null)
                    {
                        using var dataDoc = JsonDocument.Parse(dataRaw);
                        if (dataDoc.RootElement.TryGetProperty("image", out var imgEl))
                            scene.BackgroundImage = imgEl.GetString();
                    }
                    else if (type == "rowl.dialogue")
                    {
                        using var dataDoc = JsonDocument.Parse(dataRaw);
                        var speaker = dataDoc.RootElement.TryGetProperty("speaker", out var spEl)
                            ? spEl.GetString() ?? "" : "";
                        if (dataDoc.RootElement.TryGetProperty("lines", out var linesEl))
                            foreach (var lineEl in linesEl.EnumerateArray())
                                scene.Lines.Add(new DialogueLine
                                {
                                    Scene = scene,
                                    Speaker = speaker,
                                    Text = lineEl.TryGetProperty("text", out var txEl) ? txEl.GetString() ?? "" : "",
                                    ContentId = lineEl.TryGetProperty("content_id", out var cidEl) ? cidEl.GetString() ?? "" : "",
                                });
                    }
                    else if (type == "rowl.choice")
                    {
                        using var dataDoc = JsonDocument.Parse(dataRaw);
                        if (dataDoc.RootElement.TryGetProperty("options", out var optsEl))
                            foreach (var optEl in optsEl.EnumerateArray())
                                scene.Choices.Add(new ChoiceOption
                                {
                                    Scene = scene,
                                    Label = optEl.TryGetProperty("label", out var lEl) ? lEl.GetString() ?? "" : "",
                                    Text = optEl.TryGetProperty("text", out var txEl) ? txEl.GetString() ?? "" : "",
                                    To = optEl.TryGetProperty("to", out var toEl) ? toEl.GetString() ?? "" : "",
                                    When = optEl.TryGetProperty("when", out var wEl) && wEl.ValueKind == JsonValueKind.String
                                        ? wEl.GetString() : null,
                                    LockedHint = optEl.TryGetProperty("locked_hint", out var lhEl) && lhEl.ValueKind == JsonValueKind.String
                                        ? lhEl.GetString() : null,
                                });
                    }
                }
            scene.Objects.Add(obj);
        }
        return scene;
    }

    private static string? EmbeddedName(string fileName) =>
        typeof(EditorState).Assembly.GetManifestResourceNames()
            .FirstOrDefault(n => n.EndsWith(fileName, StringComparison.OrdinalIgnoreCase));

    public static Stream? OpenEmbedded(string fileName)
    {
        var name = EmbeddedName(fileName);
        return name is null ? null : typeof(EditorState).Assembly.GetManifestResourceStream(name);
    }

    private static string? ReadEmbeddedText(string fileName)
    {
        using var stream = OpenEmbedded(fileName);
        if (stream is null) return null;
        using var reader = new StreamReader(stream);
        return reader.ReadToEnd();
    }
}

/// <summary>
/// Scripted playback of a scene's dialogue lines (phone "Sına" tab and the
/// tablet scene pane). Read-only: it never edits the sample data.
/// </summary>
public sealed class Player
{
    private readonly DispatcherTimer _timer = new() { Interval = TimeSpan.FromMilliseconds(2600) };

    public Player() => _timer.Tick += (_, _) => Advance();

    public bool Playing { get; private set; }
    public int Index { get; private set; } = -1;
    public SceneData? Scene { get; private set; }
    public event Action? Changed;

    public int Total => Scene?.Lines.Count ?? 0;

    public DialogueLine? Current =>
        Scene is not null && Index >= 0 && Index < Scene.Lines.Count ? Scene.Lines[Index] : null;

    public string StatusText => Scene is null ? "Hazır"
        : Playing ? $"Sınanıyor: satır {Index + 1}/{Total}"
        : Index >= 0 ? $"Durdu: satır {Math.Min(Index + 1, Total)}/{Total}" : "Hazır";

    public void Toggle(SceneData scene, Action<string> log)
    {
        if (Playing && ReferenceEquals(Scene, scene))
        {
            Stop();
            Changed?.Invoke();
            return;
        }
        Scene = scene;
        Playing = true;
        Index = 0;
        _timer.Start();
        log($"Sınama başladı: {scene.Title}");
        Changed?.Invoke();
    }

    public void Replay(SceneData scene, Action<string> log)
    {
        Scene = scene;
        Playing = true;
        Index = 0;
        _timer.Start();
        log($"Sınama baştan başlatıldı: {scene.Title}");
        Changed?.Invoke();
    }

    public void Advance()
    {
        if (Scene is null) return;
        if (Index + 1 >= Scene.Lines.Count)
        {
            Playing = false;
            _timer.Stop();
            Index = Scene.Lines.Count - 1;
            Changed?.Invoke();
            return;
        }
        Index++;
        Changed?.Invoke();
    }

    public void Stop()
    {
        Playing = false;
        _timer.Stop();
    }
}
