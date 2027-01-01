// SPDX-License-Identifier: FSL-1.1-MIT
using System.Security.Cryptography;
using System.Text;
using System.Text.Json;
using System.Text.Json.Nodes;
using System.Text.Json.Serialization;
using Rowl.Bridge;

namespace Rowl.Editor.Core.Services;

/// <summary>A project that this editor knows.</summary>
/// <param name="Opened">When it was open last; null if it never was here.</param>
/// <param name="IsThere">Whether its folder is still where it was.</param>
/// <param name="IsOwn">Whether it lies where the editor puts projects.</param>
/// <param name="Cover">A picture of its first scene, if there is one.</param>
public sealed record ShelfEntry(string Folder, string Name, DateTimeOffset? Opened, bool IsThere, bool IsOwn, string? Cover)
{
    /// <summary>Whether it is a mod or an additional package of a game.</summary>
    public bool IsMod { get; init; }

    /// <summary>How many scenes it has.</summary>
    public int Scenes { get; init; }
}

/// <summary>What was put away and can still be brought back.</summary>
public sealed record PutAway(string Name, string From, string To);

/// <summary>
/// The projects of a person on this device: those in <paramref name="home"/>, and those that were opened
/// from elsewhere. <paramref name="own"/> is where the editor keeps what it knows about them.
/// </summary>
public sealed class ProjectShelf(string home, string own)
{
    public const string ProjectFile = "project.rowl.json";

    /// <summary>What a project of the engine before this one has.</summary>
    public const string OldProjectFile = "project.rowlproj";

    /// <summary>What somebody took away, for a while.</summary>
    private const string Away = ".deleted";

    private static readonly TimeSpan Kept = TimeSpan.FromDays(30);
    private readonly Lock drawing = new();
    private readonly TextFile file = new(Path.Combine(own, "projects.json"));

    /// <summary>Where new projects go unless somebody says something else.</summary>
    public string Home { get; } = home;

    /// <summary>Writes a picture of RGBA pixels into a file. Without it projects have no covers.</summary>
    public Action<string, int, int, byte[]>? Draw { get; init; }

    /// <summary>All of them, those that were open last first.</summary>
    public IReadOnlyList<ShelfEntry> List()
    {
        var known = Read();
        var found = known.Select(one => one.Folder).Concat(Folders()).Distinct(Same);
        return
        [
            .. found.Select(folder =>
            {
                var before = known.Find(one => Same.Equals(one.Folder, folder));
                var there = IsProject(folder);
                return new ShelfEntry(folder, (there ? NameOf(folder) : null) ?? before?.Name ?? Path.GetFileName(folder), before?.Opened, there, IsOwn(folder),
                    File.Exists(CoverOf(folder)) ? CoverOf(folder) : null)
                {
                    IsMod = there && ModFile.IsMod(folder),
                    Scenes = there ? ScenesIn(folder) : 0,
                };
            }).OrderByDescending(one => one.IsThere).ThenByDescending(one => one.Opened ?? DateTimeOffset.MinValue).ThenBy(one => one.Name, StringComparer.CurrentCultureIgnoreCase),
        ];
    }

    private static int ScenesIn(string folder)
    {
        try
        {
            var chapters = Path.Combine(folder, "chapters");
            return Directory.Exists(chapters) ? Directory.EnumerateFiles(chapters, "*.scene.json", SearchOption.AllDirectories).Count() : 0;
        }
        catch (Exception error) when (error is IOException or UnauthorizedAccessException)
        {
            return 0;
        }
    }

    public static bool IsProject(string folder) => File.Exists(Path.Combine(folder, ProjectFile));

    /// <summary>Remembers that a project was opened.</summary>
    public void Opened(string folder, string name)
    {
        folder = Clean(folder);
        Write([new(folder, name, DateTimeOffset.Now), .. Read().Where(one => !Same.Equals(one.Folder, folder))]);
    }

    /// <summary>Does not show a project any more; nothing happens to its files.</summary>
    public void Forget(string folder)
    {
        Write([.. Read().Where(one => !Same.Equals(one.Folder, folder))]);
        Try(() => File.Delete(CoverOf(folder)));
    }

    /// <summary>Makes a new project.</summary>
    /// <param name="into">The folder that gets the folder of the project.</param>
    /// <returns>The folder of the project.</returns>
    /// <exception cref="IOException">It cannot be written there.</exception>
    public static string Make(Template template, string name, string into) => Fill(into, name, folder => template.Write(folder, name));

