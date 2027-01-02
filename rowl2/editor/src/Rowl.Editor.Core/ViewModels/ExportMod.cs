// SPDX-License-Identifier: FSL-1.1-MIT
using System.Text.Json;
using System.Text.Json.Nodes;
using System.Text.RegularExpressions;
using CommunityToolkit.Mvvm.ComponentModel;
using Rowl.Bridge;
using Rowl.Editor.Core.Models;
using Rowl.Editor.Core.Services;

namespace Rowl.Editor.Core.ViewModels;

/// <summary>What a mod or an additional package says about itself, and how it differs from its game.</summary>
public sealed partial class ExportViewModel
{
    /// <summary>The engine reads the whole project to compare it, so nobody asks while somebody writes.</summary>
    private static readonly TimeSpan Calm = TimeSpan.FromMilliseconds(600);

    private const string Persistent = "persistent_vars";
    private int comparing;

    /// <summary>Why the last comparison failed.</summary>
    private string? trouble;

    /// <summary>What is said about it; null in a game.</summary>
    [ObservableProperty]
    [NotifyPropertyChangedFor(nameof(IsMod))]
    public partial ModSheet? Mod { get; private set; }

    public bool IsMod => Mod is not null;

    /// <summary>What goes into the file; null while nobody knows yet.</summary>
    [ObservableProperty]
    public partial ModChanges? Changes { get; private set; }

    public Task SetModNameAsync(string language, string name) => string.IsNullOrWhiteSpace(name) && Mod?.Texts.Count(one => !string.IsNullOrWhiteSpace(one.Name)) < 2
        ? Again() : SetModAsync($"/name/{language}", name, Mod?.In(language)?.Name);

    public Task SetModAboutAsync(string language, string about) => SetModAsync($"/about/{language}", about, Mod?.In(language)?.About);

    public Task SetModAuthorAsync(string author) => SetModAsync("/author", author, Mod?.Author);

    public Task SetModVersionAsync(string version) => ModFile.IsVersion(version.Trim())
        ? SetModAsync("/version", version, Mod?.Version) : RefuseAsync("Export.Mod.BadVersion");

    /// <summary>Saves and other mods know it by this one.</summary>
    public Task SetModIdAsync(string id) => ModFile.IsId(id.Trim())
        ? SetModAsync("/id", id, Mod?.Id) : RefuseAsync("Export.Mod.BadId");

    /// <summary>Other mods that have to be there, or must not: <c>ada.lib ^1.0, ada.other</c>.</summary>
    public Task SetModOthersAsync(bool areNeeded, string others)
    {
        var field = areNeeded ? "depends" : "conflicts";
        if (ModOthers.Read(others) is not { } list)
        {
            return RefuseAsync("Export.Mod.BadOthers");
        }
        return ModOthers.Write(list) == (areNeeded ? Mod?.Depends : Mod?.Conflicts) ? Again()
            : WriteAsync(ModFile.Target, $"/{field}", list.Count == 0 ? null : list);
    }

    /// <summary>Whether it may change what stays from one new game to the next. Players are told.</summary>
    public Task SetModPersistentAsync(bool may)
    {
        if (Mod is null || Mod.IsPersistent == may)
        {
            return Task.CompletedTask;
        }
        var all = Mod.Permissions.Where(one => one != Persistent).Concat(may ? [Persistent] : []);
        var list = new JsonArray([.. all.Select(one => (JsonNode)one)]);
        return WriteAsync(ModFile.Target, "/permissions", list.Count == 0 ? null : list);
    }

