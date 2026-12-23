// SPDX-License-Identifier: FSL-1.1-MIT
using Android.App;
using Android.Widget;
using Avalonia.Android;
using Avalonia.Controls;
using Rowl.Editor.Core;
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

    private static AlertDialog? shown;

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

    public async Task<string?> PickAsync(TopLevel window, string? open)
    {
        Directory.CreateDirectory(Home);
        var known = Directory.GetDirectories(Home)
            .Where(folder => !Path.GetFileName(folder).StartsWith('.')).Order(StringComparer.CurrentCulture).ToArray();
        string[] more = open is null
            ? [Words.Get("App.TakeFolder")] : [Words.Get("App.TakeFolder"), Words.Get("App.GiveFolder")];
        var chosen = await ChooseAsync([.. known.Select(folder => Path.GetFileName(folder)!), .. more]);
        if (chosen < 0)
        {
            return null;
        }
        if (chosen < known.Length)
        {
            return known[chosen];
        }
        var take = chosen == known.Length;
        try
        {
            using var folder = await FolderPicker.AskAsync(window, take ? "App.TakeFolder" : "App.GiveFolder");
            if (folder is null)
            {
                return null;
            }
            if (take)
            {
                return await FolderCopy.TakeAsync(folder, Home);
            }
            await FolderCopy.GiveAsync(open!, folder);
            Toast.MakeText(Program, Words.Get("App.Given"), ToastLength.Short)!.Show();
            return null;
        }
        catch (Java.Lang.Exception error)
        {
            // The program that keeps the folder said no in its own way, or there is none to choose with.
            throw new IOException(error.Message, error);
        }
    }

    /// <summary>The window goes away, and the list with it.</summary>
    public static void Forget() => shown?.Dismiss();

    /// <summary>A list of the system; -1 when nothing was chosen.</summary>
    private static Task<int> ChooseAsync(string[] names)
    {
        var chosen = new TaskCompletionSource<int>();
        if (MainActivity.Seen is not { } activity)
        {
            return Task.FromResult(-1);
        }
        var list = new AlertDialog.Builder(activity);
        list.SetTitle(Words.Get("App.Open"));
        list.SetItems(names, (_, what) => chosen.TrySetResult(what.Which));
        var dialog = list.Create()!;
        // This comes after a choice too, which stays then.
        dialog.DismissEvent += (_, _) =>
        {
            shown = null;
            chosen.TrySetResult(-1);
        };
        shown = dialog;
        dialog.Show();
        return chosen.Task;
    }
}