    /// <summary>Makes a project of this engine out of one of the engine before it, which stays as it is.</summary>
    /// <returns>The folder of the new project, and what could not be taken over.</returns>
    /// <exception cref="BridgeException">It is no such project, or cannot be read.</exception>
    public (string Folder, IReadOnlyList<string> Notes) Convert(string from)
    {
        IReadOnlyList<string> notes = [];
        var folder = Fill(Home, Path.GetFileName(Clean(from)), to => notes = EngineProject.Convert(from, to));
        return (folder, notes);
    }

    /// <summary>Begins a mod or an additional package of a game, which stays as it is.</summary>
    /// <param name="from">The folder of the game, or its <c>.rowlpkg</c> file.</param>
    /// <returns>The folder of the new project.</returns>
    /// <exception cref="IOException">It cannot be done, and why.</exception>
    public static string MakeMod(string from, string name, string author, string into) => Fill(into, name, to =>
    {
        var about = new JsonObject { ["id"] = ModFile.IdOf(author, name), ["name"] = name, ["language"] = Words.Language, ["author"] = author };
        if (EngineProject.BeginMod(from, to, about.ToJsonString()) is { } wrong)
        {
            var key = $"Home.ModError.{wrong.Code}";
            throw new IOException(Words.Has(key) ? Words.Get(key, wrong.Text) : wrong.Text);
        }
    });

    /// <summary>Takes a folder that was only made for this into the home folder.</summary>
    /// <returns>Where it is now; a number is added to a name that is taken.</returns>
    /// <exception cref="IOException">It cannot be moved.</exception>
    public string Adopt(string from)
    {
        Directory.CreateDirectory(Home);
        var to = Free(Home, Path.GetFileName(Clean(from)));
        Directory.Move(from, to);
        return to;
    }

    /// <summary>Gives a project that is not open another name. Its folder keeps its own.</summary>
    /// <exception cref="BridgeException">It cannot be changed.</exception>
    public static void Rename(string folder, string name)
    {
        // A mod has a name of its own; that of the game stays.
        var (target, path) = ModFile.IsMod(folder) ? (ModFile.Target, $"/name/{ModFile.LanguageIn(folder) ?? Words.Language}") : ($"file:{ProjectFile}", "/name");
        using var project = EngineProject.Open(folder);
        project.Run(new JsonObject { ["do"] = "set", ["target"] = target, ["path"] = path, ["value"] = name }.ToJsonString());
    }

    /// <summary>
    /// Takes a project of the home folder away. It can be brought back for some weeks, and only then its
    /// files are deleted.
    /// </summary>
    /// <exception cref="IOException">It is in use, or belongs to somebody else.</exception>
    public PutAway PutAway(string folder)
    {
        if (!IsOwn(folder))
        {
            throw new IOException(folder);
        }
        var name = NameOf(folder) ?? Path.GetFileName(folder);
        var to = Path.Combine(Home, Away, $"{DateTime.UtcNow:yyyyMMdd}-{Guid.NewGuid():N}", Path.GetFileName(folder));
        Directory.CreateDirectory(Path.GetDirectoryName(to)!);
        Directory.Move(folder, to);
        return new PutAway(name, folder, to);
    }

    /// <summary>Puts it back where it was.</summary>
    /// <exception cref="IOException">Something else is there now.</exception>
    public static void BringBack(PutAway what)
    {
        Directory.Move(what.To, what.From);
        Try(() => Directory.Delete(Path.GetDirectoryName(what.To)!));
    }

    /// <summary>Deletes what nobody has missed for some weeks.</summary>
    public void CleanUp() => Try(() =>
    {
        var oldest = (DateTime.UtcNow - Kept).ToString("yyyyMMdd", System.Globalization.CultureInfo.InvariantCulture);
        foreach (var folder in new DirectoryInfo(Path.Combine(Home, Away)) is { Exists: true } away ? away.GetDirectories() : [])
        {
            if (folder.Name is { Length: 41 } name && name[8] == '-' && name[..8].All(char.IsAsciiDigit) && string.CompareOrdinal(name[..8], oldest) < 0)
            {
                folder.Delete(recursive: true);
            }
        }
    });

    /// <summary>Keeps a picture of a project.</summary>
    public void Picture(string folder, int width, int height, byte[] pixels) => Try(() =>
    {
        lock (drawing)
        {
            folder = Clean(folder);
            // It may have been taken away while its picture was made.
            if (Draw is not null && IsProject(folder) && Read().Any(one => Same.Equals(one.Folder, folder)))
            {
                var to = CoverOf(folder);
                Directory.CreateDirectory(Path.GetDirectoryName(to)!);
                Draw(to + ".new", width, height, pixels);
                File.Move(to + ".new", to, overwrite: true);
            }
        }
    });

