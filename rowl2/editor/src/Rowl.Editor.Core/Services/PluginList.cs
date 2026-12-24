// SPDX-License-Identifier: FSL-1.1-MIT
using System.ComponentModel;
using System.Diagnostics;
using System.Globalization;
using System.IO.Compression;

namespace Rowl.Editor.Core.Services;

/// <param name="Folder">Where its files are.</param>
/// <param name="IsOn">Whether it is wanted.</param>
/// <param name="Runs">Whether it was begun with this editor.</param>
/// <param name="Error">What went wrong with it; null if nothing did.</param>
/// <param name="IsNew">Whether what runs is still the version before.</param>
public sealed record PluginEntry(PluginAbout About, string Folder, bool IsOn, bool Runs = false, string? Error = null, bool IsNew = false)
{
    /// <summary>What was chosen counts from the next start on.</summary>
    public bool Waits => (IsOn != Runs || (IsOn && IsNew)) && Error is null;
}

/// <summary>A plugin that somebody chose, as long as they have not said that they trust it.</summary>
public sealed record PluginGuest(PluginAbout About, string Folder);

/// <summary>
/// The plugins that a person added to their editor. They are code of others that may do everything that
/// the editor may, so each one begins only when somebody said so, and one that spoils the start of the
/// editor is off at the next one.
/// </summary>
public sealed class PluginList
{
    /// <summary>In a folder that is not wanted any more.</summary>
    private const string Gone = ".gone";

    /// <summary>At the end of the name of a folder that nobody said yes to yet; it begins with the process that asks.</summary>
    private const string Asked = ".asked";

    /// <summary>Before the process that is starting with the plugins in this file.</summary>
    private const string Starting = "starting-";

    private readonly string folder;
    private readonly SettingsService settings;
    private readonly string marker;

    /// <param name="folder">One folder in it for each.</param>
    public PluginList(string folder, SettingsService settings)
    {
        (this.folder, this.settings) = (folder, settings);
        marker = Path.Combine(folder, Starting + Environment.ProcessId.ToString(CultureInfo.InvariantCulture));
        All = [.. Find()];
    }

    public IReadOnlyList<PluginEntry> All { get; private set; }

    /// <summary>Something else is true of one of them.</summary>
    public event Action? Changed;

    /// <summary>No plugin begins this time, whatever is chosen.</summary>
    public bool IsOff { get; init; }

    /// <summary>The folder of one that somebody is working on; it begins without being added.</summary>
    public string? Trial { get; init; }

    private IEnumerable<PluginEntry> Find()
    {
        DirectoryInfo[] folders;
        try
        {
            folders = new DirectoryInfo(folder).GetDirectories();
        }
        catch (Exception error) when (error is IOException or UnauthorizedAccessException)
        {
            // Mostly there is no such folder.
            yield break;
        }
        var found = new List<PluginEntry>();
        foreach (var one in folders.OrderBy(one => one.Name, StringComparer.Ordinal))
        {
            var isAsked = one.Name.EndsWith(Asked, StringComparison.Ordinal);
            // Another window of the editor may be asking right now.
            if (isAsked && IsOther(one.Name.Split('-')[0]))
            {
                continue;
            }
            if (isAsked || File.Exists(Path.Combine(one.FullName, Gone)))
            {
                Delete(one.FullName);
                continue;
            }
            PluginEntry entry;
            try
            {
                var about = PluginAbout.Read(one.FullName);
                entry = new(about, one.FullName, settings.Now.Plugins.Contains(about.Id));
            }
            catch (PluginException error)
            {
                // It can still be seen and taken away.
                var none = new Dictionary<string, string>();
                entry = new(new(one.Name, "", "", null, "", none, none), one.FullName, false, false, error.InWords);
            }
            found.Add(entry);
        }
        foreach (var same in found.GroupBy(one => one.About.Id))
        {
            yield return same.MaxBy(one => Version.TryParse(one.About.Version, out var version) ? version : new Version())!;
        }
    }