    /// <summary>Lets the author choose the script that runs in every scene, or the plugin with its functions.</summary>
    public async void PickModCode(bool isPlugin)
    {
        IReadOnlyList<AssetEntry> all;
        try
        {
            all = await Services.Project.AssetsAsync();
        }
        catch (Exception error) when (error is BridgeException or ObjectDisposedException)
        {
            return;
        }
        if (IsClosed)
        {
            return;
        }
        var (field, before) = isPlugin ? ("/plugin", Mod?.Plugin) : ("/script", Mod?.Script);
        var files = all.Where(one => isPlugin ? one.Asset.EndsWith(".wasm", StringComparison.OrdinalIgnoreCase) : one.Kind == "script").ToList();
        var none = new PaletteItem("Close", Words.Get("Export.Mod.None"), "", "", () => _ = SetModAsync(field, "", before));
        Services.Events.Publish(new PickAsked(new ChoiceList(
            Words.Get(files.Count > 0 ? (isPlugin ? "Export.Mod.Plugin" : "Export.Mod.Script") : "Inspector.NothingToPick"),
            query => files.Where(one => one.Asset.Contains(query, StringComparison.CurrentCultureIgnoreCase))
                .Select(one => new PaletteItem(isPlugin ? "Puzzle" : "Code", one.Name, one.Folder, "", () => _ = SetModAsync(field, one.Asset["asset:".Length..], before)))
                .Concat(before is { Length: > 0 } && query.Length == 0 ? [none] : []),
            () => { })));
    }

    private Task RefuseAsync(string key)
    {
        Refusal = Words.Get(key);
        return Again();
    }

    private Task SetModAsync(string path, string value, string? before)
    {
        value = value.Trim();
        return value == (before ?? "") ? Again() : WriteAsync(ModFile.Target, path, value.Length > 0 ? value : null);
    }

    private async Task ReadModAsync(int own)
    {
        if (!ModFile.IsMod(Services.Project.Folder))
        {
            (Mod, Changes) = (null, null);
            return;
        }
        JsonObject? written;
        try
        {
            written = await Services.Project.WrittenAsync(ModFile.Target) as JsonObject;
        }
        catch (BridgeException)
        {
            // Somebody wrote something into it that is no JSON; the list of mistakes tells it.
            written = null;
        }
        var languages = (await Services.Project.LanguagesAsync()).Languages;
        if (IsClosed || own != turn)
        {
            return;
        }
        Mod = ModSheet.Of(written ?? [], languages);
        Compare();
    }

    private async void Compare()
    {
        var own = ++comparing;
        try
        {
            await Task.Delay(Changes is null ? TimeSpan.Zero : Calm);
            if (own != comparing)
            {
                return;
            }
            var answer = await Services.Project.ExportAsync(new JsonObject { ["export"] = "changes" });
            var scenes = (await Services.Project.OutlineAsync()).Scenes;
            if (own == comparing && !IsClosed)
            {
                Changes = answer is null ? null : ModChanges.Of(answer, scenes);
                Refusal = Refusal == trouble ? null : Refusal;
            }
        }
        catch (ObjectDisposedException)
        {
        }
        catch (BridgeException error)
        {
            if (own == comparing && !IsClosed)
            {
                Refusal = trouble = ViewModels.Mistakes.InWords(error);
            }
        }
    }
}

/// <summary>What players read about a mod in one language.</summary>
/// <param name="Label">What the language calls itself.</param>
public sealed record ModText(string Language, string Label, string Name, string About);

/// <summary>What a mod says about itself.</summary>
/// <param name="Script">A file below <c>assets</c> that runs in every scene.</param>
/// <param name="Plugin">A file below <c>assets</c> with functions for its scripts.</param>
/// <param name="Depends">As <see cref="ModOthers"/> writes them.</param>
public sealed record ModSheet(string Id, string Version, string Author, IReadOnlyList<ModText> Texts, IReadOnlyList<string> Permissions, string Script, string Plugin, string Depends, string Conflicts)
{
    public bool IsPersistent => Permissions.Contains("persistent_vars");

    public ModText? In(string language) => Texts.FirstOrDefault(one => one.Language == language);

