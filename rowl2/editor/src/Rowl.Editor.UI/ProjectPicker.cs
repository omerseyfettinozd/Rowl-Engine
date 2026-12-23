// SPDX-License-Identifier: FSL-1.1-MIT
using Avalonia.Controls;
using Avalonia.Platform.Storage;
using Rowl.Editor.Core;

namespace Rowl.Editor.UI;

/// <summary>Lets the author choose a project.</summary>
public interface IProjectPicker
{
    /// <summary>The folder to open; null when the author wants none after all.</summary>
    /// <exception cref="IOException">What was chosen cannot be read or written.</exception>
    Task<string?> PickAsync(TopLevel window, string? open);
}

/// <summary>Any folder, where programs may simply use them.</summary>
public sealed class FolderPicker : IProjectPicker
{
    public async Task<string?> PickAsync(TopLevel window, string? open) =>
        (await AskAsync(window, "App.Open"))?.TryGetLocalPath();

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
