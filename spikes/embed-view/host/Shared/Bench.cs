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

    public static async Task Run(int width, int height, double seconds, Action<string> report, TopLevel topLevel)
    {
        var view = new CopySceneView((uint)width, (uint)height);

        // Pencere içeriğini view yap (App.cs zaten yapıyor, ama güvenlik için)
        // Isınma: 2 saniye
        var warmupEnd = Stopwatch.GetTimestamp() + (long)(2.0 * Stopwatch.Frequency);
        while (Stopwatch.GetTimestamp() < warmupEnd)
        {
            await NextFrame(topLevel);
        }

        // GC sıfırla
        GC.Collect();
        GC.WaitForPendingFinalizers();
        GC.Collect();
        var gc0Start = GetGcCount(0);
        var gc1Start = GetGcCount(1);
        var gc2Start = GetGcCount(2);
        var allocStart = GC.GetTotalAllocatedBytes();

        // Ölçüm listeleri
        var frameTimes = new List<double>();
        var renderMs = new List<double>();
        var readbackMs = new List<double>();
        var csMs = new List<double>();
        var latencies = new List<double>();

        var measureEnd = Stopwatch.GetTimestamp() + (long)(seconds * Stopwatch.Frequency);
        var lastMarkerChange = Stopwatch.GetTimestamp();
        var markerToggle = false;

        // Composition GPU Interop sorgula (Avalonia 12) - argümansız ValueTask döner
        string gpuInteropImages = "yok";
        string gpuInteropSemaphores = "yok";
        try
        {
            var visual = ElementComposition.GetElementVisual(view);
            var compositor = visual.Compositor;
            var interop = await compositor.TryGetCompositionGpuInterop();
            if (interop is not null)
            {
                gpuInteropImages = string.Join(",", interop.SupportedImageHandleTypes ?? new[] { "yok" });
                gpuInteropSemaphores = string.Join(",", interop.SupportedSemaphoreTypes ?? new[] { "yok" });
            }
        }
        catch { /* yok say */ }

        // Adapter info
        var adapterInfo = Bridge.GetAdapterInfo();

        while (Stopwatch.GetTimestamp() < measureEnd)
        {
            var frameStart = Stopwatch.GetTimestamp();
            await NextFrame(topLevel);
            var frameEnd = Stopwatch.GetTimestamp();
            
            var frameMs = (frameEnd - frameStart) * 1000.0 / Stopwatch.Frequency;
            frameTimes.Add(frameMs);

            // Rust zamanlamaları (CopySceneView.LastTimings'tan al)
            var timings = view.LastTimings;
            renderMs.Add(timings.RenderMs);
            readbackMs.Add(timings.ReadbackMs);

            // Her 250 ms'de marker_x değiştir + gecikme ölç
            var now = Stopwatch.GetTimestamp();
            if ((now - lastMarkerChange) * 1000.0 / Stopwatch.Frequency >= 250)
            {
                var setFieldTime = Stopwatch.GetTimestamp();
                markerToggle = !markerToggle;
                view.SetMarker(markerToggle ? 0.2f : 0.8f);
                // Gecikme = set_field anı → o değişikliği içeren karenin bitmap'e yazılıp
                // sonraki RequestAnimationFrame geri çağrısının geldiği an (sunum zamanı yaklaşığı).
                // Bu basit yaklaşımda: bir sonraki frame callback'inde ölçeriz.
                // Daha doğru için CopySceneView'de event/TaskCompletionSource kullanılır.
                // Şimdilik basit yaklaşım: next frame'de latency kaydet.
                var latencyTask = NextFrame(topLevel).ContinueWith(t => 
                {
                    var latencyMs = (Stopwatch.GetTimestamp() - setFieldTime) * 1000.0 / Stopwatch.Frequency;
                    latencies.Add(latencyMs);
                });
                lastMarkerChange = now;
            }
        }

        // Sonuçları topla
        var gc0 = GetGcCount(0) - gc0Start;
        var gc1 = GetGcCount(1) - gc1Start;
        var gc2 = GetGcCount(2) - gc2Start;
        var allocBytes = GC.GetTotalAllocatedBytes() - allocStart;

        var reportObj = new JsonObject
        {
            ["mode"] = "copy",
            ["width"] = width,
            ["height"] = height,
            ["frames"] = frameTimes.Count,
            ["frame_ms"] = Stat(frameTimes),
            ["render_ms"] = Stat(renderMs),
            ["readback_ms"] = Stat(readbackMs),
            ["cs_ms"] = Stat(csMs),
            ["latency_ms"] = Stat(latencies),
            ["gc"] = new JsonObject
            {
                ["gen0"] = gc0,
                ["gen1"] = gc1,
                ["gen2"] = gc2
            },
            ["alloc_bytes"] = allocBytes,
            ["gpu_interop"] = new JsonObject
            {
                ["images"] = gpuInteropImages,
                ["semaphores"] = gpuInteropSemaphores
            },
            ["adapter"] = adapterInfo
        };

        var json = reportObj.ToJsonString();
        report($"K24_REPORT {json}");
    }
}