    internal static ModSheet Of(JsonObject written, IReadOnlyList<GameLanguage> languages)
    {
        string Text(string field) => ModFile.TextOf(written[field]) ?? "";
        var (names, abouts) = (written["name"] as JsonObject ?? [], written["about"] as JsonObject ?? []);
        var all = names.Concat(abouts).Select(one => one.Key).Concat(languages.Where(one => one.IsFirst || one.IsShown).Select(one => one.Language)).Distinct();
        return new ModSheet(
            Text("id"), Text("version"), Text("author"),
            [.. all.Select(one => new ModText(one, languages.FirstOrDefault(own => own.Language == one)?.Name ?? one, ModFile.TextOf(names[one]) ?? "", ModFile.TextOf(abouts[one]) ?? ""))],
            [.. (written["permissions"] as JsonArray ?? []).Select(ModFile.TextOf).OfType<string>()],
            Text("script"), Text("plugin"), ModOthers.Write(written["depends"] as JsonArray), ModOthers.Write(written["conflicts"] as JsonArray));
    }
}

/// <summary>How a mod differs from its game.</summary>
/// <param name="Game">The game and its version.</param>
/// <param name="Files">What goes into the mod.</param>
/// <param name="Gone">What was deleted here; the game still has it.</param>
/// <param name="HasSettings">Whether the settings of the game were changed. A mod cannot do that.</param>
public sealed record ModChanges(string Game, IReadOnlyList<string> Files, IReadOnlyList<string> Gone, bool HasSettings)
{
    /// <summary>The same as their authors know them: scenes by their titles.</summary>
    public IReadOnlyList<string> Names { get; private init; } = Files;

    internal static ModChanges Of(JsonNode answer, IReadOnlyList<SceneEntry> scenes)
    {
        IReadOnlyList<string> List(string name) => [.. (answer[name] as JsonArray ?? []).Select(ModFile.TextOf).OfType<string>()];
        var files = List("changed");
        return new ModChanges($"{ModFile.TextOf(answer["game"]?["name"])} {ModFile.TextOf(answer["game"]?["version"])}", files, List("gone"), (bool?)answer["settings"] == true)
        {
            Names = [.. files.Select(file => scenes.FirstOrDefault(one => one.Path == file) is { Title.Length: > 0 } scene ? scene.Title : file)],
        };
    }
}

/// <summary>Other mods as an author writes them: <c>ada.lib ^1.0, ada.other? *</c>. With a question mark only the version matters.</summary>
internal static partial class ModOthers
{
    /// <returns>Null when somebody wrote something else.</returns>
    public static JsonArray? Read(string text)
    {
        var list = new JsonArray();
        // A version may have commas too.
        foreach (var one in Between().Split(text.Trim().TrimEnd(',')).Where(one => one.Length > 0))
        {
            if (One().Match(one) is not { Success: true } parts || !ModFile.IsId(parts.Groups["id"].Value))
            {
                return null;
            }
            var other = new JsonObject { ["id"] = parts.Groups["id"].Value, ["version"] = parts.Groups["version"].Value is { Length: > 0 } version ? version.Trim() : "*" };
            if (parts.Groups["optional"].Success)
            {
                other["optional"] = true;
            }
            list.Add((JsonNode)other);
        }
        return list;
    }

    public static string Write(JsonArray? list) => string.Join(", ", (list ?? []).OfType<JsonObject>().Select(one =>
        $"{ModFile.TextOf(one["id"])}{(one["optional"]?.GetValueKind() == JsonValueKind.True ? "?" : "")}{(ModFile.TextOf(one["version"]) is { } version and not "*" ? " " + version : "")}"));

    [GeneratedRegex(@",\s*(?=[a-z])", RegexOptions.CultureInvariant)]
    private static partial Regex Between();

    [GeneratedRegex(@"^(?<id>[a-z0-9._-]+)(?<optional>\?)?(\s+(?<version>(>=|<=|[<>=^~])?\s*[0-9*][0-9A-Za-z.*+-]*(\s*,\s*(>=|<=|[<>=^~])?\s*[0-9*][0-9A-Za-z.*+-]*)*))?\s*\z", RegexOptions.CultureInvariant | RegexOptions.ExplicitCapture)]
    private static partial Regex One();
}
