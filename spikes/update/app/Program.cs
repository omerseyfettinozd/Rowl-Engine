// K39 spike: Velopack self-update + two-slot (stable/beta) probe, Linux only.
//
// API basis: docs.velopack.io reference generated from Velopack 1.2.161
// (UpdateManager, UpdateInfo, VelopackAsset, UpdateOptions, VelopackApp,
// Velopack.Sources, Velopack.Locators) plus the integrating/packaging guides.
//
// Uncertain points (marked UNCERTAIN at the use site; chef to fix if the
// compiler disagrees):
//   - VelopackLocator.Current static accessor shape after VelopackApp.Run().
//   - IUpdateSource living in the Velopack.Sources namespace.
//   - SemanticVersion.ToString() formatting ("1.1.0").
//   - ApplyUpdatesAndExit never returning (process exits inside the call).
//   - Locator Channel/AppId being populated when run from a packed AppImage.

using System.Diagnostics;
using System.Text.Json;
using Avalonia;
using Velopack;
using Velopack.Locators;
using Velopack.Sources;

namespace UpdateSpike;

public static class Program
{
    [STAThread]
    public static int Main(string[] args)
    {
        // Velopack hook handling must be the first code in Main (documented
        // contract): during install/update Velopack relaunches this binary
        // with hook arguments and expects it to exit from inside Run().
        // Auto-apply is disabled so this spike applies updates only on an
        // explicit GUI click or --update run; headless timings stay
        // deterministic and a pending download cannot surprise the script.
        VelopackApp.Build().SetAutoApplyOnStartup(false).Run();

        var meta = AppMeta.Resolve(args);
        MetaHolder.Current = meta;
        meta.EnsureConfigDir();

        string? mode = args.Contains("--check") ? "check"
            : args.Contains("--update") ? "update"
            : args.Contains("--version") ? "version"
            : null;

        if (mode is not null)
            return Headless.RunAsync(meta, mode).GetAwaiter().GetResult();

        AppBuilder.Configure<App>()
            .UsePlatformDetect()
            .WithInterFont()
            .StartWithClassicDesktopLifetime(args);
        return 0;
    }
}

/// <summary>Side channel handing the resolved metadata to the Avalonia window.</summary>
public static class MetaHolder
{
    public static AppMeta? Current { get; set; }
}

public sealed class AppMeta
{
    public required string AppId { get; init; }
    public required string Channel { get; init; }
    public required bool ChannelExplicit { get; init; }
    public string? Feed { get; init; }
    public required string VersionText { get; init; }
    public required string AssemblyVersion { get; init; }
    public string? VelopackVersion { get; init; }
    public bool IsInstalledGuess { get; init; }
    public required string ConfigDir { get; init; }

    public static AppMeta Resolve(string[] args)
    {
        // Channel sources, in order: ROWL_UPDATE_CHANNEL environment variable,
        // the channel embedded by `vpk pack --channel`, compile-time fallback.
        // The brief allows either a compile constant or the vpk channel; this
        // spike uses the vpk channel as primary so one publish output serves
        // both slots.
        // UNCERTAIN: VelopackLocator.Current is documented to exist after
        // VelopackApp.Run(); wrapped so a shape mismatch falls back instead
        // of crashing startup.
        IVelopackLocator? locator = null;
        try { locator = VelopackLocator.Current; } catch { locator = null; }

        string? envChannel = Environment.GetEnvironmentVariable("ROWL_UPDATE_CHANNEL");
        bool explicitChannel = !string.IsNullOrWhiteSpace(envChannel);
        string channel = !string.IsNullOrWhiteSpace(envChannel)
            ? envChannel!
            : locator?.Channel ?? "stable";

        string appId = locator?.AppId
            ?? (channel == "beta" ? "RowlEditor.Beta" : "RowlEditor");

        var asm = typeof(Program).Assembly.GetName().Version;
        string assemblyVersion = asm is null
            ? "0.0.0"
            : $"{asm.Major}.{asm.Minor}.{Math.Max(asm.Build, 0)}";

        // UNCERTAIN: SemanticVersion.ToString() is assumed to render "1.1.0".
        string? velopackVersion = locator?.CurrentlyInstalledVersion?.ToString();

        string? feed = null;
        for (int i = 0; i + 1 < args.Length; i++)
            if (args[i] == "--feed") feed = args[i + 1];
        feed ??= Environment.GetEnvironmentVariable("ROWL_UPDATE_FEED");
        if (string.IsNullOrWhiteSpace(feed)) feed = null;

        // Two-slot rule: settings live per channel under XDG_CONFIG_HOME,
        // never inside the AppImage (which updates replace atomically), so
        // updating one slot cannot touch the other slot's settings.
        string xdg = Environment.GetEnvironmentVariable("XDG_CONFIG_HOME") ?? "";
        string configBase = xdg.Length > 0
            ? xdg
            : Path.Combine(
                Environment.GetFolderPath(Environment.SpecialFolder.UserProfile),
                ".config");
        string configDir = Path.Combine(configBase, "rowl-editor", channel);

        return new AppMeta
        {
            AppId = appId,
            Channel = channel,
            ChannelExplicit = explicitChannel,
            Feed = feed,
            VelopackVersion = velopackVersion,
            AssemblyVersion = assemblyVersion,
            VersionText = velopackVersion ?? assemblyVersion,
            IsInstalledGuess = locator?.CurrentlyInstalledVersion is not null,
            ConfigDir = configDir,
        };
    }

