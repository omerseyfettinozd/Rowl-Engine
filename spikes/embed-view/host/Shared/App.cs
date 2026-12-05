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
        // XAML yok; kod ile kurulum. Tema şart: açılır menü/ipucu katmanı (OverlayLayer) temanın
        // şablonundan gelir; temasız açılır menü "no overlay layer" hatası veriyordu.
        Styles.Add(new Avalonia.Themes.Fluent.FluentTheme());
    }

    private Func<Task>? root_scenario;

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
        // views=2: aynı anda iki sahne görünümü (ör. sahne + oyun penceresi), alt alta.
        Control sceneContent = viewControl;
        ISceneView? secondView = null;
        if (Config.Get("views") == "2")
        {
            var second = mode == "native" && Config.NativeViewFactory is { } f2 ? f2(w, h)
                : mode == "shared" ? new SharedSceneView(w, h) : new CopySceneView(w, h);
            secondView = (ISceneView)second;
            sceneContent = new StackPanel { Spacing = 8, Children = { viewControl, second } };
        }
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
        Control sceneArea = sceneContent;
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
            button.Flyout = new MenuFlyout
            {
                Items =
                {
                    new MenuItem { Header = "Kopyala" },
                    new MenuItem { Header = "Yapıştır" },
                    new MenuItem { Header = "Sil" },
                },
            };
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
            ToolTip.SetTip(handle, "Tutamaç ipucu");
            var grid = new Grid { Background = Brushes.Transparent, Children = { sceneContent, handle, button } };
            root_scenario = () => RunScenarios(button, handle, viewControl, view, secondView);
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
        if (root_scenario is { } scen)
            root.AttachedToVisualTree += (_, _) => _ = scen();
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
                    // Tema, saydamlık yokken TopLevel'i yedek renkle boyar (Fluent: beyaz) → sahneyi örter.
                    tl.TransparencyBackgroundFallback = Brushes.Transparent;
                    Report($"K24_TRANSPARENCY {tl.ActualTransparencyLevel} tl={tl.GetType().Name}");
                    Avalonia.Threading.Dispatcher.UIThread.Post(() =>
                    {
                        // Fluent şablonundaki yedek zemin TransparencyBackgroundFallback'i dinlemiyor (Honor'da
                        // beyaz kaldı) → doğrudan gizle. Kırılgan: tema güncellemesinde android-checks.sh yakalar.
                        foreach (var d in Avalonia.VisualTree.VisualExtensions.GetVisualDescendants(tl))
                            if (d is Border { Name: "PART_TransparencyFallback" } fb) fb.IsVisible = false;
                        DumpBackgrounds(tl);
                    }, Avalonia.Threading.DispatcherPriority.Loaded);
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

    /// <summary>
    /// scenario=popup,snapshot (virgüllü). popup: düğmenin açılır menüsü + tutamaç ipucu sahne üstünde açılır.
    /// snapshot: Avalonia'nın kendi ekran görüntüsü ile motorun tek kare yakalaması karşılaştırılır.
    /// </summary>
    private static async Task RunScenarios(Button button, Control handle, Control viewControl, ISceneView view, ISceneView? second)
    {
        var list = (Config.Get("scenario") ?? "").Split(',', StringSplitOptions.RemoveEmptyEntries);
        await Task.Delay(2500);
        if (list.Contains("popup"))
        {
            try
            {
                button.Flyout!.ShowAt(button);
                await Task.Delay(300);
                bool tipOpen;
                try { ToolTip.SetIsOpen(handle, true); tipOpen = ToolTip.GetIsOpen(handle); }
                catch (Exception te) { tipOpen = false; Report($"K24_POPUP_TOOLTIP_ERROR {te.GetType().Name}: {te.Message}"); }
                await Task.Delay(300);
                Report($"K24_POPUP flyout_open={button.Flyout.IsOpen} tooltip_open={tipOpen}");
            }
            catch (Exception e) { Report($"K24_POPUP_ERROR {e.GetType().Name}: {e.Message}"); }
        }
        if (list.Contains("snapshot"))
        {
            var scale = TopLevel.GetTopLevel(viewControl)?.RenderScaling ?? 1.0;
            var pw = (int)view.PixelWidth; var ph = (int)view.PixelHeight;
            // 1) Avalonia'nın kendi ekran görüntüsü (RenderTargetBitmap) — yerel kipte sahne burada YOK
            using var rtb = new Avalonia.Media.Imaging.RenderTargetBitmap(new PixelSize(pw, ph), new Vector(96 * scale, 96 * scale));
            rtb.Render(viewControl);
            var avBytes = new byte[pw * ph * 4];
            unsafe
            {
                fixed (byte* p = avBytes)
                    rtb.CopyPixels(new PixelRect(0, 0, pw, ph), (IntPtr)p, avBytes.Length, pw * 4);
            }
            // 2) Motorun tek kare yakalaması (her kipte)
            var engBytes = view.Snapshot();
            var dir = Config.SnapshotDir ?? System.IO.Path.GetTempPath();
            var avPath = System.IO.Path.Combine(dir, "k24-avalonia.png");
            var engPath = System.IO.Path.Combine(dir, "k24-engine.png");
            rtb.Save(avPath);
            SavePng(engBytes, pw, ph, engPath);
            Report($"K24_SNAP mode={view.Mode} avalonia_mean={Mean(avBytes):F1} engine_mean={Mean(engBytes):F1} av={avPath} eng={engPath}");
        }
        if (second is not null)
            Report($"K24_VIEWS2 first={view.Mode} second={second.Mode}");
    }

    /// <summary>Teşhis: sahneyi örtebilecek opak arka planları (görsel ağaç) logla.</summary>
    private static void DumpBackgrounds(Visual v, int depth = 0)
    {
        if (depth > 12) return;
        Avalonia.Media.IBrush? bg = v switch
        {
            Avalonia.Controls.Primitives.TemplatedControl t => t.Background,
            Panel p => p.Background,
            Border b => b.Background,
            _ => null,
        };
        if (bg is not null)
            Report($"K24_BG {new string(' ', depth)}{v.GetType().Name} {(v as Control)?.Name} {bg} {v.Bounds}");
        foreach (var c in Avalonia.VisualTree.VisualExtensions.GetVisualChildren(v)) DumpBackgrounds(c, depth + 1);
    }

    private static double Mean(byte[] rgba)
    {
        long sum = 0;
        for (var i = 0; i < rgba.Length; i += 4) sum += rgba[i] + rgba[i + 1] + rgba[i + 2];
        return sum / (rgba.Length / 4 * 3.0);
    }

    private static unsafe void SavePng(byte[] rgba, int w, int h, string path)
    {
        using var wb = new Avalonia.Media.Imaging.WriteableBitmap(new PixelSize(w, h), new Vector(96, 96),
            Avalonia.Platform.PixelFormat.Rgba8888, Avalonia.Platform.AlphaFormat.Premul);
        using (var fb = wb.Lock())
        {
            for (var y = 0; y < h; y++)
                System.Runtime.InteropServices.Marshal.Copy(rgba, y * w * 4, fb.Address + y * fb.RowBytes, w * 4);
        }
        wb.Save(path);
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
    /// <summary>Ekran görüntüsü klasörü (Android: adb'nin okuyabildiği uygulama dış klasörü).</summary>
    public static string? SnapshotDir;

    public static string? Get(string name) => Provider(name) is { Length: > 0 } v ? v : null;
}
