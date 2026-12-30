// SPDX-License-Identifier: FSL-1.1-MIT
using Avalonia;
using Avalonia.Styling;
using Rowl.Editor.Core.Services;
using Rowl.Editor.Core.ViewModels;
using Rowl.Editor.UI;
using Rowl.Editor.UI.Panels;

namespace Rowl.Editor.Desktop;

/// <summary>
/// <c>rowl-editor [project folder] [--trial file] [--plugin folder] [--no-plugins]</c>: a plugin that somebody
/// is working on begins without being added, or none begins at all.
/// </summary>
internal static class Program
{
    [STAThread]
    public static int Main(string[] args)
    {
        string? After(string name) => Array.IndexOf(args, name) is >= 0 and var at && at + 1 < args.Length ? args[at + 1] : null;
        var (trial, plugin) = (After("--trial"), After("--plugin"));
        var folder = args.FirstOrDefault(arg => !arg.StartsWith("--", StringComparison.Ordinal) && arg != trial && arg != plugin);
        (DesktopPlatform.Plugin, DesktopPlatform.NoPlugins) = (plugin is null ? null : Path.GetFullPath(plugin), args.Contains("--no-plugins"));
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

    /// <summary>What was said when the editor was started.</summary>
    internal static string? Plugin { get; set; }

    internal static bool NoPlugins { get; set; }

    public PluginList? PluginsWith(SettingsService settings) =>
        new(Path.Combine(Home, "plugins"), settings) { Trial = Plugin, IsOff = NoPlugins };

    public bool IsTouch => false;

    public IProjectPicker Projects { get; } = new FolderPicker(
        Path.Combine(Folder(Environment.SpecialFolder.MyDocuments), "Rowl"));

    public string Own => Home;

    /// <summary>Beside the editor; somebody who works on the editor has them elsewhere.</summary>
    public string Players { get; } = Environment.GetEnvironmentVariable("ROWL_PLAYERS") ?? Path.Combine(AppContext.BaseDirectory, "players");

    public Stream? Notices()
    {
        var file = Path.Combine(AppContext.BaseDirectory, "NOTICES.txt");
        return File.Exists(file) ? File.OpenRead(file) : null;
    }

    public EditorUpdates Updates { get; } = EditorUpdates.Here();

    public IEnumerable<IStyle> Styles => AvaloniaEditHost.Styles;

    private static string Home => Path.Combine(Folder(Environment.SpecialFolder.ApplicationData), "rowl-editor");

    /// <summary>
    /// The path also when nobody has made the folder yet, as for a new user on Linux. Without this it is
    /// empty there, and everything would land in the folder that the editor was started in.
    /// </summary>
    private static string Folder(Environment.SpecialFolder folder) =>
        Environment.GetFolderPath(folder, Environment.SpecialFolderOption.DoNotVerify);

    private static TextFile Kept(string name) => new(Path.Combine(Home, name));
}
