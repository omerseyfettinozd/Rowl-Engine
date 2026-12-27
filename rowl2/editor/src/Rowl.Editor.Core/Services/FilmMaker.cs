// SPDX-License-Identifier: FSL-1.1-MIT
using System.ComponentModel;
using System.Diagnostics;
using System.Text;
using System.Text.RegularExpressions;

namespace Rowl.Editor.Core.Services;

/// <param name="File">What can go into the project; null if there is none.</param>
/// <param name="Reason">Why there is none, in words.</param>
public sealed record FilmAnswer(string? File, string? Reason);

/// <summary>
/// Makes the kind of video that every device can play out of any other one: AV1 and Opus in WebM. That is
/// done by the program ffmpeg of the author, which is no part of the editor. What it makes lives as long as this.
/// </summary>
public sealed partial class FilmMaker : IDisposable
{
    /// <summary>Longer or higher pictures are made smaller. Whoever wants them brings a WebM file of their own.</summary>
    private const int Wide = 1920;
    private const int Most = 60;

    /// <summary>The usual endings of files with pictures that move.</summary>
    public static readonly IReadOnlyList<string> Endings =
        [".webm", ".mp4", ".mov", ".mkv", ".m4v", ".avi", ".ogv", ".wmv", ".mpg", ".mpeg", ".gif"];

    private string? folder;
    private int made;

    /// <summary>Something else than a video is ready as it is, and so is a video that the engine can play.</summary>
    public async Task<FilmAnswer> ReadyAsync(string file, Action<string>? tell = null)
    {
        if (!Endings.Contains(Path.GetExtension(file).ToLowerInvariant()) || IsReady(file))
        {
            return new(file, null);
        }
        if (Program() is not { } program)
        {
            return new(null, Words.Get(OperatingSystem.IsAndroid() || OperatingSystem.IsIOS() ? "Film.OnComputer" : "Film.NoProgram"));
        }
        var name = Path.GetFileName(file);
        tell?.Invoke(Words.Get("Film.Making", name, 0));
        try
        {
            // Without a place to write to it only tells what is in the file, and calls that an error.
            var about = (await RunAsync(program, ["-hide_banner", "-i", file], null)).Said;
            if (!about.Contains("Video:", StringComparison.Ordinal))
            {
                return new(null, Words.Get("Film.Broken"));
            }
            var encoders = (await RunAsync(program, ["-hide_banner", "-encoders"], null)).Said;
            if (Encoder(encoders) is not { } encoder)
            {
                return new(null, Words.Get("Film.OldProgram"));
            }
            folder ??= Directory.CreateTempSubdirectory("rowl-film-").FullName;
            // Its name stays, and two with the same one do not meet.
            var to = Path.Combine(Directory.CreateDirectory(Path.Combine(folder, $"{++made}")).FullName, $"{Path.GetFileNameWithoutExtension(file)}.webm");
            var seconds = Seconds(about);
            var (code, said) = await RunAsync(program, [.. Order(file, about, encoder), to], time =>
            {
                if (seconds > 0)
                {
                    tell?.Invoke(Words.Get("Film.Making", name, (int)Math.Clamp(time / seconds * 100, 0, 99)));
                }
            });
            if (code == 0 && IsReady(to))
            {
                return new(to, null);
            }
            Activity.Note(new IOException(said.Length > 2000 ? said[^2000..] : said));
        }
        catch (Exception error) when (error is IOException or UnauthorizedAccessException or Win32Exception or InvalidOperationException)
        {
            Activity.Note(error);
        }
        return new(null, Words.Get("Film.Broken"));
    }

    /// <summary>What a program is to do with a video. Behind clear places something is seen, so how solid the picture is comes below it.</summary>
    private static IEnumerable<string> Order(string file, string about, IReadOnlyList<string> encoder)
    {
        var picture = about.Split('\n').First(line => line.Contains("Video:", StringComparison.Ordinal));
        // The usual readers of these two do not know of clear places.
        var marked = AlphaMark().IsMatch(about);
        string? reader = !marked ? null : picture.Contains("vp9", StringComparison.Ordinal) ? "libvpx-vp9" : picture.Contains("vp8", StringComparison.Ordinal) ? "libvpx" : null;
        var isClear = reader is not null || Clear().IsMatch(picture) || picture.Contains("Video: gif", StringComparison.Ordinal);
        // Both sides are even, and nothing becomes larger.
        var size = $"fps='min(source_fps,{Most})',scale='trunc(min(1,min({Wide}/iw,{Wide}/ih))*iw/2)*2':'trunc(min(1,min({Wide}/iw,{Wide}/ih))*ih/2)*2'";
        const string Colors = "scale=out_color_matrix=bt709:out_range=tv,format=yuv420p,setsar=1";
        var filter = isClear
            ? $"[0:v:0]{size},format=rgba,split[a][b];[b]alphaextract,format=gbrp,format=rgba[c];[a]format=rgb0,format=rgba[d];[d][c]vstack,{Colors}[v]"
            : $"[0:v:0]{size},{Colors}[v]";
        return
        [
            "-hide_banner", "-nostdin", "-y", "-progress", "pipe:1", "-nostats",
            .. reader is null ? Array.Empty<string>() : ["-c:v", reader],
            "-i", file, "-filter_complex", filter, "-map", "[v]", "-map", "0:a:0?", "-sn", "-dn", "-map_metadata", "-1", "-map_chapters", "-1",
            .. encoder, "-pix_fmt", "yuv420p", "-g", "60",
            "-color_primaries", "bt709", "-color_trc", "bt709", "-colorspace", "bt709", "-color_range", "tv",
            "-c:a", "libopus", "-ac", "2", "-b:a", "128k",
            .. isClear ? ["-metadata", "ROWL_ALPHA=below"] : Array.Empty<string>(),
            "-f", "webm",
        ];
    }

