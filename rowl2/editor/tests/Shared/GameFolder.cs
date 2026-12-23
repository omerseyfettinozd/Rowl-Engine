// SPDX-License-Identifier: FSL-1.1-MIT
using System.Runtime.CompilerServices;

namespace Rowl.Tests;

/// <summary>A copy of the small game of <c>rowl-ffi</c> that goes away with the test.</summary>
internal sealed class GameFolder : IDisposable
{
    public const string Scene = "00000000-0000-7000-8000-00000000000a";
    public const string Object = "00000000-0000-7000-8000-0000000000a1";
    public const string Dialogue = "00000000-0000-7000-8000-0000000000a2";
    private const string SceneFile = "chapters/c/a.scene.json";

    public GameFolder()
    {
        Folder = Directory.CreateTempSubdirectory("rowl-editor-").FullName;
        var from = Path.Combine(Engine, "crates/bridge/rowl-ffi/tests/game");
        foreach (var file in Directory.EnumerateFiles(from, "*", SearchOption.AllDirectories))
        {
            var to = Path.Combine(Folder, Path.GetRelativePath(from, file));
            Directory.CreateDirectory(Path.GetDirectoryName(to)!);
            File.Copy(file, to);
        }
    }

    /// <summary>Where the engine is.</summary>
    public static string Engine { get; } = Path.GetFullPath(Path.Combine(Here(), "../../.."));

    public string Folder { get; }

    public string SceneText
    {
        get => File.ReadAllText(Path.Combine(Folder, SceneFile));
        set => File.WriteAllText(Path.Combine(Folder, SceneFile), value);
    }

    public void Dispose() => Directory.Delete(Folder, recursive: true);

    private static string Here([CallerFilePath] string file = "") => Path.GetDirectoryName(file)!;
}
