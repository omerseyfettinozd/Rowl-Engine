using System.Diagnostics;
using System.Text.Json.Nodes;
using Avalonia.Controls;

namespace K41;

/// Android'in yerel EditText denetimi gibi platform metin düzenleyicisi sözleşmesi.
public interface INativeText
{
    Control Root { get; }
    string Text { get; }
    Task Place(int offset);
    Task<(double total, double draw)> Type(string s);
    Task<double> ScrollFrame(double fraction);
    Task NextFrame();
}

/// Yerel metin denetimi için Choreographer ve çizim tabanlı ölçüm.
public static class NativeBench
{
    const int Keys = 100, Scrolls = 300;

    static JsonNode? Stat(List<double> v)
    {
        if (v.Count == 0) return null;
        var s = v.Order().ToList();
        double P(double q) => Math.Round(s[(int)Math.Round((s.Count - 1) * q)], 2);
        return new JsonObject { ["n"] = s.Count, ["median"] = P(0.5), ["p99"] = P(0.99), ["max"] = P(1) };
    }

    static long? Kb(string key)
    {
        var line = File.ReadLines("/proc/self/status").FirstOrDefault(l => l.StartsWith(key));
        return line is null ? null : long.Parse(line.Split(' ', StringSplitOptions.RemoveEmptyEntries)[1]);
    }

    public static async Task Run(INativeText view, double inProcess)
    {
        var report = new JsonObject
        {
            ["candidate"] = "native",
            ["chars"] = view.Text.Length,
            ["first_frame_in_process_ms"] = inProcess,
        };

        async Task Settle() { for (var i = 0; i < 20; i++) await view.NextFrame(); }
        async Task Gap() { for (var i = 0; i < 3; i++) await view.NextFrame(); }

        for (var i = 0; i < 60; i++) await view.NextFrame();

        // "key": 8. karakter; "key_mid": metnin ortası.
        foreach (var (name, offset) in new[] { ("key", 8), ("key_mid", view.Text.Length / 2) })
        {
            var at = Math.Min(offset, view.Text.Length);
            if (at < view.Text.Length && char.IsLowSurrogate(view.Text[at])) at++;
            await view.Place(at);
            await Settle();

            var before = view.Text.Length;
            var total = new List<double>(Keys);
            var draw = new List<double>(Keys);
            for (var n = 0; n < Keys; n++)
            {
                await Gap();
                var (t, d) = await view.Type("ğ");
                total.Add(t);
                draw.Add(d);
            }

            report[name + "_ms"] = Stat(total);
            report[name + "_draw_ms"] = Stat(draw);
            report[name + "_typed"] = view.Text.Length - before;
        }

        await view.Place(0);
        await Settle();

        var scroll = new List<double>(Scrolls);
        for (var n = 0; n < Scrolls; n++)
        {
            var phase = n / 150.0 % 1.0;
            var f = n < 150 ? phase * 0.95 : (1.0 - phase) * 0.95;
            scroll.Add(await view.ScrollFrame(f));
        }

        report["scroll_frame_ms"] = Stat(scroll);
        report["rss_kb"] = Kb("VmRSS:");
        report["rss_peak_kb"] = Kb("VmHWM:");

        var json = report.ToJsonString();
        Config.Report?.Invoke(json);
        Console.WriteLine("K41_REPORT " + json);
    }
}
