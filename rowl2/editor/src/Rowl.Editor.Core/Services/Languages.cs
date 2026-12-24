// SPDX-License-Identifier: FSL-1.1-MIT
namespace Rowl.Editor.Core.Services;

/// <summary>
/// The languages that somebody added to their editor, one file for each. A file that is put into the
/// folder by hand is found at the next start.
/// </summary>
public sealed class LanguageFolder(string folder)
{
    private const long Longest = 4 * 1024 * 1024;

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
        Directory.CreateDirectory(folder);
        File.WriteAllText(PathOf(added.Code), text);
        return added;
    }

    public void Remove(string code)
    {
        Words.Remove(code);
        // Somebody may have given the file another name.
        foreach (var file in Directory.Exists(folder) ? Directory.GetFiles(folder, "*.json") : [])
        {
            if (Path.GetFileNameWithoutExtension(file).Equals(code, StringComparison.OrdinalIgnoreCase))
            {
                File.Delete(file);
            }
        }
    }

    private string PathOf(string code) => Path.Combine(folder, $"{code}.json");
}
