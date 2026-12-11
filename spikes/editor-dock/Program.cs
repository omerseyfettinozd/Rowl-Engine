using System;
using System.Diagnostics;
using Avalonia;

namespace EditorDockSpike;

internal static class Program
{
    /// <summary>Main'e giriş anı (açılış ölçümü için).</summary>
    public static readonly Stopwatch SinceMain = Stopwatch.StartNew();
    public static SpikeOptions Options { get; private set; } = new();

    [STAThread]
    public static int Main(string[] args)
    {
        Options = SpikeOptions.Parse(args);
        return BuildAvaloniaApp().StartWithClassicDesktopLifetime(args);
    }

    public static AppBuilder BuildAvaloniaApp() =>
        AppBuilder.Configure<App>().UsePlatformDetect().WithInterFont().LogToTrace();
}

/// <summary>Komut satırı: --bench, --layout &lt;yol&gt;, --fresh, --view-cache.</summary>
public sealed class SpikeOptions
{
    public bool Bench { get; private set; }
    public bool Fresh { get; private set; }

    // --view-cache: the Tool data template returns the same Control instance
    // per panel id (see Docking/PanelViewCache). Without it, every template
    // realization builds a fresh view via the panel factory.
    public bool ViewCache { get; private set; }

    public string LayoutPath { get; private set; } = System.IO.Path.Combine(
        Environment.GetFolderPath(Environment.SpecialFolder.LocalApplicationData), "rowl-editor-dock-spike", "layout.json");

    public static SpikeOptions Parse(string[] args)
    {
        var o = new SpikeOptions();
        for (int i = 0; i < args.Length; i++)
        {
            switch (args[i])
            {
                case "--bench": o.Bench = true; break;
                case "--fresh": o.Fresh = true; break;
                case "--view-cache": o.ViewCache = true; break;
                case "--layout" when i + 1 < args.Length: o.LayoutPath = args[++i]; break;
            }
        }
        return o;
    }
}
