// SPDX-License-Identifier: FSL-1.1-MIT
using Avalonia.Platform.Storage;

namespace Rowl.Editor.UI;

/// <summary>
/// Copies whole projects to and from folders that have no path: phones give those only through the system.
/// </summary>
public static class FolderCopy
{
    /// <summary>What the editor keeps in a project; it goes with it.</summary>
    private const string Notes = ".rowl-editor";

    /// <summary>What a folder is called until all of it is there.</summary>
    private const string Half = ".copy-";

    /// <summary>Copies a folder into a new one below <paramref name="home"/>, all of it or nothing.</summary>
    /// <returns>Where it is now; a number is added to a name that is taken.</returns>
    public static async Task<string> TakeAsync(IStorageFolder from, string home)
    {
        Directory.CreateDirectory(home);
        // What is left of a copy during which the program was ended. There is only one at a time.
        foreach (var half in Directory.EnumerateDirectories(home, Half + "*").ToList())
        {
            Directory.Delete(half, recursive: true);
        }
        var coming = Path.Combine(home, $"{Half}{Guid.NewGuid():N}");
        try
        {
            await TakeInto(from, coming);
            var name = IsName(from.Name) ? from.Name : "rowl";
            var to = Path.Combine(home, name);
            for (var number = 2; Path.Exists(to); number++)
            {
                to = Path.Combine(home, $"{name} {number}");
            }
            Directory.Move(coming, to);
            return to;
        }
        catch
        {
            if (Directory.Exists(coming))
            {
                Directory.Delete(coming, recursive: true);
            }
            throw;
        }
    }

    /// <summary>Copies a folder into a new one inside of another, all of it or nothing.</summary>
    public static async Task GiveAsync(string from, IStorageFolder into)
    {
        var taken = new HashSet<string>(StringComparer.OrdinalIgnoreCase);
        await foreach (var item in into.GetItemsAsync())
        {
            using (item)
            {
                taken.Add(item.Name);
            }
        }
        var name = Path.GetFileName(from);
        for (var number = 2; taken.Contains(name); number++)
        {
            name = $"{Path.GetFileName(from)} {number}";
        }
        using var to = await into.CreateFolderAsync(name) ?? throw Refused(from);
        try
        {
            await GiveInto(from, to);
        }
        catch
        {
            try
            {
                await to.DeleteAsync();
            }
            catch (Exception)
            {
                // Whoever keeps the folder is gone; the first mistake says more.
            }
            throw;
        }
    }

    /// <summary>Whether a name names something in the folder it is in, and nothing elsewhere.</summary>
    internal static bool IsName(string name) =>
        name.Length > 0 && name[0] != '.' && name.AsSpan().IndexOfAny('/', '\\', '\0') < 0;

    private static bool IsOurs(string path) =>
        Path.GetFileName(path) is var name && (IsName(name) || name == Notes);

    private static async Task TakeInto(IStorageFolder from, string to)
    {
        Directory.CreateDirectory(to);
        await foreach (var item in from.GetItemsAsync())
        {
            using (item)
            {
                // What begins with a point belongs to other programs, but for the notes of the editor.
                if (!IsName(item.Name) && item.Name != Notes)
                {
                    continue;
                }
                var path = Path.Combine(to, item.Name);
                if (item is IStorageFolder folder)
                {
                    await TakeInto(folder, path);
                }
                else if (item is IStorageFile file)
                {
                    await using var source = await file.OpenReadAsync();
                    await using var target = new FileStream(path, FileMode.CreateNew);
                    await source.CopyToAsync(target);
                }
            }
        }
    }

    private static async Task GiveInto(string from, IStorageFolder to)
    {
        // The engine makes what begins with a point again, but for the notes of the editor.
        foreach (var path in Directory.EnumerateFiles(from).Where(IsOurs))
        {
            using var file = await to.CreateFileAsync(Path.GetFileName(path)) ?? throw Refused(path);
            await using var source = File.OpenRead(path);
            await using var target = await file.OpenWriteAsync();
            await source.CopyToAsync(target);
        }
        foreach (var path in Directory.EnumerateDirectories(from).Where(IsOurs))
        {
            using var folder = await to.CreateFolderAsync(Path.GetFileName(path)) ?? throw Refused(path);
            await GiveInto(path, folder);
        }
    }

    private static IOException Refused(string path) => new($"{Path.GetFileName(path)} cannot be written there");
}
