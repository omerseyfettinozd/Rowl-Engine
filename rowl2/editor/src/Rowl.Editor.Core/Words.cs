// SPDX-License-Identifier: FSL-1.1-MIT
using System.Globalization;
using System.Text;
using System.Text.Encodings.Web;
using System.Text.Json;
using System.Text.Json.Serialization;
using System.Text.RegularExpressions;

namespace Rowl.Editor.Core;

/// <summary>A language of the interface.</summary>
/// <param name="Code">Such as <c>tr</c> or <c>pt-BR</c>.</param>
/// <param name="Name">What the people who speak it call it.</param>
/// <param name="Done">How much of it is translated, from 0 to 1.</param>
/// <param name="IsOwn">Somebody added it, or changed one that the editor comes with.</param>
public sealed record EditorLanguage(string Code, string Name, bool IsRightToLeft, double Done, bool IsOwn)
{
    internal IReadOnlyDictionary<string, string> All { get; init; } = new Dictionary<string, string>();
}

/// <summary>
/// The words of the interface. Nothing an author reads is written in the code. Every language is one
/// file, and anybody can add one: what is missing in it stays English.
/// </summary>
public static partial class Words
{
    private const string Fallback = "en";
    private const string About = "Language.";
    private static readonly Dictionary<string, EditorLanguage> Own = [];
    private static readonly Dictionary<string, EditorLanguage> Built = [];
    private static EditorLanguage now;

    static Words()
    {
        var assembly = typeof(Words).Assembly;
        using (var english = assembly.GetManifestResourceStream($"{Fallback}.json")!)
        {
            Built[Fallback] = Made(Fallback, JsonSerializer.Deserialize(english, WordsJson.Default.DictionaryStringString)!, false);
        }
        foreach (var file in assembly.GetManifestResourceNames().Where(name => name.EndsWith(".json", StringComparison.Ordinal) && !name.Contains('/')))
        {
            using var stream = assembly.GetManifestResourceStream(file)!;
            var code = Path.GetFileNameWithoutExtension(file);
            Built[code] = Made(code, JsonSerializer.Deserialize(stream, WordsJson.Default.DictionaryStringString)!, false);
        }
        now = Find(CultureInfo.CurrentUICulture.Name);
    }

    /// <summary>The languages there are, by their names.</summary>
    public static IReadOnlyList<EditorLanguage> Languages =>
        [.. Built.Where(one => !Own.ContainsKey(one.Key)).Concat(Own).Select(one => one.Value).OrderBy(one => one.Name, StringComparer.CurrentCultureIgnoreCase)];

    /// <summary>The language that is used. Another one is only seen in what is made afterwards.</summary>
    public static string Language
    {
        get => now.Code;
        set => now = Find(value);
    }

    public static bool IsRightToLeft => now.IsRightToLeft;

    /// <summary>English, then the last part of the key, stand in for words that are missing.</summary>
    public static string Get(string key) =>
        now.All.GetValueOrDefault(key)
        ?? Built[Fallback].All.GetValueOrDefault(key)
        ?? key[(key.LastIndexOf('.') + 1)..];

    /// <summary>Whether there are words for it at all.</summary>
    public static bool Has(string key) => now.All.ContainsKey(key) || Built[Fallback].All.ContainsKey(key);

    /// <summary>The keys that begin like this, such as <c>State.</c>, in the order of the file.</summary>
    internal static IEnumerable<string> Under(string start) => Built[Fallback].All.Keys.Where(key => key.StartsWith(start, StringComparison.Ordinal));

    public static string Get(string key, params object[] parts) =>
        string.Format(CultureInfo.CurrentCulture, Get(key), parts);

    /// <summary>The language for a code: the same one, else the same without its country, else English.</summary>
    public static EditorLanguage Find(string? code)
    {
        for (var wanted = code ?? CultureInfo.CurrentUICulture.Name; wanted.Length > 0; wanted = wanted[..Math.Max(wanted.LastIndexOf('-'), 0)])
        {
            if ((Own.GetValueOrDefault(wanted) ?? Built.GetValueOrDefault(wanted)) is { } found)
            {
                return found;
            }
        }
        return Built[Fallback];
    }

