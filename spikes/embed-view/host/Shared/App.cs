using System.Diagnostics;
using Avalonia;
using Avalonia.Controls;
using Avalonia.Controls.ApplicationLifetimes;
using Avalonia.Input;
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
            : mode == "shared" ? new SharedSceneView(w, h) : new CopySceneView(w, h);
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

        // overlay=1: sahnenin ÜSTÜNE editör öğeleri (düğme + yarı saydam "tutamaç" kutusu).
        // Soru: yerel kipte (SurfaceView ayrı katman) Avalonia öğeleri sahnenin üstünde görünür mü,
        // dokunuşlar Avalonia'ya ulaşır mı? Tıklama/dokunuş logcat'e K24_CLICK / K24_PTR olarak yazılır.
        Control sceneArea = viewControl;
        if (Config.Get("overlay") == "1")
        {
            var clicks = 0;
            var button = new Button
            {
                Content = "Düğme",
                Margin = new Thickness(40, 30, 0, 0),
                Width = 110, Height = 44,
                HorizontalAlignment = HorizontalAlignment.Left,
                VerticalAlignment = VerticalAlignment.Top,
                Background = Brushes.Orange, Foreground = Brushes.Black,
            };
            button.Click += (_, _) => { clicks++; Report($"K24_CLICK {clicks}"); };
            var handle = new Border
            {
                Margin = new Thickness(200, 60, 0, 0),
                Width = 80, Height = 80,
                HorizontalAlignment = HorizontalAlignment.Left,
                VerticalAlignment = VerticalAlignment.Top,
                Background = new SolidColorBrush(Color.FromArgb(128, 255, 0, 0)),
                BorderBrush = Brushes.Lime, BorderThickness = new Thickness(3),
            };
            // Saydam arka plan: NativeControlHost hiçbir şey çizmediği için isabet testinde görünmez;
            // Transparent fırça isabet alır → sahneye dokunuş Avalonia'ya ulaşır (tutamaç sürükleme vb.).
            var grid = new Grid { Background = Brushes.Transparent, Children = { viewControl, handle, button } };
            grid.AddHandler(InputElement.PointerPressedEvent, (_, e) =>
            {
                var pt = e.GetPosition(grid);
                Report($"K24_PTR {pt.X:F0},{pt.Y:F0} src={(e.Source as Control)?.GetType().Name}");
            }, Avalonia.Interactivity.RoutingStrategies.Tunnel, handledEventsToo: true);
            sceneArea = grid;
        }

        var root = new DockPanel
        {
            Children = { bar, sceneArea }
        };
        DockPanel.SetDock(bar, Dock.Top);
        viewControl.VerticalAlignment = VerticalAlignment.Stretch;
        viewControl.HorizontalAlignment = HorizontalAlignment.Stretch;

        if (Config.Get("zfix") == "1")
        {
            // Avalonia yüzeyi sahnenin üstüne alınınca sahne yalnız saydam bölgeden görünür.
            root.AttachedToVisualTree += (_, _) =>
            {
                if (TopLevel.GetTopLevel(root) is { } tl)
                {
                    // Pencere saydamlığı İSTENMEZ (yoksa arkadaki ana ekran görünür); yalnız Avalonia
                    // yüzeyinin arka planı saydam, pencerenin kendi arka planı opak kalır.
                    tl.Background = Brushes.Transparent;
                    Report($"K24_TRANSPARENCY {tl.ActualTransparencyLevel}");
                }
            };
        }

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

    private static void Report(string line)
    {
        Console.WriteLine(line);
        Config.Report?.Invoke(line);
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
