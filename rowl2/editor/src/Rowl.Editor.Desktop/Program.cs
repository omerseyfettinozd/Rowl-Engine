// SPDX-License-Identifier: FSL-1.1-MIT
using Avalonia;
using Avalonia.Styling;
using Rowl.Editor.Core.ViewModels;
using Rowl.Editor.UI;
using Rowl.Editor.UI.Panels;

namespace Rowl.Editor.Desktop;

/// <summary><c>rowl-editor [project folder] [--trial file]</c></summary>
internal static class Program
{
    [STAThread]
    public static int Main(string[] args)
    {
        var trial = Array.IndexOf(args, "--trial") is >= 0 and var at && at + 1 < args.Length ? args[at + 1] : null;
        var folder = args.FirstOrDefault(arg => !arg.StartsWith("--", StringComparison.Ordinal) && arg != trial);
        return BuildAvaloniaApp()
            .AfterSetup(builder =>
            {
                if (folder is not null)
                {
                    var app = (EditorApp)builder.Instance!;
                    Avalonia.Threading.Dispatcher.UIThread.Post(() => _ = Begin(app, folder, trial));
                }
            })
            .StartWithClassicDesktopLifetime(args);
    }

    public static AppBuilder BuildAvaloniaApp() =>
        AppBuilder.Configure(() => new EditorApp(new DesktopPlatform())).UsePlatformDetect();

    private static async Task Begin(EditorApp app, string folder, string? trial)
    {
        var opened = await app.Shell.OpenAsync(Path.GetFullPath(folder));
        if (trial is not null)
        {
            await Trial.RunAsync(app, opened, trial);
        }
    }
}

internal sealed class DesktopPlatform : IPlatform
{
    public ILongTextHost LongText { get; } = new AvaloniaEditHost();

    public ILayoutStore Layouts { get; } = new LayoutFile(Path.Combine(
        Environment.GetFolderPath(Environment.SpecialFolder.ApplicationData), "rowl-editor", "layout.json"));

    public IEnumerable<IStyle> Styles => AvaloniaEditHost.Styles;
}

/// <summary>The layout of this person on this computer. Without it the editor starts as it came.</summary>
internal sealed class LayoutFile(string path) : ILayoutStore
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