    /// <summary>Adds a language that somebody translated; one with the same code is replaced.</summary>
    /// <exception cref="FormatException">It is no such file.</exception>
    public static EditorLanguage Add(string text)
    {
        Dictionary<string, string>? words;
        try
        {
            words = JsonSerializer.Deserialize(text, WordsJson.Default.DictionaryStringString);
        }
        catch (JsonException error)
        {
            throw new FormatException(error.Message, error);
        }
        var code = words?.GetValueOrDefault(About + "Code")?.Trim() ?? "";
        if (!CodeShape().IsMatch(code))
        {
            throw new FormatException(About + "Code");
        }
        var made = Made(code, words!, true);
        if (Built.TryGetValue(code, out var built))
        {
            // Whoever changes a few words of a language does not want to lose the others.
            var both = built.All.ToDictionary();
            foreach (var (key, word) in made.All)
            {
                both[key] = word;
            }
            made = made with { All = both, Done = Share(both) };
        }
        Own[code] = made;
        now = now.Code == code ? made : now;
        return made;
    }

    /// <summary>The language that a file is for; null if it is no such file.</summary>
    internal static string? CodeOf(string text)
    {
        try
        {
            return JsonSerializer.Deserialize(text, WordsJson.Default.DictionaryStringString)?.GetValueOrDefault(About + "Code")?.Trim();
        }
        catch (JsonException)
        {
            return null;
        }
    }

    /// <summary>Takes away what somebody added.</summary>
    public static void Remove(string code)
    {
        if (Own.Remove(code) && now.Code == code)
        {
            now = Find(code);
        }
    }

    /// <summary>A file with all words of a language, and English ones where it has none, for people to translate.</summary>
    public static string Write(string code)
    {
        var language = Find(code);
        var words = new Dictionary<string, string>
        {
            [About + "Code"] = language.Code,
            [About + "Name"] = language.Name,
            [About + "Direction"] = language.IsRightToLeft ? "rtl" : "ltr",
        };
        foreach (var (key, word) in Built[Fallback].All)
        {
            words[key] = language.All.GetValueOrDefault(key) ?? word;
        }
        return JsonSerializer.Serialize(words, WordsJson.Readable.DictionaryStringString);
    }

    /// <summary>For looking something up: without case, and without signs above and below letters.</summary>
    public static string Fold(string text)
    {
        var folded = new StringBuilder(text.Length);
        foreach (var letter in text.Normalize(NormalizationForm.FormD))
        {
            if (CharUnicodeInfo.GetUnicodeCategory(letter) != UnicodeCategory.NonSpacingMark)
            {
                folded.Append(letter == 'ı' ? 'i' : char.ToLowerInvariant(letter));
            }
        }
        return folded.ToString();
    }

    internal static IReadOnlyCollection<string> Keys(string language) => [.. Built[language].All.Keys];

    private static EditorLanguage Made(string code, Dictionary<string, string> words, bool own)
    {
        // A word that has not the same gaps would lack something, or could not be written at all.
        var english = Built.GetValueOrDefault(Fallback)?.All ?? words;
        var good = words
            .Where(word => !string.IsNullOrWhiteSpace(word.Value) && english.TryGetValue(word.Key, out var other) && Gaps(word.Value).SetEquals(Gaps(other)))
            .Where(word => !word.Key.StartsWith(About, StringComparison.Ordinal) || !IsAbout(word.Key))
            .ToDictionary();
        CultureInfo? culture = null;
        try
        {
            culture = CultureInfo.GetCultureInfo(code);
        }
        catch (CultureNotFoundException)
        {
            // People also invent languages.
        }
        var name = words.GetValueOrDefault(About + "Name");
        return new EditorLanguage(
            code,
            string.IsNullOrWhiteSpace(name) ? culture?.NativeName ?? code : name.Trim(),
            words.GetValueOrDefault(About + "Direction") is { Length: > 0 } direction
                ? direction.Trim().Equals("rtl", StringComparison.OrdinalIgnoreCase)
                : culture?.TextInfo.IsRightToLeft == true,
            Share(good),
            own)
        { All = good };
    }

    private static bool IsAbout(string key) => key[About.Length..] is "Code" or "Name" or "Direction";

    private static double Share(Dictionary<string, string> words) =>
        Built.TryGetValue(Fallback, out var english) ? (double)words.Count / english.All.Count : 1;

    private static HashSet<string> Gaps(string word) => [.. GapShape().Matches(word).Select(gap => gap.Value)];

    [GeneratedRegex(@"\{\d*\}?|\}")]
    private static partial Regex GapShape();

    [GeneratedRegex("^[A-Za-z]{2,8}(-[A-Za-z0-9]{1,8})*$")]
    private static partial Regex CodeShape();
}

[JsonSerializable(typeof(Dictionary<string, string>))]
internal sealed partial class WordsJson : JsonSerializerContext
{
    /// <summary>For people to read: one line for each word, and letters as they are.</summary>
    public static WordsJson Readable { get; } = new(new JsonSerializerOptions
    {
        WriteIndented = true,
        Encoder = JavaScriptEncoder.UnsafeRelaxedJsonEscaping,
    });
}