    private bool IsTrial(string id) => Trial is not null && All.Any(one => one.About.Id == id && one.Folder == Trial);

    /// <summary>Those that have to begin now. If the editor did not get far with them the last time, none of them does.</summary>
    public IReadOnlyList<PluginEntry> Begin()
    {
        if (Fallen() is { Count: > 0 } fallen)
        {
            settings.Change(now => now with { Plugins = [.. now.Plugins.Except(fallen)] });
            settings.Save();
            All = [.. All.Select(one => fallen.Contains(one.About.Id) ? one with { IsOn = false, Error = Words.Get("Settings.Plugins.Fell") } : one)];
        }
        if (Trial is { } trial)
        {
            try
            {
                var about = PluginAbout.Read(trial);
                All = [new(about, trial, true), .. All.Where(one => one.About.Id != about.Id)];
            }
            catch (PluginException error)
            {
                Activity.Note(error);
            }
        }
        return IsOff ? [] : [.. All.Where(one => one is { IsOn: true, Error: null })];
    }

    /// <summary>These begin now. If the editor ends before <see cref="Works"/>, it was because of them.</summary>
    public void Starts(params IReadOnlyCollection<string> ids)
    {
        try
        {
            Directory.CreateDirectory(folder);
            // Who works on a plugin wants to try again at once, and may use an older one of the same name.
            File.WriteAllLines(marker, ids.Where(one => !IsTrial(one)));
        }
        catch (Exception error) when (error is IOException or UnauthorizedAccessException)
        {
            // Then nobody can tell later.
        }
    }

    /// <summary>The editor can be seen and used.</summary>
    public void Works()
    {
        try
        {
            File.Delete(marker);
        }
        catch (Exception error) when (error is IOException or UnauthorizedAccessException)
        {
        }
    }

    private HashSet<string> Fallen()
    {
        var fallen = new HashSet<string>();
        try
        {
            foreach (var file in Directory.GetFiles(folder, Starting + "*"))
            {
                // Another window of the editor may be starting right now.
                if (!IsOther(Path.GetFileName(file)[Starting.Length..]))
                {
                    fallen.UnionWith(File.ReadAllLines(file));
                    File.Delete(file);
                }
            }
        }
        catch (Exception error) when (error is IOException or UnauthorizedAccessException)
        {
            // Mostly there is no such folder.
        }
        return fallen;
    }

    /// <summary>Whether this is another editor that runs now.</summary>
    private static bool IsOther(string process)
    {
        if (!int.TryParse(process, CultureInfo.InvariantCulture, out var id) || id == Environment.ProcessId)
        {
            return false;
        }
        try
        {
            using var other = Process.GetProcessById(id);
            using var own = Process.GetCurrentProcess();
            return other.ProcessName == own.ProcessName;
        }
        catch (Exception error) when (error is ArgumentException or InvalidOperationException or Win32Exception)
        {
            return false;
        }
    }

    public void Began(string id) => Set(id, one => one with { Runs = true });

    /// <summary>It is not used any more until the next start.</summary>
    public void Fail(string id, string error) => Set(id, one => one with { Runs = false, Error = error });

    public void Turn(string id, bool on)
    {
        if (!IsTrial(id))
        {
            settings.Change(now => now with { Plugins = [.. now.Plugins.Where(one => one != id), .. on ? new[] { id } : []] });
            settings.Save();
        }
        Set(id, one => one with { IsOn = on });
    }

