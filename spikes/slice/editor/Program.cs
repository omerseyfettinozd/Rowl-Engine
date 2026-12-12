using Avalonia;
using Avalonia.Controls.ApplicationLifetimes;

namespace SliceEditor;

/// <summary>
/// Uygulama kabuğu: komut satırı (--game &lt;dir&gt; [--selftest]), geçici
/// kayıt dizini, --selftest kipinde game dizininin geçici kopyası.
/// Asıl game/ dizini selftest'te asla değiştirilmez.
/// </summary>
internal static class Program
{
    public static int Main(string[] args)
    {
        string? gameDir = null;
        var selfTest = false;

        for (var i = 0; i < args.Length; i++)
        {
            if (args[i] == "--game")
            {
                if (i + 1 >= args.Length)
                {
                    return Fail(selfTest, "--game değerini bekliyor", 2);
                }
                gameDir = args[++i];
            }
            else if (args[i].StartsWith("--game=", StringComparison.Ordinal))
            {
                gameDir = args[i]["--game=".Length..];
            }
            else if (args[i] == "--selftest")
            {
                selfTest = true;
            }
            else
            {
                return Fail(selfTest, $"bilinmeyen argüman: {args[i]}", 2);
            }
        }

        if (string.IsNullOrWhiteSpace(gameDir))
        {
            return Fail(selfTest, "--game <dir> gerekli", 2);
        }
        if (!Directory.Exists(gameDir))
        {
            return Fail(selfTest, $"--game dizini yok: {gameDir}", 2);
        }

        var fullGame = Path.GetFullPath(gameDir);
        var tempRoot = Path.Combine(Path.GetTempPath(), "slice-editor-" + Guid.NewGuid().ToString("N"));
        Directory.CreateDirectory(tempRoot);
        try
        {
            var saveDir = Path.Combine(tempRoot, "saves");
            Directory.CreateDirectory(saveDir);
            // Selftest: game kopyalanarak çalışılır (asıl dizin değişmesin).
            var workGame = selfTest
                ? CopyDirectory(fullGame, Path.Combine(tempRoot, "game"))
                : fullGame;

            SliceEditorApp.WorkGameDir = workGame;
            SliceEditorApp.SaveDir = saveDir;
            SliceEditorApp.SelfTest = selfTest;

            SliceBridge.RegisterResolver();
            AppBuilder.Configure<SliceEditorApp>()
                .UsePlatformDetect()
                .StartWithClassicDesktopLifetime(Array.Empty<string>());
            return SliceEditorApp.SelfTestExitCode ?? Environment.ExitCode;
        }
        catch (Exception ex)
        {
            Console.Error.WriteLine(ex.ToString());
            if (selfTest && SliceEditorApp.SelfTestExitCode is { } finishedCode)
            {
                return finishedCode;
            }
            return Fail(selfTest, ex.Message, 1);
        }
        finally
        {
            try { Directory.Delete(tempRoot, recursive: true); }
            catch { /* geçici dizin temizliği en iyi çabayla */ }
        }
    }

    private static int Fail(bool selfTest, string message, int code)
    {
        if (selfTest)
        {
            Console.WriteLine($"SLICE_EDITOR_SELFTEST FAIL {message}");
        }
        else
        {
            Console.Error.WriteLine(message);
            Console.Error.WriteLine("kullanım: SliceEditor --game <dir> [--selftest]");
        }
        return code;
    }

    private static string CopyDirectory(string src, string dst)
    {
        Directory.CreateDirectory(dst);
        foreach (var file in Directory.EnumerateFiles(src, "*", SearchOption.AllDirectories))
        {
            var rel = Path.GetRelativePath(src, file);
            var target = Path.Combine(dst, rel);
            Directory.CreateDirectory(Path.GetDirectoryName(target)!);
            File.Copy(file, target);
        }
        return dst;
    }
}

/// <summary>Avalonia uygulaması (kod ile kurulum; XAML yok).</summary>
internal sealed class SliceEditorApp : Application
{
    public static string WorkGameDir = "";
    public static string SaveDir = "";
    public static bool SelfTest;
    public static int? SelfTestExitCode;

    public override void Initialize()
    {
        // Temasız Fluent, açılır menü/ipucu katmanını kurmaz (bkz. embed-view App.cs).
        Styles.Add(new Avalonia.Themes.Fluent.FluentTheme());
    }

    public override void OnFrameworkInitializationCompleted()
    {
        if (ApplicationLifetime is IClassicDesktopStyleApplicationLifetime desktop)
        {
            var window = new MainWindow(WorkGameDir, SaveDir, SelfTest);
            desktop.MainWindow = window;
        }
        else
        {
            throw new InvalidOperationException("SliceEditor yalnız masaüstü yaşam döngüsünü destekler");
        }
        base.OnFrameworkInitializationCompleted();
    }
}
