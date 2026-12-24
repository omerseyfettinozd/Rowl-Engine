// SPDX-License-Identifier: FSL-1.1-MIT
using System.Globalization;
using System.Text.Json;
using System.Text.Json.Nodes;
using System.Text.RegularExpressions;

namespace Rowl.Editor.Core.Services;

/// <summary>Why something is no plugin; <see cref="Exception.Message"/> is the last part of a key of <see cref="Words"/>.</summary>
public sealed class PluginException(string code, string detail = "") : Exception(code)
{
    public string Detail { get; } = detail;

    public string InWords => Words.Get($"Settings.Plugins.Error.{Message}", Detail);
}

/// <summary>What a plugin of the editor says about itself in <c>plugin.rowl.json</c>.</summary>
/// <param name="Id">Such as <c>ada.word-count</c>; stays the same for ever.</param>
/// <param name="File">The library with its code.</param>
/// <param name="Class">Which class begins, if there are several.</param>
/// <param name="Name">By language.</param>
/// <param name="About">By language.</param>
public sealed partial record PluginAbout(
    string Id, string Version, string File, string? Class, string Author,
    IReadOnlyDictionary<string, string> Name, IReadOnlyDictionary<string, string> About)
{
    public const string FileName = "plugin.rowl.json";

    /// <summary>
    /// The version of everything that plugins can rely on. The second number grows when there is more, the
    /// first when something is gone.
    /// </summary>
    public static Version Api { get; } = new(1, 0);

    public string Title => In(Name) is { Length: > 0 } name ? name : Id;

    public string Text => In(About);

    /// <exception cref="PluginException">It is none, or none for this editor.</exception>
    public static PluginAbout Read(string folder)
    {
        JsonObject? all;
        try
        {
            all = JsonNode.Parse(System.IO.File.ReadAllBytes(Path.Combine(folder, FileName))) as JsonObject;
        }
        catch (Exception error) when (error is FileNotFoundException or DirectoryNotFoundException)
        {
            throw new PluginException("none");
        }
        catch (Exception error) when (error is IOException or UnauthorizedAccessException)
        {
            throw new PluginException("read", error.Message);
        }
        catch (JsonException error)
        {
            throw new PluginException("manifest", error.Message);
        }
        if (all is null)
        {
            throw new PluginException("manifest", "{ }");
        }
        string Needed(string name, Func<string, bool> fits) =>
            ModFile.TextOf(all[name]) is { } text && fits(text) ? text : throw new PluginException("field", name);
        var made = new PluginAbout(
            Needed("id", ModFile.IsId), Needed("version", ModFile.IsVersion),
            // Never outside of its own folder.
            Needed("file", file => file.EndsWith(".dll", StringComparison.OrdinalIgnoreCase) && file == Path.GetFileName(file) && !file.Contains('\\', StringComparison.Ordinal)),
            ModFile.TextOf(all["class"]), ModFile.TextOf(all["author"]) ?? "", Texts(all["name"]), Texts(all["about"]));
        var wanted = ApiShape().Match(Needed("editor", ApiShape().IsMatch));
        int Number(int group) => wanted.Groups[group].Success ? int.Parse(wanted.Groups[group].ValueSpan, CultureInfo.InvariantCulture) : 0;
        return Number(1) == Api.Major && Number(2) <= Api.Minor ? made : throw new PluginException(Number(1) < Api.Major ? "old" : "new", made.Title);
    }

    /// <summary>One text for all languages, or one for each.</summary>
    private static Dictionary<string, string> Texts(JsonNode? value) => value is JsonObject all
        ? all.Where(one => ModFile.TextOf(one.Value) is not null).ToDictionary(one => one.Key, one => ModFile.TextOf(one.Value)!)
        : ModFile.TextOf(value) is { } text ? new() { ["en"] = text } : [];

    private static string In(IReadOnlyDictionary<string, string> all) =>
        all.GetValueOrDefault(Words.Language) ?? all.GetValueOrDefault("en") ?? all.Values.FirstOrDefault() ?? "";

    [GeneratedRegex(@"^\^(0|[1-9][0-9]{0,4})(?:\.(0|[1-9][0-9]{0,4}))?\z", RegexOptions.CultureInvariant)]
    private static partial Regex ApiShape();
}
