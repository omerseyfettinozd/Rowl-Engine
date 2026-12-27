// SPDX-License-Identifier: FSL-1.1-MIT
using System.Text.Json.Nodes;
using Rowl.Editor.Core.Commands;
using Rowl.Editor.Core.Panels;
using Rowl.Editor.Core.Services;
using Rowl.Editor.Core.ViewModels;
using Rowl.Tests;
using static Rowl.Editor.Core.Tests.InterfaceThread;

namespace Rowl.Editor.Core.Tests;

/// <summary>The files of a project: taken in, found, moved and taken away.</summary>
public sealed class AssetTests : IDisposable
{
    private static readonly byte[] Png = Convert.FromBase64String("iVBORw0KGgoAAAANSUhEUgAAAAEAAAABCAYAAAAfFcSJAAAADUlEQVR42mNk+M/wHwAEBgIApD5fRAAAAABJRU5ErkJggg==");
    private readonly GameFolder game = new();
    private readonly string outside = Directory.CreateTempSubdirectory("rowl-outside-").FullName;

    private sealed class NoStore : ITextStore
    {
        public string? Read() => null;

        public void Write(string layout)
        {
        }
    }

    public AssetTests() => Words.Language = "tr";

    public void Dispose()
    {
        game.Dispose();
        Directory.Delete(outside, recursive: true);
    }

    /// <summary>An image that is another one than those with other numbers.</summary>
    private string Image(string name, int number = 0) => Write(name, [.. Png, (byte)number]);

    private string Write(string name, byte[] bytes)
    {
        var path = Path.Combine(outside, name);
        Directory.CreateDirectory(Path.GetDirectoryName(path)!);
        File.WriteAllBytes(path, bytes);
        return path;
    }

    private void With(Func<ShellViewModel, AssetsViewModel, Task> test) => Run(async () =>
    {
        var registry = new PanelRegistry();
        BuiltInPanels.AddTo(registry);
        using var shell = new ShellViewModel(registry, new NoStore());
        Assert.True(await shell.OpenAsync(game.Folder), shell.Notice);
        shell.Services!.Selection.SelectScene(GameFolder.Scene);
        var assets = (AssetsViewModel)shell.Panels!.Get(BuiltInPanels.Assets);
        await Until(() => assets.IsSettled, "the first answer");
        await test(shell, assets);
    });

    private static string Seen(AssetsViewModel assets) => string.Join(' ', assets.Tiles.Select(tile => tile.Name + (tile.IsFolder ? $"/{tile.Count}" : "")));

    private static AssetTile Tile(AssetsViewModel assets, string name) => assets.Tiles.Single(tile => tile.Name == name);

    private static async Task Becomes(AssetsViewModel assets, string seen) => await Until(() => Seen(assets) == seen, $"{seen}, and not {Seen(assets)}");

    /// <summary>A video of one second, as other programs make them.</summary>
    private string Film(string name, params string[] how)
    {
        var path = Path.Combine(outside, name);
        var start = new System.Diagnostics.ProcessStartInfo("ffmpeg", ["-v", "error", "-y", .. how, path]) { RedirectStandardError = true };
        using var program = System.Diagnostics.Process.Start(start)!;
        var said = program.StandardError.ReadToEnd();
        program.WaitForExit();
        Assert.True(program.ExitCode == 0, said);
        return path;
    }

