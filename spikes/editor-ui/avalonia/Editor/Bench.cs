using System.Diagnostics;
using System.Text.Json.Nodes;
using Avalonia;
using Avalonia.Controls;
using Avalonia.Input;
using Avalonia.Media;
using Avalonia.Rendering.SceneGraph;
using Avalonia.Rendering.Composition;
using Avalonia.Threading;
using Avalonia.VisualTree;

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

/// egui tarafındaki bench.rs ile aynı adımlar ve sayılar.
/// Gecikme: girdinin uygulamaya verildiği andan, birleştiricinin o kareyi çizdiği ana kadar.
public static class Bench
{
    const int Selects = 60, Keys = 100, Fields = 100, Scrolls = 300, Undos = 40;

    static Task NextFrame(TopLevel top)
    {
        var tcs = new TaskCompletionSource<TimeSpan>();
        top.RequestAnimationFrame(t => tcs.SetResult(t));
        return tcs.Task;
    }

    static async Task Presented(Visual visual)
    {
        // Yerleşim ve çizim kuyruğu boşalsın, sonra birleştirici partisi ekrana çizilsin.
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

    public static async Task<double?> FirstFrame(Visual root)
    {
        await Presented(root);
        var t0 = Config.Get("t0_ns");
        double? fromExec = t0 is null ? null : ((DateTime.UtcNow - DateTime.UnixEpoch).Ticks * 100 - long.Parse(t0)) / 1e6;
        Log.Event("rowl.editor", "frame.first", ("startup_ms", fromExec));
        return fromExec;
    }

    public static async Task Run(Editor editor, TopLevel top, Control root, Action<string> showPanel, double? firstFrame, double inProcess)
    {
        var select = new List<double>();
        var key = new List<double>();
        var field = new List<double>();
        var undo = new List<double>();
        var scroll = new List<double>();
        var bridge = new List<double>();
        var uiThread = new List<double>();
        // Taban: tek satırlık bir yazıyı değiştirip aynı yolla ölçmek (ölçüm hattının en azı).
        var baseline = new List<double>();
        var probe = new TextBlock { Text = "0", IsHitTestVisible = false };
        var ui = new Dictionary<string, JsonNode?>();
        // Girdiden çizim iş parçacığının yeni kareyi çizmesine kadar.
        var draw = new List<double>();
        var drawn_ = new Dictionary<string, JsonNode?>();
        var drawProbe = new DrawProbe { Width = 4, Height = 4 };
        void Phase(string name) { ui[name] = Stat(uiThread); uiThread.Clear(); drawn_[name] = Stat(draw); draw.Clear(); }
        editor.Hierarchy.OpenAll();
        async Task Settle() { for (var i = 0; i < 20; i++) await NextFrame(top); }
        async Task Gap() { for (var i = 0; i < 3; i++) await NextFrame(top); }
        async Task<double> Measure(Action action)
        {
            await Gap();
            // Ölçüm kare başından başlar (egui ile aynı faz).
            await NextFrame(top);
            var t = Stopwatch.GetTimestamp();
            action();
            var drawn = drawProbe.Parent is null ? null : drawProbe.Arm();
            await Dispatcher.UIThread.InvokeAsync(() => { }, DispatcherPriority.Loaded);
            uiThread.Add(Stopwatch.GetElapsedTime(t).TotalMilliseconds);
            await Presented(root);
            var total = Stopwatch.GetElapsedTime(t).TotalMilliseconds;
            if (drawn is not null) draw.Add(Stopwatch.GetElapsedTime(t, await drawn).TotalMilliseconds);
            return total;
        }

        for (var i = 0; i < 60; i++) await NextFrame(top);

        if (root is DockPanel { Children: [StackPanel bar, ..] })
        {
            bar.Children.Add(probe);
            bar.Children.Add(drawProbe);
            for (var n = 0; n < 60; n++)
            {
                var text = n.ToString();
                baseline.Add(await Measure(() => probe.Text = text));
            }
            Phase("baseline");
        }

        showPanel("Inspector");
        await Settle();
        for (var n = 0; n < Selects; n++)
        {
            var target = (n * 37 + 1) % 50;
            select.Add(await Measure(() => editor.Doc.Select(target)));
        }

        Phase("select");
        showPanel("Text");
        await Settle();
        editor.Text.Box.Focus();
        editor.Text.Box.CaretIndex = 8;
        await Settle();
        for (var n = 0; n < Keys; n++)
        {
            key.Add(await Measure(() => editor.Text.Box.RaiseEvent(
                new TextInputEventArgs { RoutedEvent = InputElement.TextInputEvent, Text = "ğ" })));
        }

        Phase("key");
        showPanel("Scene");
        await Settle();
        for (var n = 0; n < Fields; n++)
        {
            var x = 100 + n * 15;
            field.Add(await Measure(() => editor.Doc.Set("char_x", JsonValue.Create((double)x))));
            bridge.Add(editor.Scene.LastRenderMs);
        }

        Phase("field");
        await Settle();
        for (var n = 0; n < Undos; n++)
        {
            var even = n % 2 == 0;
            undo.Add(await Measure(() => { if (even) editor.Doc.Undo(); else editor.Doc.Redo(); }));
        }

        showPanel("Hierarchy");
        await Settle();
        var viewer = editor.Hierarchy.List.GetVisualDescendants().OfType<ScrollViewer>().First();
        TimeSpan? last = null;
        for (var n = 0; n < Scrolls; n++)
        {
            var phase = n / 150.0 % 1.0;
            var f = n < 150 ? phase * 0.95 : (1.0 - phase) * 0.95;
            viewer.Offset = new Vector(0, f * viewer.Extent.Height);
            var tcs = new TaskCompletionSource<TimeSpan>();
            top.RequestAnimationFrame(t => tcs.SetResult(t));
            await tcs.Task;
            var now = Stopwatch.GetElapsedTime(0);
            if (last is { } l) scroll.Add((now - l).TotalMilliseconds);
            last = now;
        }

        var report = new JsonObject
        {
            ["candidate"] = "avalonia",
            ["screen_points"] = new JsonArray(top.ClientSize.Width, top.ClientSize.Height),
            ["pixels_per_point"] = top.RenderScaling,
            ["first_frame_in_process_ms"] = inProcess,
            ["first_frame_from_exec_ms"] = firstFrame,
            ["select_ms"] = Stat(select),
            ["key_ms"] = Stat(key),
            ["field_to_scene_ms"] = Stat(field),
            ["undo_ms"] = Stat(undo),
            ["scroll_frame_ms"] = Stat(scroll),
            ["bridge_render_ms"] = Stat(bridge),
            ["baseline_ms"] = Stat(baseline),
            ["ui_thread_ms"] = new JsonObject(ui),
            ["draw_ms"] = new JsonObject(drawn_),
            ["rss_kb"] = Kb("VmRSS:"),
            ["rss_peak_kb"] = Kb("VmHWM:"),
        }.ToJsonString();
        if (Config.Get("out") is { } path) File.WriteAllText(path, report);
        else Console.WriteLine("K41_REPORT " + report);
        Config.Report?.Invoke(report);
    }
}
