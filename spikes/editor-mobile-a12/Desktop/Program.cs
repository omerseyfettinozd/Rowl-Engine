using Avalonia;

namespace EditorMobile.Desktop;

internal static class Program
{
    /// <summary>
    /// Desktop entry point. `--shot &lt;width&gt;x&lt;height&gt; &lt;png&gt;` opens the
    /// window at that size, saves a screenshot there, and exits.
    /// </summary>
    [STAThread]
    public static int Main(string[] args)
    {
        App.Shot = ParseShot(args);
        var builder = AppBuilder.Configure<App>()
            .UsePlatformDetect()
            .WithInterFont();
        return builder.StartWithClassicDesktopLifetime(args);
    }

    private static EditorMobile.ShotOptions ParseShot(string[] args)
    {
        for (var i = 0; i < args.Length; i++)
        {
            string? sizeToken = null;
            string? path = null;
            if (args[i] == "--shot" && i + 2 < args.Length)
            {
                sizeToken = args[i + 1];
                path = args[i + 2];
            }
            else if (args[i].StartsWith("--shot=", StringComparison.Ordinal) && i + 1 < args.Length)
            {
                sizeToken = args[i]["--shot=".Length..];
                path = args[i + 1];
            }
            if (sizeToken is null || path is null) continue;

            var parts = sizeToken.Split('x', 2);
            if (parts.Length == 2
                && int.TryParse(parts[0], out var width)
                && int.TryParse(parts[1], out var height)
                && width > 0 && height > 0)
            {
                return new EditorMobile.ShotOptions { Width = width, Height = height, Path = path };
            }
        }
        return new EditorMobile.ShotOptions();
    }
}