    public void EnsureConfigDir()
    {
        Directory.CreateDirectory(ConfigDir);
        string settings = Path.Combine(ConfigDir, "settings.json");
        if (!File.Exists(settings))
        {
            var payload = new Dictionary<string, object?>
            {
                ["appId"] = AppId,
                ["channel"] = Channel,
                ["version"] = VersionText,
                ["feed"] = Feed,
                ["note"] = "K39 spike: kanal basina ayri ayar klasoru",
            };
            File.WriteAllText(settings, JsonSerializer.Serialize(payload));
        }
    }

    public UpdateManager CreateManager()
    {
        if (Feed is null)
            throw new InvalidOperationException(
                "Güncelleme kaynağı yok: ROWL_UPDATE_FEED ortam değişkenini ya da --feed <klasör|URL> argümanını verin.");

        // UNCERTAIN (low risk): SimpleWebSource(string) and
        // SimpleFileSource(DirectoryInfo) are the documented 1.2.161 sources;
        // IUpdateSource is assumed to live in Velopack.Sources.
        IUpdateSource source = Feed.StartsWith("http://", StringComparison.OrdinalIgnoreCase)
            || Feed.StartsWith("https://", StringComparison.OrdinalIgnoreCase)
                ? new SimpleWebSource(Feed)
                : new SimpleFileSource(new DirectoryInfo(Feed));

        var options = new UpdateOptions();
        // Only force the channel when it came from the environment; otherwise
        // Velopack uses the channel the release was packed with.
        if (ChannelExplicit) options.ExplicitChannel = Channel;
        return new UpdateManager(source, options);
    }
}

public static class Headless
{
    private static Dictionary<string, object?> Base(AppMeta meta, string mode) => new()
    {
        ["mode"] = mode,
        ["appId"] = meta.AppId,
        ["channel"] = meta.Channel,
        ["version"] = meta.VersionText,
        ["assemblyVersion"] = meta.AssemblyVersion,
        ["velopackVersion"] = meta.VelopackVersion,
        ["isInstalled"] = meta.IsInstalledGuess,
        ["feed"] = meta.Feed,
        ["configDir"] = meta.ConfigDir,
    };

    private static void Print(Dictionary<string, object?> payload)
    {
        Console.WriteLine(JsonSerializer.Serialize(payload));
        Console.Out.Flush();
    }

    public static async Task<int> RunAsync(AppMeta meta, string mode)
    {
        var total = Stopwatch.StartNew();
        var payload = Base(meta, mode);
        try
        {
            if (mode == "version")
            {
                payload["status"] = "ok";
                payload["totalMs"] = total.Elapsed.TotalMilliseconds;
                Print(payload);
                return 0;
            }

            UpdateManager mgr = meta.CreateManager();
            // Authoritative install flag from Velopack itself (the locator
            // guess in Base() is only a fallback for --version).
            payload["isInstalled"] = mgr.IsInstalled;

            var checkSw = Stopwatch.StartNew();
            UpdateInfo? info = await mgr.CheckForUpdatesAsync();
            payload["checkMs"] = checkSw.Elapsed.TotalMilliseconds;

            if (info is null)
            {
                payload["status"] = "up-to-date";
                payload["updateAvailable"] = false;
                payload["totalMs"] = total.Elapsed.TotalMilliseconds;
                Print(payload);
                return 0;
            }

            payload["updateAvailable"] = true;
            payload["targetVersion"] = info.TargetFullRelease.Version.ToString();
            payload["targetFileName"] = info.TargetFullRelease.FileName;
            payload["fullSizeBytes"] = info.TargetFullRelease.Size;
            payload["deltaCount"] = info.DeltasToTarget.Length;
            payload["deltaSizeBytes"] = info.DeltasToTarget.Sum(d => d.Size);
            payload["isDowngrade"] = info.IsDowngrade;

            if (mode == "check")
            {
                payload["status"] = "update-available";
                payload["totalMs"] = total.Elapsed.TotalMilliseconds;
                Print(payload);
                return 0;
            }

            // mode == "update": download, then apply WITHOUT restart.
            var dlSw = Stopwatch.StartNew();
            await mgr.DownloadUpdatesAsync(info, _ => { });
            payload["downloadMs"] = dlSw.Elapsed.TotalMilliseconds;
            payload["status"] = "applying";
            payload["totalMs"] = total.Elapsed.TotalMilliseconds;
            // Printed (and flushed) BEFORE applying, see below.
            Print(payload);

            // UNCERTAIN: ApplyUpdatesAndExit is documented to exit the current
            // process immediately while the updater replaces the AppImage, so
            // it may never return. run.sh therefore treats the installed
            // version afterwards -- not this process -- as ground truth.
            mgr.ApplyUpdatesAndExit(info.TargetFullRelease);

            payload["status"] = "apply-returned";
            payload["totalMs"] = total.Elapsed.TotalMilliseconds;
            Print(payload);
            return 0;
        }
        catch (Exception ex)
        {
            // ChecksumFailedException / NotInstalledException /
            // AcquireLockFailedException all land here; the concrete type
            // name is reported without depending on the exception namespace.
            payload["status"] = "error";
            payload["errorType"] = ex.GetType().Name;
            payload["error"] = ex.Message;
            payload["totalMs"] = total.Elapsed.TotalMilliseconds;
            Print(payload);
            return 1;
        }
    }
}
