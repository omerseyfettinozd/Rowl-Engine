// SPDX-License-Identifier: FSL-1.1-MIT
namespace Rowl.Editor.Core.Services;

/// <summary>Keeps where the panels are.</summary>
public interface ILayoutStore
{
    string? Read();

    void Write(string layout);
}

/// <summary>The layout of this person on this computer. Without it the editor starts as it came.</summary>
public sealed class LayoutFile(string path) : ILayoutStore
{
    public string? Read()
    {
        try
        {
            return File.Exists(path) ? File.ReadAllText(path) : null;
        }
        catch (Exception error) when (error is IOException or UnauthorizedAccessException)
        {
            return null;
        }
    }

    public void Write(string layout)
    {
        try
        {
            Directory.CreateDirectory(Path.GetDirectoryName(path)!);
            var next = path + ".new";
            File.WriteAllText(next, layout);
            File.Move(next, path, overwrite: true);
        }
        catch (Exception error) when (error is IOException or UnauthorizedAccessException)
        {
            // Closing the editor must not fail because of this.
        }
    }
}
