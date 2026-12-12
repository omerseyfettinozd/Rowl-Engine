using Avalonia;
using Avalonia.Controls;
using Avalonia.Controls.ApplicationLifetimes;
using Avalonia.Markup.Xaml;
using Avalonia.Media.Imaging;
using Avalonia.Threading;

namespace EditorMobile;

/// <summary>Desktop screenshot mode, set by the desktop Program before startup.</summary>
public sealed class ShotOptions
{
    public int Width { get; init; }
    public int Height { get; init; }
    public string Path { get; init; } = "";
    public bool Enabled => Width > 0 && Height > 0 && !string.IsNullOrWhiteSpace(Path);
}

public partial class App : Application
{
    public static ShotOptions Shot { get; set; } = new();

    public override void Initialize() => AvaloniaXamlLoader.Load(this);

    public override void OnFrameworkInitializationCompleted()
    {
        var state = EditorState.LoadEmbedded();
        var shell = new MobileShell(state);

        if (ApplicationLifetime is IClassicDesktopStyleApplicationLifetime desktop)
        {
            var window = new Window
            {
                Title = "Rowl Mobil Editör — prototip",
                Width = Shot.Enabled ? Shot.Width : 1280,
                Height = Shot.Enabled ? Shot.Height : 800,
                Content = shell,
            };
            if (Shot.Enabled) window.Opened += async (_, _) => await CaptureAsync(window, shell);
            desktop.MainWindow = window;
        }
        else if (ApplicationLifetime is ISingleViewApplicationLifetime singleView)
        {
            singleView.MainView = shell;
        }
        base.OnFrameworkInitializationCompleted();
    }

    /// <summary>
    /// Screenshot mode: lay the window out at the requested size, render it
    /// with RenderTargetBitmap, save the PNG, then close the window.
    /// </summary>
    private static async Task CaptureAsync(Window window, MobileShell shell)
    {
        try
        {
            // A tiling window manager may ignore the requested window size
            // (observed on Hyprland: the window gets tiled to half the
            // workspace). Hide the window, then lay the shell out at the
            // requested size ourselves so the bitmap matches --shot exactly.
            window.Hide();
            await Task.Delay(300);
            await Dispatcher.UIThread.InvokeAsync(() => { }, DispatcherPriority.Loaded);

            var scale = TopLevel.GetTopLevel(window)?.RenderScaling ?? 1.0;
            var size = new Size(Shot.Width, Shot.Height);
            for (var pass = 0; pass < 2; pass++)
            {
                shell.ApplySize(size);
                shell.Measure(size);
                shell.Arrange(new Rect(size));
                await Dispatcher.UIThread.InvokeAsync(() => { }, DispatcherPriority.Loaded);
            }
            shell.ApplySize(size);
            shell.Measure(size);
            shell.Arrange(new Rect(size));

            var pixelSize = new PixelSize(
                (int)Math.Round(Shot.Width * scale),
                (int)Math.Round(Shot.Height * scale));
            using var bitmap = new RenderTargetBitmap(pixelSize, new Vector(96 * scale, 96 * scale));
            bitmap.Render(shell);

            var fullPath = Path.GetFullPath(Shot.Path);
            var directory = Path.GetDirectoryName(fullPath);
            if (!string.IsNullOrEmpty(directory)) Directory.CreateDirectory(directory);
            using (var file = File.Create(fullPath))
                bitmap.Save(file, new PngBitmapEncoderOptions());
            Console.WriteLine($"SHOT saved {fullPath} {pixelSize.Width}x{pixelSize.Height}");
        }
        catch (Exception ex)
        {
            Console.Error.WriteLine($"SHOT_ERROR {ex.GetType().Name}: {ex.Message}");
        }
        finally
        {
            window.Close();
        }
    }
}
