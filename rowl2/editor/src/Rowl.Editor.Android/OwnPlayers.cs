// SPDX-License-Identifier: FSL-1.1-MIT
using Android.Content.Res;

namespace Rowl.Editor.Android;

/// <summary>
/// The players for finished games. They lie packed in the program, but the engine needs files; they are
/// laid out when somebody makes their first game, and again after an update of the editor.
/// </summary>
internal static class OwnPlayers
{
    private const string Packed = "players";

    private static global::Android.Content.Context Program => global::Android.App.Application.Context;

    public static string Folder { get; } = Path.Combine(DeviceProjects.Private, Packed);

    private static readonly Lock One = new();

    public static Task PrepareAsync() => Task.Run(() =>
    {
        // The panel and the first game may both ask for them.
        lock (One)
        {
            Prepare();
        }
    });

    private static void Prepare()
    {
        try
        {
            var mark = Path.Combine(Folder, "made-from");
            var version = Program.PackageManager!.GetPackageInfo(Program.PackageName!, 0)!.LastUpdateTime.ToString(System.Globalization.CultureInfo.InvariantCulture);
            if (File.Exists(mark) && File.ReadAllText(mark) == version)
            {
                return;
            }
            if (Directory.Exists(Folder))
            {
                Directory.Delete(Folder, recursive: true);
            }
            Lay(Program.Assets!, Packed, Folder);
            // Only now: half of them must not count.
            File.WriteAllText(mark, version);
        }
        catch (Java.Lang.Exception error)
        {
            throw new IOException(error.Message, error);
        }
    }

    private static void Lay(AssetManager from, string there, string here)
    {
        Directory.CreateDirectory(here);
        foreach (var name in from.List(there) ?? [])
        {
            var (inside, file) = ($"{there}/{name}", Path.Combine(here, name));
            if (from.List(inside) is { Length: > 0 })
            {
                Lay(from, inside, file);
                continue;
            }
            using var packed = from.Open(inside);
            using var laid = File.Create(file);
            packed.CopyTo(laid);
        }
    }
}