    /// <summary>The best one that it has.</summary>
    private static IReadOnlyList<string>? Encoder(string all) =>
        all.Contains("libsvtav1", StringComparison.Ordinal) ? ["-c:v", "libsvtav1", "-preset", "6", "-crf", "30", "-svtav1-params", "fast-decode=1:tile-columns=1"]
        : all.Contains("libaom-av1", StringComparison.Ordinal) ? ["-c:v", "libaom-av1", "-crf", "30", "-b:v", "0", "-cpu-used", "6", "-row-mt", "1", "-tile-columns", "1"]
        : all.Contains("librav1e", StringComparison.Ordinal) ? ["-c:v", "librav1e", "-qp", "100", "-speed", "8"]
        : null;

    /// <summary>The engine looks at the same; it has the last word.</summary>
    private static bool IsReady(string file)
    {
        try
        {
            using var stream = File.OpenRead(file);
            var bytes = new byte[1 << 16];
            var head = bytes.AsSpan(0, stream.ReadAtLeast(bytes, bytes.Length, throwOnEndOfStream: false));
            if (!head.StartsWith((ReadOnlySpan<byte>)[0x1a, 0x45, 0xdf, 0xa3]) || head.IndexOf("V_AV1"u8) < 0)
            {
                return false;
            }
            return head.IndexOf("A_AAC"u8) < 0 && head.IndexOf("A_AC3"u8) < 0 && head.IndexOf("A_EAC3"u8) < 0
                && head.IndexOf("A_DTS"u8) < 0 && head.IndexOf("A_PCM"u8) < 0 && head.IndexOf("A_MPEG"u8) < 0;
        }
        catch (Exception error) when (error is IOException or UnauthorizedAccessException)
        {
            // Whoever takes it tells what is wrong.
            return true;
        }
    }

    /// <summary>Where the program is, beside the editor or among those of the computer.</summary>
    private static string? Program()
    {
        if (OperatingSystem.IsAndroid() || OperatingSystem.IsIOS())
        {
            return null;
        }
        var name = OperatingSystem.IsWindows() ? "ffmpeg.exe" : "ffmpeg";
        // Programs that are opened from a desktop do not know these two on every computer.
        IEnumerable<string> usual = OperatingSystem.IsMacOS() ? ["/opt/homebrew/bin", "/usr/local/bin"] : [];
        var places = (Environment.GetEnvironmentVariable("PATH") ?? "").Split(Path.PathSeparator, StringSplitOptions.RemoveEmptyEntries);
        return places.Prepend(AppContext.BaseDirectory).Concat(usual).Where(Path.IsPathFullyQualified).Select(place => Path.Combine(place, name)).FirstOrDefault(File.Exists);
    }

    private static async Task<(int Code, string Said)> RunAsync(string program, IEnumerable<string> order, Action<double>? reached)
    {
        var start = new ProcessStartInfo(program)
        {
            RedirectStandardOutput = true,
            RedirectStandardError = true,
            StandardOutputEncoding = Encoding.UTF8,
            StandardErrorEncoding = Encoding.UTF8,
            UseShellExecute = false,
            CreateNoWindow = true,
        };
        foreach (var word in order)
        {
            start.ArgumentList.Add(word);
        }
        using var running = Process.Start(start) ?? throw new IOException(program);
        void End(object? sender, EventArgs what) => Kill(running);
        AppDomain.CurrentDomain.ProcessExit += End;
        try
        {
            var errors = running.StandardError.ReadToEndAsync();
            var said = new StringBuilder();
            while (await running.StandardOutput.ReadLineAsync() is { } line)
            {
                if (reached is null)
                {
                    said.AppendLine(line);
                }
                else if (line.StartsWith("out_time_us=", StringComparison.Ordinal) && long.TryParse(line["out_time_us=".Length..], out var time))
                {
                    reached(time / 1e6);
                }
            }
            said.Append(await errors);
            await running.WaitForExitAsync();
            return (running.ExitCode, said.ToString());
        }
        finally
        {
            AppDomain.CurrentDomain.ProcessExit -= End;
        }
    }

    private static void Kill(Process running)
    {
        try
        {
            running.Kill();
        }
        catch (Exception error) when (error is InvalidOperationException or Win32Exception)
        {
            // It is over.
        }
    }

    private static double Seconds(string about) =>
        Long().Match(about) is { Success: true } match && TimeSpan.TryParse(match.Groups[1].Value, System.Globalization.CultureInfo.InvariantCulture, out var time) ? time.TotalSeconds : 0;

    [GeneratedRegex(@"Duration: (\d+:\d+:\d+\.\d+)")]
    private static partial Regex Long();

    [GeneratedRegex(@"alpha_mode\s*: 1", RegexOptions.IgnoreCase)]
    private static partial Regex AlphaMark();

    /// <summary>The names of the ways to write colors that have clear places.</summary>
    [GeneratedRegex(@"\b(yuva\w+|rgba\w*|bgra\w*|argb|abgr|gbrap\w*|ya8|ya16\w*|ayuv\w*)\b")]
    private static partial Regex Clear();

    public void Dispose()
    {
        try
        {
            if (folder is not null)
            {
                Directory.Delete(folder, recursive: true);
            }
        }
        catch (Exception error) when (error is IOException or UnauthorizedAccessException)
        {
            // The system empties that place.
        }
    }
}