    [Fact]
    public void Videos_of_any_kind_become_those_that_every_device_can_show() => With(async (shell, assets) =>
    {
        string[] steps = ["-f", "lavfi", "-i", "testsrc=s=320x180:d=1:r=10"];
        string[] clear = ["-f", "lavfi", "-i", "color=red:s=96x64:d=1:r=10,format=yuva420p,geq=lum='p(X,Y)':cb='p(X,Y)':cr='p(X,Y)':a='if(lt(X,48),255,0)'"];
        await assets.ImportAsync(
        [
            Film("Açılış.mp4", [.. steps, "-f", "lavfi", "-i", "sine=d=1", "-c:v", "mpeg4", "-c:a", "aac"]),
            Film("ghost.webm", [.. clear, "-c:v", "libvpx-vp9"]),
            Film("wave.gif", [.. steps]),
            Film("only-sound.mp4", ["-f", "lavfi", "-i", "sine=d=1", "-c:a", "aac"]),
            Write("broken.mov", "x"u8.ToArray()),
        ]);
        await Until(() => assets.IsSettled && assets.Current is not null, "the first one is selected");
        Assert.Equal("videos", assets.Folder);
        Assert.Equal(["acilis.webm", "ghost.webm", "wave.webm"], assets.Tiles.Select(tile => tile.Name).Order());
        Assert.All(assets.Tiles, tile => Assert.Equal(("video", "Film"), (tile.Kind, tile.Icon)));
        Assert.Contains("only-sound.mp4", assets.Notice);
        Assert.Contains("broken.mov", assets.Notice);
        Assert.EndsWith(Words.Get("Film.Broken"), assets.Notice);
        string Inside(string name) => System.Text.Encoding.Latin1.GetString(File.ReadAllBytes(assets.FileOf(Tile(assets, name).Asset)));
        Assert.Contains("A_OPUS", Inside("acilis.webm"));
        Assert.DoesNotContain("ROWL_ALPHA", Inside("acilis.webm"));
        Assert.Contains("ROWL_ALPHA", Inside("ghost.webm"));

        // What is ready stays as it is, byte for byte.
        var many = assets.Tiles.Count;
        await assets.ImportAsync([assets.FileOf(Tile(assets, "ghost.webm").Asset)]);
        await Until(() => assets.IsSettled, "the answer");
        Assert.Null(assets.Notice);
        Assert.Equal(many, assets.Tiles.Count);

        // As a cutscene it fills the picture.
        assets.Choose([Tile(assets, "acilis.webm")]);
        var offer = assets.Offers().Single(one => one.Name == Words.Get("Assets.ToScene")).Inside!.Single(one => one.Name == Words.Get("Assets.AsCutscene"));
        offer.Run!();
        await Until(() => shell.Services!.Selection.Object is not null, "the new object");
        var scene = await shell.Services!.Project.SceneAsync(GameFolder.Scene);
        var made = scene.Objects.Single(one => one.Id == shell.Services.Selection.Object);
        Assert.Equal(["rowl.transform", "rowl.sprite", "rowl.video"], made.Components.Select(one => one.Type));
    });

    [Fact]
    public void Files_come_in_one_step_and_are_seen_at_once() => With(async (shell, assets) =>
    {
        var before = Seen(assets);
        await assets.ImportAsync([Image("Bahçe 10.png", 1), Image("Bahçe 9.png", 2), Write("not.txt", "x"u8.ToArray())]);
        await Until(() => assets.IsSettled && assets.Current is not null, "the new one is selected");
        Assert.Equal("images", assets.Folder);
        Assert.Equal(["bahce-9.png", "bahce-10.png"], assets.Tiles.Where(tile => tile.Name.StartsWith("bahce", StringComparison.Ordinal)).Select(tile => tile.Name));
        Assert.Equal("bahce-10.png", assets.Current!.Name);
        Assert.Contains("not.txt", assets.Notice);
        Assert.True(File.Exists(assets.FileOf(assets.Current.Asset)));

        // The same file again is no other one.
        var many = assets.Tiles.Count;
        await assets.ImportAsync([Image("again.png", 1)]);
        await Until(() => assets.IsSettled, "the answer");
        Assert.Equal((many, "bahce-10.png"), (assets.Tiles.Count, assets.Current!.Name));
        Assert.Null(assets.Notice);

        assets.Go("");
        while (shell.UndoCommand.CanExecute(null))
        {
            await shell.UndoCommand.ExecuteAsync(null);
        }
        await Becomes(assets, before);
    });

    [Fact]
    public void A_folder_keeps_its_name_and_hidden_files_stay_out() => With(async (_, assets) =>
    {
        Image("Yürüyüş/1.png", 1);
        Image("Yürüyüş/2.png", 2);
        Image("Yürüyüş/yan/1.png", 3);
        Write("Yürüyüş/.DS_Store", [1]);
        Write("Yürüyüş/Thumbs.db", [1]);
        await assets.ImportAsync([Path.Combine(outside, "Yürüyüş")], "images");
        Assert.Null(assets.Notice);
        await Until(() => assets.IsSettled && assets.Folder.Length > 0, "the folder");
        Assert.Equal("images/Yürüyüş", assets.Folder);
        Assert.Equal("yan/1 1.png 2.png", Seen(assets));
        Assert.Equal([("images", "images"), ("Yürüyüş", "images/Yürüyüş")], assets.Path);
        Assert.True(assets.Open(assets.Tiles[0]));
        Assert.Equal("1.png", Seen(assets));
        assets.Up();
        Assert.Equal("yan", assets.Current?.Name);
    });

