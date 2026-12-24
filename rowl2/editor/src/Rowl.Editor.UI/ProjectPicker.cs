// SPDX-License-Identifier: FSL-1.1-MIT
using Avalonia.Controls;
using Avalonia.Platform.Storage;
using Rowl.Editor.Core;

namespace Rowl.Editor.UI;

/// <summary>Lets the author choose folders, and knows which of them the engine can use.</summary>
public interface IProjectPicker
{
    /// <summary>Where projects go unless the author says something else.</summary>
    string Home { get; }

    /// <summary>Whether projects can lie in any folder, and other programs can see them.</summary>
    bool IsOpen { get; }

    /// <summary>The folder of a project that is there already; null when the author wants none after all.</summary>
    /// <exception cref="IOException">What was chosen cannot be read.</exception>
    Task<string?> PickAsync(TopLevel window, string title);
}

/// <summary>Any folder, where programs may simply use them.</summary>
public sealed class FolderPicker(string home) : IProjectPicker
{
    public string Home => home;

    public bool IsOpen => true;

    public async Task<string?> PickAsync(TopLevel window, string title)
    {
        using var folder = await AskAsync(window, title);
        return folder?.TryGetLocalPath();
    }

    /// <summary>Asks the system for a folder. Whoever gets it has to give it back.</summary>
    public static async Task<IStorageFolder?> AskAsync(TopLevel window, string title)
    {
        if (window.StorageProvider is not { CanPickFolder: true } storage)
        {
            return null;
        }
        var picked = await storage.OpenFolderPickerAsync(new FolderPickerOpenOptions { Title = Words.Get(title) });
        return picked is [var folder, ..] ? folder : null;
    }
}
