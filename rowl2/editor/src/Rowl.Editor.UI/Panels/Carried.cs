// SPDX-License-Identifier: FSL-1.1-MIT
using Avalonia;
using Avalonia.Controls;
using Avalonia.Input;
using Avalonia.Interactivity;
using Avalonia.Layout;
using Avalonia.Platform.Storage;
using Avalonia.VisualTree;
using Rowl.Editor.Core;
using Rowl.Editor.Core.Services;
using Rowl.Editor.Core.ViewModels;

namespace Rowl.Editor.UI.Panels;

/// <summary>What is dragged from one panel to another, or into the editor from other programs.</summary>
internal static class Carried
{
    /// <summary>Assets of the project; other programs do not see them.</summary>
    public static readonly DataFormat<IReadOnlyList<AssetTile>> Tiles = DataFormat.CreateInProcessFormat<IReadOnlyList<AssetTile>>("rowl-assets");

    public static IDataTransfer Of(IReadOnlyList<AssetTile> tiles)
    {
        var all = new DataTransfer();
        all.Add(DataTransferItem.Create(Tiles, tiles));
        return all;
    }

    /// <summary>Lets something be dropped on a control. Whatever it does not want goes on to what is around it.</summary>
    /// <param name="isPlace">Whether anything can be dropped there.</param>
    /// <param name="wants">Whether these assets can be.</param>
    /// <param name="files">
    /// Asked at once where something was dropped; what it answers gets the paths of files and folders from
    /// other programs, which are only there until it is done.
    /// </param>
    /// <param name="over">Told when something that can be dropped comes and goes.</param>
    public static void Accept(
        Interactive on, Func<DragEventArgs, bool> isPlace, Func<IReadOnlyList<AssetTile>, bool> wants,
        Action<Point, IReadOnlyList<AssetTile>> assets, Func<Point, Func<IReadOnlyList<string>, Task>> files, Action<bool>? over = null)
    {
        bool Fits(DragEventArgs what) => !what.Handled && isPlace(what)
            && (what.DataTransfer.TryGetValue(Tiles) is { } tiles ? wants(tiles) : what.DataTransfer.Contains(DataFormat.File));
        DragDrop.SetAllowDrop(on, true);
        DragDrop.AddDragOverHandler(on, (_, what) =>
        {
            var fits = Fits(what);
            over?.Invoke(fits);
            // Whoever is asked last decides that nobody wants it.
            what.DragEffects = fits ? DragDropEffects.Copy : DragDropEffects.None;
            what.Handled = fits;
        });
        DragDrop.AddDragLeaveHandler(on, (_, _) => over?.Invoke(false));
        DragDrop.AddDropHandler(on, async (_, what) =>
        {
            if (!Fits(what))
            {
                over?.Invoke(false);
                return;
            }
            what.Handled = true;
            var at = what.GetPosition(on);
            if (what.DataTransfer.TryGetValue(Tiles) is { } tiles)
            {
                assets(at, tiles);
                over?.Invoke(false);
            }
            else
            {
                var use = files(at);
                over?.Invoke(false);
                try
                {
                    await WithPathsAsync(what.DataTransfer.TryGetFiles() ?? [], use);
                }
                catch (Exception error) when (error is IOException or UnauthorizedAccessException)
                {
                    // They could not be copied: no room is left, or nobody may read them.
                    ((on as Visual)?.FindAncestorOfType<MainView>(includeSelf: true)?.DataContext as ShellViewModel)?.Tell(error.Message);
                }
            }
        });
    }

    /// <summary>A button that asks for files. With fingers nothing can be dropped from other programs.</summary>
    public static Button Picker(string word, FilePickerFileType kind, Func<IReadOnlyList<string>, Task> use)
    {
        var button = new Button { Content = Words.Get(word), HorizontalAlignment = HorizontalAlignment.Center };
        button.Click += async (_, _) =>
        {
            if (TopLevel.GetTopLevel(button)?.StorageProvider is not { CanOpen: true } storage)
            {
                return;
            }
            try
            {
                var files = await storage.OpenFilePickerAsync(new FilePickerOpenOptions { Title = Words.Get(word), AllowMultiple = true, FileTypeFilter = [kind] });
                if (files.Count > 0)
                {
                    await WithPathsAsync(files, use);
                }
            }
            // What gives the files on phones is another program, which can fail with anything.
            catch (Exception error) when (error is not OutOfMemoryException)
            {
                (button.FindAncestorOfType<MainView>()?.DataContext as ShellViewModel)?.Tell(error.Message);
            }
        };
        return button;
    }

    public static FilePickerFileType Images => new(Words.Get("Assets.Kind.image")) { Patterns = ["*.png", "*.jpg", "*.jpeg", "*.webp", .. FilmMaker.Endings.Select(one => $"*{one}")], MimeTypes = ["image/*", "video/*"] };

    public static FilePickerFileType Audio => new(Words.Get("Assets.Kind.audio")) { Patterns = ["*.ogg", "*.opus", "*.mp3", "*.wav", "*.flac"], MimeTypes = ["audio/*", "application/ogg"] };

    /// <summary>Phones give files that have no path, so those are copied for as long as they are needed.</summary>
    public static async Task WithPathsAsync(IEnumerable<IStorageItem> items, Func<IReadOnlyList<string>, Task> use)
    {
        var (paths, copies) = (new List<string>(), "");
        try
        {
            foreach (var item in items)
            {
                using (item)
                {
                    if (item.TryGetLocalPath() is { } path)
                    {
                        paths.Add(path);
                        continue;
                    }
                    copies = copies.Length > 0 ? copies : Directory.CreateTempSubdirectory("rowl-import-").FullName;
                    if (item is IStorageFolder folder)
                    {
                        paths.Add(await FolderCopy.TakeAsync(folder, copies));
                    }
                    else if (item is IStorageFile file && Path.GetFileName(file.Name) is { Length: > 0 } name)
                    {
                        // Each in a folder of its own: two of them may have the same name.
                        var to = Path.Combine(Directory.CreateDirectory(Path.Combine(copies, $"{paths.Count}")).FullName, name);
                        await using var from = await file.OpenReadAsync();
                        await using var into = File.Create(to);
                        await from.CopyToAsync(into);
                        paths.Add(to);
                    }
                }
            }
            if (paths.Count > 0)
            {
                await use(paths);
            }
        }
        finally
        {
            if (copies.Length > 0)
            {
                try
                {
                    Directory.Delete(copies, recursive: true);
                }
                catch (Exception error) when (error is IOException or UnauthorizedAccessException)
                {
                    // The system clears its folder for such things.
                }
            }
        }
    }
}