    /// <summary>Unpacks a file, so that somebody can see what it is. Nothing of it runs.</summary>
    /// <exception cref="PluginException">It is no plugin.</exception>
    public async Task<PluginGuest> LookAsync(string file)
    {
        var place = Path.Combine(folder, $"{Environment.ProcessId}-{Guid.NewGuid():N}{Asked}");
        try
        {
            return await Task.Run(() =>
            {
                Directory.CreateDirectory(place);
                ZipFile.ExtractToDirectory(file, place);
                var inside = place;
                // Many programs pack the folder and not what is in it.
                if (!File.Exists(Path.Combine(place, PluginAbout.FileName)) && Directory.GetFileSystemEntries(place) is [var only] && Directory.Exists(only))
                {
                    inside = only;
                }
                var about = PluginAbout.Read(inside);
                return File.Exists(Path.Combine(inside, about.File)) ? new PluginGuest(about, inside) : throw new PluginException("file", about.File);
            }).ConfigureAwait(true);
        }
        catch (Exception error) when (error is PluginException or IOException or UnauthorizedAccessException or InvalidDataException or NotSupportedException)
        {
            Delete(place);
            throw error is PluginException ? error : new PluginException(error is InvalidDataException ? "none" : "read", error.Message);
        }
    }

    /// <summary>Somebody trusts it. It begins with the next start.</summary>
    /// <exception cref="PluginException">It cannot be kept.</exception>
    public void Add(PluginGuest guest)
    {
        ArgumentNullException.ThrowIfNull(guest);
        var id = guest.About.Id;
        var to = Path.Combine(folder, $"{id}-{guest.About.Version}-{Guid.NewGuid().ToString("N")[..8]}");
        var before = All.FirstOrDefault(one => one.About.Id == id);
        try
        {
            Directory.Move(guest.Folder, to);
        }
        catch (Exception error) when (error is IOException or UnauthorizedAccessException)
        {
            Forget(guest);
            throw new PluginException("read", error.Message);
        }
        Forget(guest);
        if (before is not null && before.Folder != Trial)
        {
            Discard(before);
        }
        var runs = before?.Runs == true;
        All = [.. All.Where(one => one.About.Id != id), new(guest.About, to, true, runs, IsNew: runs)];
        Turn(id, true);
        Activity.Note("info", "editor.plugin", ("id", id), ("version", guest.About.Version), ("what", "added"));
    }

    /// <summary>Somebody does not want it after all.</summary>
    public static void Forget(PluginGuest guest)
    {
        ArgumentNullException.ThrowIfNull(guest);
        Delete(guest.Folder);
        if (Path.GetDirectoryName(guest.Folder) is { } above && above.EndsWith(Asked, StringComparison.Ordinal))
        {
            Delete(above);
        }
    }

    public void Remove(string id)
    {
        if (All.FirstOrDefault(one => one.About.Id == id) is not { } gone)
        {
            return;
        }
        // One that somebody works on is theirs, and only not shown any more.
        if (gone.Folder != Trial)
        {
            Discard(gone);
            Turn(id, false);
        }
        All = [.. All.Where(one => one.About.Id != id)];
        Changed?.Invoke();
        Activity.Note("info", "editor.plugin", ("id", id), ("what", "removed"));
    }

    /// <summary>One that runs may still read its files, so they stay until the next start.</summary>
    private static void Discard(PluginEntry entry)
    {
        try
        {
            File.WriteAllText(Path.Combine(entry.Folder, Gone), "");
        }
        catch (Exception error) when (error is IOException or UnauthorizedAccessException)
        {
        }
        if (!entry.Runs)
        {
            Delete(entry.Folder);
        }
    }

    private static void Delete(string place)
    {
        try
        {
            // The mark goes last: what is left of it is still not wanted.
            foreach (var one in Directory.GetFileSystemEntries(place).Where(one => Path.GetFileName(one) != Gone))
            {
                if (Directory.Exists(one))
                {
                    // What a link leads to is not ours.
                    Directory.Delete(one, recursive: !File.GetAttributes(one).HasFlag(FileAttributes.ReparsePoint));
                }
                else
                {
                    File.Delete(one);
                }
            }
            Directory.Delete(place, recursive: true);
        }
        catch (Exception error) when (error is IOException or UnauthorizedAccessException)
        {
            // The next start tries again.
        }
    }

    private void Set(string id, Func<PluginEntry, PluginEntry> change)
    {
        All = [.. All.Select(one => one.About.Id == id ? change(one) : one)];
        Changed?.Invoke();
    }
}
