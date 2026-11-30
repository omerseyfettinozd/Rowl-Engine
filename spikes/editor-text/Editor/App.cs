using System.Diagnostics;
using Avalonia;
using Avalonia.Controls;
using Avalonia.Controls.ApplicationLifetimes;
using Avalonia.Layout;

namespace K41;

public partial class App : Application
{
    public static readonly long Started = Stopwatch.GetTimestamp();

    public override void Initialize()
    {
        _ = Started;
        Avalonia.Markup.Xaml.AvaloniaXamlLoader.Load(this);
    }

    public override void OnFrameworkInitializationCompleted()
    {
        var mode = Config.Get("mode") ?? "textbox";
        var text = Config.Dialog();
        ITextView view = mode switch { "edit" => new EditView(text), "lines" => new LinesView(text), _ => new BoxView(text) };
        var bar = new StackPanel
        {
            Orientation = Orientation.Horizontal,
            Spacing = 8,
            Children = { new TextBlock { Text = $"K41 metin: {mode}, {text.Length} karakter", Margin = new Thickness(6) } },
        };
        DockPanel.SetDock(bar, Dock.Top);
        // Telefonda durum çubuğunun altında kalsın (PR #25 sade kip ile aynı üst boşluk).
        var root = new DockPanel { Margin = new Thickness(0, OperatingSystem.IsAndroid() ? 32 : 0, 0, 0), Children = { bar, view.Root } };

        if (ApplicationLifetime is IClassicDesktopStyleApplicationLifetime desktop)
        {
            var window = new Window { Title = "k41-text", Width = 900, Height = 900, Content = root };
            if (Config.Get("fullscreen") == "1") window.WindowState = WindowState.FullScreen;
            window.Opened += async (_, _) => await Start(view, window, root, bar, window.Close);
            desktop.MainWindow = window;
        }
        else if (ApplicationLifetime is ISingleViewApplicationLifetime single)
        {
            root.AttachedToVisualTree += async (_, _) => await Start(view, TopLevel.GetTopLevel(root)!, root, bar, () => { });
            single.MainView = root;
        }
        else if (ApplicationLifetime is IActivityApplicationLifetime activity)
        {
            root.AttachedToVisualTree += async (_, _) => await Start(view, TopLevel.GetTopLevel(root)!, root, bar, () => { });
            activity.MainViewFactory = () => root;
        }
        base.OnFrameworkInitializationCompleted();
    }

    private static async Task Start(ITextView view, TopLevel top, Control root, Panel bar, Action close)
    {
        await Bench.Presented(root);
        var inProcess = Stopwatch.GetElapsedTime(Started).TotalMilliseconds;
        Config.Report?.Invoke($"FIRST_FRAME {inProcess:F1}");
        if (Config.Get("show") is { } show) await Show.Run(view, show);
        if (Config.Get("bench") != "1") return;
        try { await Bench.Run(view, top, root, bar, inProcess); }
        catch (Exception e) { Console.Error.WriteLine(e); Config.Report?.Invoke("{\"error\":\"" + e.Message.Replace('"', '\'') + "\"}"); }
        if (Config.Get("exit") != "0") close();
    }
}
