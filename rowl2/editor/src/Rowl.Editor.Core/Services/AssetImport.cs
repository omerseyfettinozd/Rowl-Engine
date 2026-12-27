// SPDX-License-Identifier: FSL-1.1-MIT
using System.Text.Json.Nodes;
using Rowl.Bridge;
using Rowl.Editor.Core.Commands;

namespace Rowl.Editor.Core.Services;

/// <param name="Assets">What they are called in the project.</param>
/// <param name="Refused">The names of files that nobody can use here.</param>
public sealed record ImportAnswer(IReadOnlyList<string> Assets, IReadOnlyList<string> Refused)
{
    /// <summary>What the file of each asset was called outside, where names may have any letter.</summary>
    public IReadOnlyDictionary<string, string> Names { get; init; } = new Dictionary<string, string>();

    /// <summary>Why videos were refused, in words; null when there is nothing to say about them.</summary>
    public string? Reason { get; init; }
}

/// <summary>Takes files from anywhere on the device into the project.</summary>
public static class AssetImport
{
    /// <summary>The project itself must not be put into the project.</summary>
    private static readonly HashSet<string> Never = new(StringComparer.OrdinalIgnoreCase) { "Thumbs.db", "desktop.ini" };

    /// <summary>All of them in one step that can be taken back; when some of them cannot be used, the others still come.</summary>
    /// <param name="paths">Files, and folders with all that is in them.</param>
    /// <param name="folder">Where they go, such as <c>images/town</c>; empty for the folder of their kind.</param>
    /// <param name="tell">Hears what is going on when it takes longer.</param>
    public static async Task<ImportAnswer> RunAsync(ICommandBus commands, IReadOnlyList<string> paths, string folder, Action<string>? tell = null)
    {
        var found = await Task.Run(() => paths.SelectMany(path => Find(path, folder)).ToList());
        using var films = new FilmMaker();
        var (files, refused) = (new List<(string Path, string Folder)>(), new List<string>());
        string? reason = null;
        foreach (var (path, into) in found)
        {
            var film = await films.ReadyAsync(path, tell);
            if (film.File is { } ready)
            {
                files.Add((ready, into));
                continue;
            }
            refused.Add(Path.GetFileName(path));
            reason ??= film.Reason;
        }
        var done = await SendAsync(commands, files);
        return done with { Refused = [.. refused, .. done.Refused], Reason = reason };
    }

    private static async Task<ImportAnswer> SendAsync(ICommandBus commands, List<(string Path, string Folder)> files)
    {
        var names = new Dictionary<string, string>();
        if (files.Count == 0)
        {
            return new([], []);
        }
        try
        {
            return new(await RunAsync(commands, files, names), []) { Names = names };
        }
        catch (BridgeException error) when (error.Code != BridgeError.Panic && files.Count > 1)
        {
            // Some of them cannot be used. Which ones, only the engine knows.
        }
        catch (BridgeException error) when (error.Code != BridgeError.Panic)
        {
            return new([], [Path.GetFileName(files[0].Path)]);
        }
        var (assets, refused) = (new List<string>(), new List<string>());
        // Halves are tried, so that one wrong file among a thousand does not make a thousand steps.
        async Task Try(int from, int count)
        {
            try
            {
                assets.AddRange(await RunAsync(commands, files.GetRange(from, count), names));
            }
            catch (BridgeException error) when (error.Code != BridgeError.Panic)
            {
                if (count == 1)
                {
                    refused.Add(Path.GetFileName(files[from].Path));
                    return;
                }
                await Try(from, count / 2);
                await Try(from + (count / 2), count - (count / 2));
            }
        }
        await Try(0, files.Count / 2);
        await Try(files.Count / 2, files.Count - (files.Count / 2));
        return new(assets, refused) { Names = names };
    }

    private static async Task<IReadOnlyList<string>> RunAsync(
        ICommandBus commands, IReadOnlyList<(string Path, string Folder)> files, Dictionary<string, string> names)
    {
        var all = files.Select(file => (JsonNode)new JsonObject
        {
            ["do"] = "import",
            ["from"] = file.Path,
            ["folder"] = file.Folder.Length > 0 ? file.Folder : null,
        });
        var command = new EngineCommand(new JsonObject { ["do"] = "many", ["label"] = "import", ["commands"] = new JsonArray([.. all]) });
        await commands.DispatchAsync(command);
        foreach (var (asset, file) in command.Assets.Zip(files))
        {
            names[asset] = Path.GetFileNameWithoutExtension(file.Path).Normalize();
        }
        return command.Assets;
    }

    /// <summary>A folder comes with its name, so that the images of an animation stay together.</summary>
    private static IEnumerable<(string Path, string Folder)> Find(string path, string folder)
    {
        if (!Directory.Exists(path))
        {
            return IsHidden(path) ? [] : [(path, folder)];
        }
        var inside = $"{folder}/{Path.GetFileName(Path.TrimEndingDirectorySeparator(path))}".TrimStart('/');
        try
        {
            var links = new EnumerationOptions { AttributesToSkip = FileAttributes.ReparsePoint | FileAttributes.Hidden | FileAttributes.System };
            return Directory.GetFileSystemEntries(path, "*", links).Order(StringComparer.Ordinal).SelectMany(one => Find(one, inside)).ToList();
        }
        catch (Exception error) when (error is IOException or UnauthorizedAccessException)
        {
            return [];
        }
    }

    private static bool IsHidden(string path) => Path.GetFileName(path) is var name && (name.StartsWith('.') || Never.Contains(name));
}
