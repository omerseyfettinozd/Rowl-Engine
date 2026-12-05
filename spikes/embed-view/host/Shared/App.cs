using System.Diagnostics;
using Avalonia;
using Avalonia.Controls;
using Avalonia.Controls.ApplicationLifetimes;
using Avalonia.Layout;
using Avalonia.Media;
using K24;

namespace K24;

public partial class App : Application
{
    public static readonly long Started = Stopwatch.GetTimestamp();

    public override void Initialize()
    {
        _ = Started;
        // XAML yok; kod ile kurulum
    }

    public override void OnFrameworkInitializationCompleted()
    {
        // Ayarlar: ortam değişkenleri (masaüstü) / setprop (Android)
        var wStr = Config.Get("w") ?? "1280";
        var hStr = Config.Get("h") ?? "720";
        var secondsStr = Config.Get("seconds") ?? "10";
        var benchStr = Config.Get("bench") ?? "0";

        if (!uint.TryParse(wStr, out var w)) w = 1280;
        if (!uint.TryParse(hStr, out var h)) h = 720;
        if (!double.TryParse(secondsStr, out var seconds)) seconds = 10;
        var bench = benchStr == "1";

        var mode = Config.Get("mode") ?? "copy";
        Control viewControl = mode == "native" && Config.NativeViewFactory is { } factory
            ? factory(w, h)
            : new CopySceneView(w, h);
        var view = (ISceneView)viewControl;
        var statusText = new TextBlock
        {
            Text = $"K24 {view.Mode}: {w}x{h}, {seconds}s, bench={bench}",
            Margin = new Thickness(12, 8),
            Foreground = Brushes.White,
            FontSize = 14
        };

        var bar = new Border
        {
            Background = Brushes.Black,
            Child = statusText
        };

        var root = new DockPanel
        {
            Children = { bar, viewControl }
        };
        DockPanel.SetDock(bar, Dock.Top);
        viewControl.VerticalAlignment = VerticalAlignment.Stretch;
        viewControl.HorizontalAlignment = HorizontalAlignment.Stretch;

        var lifetime = Application.Current!.ApplicationLifetime;
        if (lifetime is IClassicDesktopStyleApplicationLifetime desktop)
        {
            var window = new Window
            {
                Title = "K24 Embed View",
                Width = w + 100,
                Height = h + 150,
                Content = root
            };
            if (Config.Get("fullscreen") == "1") window.WindowState = WindowState.FullScreen;
            
            window.Opened += async (_, _) =>
            {
                await StartBench(view, window, seconds, bench);
            };
            desktop.MainWindow = window;
        }
        else if (lifetime is ISingleViewApplicationLifetime single)
        {
            single.MainView = root;
            root.AttachedToVisualTree += async (_, _) =>
            {
                await StartBench(view, TopLevel.GetTopLevel(root)!, seconds, bench);
            };
        }
        else if (lifetime is IActivityApplicationLifetime activity)
        {
            activity.MainViewFactory = () => root;
            root.AttachedToVisualTree += async (_, _) =>
            {
                await StartBench(view, TopLevel.GetTopLevel(root)!, seconds, bench);
            };
        }

        base.OnFrameworkInitializationCompleted();
    }

    private static async Task StartBench(ISceneView view, TopLevel topLevel, double seconds, bool bench)
    {
        await Bench.Presented(topLevel);
        var inProcess = Stopwatch.GetElapsedTime(Started).TotalMilliseconds;
        Console.WriteLine($"FIRST_FRAME {inProcess:F1}");

        if (!bench) return;

        try
        {
            await Bench.Run(view, seconds, line =>
            {
                Console.WriteLine(line);
                Config.Report?.Invoke(line);
            }, topLevel);
        }
        catch (Exception e)
        {
            Console.Error.WriteLine(e);
            Config.Report?.Invoke($"{{\"error\":\"{e.Message.Replace('"', '\'')}\"}}");
        }

        var lifetime = Application.Current!.ApplicationLifetime;
        if (lifetime is IClassicDesktopStyleApplicationLifetime desktop)
        {
            desktop.Shutdown();
        }
    }
}

/// <summary>
/// K24 için Config (K41 Config.cs desenine uygun).
/// Masaüstünde ortam değişkeni; Android'de setprop debug.k24.<ad>.
/// </summary>
public static class Config
{
    public static Func<string, string?> Provider = name => Environment.GetEnvironmentVariable("K24_" + name.ToUpperInvariant());
    public static Action<string>? Report;
    /// <summary>Android projesi doldurur: native kip görünümü (Control + ISceneView).</summary>
    public static Func<uint, uint, Control>? NativeViewFactory;

    public static string? Get(string name) => Provider(name) is { Length: > 0 } v ? v : null;
}
