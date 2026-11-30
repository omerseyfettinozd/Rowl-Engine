using System.Diagnostics;
using System.Text.Json.Nodes;
using Avalonia;
using Avalonia.Controls;
using Avalonia.Input;
using Avalonia.Media;
using Avalonia.Rendering.Composition;
using Avalonia.Rendering.SceneGraph;
using Avalonia.Threading;

namespace K41;

/// Birleştiricinin bu kontrolü gerçekten çizdiği anı (çizim iş parçacığında) yakalar.
internal sealed class DrawProbe : Control
{
    private TaskCompletionSource<long>? _next;

    public Task<long> Arm()
    {
        _next = new TaskCompletionSource<long>(TaskCreationOptions.RunContinuationsAsynchronously);
        InvalidateVisual();
        return _next.Task;
    }

    public override void Render(DrawingContext context)
    {
        if (_next is { } tcs) context.Custom(new Op(new Rect(Bounds.Size), tcs));
        _next = null;
    }

    private sealed class Op(Rect bounds, TaskCompletionSource<long> tcs) : ICustomDrawOperation
    {
        public Rect Bounds => bounds;
        public bool HitTest(Point p) => false;
        public bool Equals(ICustomDrawOperation? other) => false;
        public void Render(ImmediateDrawingContext context) => tcs.TrySetResult(Stopwatch.GetTimestamp());
        public void Dispose() { }
    }
}

/// Ölçüm yolu PR #25'teki Bench.cs ile aynı: girdinin uygulamaya verildiği andan,
/// birleştiricinin o kareyi çizdiğini bildirdiği ana kadar; her ölçüm kare başından başlar.
public static class Bench
{
    const int Keys = 100, Scrolls = 300;

    static Task NextFrame(TopLevel top)
    {
        var tcs = new TaskCompletionSource<TimeSpan>();
        top.RequestAnimationFrame(t => tcs.SetResult(t));
        return tcs.Task;
    }

    public static async Task Presented(Visual visual)
    {
        await Dispatcher.UIThread.InvokeAsync(() => { }, DispatcherPriority.Loaded);
        var compositor = ElementComposition.GetElementVisual(visual)!.Compositor;
        await compositor.RequestCompositionBatchCommitAsync().Rendered;
    }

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

    public static async Task Run(ITextView view, TopLevel top, Control root, Panel bar, double inProcess)
    {
        var uiThread = new List<double>();
        var draw = new List<double>();
        var drawProbe = new DrawProbe { Width = 4, Height = 4 };
        var report = new JsonObject
        {
            ["candidate"] = Config.Get("mode") ?? "textbox",
            ["chars"] = view.Text.Length,
            ["screen_points"] = new JsonArray(top.ClientSize.Width, top.ClientSize.Height),
            ["pixels_per_point"] = top.RenderScaling,
            ["first_frame_in_process_ms"] = inProcess,
        };

        async Task Settle() { for (var i = 0; i < 20; i++) await NextFrame(top); }
        async Task Gap() { for (var i = 0; i < 3; i++) await NextFrame(top); }
        async Task<double> Measure(Action action)
        {
            await Gap();
            await NextFrame(top);
            var t = Stopwatch.GetTimestamp();
            action();
            var drawn = drawProbe.Arm();
            await Dispatcher.UIThread.InvokeAsync(() => { }, DispatcherPriority.Loaded);
            uiThread.Add(Stopwatch.GetElapsedTime(t).TotalMilliseconds);
            await Presented(root);
            var total = Stopwatch.GetElapsedTime(t).TotalMilliseconds;
            draw.Add(Stopwatch.GetElapsedTime(t, await drawn).TotalMilliseconds);
            return total;
        }
        void Phase(string name, List<double> total)
        {
            report[name + "_ms"] = Stat(total);
            report[name + "_ui_ms"] = Stat(uiThread);
            report[name + "_draw_ms"] = Stat(draw);
            uiThread.Clear();
            draw.Clear();
        }

        bar.Children.Add(drawProbe);
        var probe = new TextBlock { Text = "0" };
        bar.Children.Add(probe);
        for (var i = 0; i < 60; i++) await NextFrame(top);
        var baseline = new List<double>();
        for (var n = 0; n < 60; n++)
        {
            var text = n.ToString();
            baseline.Add(await Measure(() => probe.Text = text));
        }
        Phase("baseline", baseline);

        // "key": PR #25 ile aynı yer (8. karakter). "key_mid": metnin ortası.
        foreach (var (name, offset) in new[] { ("key", 8), ("key_mid", view.Text.Length / 2) })
        {
            var at = offset;
            if (char.IsLowSurrogate(view.Text[at])) at++;
            var target = await view.Place(at);
            await Settle();
            var before = view.Text.Length;
            var key = new List<double>();
            for (var n = 0; n < Keys; n++)
            {
                key.Add(await Measure(() => target.RaiseEvent(
                    new TextInputEventArgs { RoutedEvent = InputElement.TextInputEvent, Text = "ğ" })));
            }
            Phase(name, key);
            report[name + "_typed"] = view.Text.Length - before;
        }

        await view.Place(0);
        await Settle();
        var viewer = view.Scroller;
        var scroll = new List<double>();
        TimeSpan? last = null;
        for (var n = 0; n < Scrolls; n++)
        {
            var phase = n / 150.0 % 1.0;
            var f = n < 150 ? phase * 0.95 : (1.0 - phase) * 0.95;
            viewer.Offset = new Vector(0, f * viewer.Extent.Height);
            await NextFrame(top);
            var now = Stopwatch.GetElapsedTime(0);
            if (last is { } l) scroll.Add((now - l).TotalMilliseconds);
            last = now;
        }
        report["scroll_frame_ms"] = Stat(scroll);
        report["scroll_extent"] = viewer.Extent.Height;
        report["rss_kb"] = Kb("VmRSS:");
        report["rss_peak_kb"] = Kb("VmHWM:");

        var json = report.ToJsonString();
        if (Config.Get("out") is { } path) File.WriteAllText(path, json);
        else Console.WriteLine("K41_REPORT " + json);
        Config.Report?.Invoke(json);
    }
}
