// SPDX-License-Identifier: FSL-1.1-MIT
using System.Security.Cryptography;
using System.Text.Json;
using System.Text.Json.Nodes;
using System.Text.RegularExpressions;

namespace Rowl.Editor.Core.Services;

/// <summary>What a project says about itself when it is a mod or an additional package of a game.</summary>
public static partial class ModFile
{
    /// <summary>The file in the folder of the project.</summary>
    public const string Name = "mod.rowl.json";

    /// <summary>What the engine calls that file in commands.</summary>
    public const string Target = $"file:{Name}";

    public static bool IsMod(string folder) => File.Exists(Path.Combine(folder, Name));

    /// <summary>What the mod calls itself; null for a game, or when nobody can read it.</summary>
    public static string? NameOf(string folder) => Read(folder) is { } mod && LanguageOf(mod) is { } language ? TextOf(mod["name"]?[language]) : null;

    /// <summary>The language of <see cref="NameOf"/>.</summary>
    public static string? LanguageIn(string folder) => Read(folder) is { } mod ? LanguageOf(mod) : null;

    /// <summary>What is written in it; null for a game, or when nobody can read it.</summary>
    public static JsonObject? Read(string folder)
    {
        try
        {
            return IsMod(folder) ? JsonNode.Parse(File.ReadAllBytes(Path.Combine(folder, Name))) as JsonObject : null;
        }
        catch (Exception error) when (error is IOException or UnauthorizedAccessException or JsonException)
        {
            return null;
        }
    }

    /// <summary>That of the editor if the mod has a name in it, or else the first that has one.</summary>
    private static string? LanguageOf(JsonObject mod) => mod["name"] is not JsonObject names ? null
        : names.Where(one => !string.IsNullOrWhiteSpace(TextOf(one.Value))).OrderByDescending(one => one.Key == Words.Language).FirstOrDefault().Key;

    /// <summary>A text, whatever else somebody wrote there.</summary>
    public static string? TextOf(JsonNode? value) => value is JsonValue one && one.TryGetValue(out string? text) ? text : null;

    /// <summary>What the engine and other mods know it by, such as <c>ada.night-watch</c>.</summary>
    public static string IdOf(string author, string name)
    {
        ArgumentNullException.ThrowIfNull(author);
        ArgumentNullException.ThrowIfNull(name);
        var who = Part(author) ?? "author";
        // Those are for the engine and the game.
        return $"{(who is "rowl" or "game" ? who + "-mods" : who)}.{Part(name) ?? $"mod-{System.Convert.ToHexStringLower(RandomNumberGenerator.GetBytes(4))}"}";
    }

    public static bool IsId(string id) => id is { Length: <= 100 } && Id().IsMatch(id);

    public static bool IsVersion(string version) => Version().IsMatch(version);

    /// <summary>Letters that every id may have; null when there are none, as in many languages.</summary>
    private static string? Part(string text)
    {
        const int Longest = 40;
        var part = Other().Replace(Words.Fold(text), "-").Trim('-');
        part = part.Length > Longest ? part[..Longest].TrimEnd('-') : part;
        return part.Length == 0 ? null : char.IsAsciiDigit(part[0]) ? $"m{part}" : part;
    }

    [GeneratedRegex("[^a-z0-9]+", RegexOptions.CultureInvariant)]
    private static partial Regex Other();

    [GeneratedRegex(@"^(?!(rowl|game)\.)[a-z][a-z0-9_-]*(\.[a-z][a-z0-9_-]*){1,7}\z", RegexOptions.CultureInvariant)]
    private static partial Regex Id();

    [GeneratedRegex(@"^(0|[1-9][0-9]{0,8})(\.(0|[1-9][0-9]{0,8})){2}(-[0-9A-Za-z-]+(\.[0-9A-Za-z-]+)*)?\z", RegexOptions.CultureInvariant)]
    private static partial Regex Version();
}
