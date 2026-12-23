// SPDX-License-Identifier: FSL-1.1-MIT
using System.Globalization;
using System.Text.Json;

namespace Rowl.Editor.Core;

/// <summary>The words of the interface. Nothing an author reads is written in the code.</summary>
public static class Words
{
    private static readonly Dictionary<string, Dictionary<string, string>> Catalogs = new()
    {
        ["tr"] = Load("tr"),
        ["en"] = Load("en"),
    };

    /// <summary>The languages there are.</summary>
    public static IReadOnlyCollection<string> Languages => Catalogs.Keys;

    public static string Language { get; set; } =
        CultureInfo.CurrentUICulture.TwoLetterISOLanguageName == "tr" ? "tr" : "en";

    /// <summary>English, then the last part of the key, stand in for words that are missing.</summary>
    public static string Get(string key) =>
        Catalogs.GetValueOrDefault(Language)?.GetValueOrDefault(key)
        ?? Catalogs["en"].GetValueOrDefault(key)
        ?? key[(key.LastIndexOf('.') + 1)..];

    public static string Get(string key, params object[] parts) =>
        string.Format(CultureInfo.CurrentCulture, Get(key), parts);

    internal static IReadOnlyCollection<string> Keys(string language) => Catalogs[language].Keys;

    private static Dictionary<string, string> Load(string language)
    {
        using var stream = typeof(Words).Assembly.GetManifestResourceStream($"{language}.json")!;
        return JsonSerializer.Deserialize(stream, WordsJson.Default.DictionaryStringString)!;
    }
}

[System.Text.Json.Serialization.JsonSerializable(typeof(Dictionary<string, string>))]
internal sealed partial class WordsJson : System.Text.Json.Serialization.JsonSerializerContext;
