using System;
using System.Collections.Generic;
using System.Diagnostics;
using System.IO;
using System.Linq;
using System.Text.Json;
using System.Threading.Tasks;
using Avalonia;
using Avalonia.Controls;
using Avalonia.Threading;
using Dock.Avalonia.Controls;
using Dock.Model.Controls;
using Dock.Model.Core;
using EditorDockSpike.Docking;

namespace EditorDockSpike.Bench;

/// <summary>
/// --bench: gerçek pencerede otomatik ölçüm. Her karede bir yerleştirme işlemi yapar,
/// sonra çıkar. Sekme taşıma ve düzen yükleme; MoveDocable / Measure / Arrange /
/// görünüm oluşturma fazlarına ayrı ayrı bölünür (ViewCounters anlık görüntüleri),
/// sonuçlar insan satırları artı sonda makinece okunur bir JSON bloğu olarak basılır.
/// Isınma koşuları (kareler ve taşıma/yükleme tekrarları) atılır, örneklere girmez.
/// </summary>
public sealed class BenchRunner
{
    private readonly MainWindow _win;
    private readonly DockControl _dock;
    private readonly RegistryDockFactory _factory;
    private readonly LayoutStore _store;
    private readonly FrameRecorder _frames;

    public BenchRunner(MainWindow win, DockControl dock, RegistryDockFactory factory, LayoutStore store, FrameRecorder frames)
        => (_win, _dock, _factory, _store, _frames) = (win, dock, factory, store, frames);

    private Task NextFrame()
    {
        var tcs = new TaskCompletionSource();
        _win.RequestAnimationFrame(_ => tcs.TrySetResult());
        return tcs.Task;
    }

    private IRootDock Root => (IRootDock)_dock.Layout!;

    private Size DockAvailableSize()
    {
        double w = _dock.Bounds.Width;
        if (w <= 0) w = _win.ClientSize.Width;
        if (w <= 0) w = 1280;
        double h = _dock.Bounds.Height;
        if (h <= 0) h = _win.ClientSize.Height;
        if (h <= 0) h = 720;
        return new Size(w, h);
    }

    private Rect DockArrangeRect() =>
        _dock.Bounds.Width > 0 && _dock.Bounds.Height > 0 ? _dock.Bounds : new Rect(new Point(0, 0), DockAvailableSize());

    // Measure and arrange are timed separately: InvalidateMeasure forces the
    // dock subtree measure-invalid, Measure() then runs only the still-invalid
    // elements (Avalonia skips measure-valid ones); Arrange() likewise runs
    // because the measure pass cleared arrange validity.
    private double MeasureDock() => Samples.Time(() =>
    {
        _dock.InvalidateMeasure();
        _dock.Measure(DockAvailableSize());
    });

    private double ArrangeDock() => Samples.Time(() => _dock.Arrange(DockArrangeRect()));

    private static Dictionary<string, int> CountDelta(IReadOnlyDictionary<string, int> after, IReadOnlyDictionary<string, int> before)
    {
        var delta = new Dictionary<string, int>(StringComparer.Ordinal);
        foreach (var (id, count) in after)
        {
            int change = count - (before.TryGetValue(id, out var old) ? old : 0);
            if (change != 0) delta[id] = change;
        }
        return delta;
    }

    private static void Accumulate(IDictionary<string, int> target, IEnumerable<KeyValuePair<string, int>> delta)
    {
        foreach (var (id, count) in delta)
            target[id] = target.TryGetValue(id, out var old) ? old + count : count;
    }

    private static string FormatCounts(IReadOnlyDictionary<string, int> counts) =>
        counts.Count == 0 ? "yok" : string.Join(", ", counts.OrderBy(kv => kv.Key, StringComparer.Ordinal).Select(kv => $"{kv.Key}={kv.Value}"));

