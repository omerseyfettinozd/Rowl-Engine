using System;
using System.Collections.Generic;
using System.Diagnostics;
using System.Linq;
using System.Text.Json.Nodes;
using Avalonia;
using Avalonia.Controls;
using Avalonia.Media;
using Avalonia.Rendering.Composition;
using Avalonia.Threading;

namespace K24;

/// <summary>
/// K24 copy kipi ölçümleri.
/// Çıktı: tek satır JSON "K24_REPORT {...}".
/// </summary>
public static class Bench
{
    private static Task<TimeSpan> NextFrame(TopLevel top)
    {
        var tcs = new TaskCompletionSource<TimeSpan>();
        top.RequestAnimationFrame(t => tcs.SetResult(t));
        return tcs.Task;
    }

    private static JsonNode? Stat(List<double> values)
    {
        if (values.Count == 0) return null;
        var sorted = values.OrderBy(x => x).ToList();
        double P(double q) => Math.Round(sorted[(int)Math.Round((sorted.Count - 1) * q)], 2);
        return new JsonObject
        {
            ["n"] = sorted.Count,
            ["median"] = P(0.5),
            ["p95"] = P(0.95),
            ["p99"] = P(0.99),
            ["max"] = P(1.0)
        };
    }

    private static long GetGcCount(int generation) => GC.CollectionCount(generation);

    /// <summary>
    /// İlk kare sunulduğunda çağrılır (reference projeden).
    /// </summary>
    public static async Task Presented(TopLevel top)
    {
        await Dispatcher.UIThread.InvokeAsync(() => { }, DispatcherPriority.Loaded);
        var compositor = ElementComposition.GetElementVisual(top)!.Compositor;
        await compositor.RequestCompositionBatchCommitAsync().Rendered;
    }

    public static async Task Run(ISceneView view, double seconds, Action<string> report, TopLevel topLevel)
    {
        // Isınma: 2 sn (görünüm kendi RAF döngüsünde çiziyor)
        var warmupEnd = Stopwatch.GetTimestamp() + (long)(2.0 * Stopwatch.Frequency);
        while (Stopwatch.GetTimestamp() < warmupEnd) await Task.Delay(100); // duvar saati; RAF değil (native kipte Avalonia boşta, RAF hemen döner)

        GC.Collect(); GC.WaitForPendingFinalizers(); GC.Collect();
        var gc0Start = GetGcCount(0); var gc1Start = GetGcCount(1); var gc2Start = GetGcCount(2);
        var allocStart = GC.GetTotalAllocatedBytes(true);
        var cpuStart = Process.GetCurrentProcess().TotalProcessorTime;
        var wallStart = Stopwatch.GetTimestamp();

        var frameTimes = new List<double>();
        var renderMs = new List<double>();
        var readbackMs = new List<double>();
        var csMs = new List<double>();
        var latencies = new List<double>();
        var latLock = new object();
        long lastRaf = 0, lastMarker = Stopwatch.GetTimestamp();
        var toggle = false;
        var measuring = true;
        var measureEnd = Stopwatch.GetTimestamp() + (long)(seconds * Stopwatch.Frequency);

        var latVsync = new List<double>();
        view.OnLatency = ms => { lock (latLock) if (measuring) latencies.Add(ms); };
        view.OnLatencyVsync = ms => { lock (latLock) if (measuring) latVsync.Add(ms); };
        view.OnFrame = f =>
        {
            if (!measuring) return;
            if (lastRaf != 0) frameTimes.Add((f.RafTs - lastRaf) * 1000.0 / Stopwatch.Frequency);
            lastRaf = f.RafTs;
            renderMs.Add(f.RenderMs); readbackMs.Add(f.ReadbackMs); csMs.Add(f.CsMs);
            // Her 250 ms'de işareti taşı; değişiklik SONRAKİ karede çizilir.
            if ((f.RafTs - lastMarker) * 1000.0 / Stopwatch.Frequency >= 250)
            {
                toggle = !toggle;
                view.SetMarker(toggle ? 0.2f : 0.8f);
                lastMarker = f.RafTs;
            }
        };

        // GPU paylaşımı desteği (bilgi amaçlı)
        string gpuInteropImages = "yok", gpuInteropSemaphores = "yok";
        try
        {
            var interop = await ElementComposition.GetElementVisual(topLevel)!.Compositor.TryGetCompositionGpuInterop();
            if (interop is not null)
            {
                gpuInteropImages = string.Join(",", interop.SupportedImageHandleTypes);
                gpuInteropSemaphores = string.Join(",", interop.SupportedSemaphoreTypes);
            }
        }
        catch (Exception e) { gpuInteropImages = "hata: " + e.GetType().Name; }
        var adapterInfo = Bridge.GetAdapterInfo();

        while (Stopwatch.GetTimestamp() < measureEnd) await Task.Delay(100);
        measuring = false;
        await Task.Delay(200); // son gecikme ölçümleri gelsin
        view.OnFrame = null; view.OnLatency = null; view.OnLatencyVsync = null;

        var wallMs = (Stopwatch.GetTimestamp() - wallStart) * 1000.0 / Stopwatch.Frequency;
        var cpuMs = (Process.GetCurrentProcess().TotalProcessorTime - cpuStart).TotalMilliseconds;
        List<double> lat, latV; lock (latLock) { lat = new List<double>(latencies); latV = new List<double>(latVsync); }

        var reportObj = new JsonObject
        {
            ["mode"] = view.Mode,
            ["width"] = (int)view.PixelWidth,
            ["height"] = (int)view.PixelHeight,
            ["render_scaling"] = topLevel.RenderScaling,
            ["frames"] = frameTimes.Count,
            ["frame_ms"] = Stat(frameTimes),
            ["render_ms"] = Stat(renderMs),
            ["readback_ms"] = Stat(readbackMs),
            ["cs_ms"] = Stat(csMs),
            ["latency_ms"] = Stat(lat),
            ["latency_vsync_ms"] = Stat(latV),
            ["cpu_pct_one_core"] = Math.Round(100.0 * cpuMs / wallMs, 1),
            ["gc"] = new JsonObject { ["gen0"] = GetGcCount(0) - gc0Start, ["gen1"] = GetGcCount(1) - gc1Start, ["gen2"] = GetGcCount(2) - gc2Start },
            ["alloc_bytes"] = GC.GetTotalAllocatedBytes(true) - allocStart,
            ["gpu_interop"] = new JsonObject { ["images"] = gpuInteropImages, ["semaphores"] = gpuInteropSemaphores },
            ["adapter"] = adapterInfo,
            ["os"] = System.Runtime.InteropServices.RuntimeInformation.OSDescription,
            ["shared_setup"] = SharedSceneView.SetupInfo,
        };
        report($"K24_REPORT {reportObj.ToJsonString()}");
    }
}