    [Fact]
    public void Names_and_folders_change_wherever_they_are_used() => With(async (shell, assets) =>
    {
        await assets.ImportAsync([Image("a.png", 1), Image("b.png", 2)]);
        await Until(() => assets.IsSettled && assets.Tiles.Any(tile => tile.Name == "a.png"), "the images");
        var add = new JsonObject
        {
            ["do"] = "add_object",
            ["scene"] = GameFolder.Scene,
            ["name"] = "Resim",
            ["components"] = new JsonArray(new JsonObject { ["type"] = "rowl.sprite", ["data"] = new JsonObject { ["image"] = "asset:images/a.png" } }),
        };
        await shell.Services!.Commands.DispatchAsync(new EngineCommand(add));
        await Until(() => assets.Tiles.Any(tile => tile is { Name: "a.png", Count: 1 }), "it is used");
        assets.Rename(Tile(assets, "a.png"), "x/y");
        Assert.NotNull(assets.Notice);
        assets.Rename(Tile(assets, "a.png"), " kapı ");
        await Until(() => assets.Current?.Name == "kapı.png", "the name");
        Assert.Contains("asset:images/kapı.png", game.SceneText);
        // A name that is there already is refused.
        assets.Rename(assets.Current!, "b");
        await Until(() => assets.Notice == Words.Get("Assets.Refused"), "the reason");

        assets.Move([Tile(assets, "kapı.png"), Tile(assets, "b.png")], "images/ev");
        await Until(() => assets.Tiles.Any(tile => tile is { Name: "ev", IsFolder: true, Count: 2 }), "the folder");
        Assert.Contains("asset:images/ev/kapı.png", game.SceneText);
        // Nothing goes into itself.
        assets.Move([Tile(assets, "ev")], "images/ev");
        assets.Move([Tile(assets, "ev")], "images/ev/in");
        assets.Move([Tile(assets, "ev")], "arka");
        await Until(() => game.SceneText.Contains("asset:arka/ev/kapı.png"), "the other folder");

        assets.Go("arka");
        await Until(() => Seen(assets) == "ev/2", "what is in it");
        assets.Choose(assets.Tiles);
        assets.Remove();
        await Until(() => assets.Notice == Words.Get("Assets.WereUsed", 1), "the warning");
        Assert.DoesNotContain("kapı.png", game.SceneText);
        await Until(() => assets.Folder.Length == 0, "a folder that is there");
        await shell.UndoCommand.ExecuteAsync(null);
        Assert.Contains("asset:arka/ev/kapı.png", game.SceneText);
    });

    [Fact]
    public void Files_are_found_by_name_kind_and_use() => With(async (shell, assets) =>
    {
        await assets.ImportAsync([Image("Işık.png", 1), Image("deniz.png", 2), Write("dalga.ogg", "OggS123"u8.ToArray())]);
        await Until(() => assets.IsSettled && assets.Kinds.Contains("audio"), "the sound");
        assets.Go("");
        assets.Query = "ISIK";
        Assert.Equal("isik.png", Seen(assets));
        Assert.Equal("images", assets.Tiles[0].Where);
        assets.Query = "";
        assets.Kind = "audio";
        Assert.All(assets.Tiles, tile => Assert.True(tile.IsFolder));
        assets.OnlyUnused = true;
        Assert.Contains(assets.Tiles, tile => tile.Name == "dalga.ogg");
        Assert.All(assets.Tiles, tile => Assert.Equal(("audio", 0), (tile.Kind, tile.Count)));

        // What is dragged into the scene stands where it was dropped.
        PickList? asked = null;
        shell.Services!.Events.Subscribe<PickAsked>(what => asked = what.List);
        var scene = (SceneViewModel)shell.Panels!.Get(BuiltInPanels.Scene);
        await scene.DropAsync([Image("kus.png", 7)], new(400, 300));
        await Until(() => game.SceneText.Contains("asset:images/kus.png"), "the object");
        assets.OnlyUnused = false;
        assets.Kind = null;
        assets.Query = "kus";
        await Until(() => assets.Tiles is [{ Count: 1 }], "its use");
        assets.Choose(assets.Tiles);
        assets.ShowUses();
        await Until(() => asked is not null, "the places");
        Assert.Equal(["kus"], asked!.Items.Select(item => item.Detail));
    });
}
