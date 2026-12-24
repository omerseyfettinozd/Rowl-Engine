// SPDX-License-Identifier: FSL-1.1-MIT
using Avalonia;
using Avalonia.Styling;
using Rowl.Editor.Core.Services;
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

    public ITextStore Layouts { get; } = Kept("layout.json");

    public ITextStore Settings { get; } = Kept("settings.json");

    public LanguageFolder Languages { get; } = new(Path.Combine(Home, "languages"));

    public bool IsTouch => false;

    public IProjectPicker Projects { get; } = new FolderPicker(
        Path.Combine(Environment.GetFolderPath(Environment.SpecialFolder.MyDocuments), "Rowl"));

    public string Own => Home;

    /// <summary>Beside the editor; somebody who works on the editor has them elsewhere.</summary>
    public string Players { get; } = Environment.GetEnvironmentVariable("ROWL_PLAYERS") ?? Path.Combine(AppContext.BaseDirectory, "players");

    public EditorUpdates Updates { get; } = EditorUpdates.Here();

    public IEnumerable<IStyle> Styles => AvaloniaEditHost.Styles;

    private static string Home => Path.Combine(Environment.GetFolderPath(Environment.SpecialFolder.ApplicationData), "rowl-editor");

    private static TextFile Kept(string name) => new(Path.Combine(Home, name));
}
