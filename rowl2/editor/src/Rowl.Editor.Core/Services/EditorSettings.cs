// SPDX-License-Identifier: FSL-1.1-MIT
using System.Text.Json;
using System.Text.Json.Serialization;
using Rowl.Editor.Core.Theme;

namespace Rowl.Editor.Core.Services;

[JsonConverter(typeof(ThemeChoiceConverter))]
public enum ThemeChoice
{
    Dark,
    Light,

    /// <summary>As the rest of the device.</summary>
    System,
}

/// <summary>A theme of a newer editor is as good as none; everything else that was chosen stays.</summary>
internal sealed class ThemeChoiceConverter : JsonConverter<ThemeChoice>
{
    public override ThemeChoice Read(ref Utf8JsonReader reader, Type typeToConvert, JsonSerializerOptions options)
    {
        if (reader.TokenType == JsonTokenType.String && Enum.TryParse<ThemeChoice>(reader.GetString(), out var known) && Enum.IsDefined(known))
        {
            return known;
        }
        reader.Skip();
        return default;
    }

    public override void Write(Utf8JsonWriter writer, ThemeChoice value, JsonSerializerOptions options) => writer.WriteStringValue(value.ToString());
}

/// <summary>
/// What somebody chose for their editor. It belongs to the person and not to a project. A value that
/// is not there has never been chosen.
/// </summary>
public sealed record EditorSettings
{
    public const double SmallestScale = 0.8;
    public const double LargestScale = 2;

    // These can be set because what is not in the file would otherwise not be what is written here.
    public ThemeChoice Theme { get; set; }

    /// <summary>Follows the device until somebody chooses.</summary>
    public bool? HighContrast { get; set; }

    public bool LessMotion { get; set; }

    public double Scale { get; set; } = 1;

    /// <summary>Whether what the editor does is kept in files on this device.</summary>
    public bool KeepsActivity { get; set; } = true;

    public IReadOnlyDictionary<string, string> DarkColors { get; set; } = new Dictionary<string, string>();

    public IReadOnlyDictionary<string, string> LightColors { get; set; } = new Dictionary<string, string>();

    /// <summary>The language of the editor; that of the device until somebody chooses.</summary>
    public string? Language { get; set; }

    /// <summary>The keys that somebody chose, by the ids of actions; nothing for no key at all.</summary>
    public IReadOnlyDictionary<string, string> Keys { get; set; } = new Dictionary<string, string>();

    /// <summary>The folder for finished games that somebody chose.</summary>
    public string? Games { get; set; }

    /// <summary>How far somebody came in every lesson: the step, or their number if it is done.</summary>
    public IReadOnlyDictionary<string, int> Lessons { get; set; } = new Dictionary<string, int>();

    /// <summary>The folders of the projects that the lessons are about.</summary>
    public IReadOnlyList<string> LessonStories { get; set; } = [];

    /// <summary>The project of each lesson that has one of its own.</summary>
    public IReadOnlyDictionary<string, string> LessonProjects { get; set; } = new Dictionary<string, string>();

    /// <summary>What of the missions was done once, such as <c>third.played</c>.</summary>
    public IReadOnlyList<string> LessonGoals { get; set; } = [];

    /// <summary>The list of projects does not tell of the lessons.</summary>
    public bool HidesLessons { get; set; }

    /// <summary>Panels do not tell what they are for.</summary>
    public bool HidesHints { get; set; }

    /// <summary>The panels that have told it.</summary>
    public IReadOnlyList<string> SeenHints { get; set; } = [];

    /// <summary>Scripts and conditions are seen as text and not as blocks.</summary>
    public bool WritesCode { get; set; }

    /// <summary>The plugins that somebody trusts and wants.</summary>
    public IReadOnlyList<string> Plugins { get; set; } = [];

    /// <summary>What a newer editor wrote stays for it.</summary>
    [JsonExtensionData]
    public Dictionary<string, JsonElement>? Others { get; set; }

    public IReadOnlyDictionary<string, string> Colors(bool light) => light ? LightColors : DarkColors;

    public bool IsLight(bool device) => Theme == ThemeChoice.Light || (Theme == ThemeChoice.System && device);

    /// <summary>Chooses a color, or goes back to the one that the theme has.</summary>
    public EditorSettings WithColor(bool light, string name, Rgba? color)
    {
        var colors = new Dictionary<string, string>(Colors(light));
        colors.Remove(name);
        if (color is { } chosen)
        {
            colors[name] = chosen.ToString();
        }
        return WithColors(light, colors);
    }

    public EditorSettings WithColors(bool light, IReadOnlyDictionary<string, string> colors) =>
        light ? this with { LightColors = colors } : this with { DarkColors = colors };

    /// <summary>Settings that nobody can read are as good as none.</summary>
    public static EditorSettings Load(string? text)
    {
        try
        {
            var read = JsonSerializer.Deserialize(text ?? "{}", SettingsJson.Default.EditorSettings) ?? new();
            return read with
            {
                Scale = double.IsFinite(read.Scale) ? Math.Clamp(read.Scale, SmallestScale, LargestScale) : 1,
                DarkColors = read.DarkColors ?? new Dictionary<string, string>(),
                LightColors = read.LightColors ?? new Dictionary<string, string>(),
                Keys = read.Keys ?? new Dictionary<string, string>(),
                Lessons = read.Lessons ?? new Dictionary<string, int>(),
                LessonStories = read.LessonStories ?? [],
                LessonProjects = read.LessonProjects ?? new Dictionary<string, string>(),
                LessonGoals = read.LessonGoals ?? [],
                SeenHints = read.SeenHints ?? [],
                Plugins = read.Plugins ?? [],
            };
        }
        catch (JsonException)
        {
            return new();
        }
    }

    public string Save() => JsonSerializer.Serialize(this, SettingsJson.Default.EditorSettings);
}

/// <summary>The settings as they are now, for everybody who wants to know when they change.</summary>
public sealed class SettingsService
{
    private readonly ITextStore store;

    public SettingsService(ITextStore store)
    {
        this.store = store;
        Now = EditorSettings.Load(store.Read());
    }

    public EditorSettings Now { get; private set; }

    public event Action? Changed;

    public void Change(Func<EditorSettings, EditorSettings> change)
    {
        Now = change(Now);
        Changed?.Invoke();
    }

    /// <summary>Not with every change: a color changes a hundred times while somebody looks for it.</summary>
    public void Save() => store.Write(Now.Save());
}

[JsonSourceGenerationOptions(WriteIndented = true, PropertyNamingPolicy = JsonKnownNamingPolicy.CamelCase,
    DefaultIgnoreCondition = JsonIgnoreCondition.WhenWritingNull)]
[JsonSerializable(typeof(EditorSettings))]
internal sealed partial class SettingsJson : JsonSerializerContext;
