// SPDX-License-Identifier: FSL-1.1-MIT
using Avalonia.Controls;
using Rowl.Editor.UI;

namespace Rowl.Editor.Android;

/// <summary>
/// The projects on this device. The engine needs real files, and Android gives those only in the folder
/// of the program; so projects are copied into it, and out of it again.
/// </summary>
internal sealed class DeviceProjects : IProjectPicker
{
    private static global::Android.Content.Context Program => global::Android.App.Application.Context;

    /// <summary>What nobody but the program sees.</summary>
    public static string Private { get; } = Program.FilesDir!.AbsolutePath;

    /// <summary>
    /// Not where other programs could reach it: what they put there would belong to them, and the engine
    /// could not write it.
    /// </summary>
    private static string Home { get; } = Path.Combine(Private, "projects");

    private static readonly string Coming = Path.Combine(Private, "coming");

    private static readonly string LastFile = Path.Combine(Private, "last-project");

    /// <summary>The project that was open when the program was seen last.</summary>
    public static string? Last
    {
        get
        {
            try
            {
                return File.Exists(LastFile) && File.ReadAllText(LastFile) is var last && Directory.Exists(last)
                    ? last : null;
            }
            catch (Exception error) when (error is IOException or UnauthorizedAccessException)
            {
                return null;
            }
        }
        set
        {
            try
            {
                if (value is not null)
                {
                    File.WriteAllText(LastFile, value);
                }
            }
            catch (Exception error) when (error is IOException or UnauthorizedAccessException)
            {
                // The author opens it by hand then.
            }
        }
    }

    string IProjectPicker.Home => Home;

    /// <summary>Only the editor sees them.</summary>
    public bool IsOpen => false;

    public async Task<string?> PickAsync(TopLevel window, string title)
    {
        try
        {
            using var folder = await FolderPicker.AskAsync(window, title);
            if (folder is null)
            {
                return null;
            }
            // Whoever asked puts it where it belongs; what is still here was left when the program was ended.
            if (Directory.Exists(Coming))
            {
                Directory.Delete(Coming, recursive: true);
            }
            return await FolderCopy.TakeAsync(folder, Coming);
        }
        catch (Java.Lang.Exception error)
        {
            // The program that keeps the folder said no in its own way, or there is none to choose with.
            throw new IOException(error.Message, error);
        }
    }
}