    public async Task RunAsync(double opened, double firstFrame, double sinceProcess)
    {
        try
        {
            for (int i = 0; i < 30; i++) await NextFrame(); // ısınma (atılır)
            ViewCounters.Reset();

            // 1) Boşta kare süresi (graf yeniden çizilmeden).
            _frames.Start();
            for (int i = 0; i < 120; i++) await NextFrame();
            var idle = _frames.Stop();

            // 2) Sekme taşıma: Denetçi her karede sol yuva ↔ orta yuva arasında taşınır.
            // Move, Measure ve Arrange ayrı ölçülür; her fazın içinde ne kadar görünüm
            // oluşturma süresi geçtiği ViewCounters delta'sıyla ayrıca raporlanır.
            var moveTotal = new Samples();
            var moveOnly = new Samples();
            var moveMeasure = new Samples();
            var moveArrange = new Samples();
            var viewBuildMove = new Samples();
            var viewBuildMeasure = new Samples();
            var viewBuildArrange = new Samples();
            var constructionsOnMove = new Dictionary<string, int>(StringComparer.Ordinal);
            int cacheHitsBeforeMove = _win.ViewCache.Hits;
            int cacheMissesBeforeMove = _win.ViewCache.Misses;
            int cacheFallbacksBeforeMove = _win.ViewCache.Fallbacks;
            const int moveWarmup = 10;
            const int moveMeasured = 120;
            _frames.Start();
            for (int i = 0; i < moveWarmup + moveMeasured; i++)
            {
                bool measured = i >= moveWarmup;
                var tool = _factory.FindDockable(Root, d => d.Id == "inspector")!;
                var from = (IDock)tool.Owner!;
                var target = RegistryDockFactory.FindAll<IToolDock>(Root).First(d => d != from && d.Id is "slot-left" or "slot-center");

                var before = ViewCounters.TakeSnapshot();
                var totalSw = Stopwatch.StartNew();
                double moveMs = Samples.Time(() => _factory.MoveDockable(from, target, tool, null));
                var afterMove = ViewCounters.TakeSnapshot();
                double measureMs = MeasureDock();
                var afterMeasure = ViewCounters.TakeSnapshot();
                double arrangeMs = ArrangeDock();
                var afterArrange = ViewCounters.TakeSnapshot();
                _win.UpdateLayout();
                double totalMs = totalSw.Elapsed.TotalMilliseconds;

                if (measured)
                {
                    moveTotal.Add(totalMs);
                    moveOnly.Add(moveMs);
                    moveMeasure.Add(measureMs);
                    moveArrange.Add(arrangeMs);
                    viewBuildMove.Add(afterMove.BuildMillisecondsTotal - before.BuildMillisecondsTotal);
                    viewBuildMeasure.Add(afterMeasure.BuildMillisecondsTotal - afterMove.BuildMillisecondsTotal);
                    viewBuildArrange.Add(afterArrange.BuildMillisecondsTotal - afterMeasure.BuildMillisecondsTotal);
                    Accumulate(constructionsOnMove, CountDelta(afterArrange.Constructions, before.Constructions));
                }
                await NextFrame();
            }
            var moveFrames = _frames.Stop();
            int cacheHitsOnMove = _win.ViewCache.Hits - cacheHitsBeforeMove;
            int cacheMissesOnMove = _win.ViewCache.Misses - cacheMissesBeforeMove;
            int cacheFallbacksOnMove = _win.ViewCache.Fallbacks - cacheFallbacksBeforeMove;

            // 3) Bölme çizgisi sürükleme: sol yuvanın oranı her karede değişir (grafik her karede yeniden çizilir).
            var split = new Samples();
            var left = RegistryDockFactory.FindAll<IToolDock>(Root).First(d => d.Id == "slot-left");
            _frames.Start();
            for (int i = 0; i < 240; i++)
            {
                left.Proportion = 0.12 + 0.18 * (0.5 + 0.5 * Math.Sin(i / 15.0));
                split.Add(Samples.Time(() => { _win.UpdateLayout(); }));
                await NextFrame();
            }
            var splitFrames = _frames.Stop();

            // 4) Yüzen pencere: Günlük dışarı alınır ve geri yerleştirilir.
            var floatT = new Samples();
            for (int i = 0; i < 5; i++)
            {
                var log = _factory.FindDockable(Root, d => d.Id == "log")!;
                floatT.Add(Samples.Time(() => { _factory.FloatDockable(log); _win.UpdateLayout(); }));
                for (int f = 0; f < 10; f++) await NextFrame();
                var window = Root.Windows!.Last();
                _factory.CloseWindow(window);
                _win.ApplyLayout(null);
                for (int f = 0; f < 5; f++) await NextFrame();
            }

            // 5) Düzen kaydet / yükle. Yükleme adımları ayrı ölçülür: dosya okuma,
            // model kurma, eski pencereleri kapatma, InitLayout, Layout atama,
            // yüzen pencereleri geri açma, Reconcile, sonra Measure + Arrange.
            // Kaydedilen düzende bir yüzen pencere de olsun: Günlük dışarıda, Denetçi solda.
            _factory.FloatDockable(_factory.FindDockable(Root, d => d.Id == "log")!);
            for (int f = 0; f < 10; f++) await NextFrame();
            var save = new Samples();
            var loadTotal = new Samples();
            var loadFile = new Samples();
            var loadRestoreModel = new Samples();
            var loadCloseOld = new Samples();
            var loadInit = new Samples();
            var loadAssign = new Samples();
            var loadRestoreWindows = new Samples();
            var loadReconcile = new Samples();
            var loadMeasure = new Samples();
            var loadArrange = new Samples();
            var viewBuildApply = new Samples();
            var viewBuildPass = new Samples();
            var constructionsOnLoad = new Dictionary<string, int>(StringComparer.Ordinal);
            const int loadWarmup = 3;
            const int loadMeasured = 30;
            int bytes = 0;
            _store.Save(Root);
            bytes = (int)new FileInfo(_store.Path).Length;
            for (int i = 0; i < loadWarmup; i++)
            {
                _win.ApplyLayoutDetailed(_store.TryLoad());
                _win.UpdateLayout();
                await NextFrame();
            }
            int recCallsBefore = _factory.ReconcileCalls;
            int recScannedBefore = _factory.ReconcileToolsScanned;
            int recRemovedBefore = _factory.ReconcileToolsRemoved;
            int recAddedBefore = _factory.ReconcilePanelsAdded;
            for (int i = 0; i < loadMeasured; i++)
            {
                save.Add(Samples.Time(() => _store.Save(Root)));
                bytes = (int)new FileInfo(_store.Path).Length;

                var loadSw = Stopwatch.StartNew();
                var before = ViewCounters.TakeSnapshot();
                LayoutStore.LayoutFile? file = null;
                double fileMs = Samples.Time(() => file = _store.TryLoad());
                var breakdown = _win.ApplyLayoutDetailed(file);
                var afterApply = ViewCounters.TakeSnapshot();
                double measureMs = MeasureDock();
                double arrangeMs = ArrangeDock();
                _win.UpdateLayout();
                var afterPass = ViewCounters.TakeSnapshot();
                double loadMs = loadSw.Elapsed.TotalMilliseconds;

                loadTotal.Add(loadMs);
                loadFile.Add(fileMs);
                loadRestoreModel.Add(breakdown.RestoreModelMs);
                loadCloseOld.Add(breakdown.CloseOldWindowsMs);
                loadInit.Add(breakdown.InitLayoutMs);
                loadAssign.Add(breakdown.AssignLayoutMs);
                loadRestoreWindows.Add(breakdown.RestoreWindowsMs);
                loadReconcile.Add(breakdown.ReconcileMs);
                loadMeasure.Add(measureMs);
                loadArrange.Add(arrangeMs);
                viewBuildApply.Add(afterApply.BuildMillisecondsTotal - before.BuildMillisecondsTotal);
                viewBuildPass.Add(afterPass.BuildMillisecondsTotal - afterApply.BuildMillisecondsTotal);
                Accumulate(constructionsOnLoad, CountDelta(afterPass.Constructions, before.Constructions));
                await NextFrame();
            }
            int recCalls = _factory.ReconcileCalls - recCallsBefore;
            int recScanned = _factory.ReconcileToolsScanned - recScannedBefore;
            int recRemoved = _factory.ReconcileToolsRemoved - recRemovedBefore;
            int recAdded = _factory.ReconcilePanelsAdded - recAddedBefore;
            var panelCount = RegistryDockFactory.FindAll<IToolDock>(Root).Sum(d => d.VisibleDockables?.Count ?? 0);
            var logFloating = Root.Windows?.Count == 1 && RegistryDockFactory.FindAll<IToolDock>((IDock)Root.Windows[0].Layout!).Any(d => d.VisibleDockables?.Any(x => x.Id == "log") == true);
            var roundTripOk = panelCount == _win.Registry.All.Count && logFloating;

            Console.WriteLine();
            Console.WriteLine("## Otomatik ölçüm (--bench)");
            Console.WriteLine($"- Açılış: Main→Opened {opened:0} ms, Main→ilk kare {firstFrame:0} ms, süreç başı→ilk kare {sinceProcess:0} ms");
            Console.WriteLine($"- Boşta kareler: {idle}");
            Console.WriteLine($"- Sekme taşıma işi (tümü): {moveTotal}");
            Console.WriteLine($"- Sekme taşıma ayrıntısı: Move {moveOnly} | Measure {moveMeasure} | Arrange {moveArrange}");
            Console.WriteLine($"- Görünüm kurma süresi (faz içinde): Move {viewBuildMove} | Measure {viewBuildMeasure} | Arrange {viewBuildArrange}");
            Console.WriteLine($"- Sekme taşıma sırasında yeniden oluşturulan görünümler: {FormatCounts(constructionsOnMove)}");
            Console.WriteLine($"- Sekme taşıma kareleri: {moveFrames}");
            Console.WriteLine($"- Bölme çizgisi işi (yerleşim): {split}");
            Console.WriteLine($"- Bölme çizgisi kareleri: {splitFrames}");
            Console.WriteLine($"- Yüzen pencere açma (Float + yerleşim): {floatT}");
            Console.WriteLine($"- Düzen kaydet: {save} | dosya {bytes} bayt");
            Console.WriteLine($"- Düzen yükle ayrıntısı: toplam {loadTotal} | dosya {loadFile} | model {loadRestoreModel} | eski pencereler {loadCloseOld} | InitLayout {loadInit} | Layout ata {loadAssign} | yüzen pencereler {loadRestoreWindows} | Reconcile {loadReconcile} | Measure {loadMeasure} | Arrange {loadArrange}");
            Console.WriteLine($"- Düzen yüklemede görünüm kurma süresi: uygulama {viewBuildApply} | yerleşim geçişi {viewBuildPass}");
            Console.WriteLine($"- Düzen yükleme sırasında yeniden oluşturulan görünümler: {FormatCounts(constructionsOnLoad)}");
            Console.WriteLine($"- Uzlaştırma (ölçülen {loadMeasured} yük toplamı): {recCalls} çağrı, {recScanned} araç tarandı, {recRemoved} kaldırıldı, {recAdded} panel eklendi");
            Console.WriteLine($"- Görünüm önbelleği: {(_win.ViewCache.Enabled ? "açık" : "kapalı")} | taşıma sırasında isabet {cacheHitsOnMove} | kaçırma {cacheMissesOnMove} | geri dönüş {cacheFallbacksOnMove} | saklanan {_win.ViewCache.CachedViews}");
            Console.WriteLine($"- Kaydet→yükle sonrası tüm paneller yerinde: {(roundTripOk ? "evet" : "HAYIR")} (panel {panelCount}/{_win.Registry.All.Count}, Günlük yüzen pencerede: {logFloating})");

            JsonElement? layoutJson = null;
            string? layoutJsonError = null;
            try
            {
                using var doc = JsonDocument.Parse(File.ReadAllText(_store.Path));
                layoutJson = doc.RootElement.Clone();
            }
            catch (Exception e) { layoutJsonError = e.Message; }

            var result = new
            {
                bench = "editor-dock",
                viewCache = _win.Options.ViewCache,
                fresh = _win.Options.Fresh,
                openedMs = opened,
                firstFrameMs = firstFrame,
                sinceProcessMs = sinceProcess,
                idleFrames = new { frames = idle.Frames, min = idle.Min, median = idle.P50, p95 = idle.P95, p99 = idle.P99, max = idle.Max, over16 = idle.Over16, over25 = idle.Over25 },
                move = new
                {
                    total = moveTotal.Stats,
                    moveOnly = moveOnly.Stats,
                    measure = moveMeasure.Stats,
                    arrange = moveArrange.Stats,
                    viewBuildDuringMove = viewBuildMove.Stats,
                    viewBuildDuringMeasure = viewBuildMeasure.Stats,
                    viewBuildDuringArrange = viewBuildArrange.Stats,
                    constructions = constructionsOnMove,
                    cacheHits = cacheHitsOnMove,
                    cacheMisses = cacheMissesOnMove,
                    cacheFallbacks = cacheFallbacksOnMove,
                    warmupDiscarded = moveWarmup,
                    frames = new { frames = moveFrames.Frames, min = moveFrames.Min, median = moveFrames.P50, p95 = moveFrames.P95, p99 = moveFrames.P99, max = moveFrames.Max, over16 = moveFrames.Over16, over25 = moveFrames.Over25 },
                },
                split = new
                {
                    layout = split.Stats,
                    frames = new { frames = splitFrames.Frames, min = splitFrames.Min, median = splitFrames.P50, p95 = splitFrames.P95, p99 = splitFrames.P99, max = splitFrames.Max, over16 = splitFrames.Over16, over25 = splitFrames.Over25 },
                },
                floatOpen = floatT.Stats,
                layoutLoad = new
                {
                    total = loadTotal.Stats,
                    fileLoad = loadFile.Stats,
                    restoreModel = loadRestoreModel.Stats,
                    closeOldWindows = loadCloseOld.Stats,
                    initLayout = loadInit.Stats,
                    assignLayout = loadAssign.Stats,
                    restoreWindows = loadRestoreWindows.Stats,
                    reconcileStep = loadReconcile.Stats,
                    measure = loadMeasure.Stats,
                    arrange = loadArrange.Stats,
                    viewBuildDuringApply = viewBuildApply.Stats,
                    viewBuildDuringLayoutPass = viewBuildPass.Stats,
                    constructions = constructionsOnLoad,
                    reconcile = new { calls = recCalls, toolsScanned = recScanned, toolsRemoved = recRemoved, panelsAdded = recAdded },
                    save = save.Stats,
                    bytes,
                    warmupDiscarded = loadWarmup,
                },
                viewCacheStats = new { enabled = _win.ViewCache.Enabled, hits = _win.ViewCache.Hits, misses = _win.ViewCache.Misses, fallbacks = _win.ViewCache.Fallbacks, cachedViews = _win.ViewCache.CachedViews },
                roundTripOk,
                panelCount,
                panelsExpected = _win.Registry.All.Count,
                logFloating,
                layoutFile = layoutJson,
                layoutFileError = layoutJsonError,
            };
            var json = JsonSerializer.Serialize(result, new JsonSerializerOptions
            {
                WriteIndented = true,
                PropertyNamingPolicy = JsonNamingPolicy.CamelCase,
            });
            Console.WriteLine("```json");
            Console.WriteLine(json);
            Console.WriteLine("```");
        }
        catch (Exception e)
        {
            Console.WriteLine($"[bench] HATA: {e}");
            Environment.ExitCode = 1;
        }
        finally
        {
            Dispatcher.UIThread.Post(() => _win.Close());
        }
    }
}