    /// <summary>A name for a folder that every system allows.</summary>
    internal static string FolderName(string name)
    {
        // Windows allows fewer than others, and projects travel.
        var allowed = new string([.. name.Select(sign => sign < ' ' || "<>:\"/\\|?*".Contains(sign, StringComparison.Ordinal) ? ' ' : sign)]);
        allowed = string.Join(' ', allowed.Split(' ', StringSplitOptions.RemoveEmptyEntries)).Trim('.', ' ');
        const int Longest = 60;
        if (allowed.Length > Longest)
        {
            allowed = allowed[..(char.IsHighSurrogate(allowed[Longest - 1]) ? Longest - 1 : Longest)].TrimEnd('.', ' ');
        }
        var first = allowed.Split('.')[0].TrimEnd().ToUpperInvariant();
        return allowed.Length == 0 || first is "CON" or "PRN" or "AUX" or "NUL" || (first.Length == 4 && (first.StartsWith("COM", StringComparison.Ordinal) || first.StartsWith("LPT", StringComparison.Ordinal)) && char.IsDigit(first[3]))
            ? $"rowl {allowed}".TrimEnd() : allowed;
    }

    /// <summary>All of a new folder, or nothing.</summary>
    private static string Fill(string into, string name, Action<string> fill)
    {
        Directory.CreateDirectory(into);
        var folder = Free(into, name);
        Directory.CreateDirectory(folder);
        try
        {
            fill(folder);
        }
        catch
        {
            Try(() => Directory.Delete(folder, recursive: true));
            throw;
        }
        return folder;
    }

    /// <summary>Where nothing is yet.</summary>
    internal static string Free(string into, string name)
    {
        var wanted = Path.Combine(into, FolderName(name));
        var folder = wanted;
        for (var number = 2; Path.Exists(folder); number++)
        {
            folder = $"{wanted} {number}";
        }
        return folder;
    }

    private static readonly StringComparer Same = OperatingSystem.IsWindows() || OperatingSystem.IsMacOS() ? StringComparer.OrdinalIgnoreCase : StringComparer.Ordinal;

    private static string Clean(string folder) => Path.TrimEndingDirectorySeparator(Path.GetFullPath(folder));

    private bool IsOwn(string folder) => Same.Equals(Path.GetDirectoryName(folder), Clean(Home));

    private string CoverOf(string folder) =>
        Path.Combine(own, "covers", System.Convert.ToHexStringLower(SHA256.HashData(Encoding.UTF8.GetBytes(folder)))[..32] + ".png");

    private IEnumerable<string> Folders()
    {
        try
        {
            return [.. Directory.EnumerateDirectories(Clean(Home)).Where(folder => !Path.GetFileName(folder).StartsWith('.') && IsProject(folder))];
        }
        catch (Exception error) when (error is IOException or UnauthorizedAccessException)
        {
            return [];
        }
    }

    /// <summary>What the project calls itself.</summary>
    private static string? NameOf(string folder)
    {
        if (ModFile.NameOf(folder) is { } mod && !string.IsNullOrWhiteSpace(mod))
        {
            return mod;
        }
        try
        {
            using var file = File.OpenRead(Path.Combine(folder, ProjectFile));
            using var project = JsonDocument.Parse(file);
            return project.RootElement.ValueKind == JsonValueKind.Object && project.RootElement.TryGetProperty("name", out var name) && name.ValueKind == JsonValueKind.String
                && name.GetString() is { } text && !string.IsNullOrWhiteSpace(text) ? text : null;
        }
        catch (Exception error) when (error is IOException or UnauthorizedAccessException or JsonException)
        {
            return null;
        }
    }

    private List<Known> Read()
    {
        try
        {
            return [.. (JsonSerializer.Deserialize(file.Read() ?? "[]", ShelfJson.Default.ListKnown) ?? []).Where(one => !string.IsNullOrEmpty(one?.Folder))];
        }
        catch (JsonException)
        {
            return [];
        }
    }

    private void Write(List<Known> known) => file.Write(JsonSerializer.Serialize(known, ShelfJson.Default.ListKnown));

    private static void Try(Action work)
    {
        try
        {
            work();
        }
        catch (Exception error) when (error is IOException or UnauthorizedAccessException)
        {
            // It is only about tidiness.
        }
    }

    internal sealed record Known(string Folder, string? Name, DateTimeOffset Opened);
}

[JsonSourceGenerationOptions(WriteIndented = true, PropertyNamingPolicy = JsonKnownNamingPolicy.CamelCase)]
[JsonSerializable(typeof(List<ProjectShelf.Known>))]
internal sealed partial class ShelfJson : JsonSerializerContext;
