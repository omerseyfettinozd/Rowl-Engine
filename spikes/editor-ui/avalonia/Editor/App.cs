using System.Diagnostics;
using Avalonia;
using Avalonia.Controls;
using Avalonia.Controls.ApplicationLifetimes;
using Avalonia.Input;
using Avalonia.Styling;
using Avalonia.Themes.Fluent;

namespace K41;

public partial class App : Application
{
    public static readonly long Started = Stopwatch.GetTimestamp();

    public override void Initialize()
    {
        _ = Started;
        Avalonia.Markup.Xaml.AvaloniaXamlLoader.Load(this);
        if (!OperatingSystem.IsAndroid() && Styles[0] is FluentTheme theme) theme.DensityStyle = DensityStyle.Compact;
    }

    public override void OnFrameworkInitializationCompleted()
    {
        var editor = new Editor();
        if (ApplicationLifetime is IClassicDesktopStyleApplicationLifetime desktop && Config.Get("phone") != "1")
        {
            var shell = DesktopShell.Build(editor, out var save);
            var reset = new Button { Content = "Yerleşimi sıfırla" };
            var bar = new StackPanel
            {
                Orientation = Avalonia.Layout.Orientation.Horizontal,
                Spacing = 8,
                Children = { new TextBlock { Text = "Rowl mini editör (Avalonia)", VerticalAlignment = Avalonia.Layout.VerticalAlignment.Center }, reset },
            };
            DockPanel.SetDock(bar, Avalonia.Controls.Dock.Top);
            var root = new DockPanel { Children = { bar, shell } };
            var window = new Window { Title = "k41-avalonia", Width = 1600, Height = 900, Content = root };
            reset.Click += (_, _) =>
            {
                var factory = new DockFactory();
                var layout = factory.CreateLayout();
                var dock = (Dock.Avalonia.Controls.DockControl)shell;
                dock.Factory = factory;
                factory.InitLayout(layout);
                dock.Layout = layout;
            };
            if (Config.Get("fullscreen") == "1") window.WindowState = WindowState.FullScreen;
            window.KeyDown += (_, e) => Shortcuts(editor, e);
            window.Closing += (_, _) => save();
            window.Opened += async (_, _) => await Start(editor, window, root, _ => { }, () => { save(); window.Close(); });
            desktop.MainWindow = window;
        }
        else
        {
            var tabs = PhoneShell.Build(editor);
            void Show(string id) => tabs.SelectedIndex = Array.FindIndex(Editor.Panels, p => p.Id == id);
            tabs.AttachedToVisualTree += async (_, _) => await Start(editor, TopLevel.GetTopLevel(tabs)!, tabs, Show, () => { });
            if (ApplicationLifetime is ISingleViewApplicationLifetime single) single.MainView = tabs;
            else if (ApplicationLifetime is IClassicDesktopStyleApplicationLifetime d)
                d.MainWindow = new Window { Width = 400, Height = 800, Content = tabs };
        }
        base.OnFrameworkInitializationCompleted();
    }

    private static void Shortcuts(Editor editor, KeyEventArgs e)
    {
        if (e.Handled || !e.KeyModifiers.HasFlag(KeyModifiers.Control)) return;
        if (e.Key == Key.Z) editor.Doc.Undo();
        else if (e.Key == Key.Y) editor.Doc.Redo();
    }

    private static async Task Start(Editor editor, TopLevel top, Control root, Action<string> show, Action close)
    {
        var first = await Bench.FirstFrame(root);
        var inProcess = Stopwatch.GetElapsedTime(Started).TotalMilliseconds;
        Config.Report?.Invoke($"FIRST_FRAME {inProcess:F1}");
        // K24: kare kopyalamadan GPU paylaşımı yapılabilir mi? Birleştiricinin bildirdiği tanıtıcılar.
        if (Config.Get("interop") == "1")
        {
            var compositor = Avalonia.Rendering.Composition.ElementComposition.GetElementVisual(root)!.Compositor;
            var gpu = await compositor.TryGetCompositionGpuInterop();
            var line = gpu is null
                ? "yok"
                : $"images=[{string.Join(",", gpu.SupportedImageHandleTypes)}] semaphores=[{string.Join(",", gpu.SupportedSemaphoreTypes)}]";
            Console.WriteLine("K41_INTEROP " + line);
            Config.Report?.Invoke("INTEROP " + line);
            close();
        }
        if (Config.Get("bench") != "1") return;
        await Bench.Run(editor, top, root, show, first, inProcess);
        if (Config.Get("exit") != "0") close();
    }
}
