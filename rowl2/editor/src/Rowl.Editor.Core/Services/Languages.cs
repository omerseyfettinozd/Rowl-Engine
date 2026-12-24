// SPDX-License-Identifier: FSL-1.1-MIT
namespace Rowl.Editor.Core.Services;

/// <summary>
/// The languages that somebody added to their editor, one file for each. A file that is put into the
/// folder by hand is found at the next start.
/// </summary>
public sealed class LanguageFolder(string folder)
{
    public const long Longest = 4 * 1024 * 1024;

    /// <summary>Makes all of them known; those that cannot be read are left out.</summary>
    public void Load()
    {
        try
        {
            foreach (var file in new DirectoryInfo(folder).EnumerateFiles("*.json").Where(file => file.Length <= Longest).OrderBy(file => file.Name, StringComparer.Ordinal))
            {
                Read(() => Words.Add(File.ReadAllText(file.FullName)));
            }
        }
        catch (Exception error) when (error is IOException or UnauthorizedAccessException)
        {
            // Mostly there is no such folder.
        }

        static void Read(Action read)
        {
            try
            {
                read();
            }
            catch (Exception error) when (error is IOException or UnauthorizedAccessException or FormatException)
            {
                // The others are still good.
            }
        }
    }

    /// <summary>Adds a language and keeps it.</summary>
    /// <exception cref="FormatException">It is no such file.</exception>
    /// <exception cref="IOException">It cannot be kept.</exception>
    public EditorLanguage Add(string text)
    {
        var added = Words.Add(text);
        try
        {
            Directory.CreateDirectory(folder);
            // The one before is only gone when the new one is there.
            var (to, others) = (PathOf(added.Code), FilesOf(added.Code));
            File.WriteAllText(to + ".new", text);
            File.Move(to + ".new", to, overwrite: true);
            foreach (var before in others.Where(before => before != to))
            {
                File.Delete(before);
            }
        }
        catch (Exception error) when (error is IOException or UnauthorizedAccessException)
        {
            // It would be gone at the next start.
            Words.Remove(added.Code);
            Load();
            throw;
        }
        return added;
    }

    public void Remove(string code)
    {
        Words.Remove(code);
        foreach (var file in FilesOf(code))
        {
            File.Delete(file);
        }
    }

    /// <summary>Somebody who put a file there by hand may have given it any name.</summary>
    private List<string> FilesOf(string code)
    {
        bool Has(FileInfo file)
        {
            try
            {
                return file.Length <= Longest && Words.CodeOf(File.ReadAllText(file.FullName)) == code;
            }
            catch (Exception error) when (error is IOException or UnauthorizedAccessException)
            {
                return false;
            }
        }
        return [.. new DirectoryInfo(folder) is { Exists: true } all ? all.EnumerateFiles("*.json").Where(Has).Select(file => file.FullName) : []];
    }

    private string PathOf(string code) => Path.Combine(folder, $"{code}.json");
}
