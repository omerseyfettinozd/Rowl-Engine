using System;
using System.Linq;
using System.Threading.Tasks;
using Avalonia.Controls;
using Avalonia.Threading;
using Dock.Avalonia.Controls;
using Dock.Model.Controls;
using Dock.Model.Core;
using EditorDockSpike.Docking;

namespace EditorDockSpike.Bench;

/// <summary>
/// --bench: gerçek pencerede otomatik ölçüm. Her karede bir yerleştirme işlemi yapar,
/// işlemin + yerleşim geçişinin süresini (UI iş parçacığı) ve kare aralığını ölçer, sonra çıkar.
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

    public async Task RunAsync(double opened, double firstFrame, double sinceProcess)
    {
        try
        {
            for (int i = 0; i < 30; i++) await NextFrame(); // ısınma

            // 1) Boşta kare süresi (graf yeniden çizilmeden).
            _frames.Start();
            for (int i = 0; i < 120; i++) await NextFrame();
            var idle = _frames.Stop();

            // 2) Sekme taşıma: Denetçi her karede sol yuva ↔ orta yuva arasında taşınır (sürükle-bırakın model işi).
            var move = new Samples();
            _frames.Start();
            for (int i = 0; i < 120; i++)
            {
                var tool = _factory.FindDockable(Root, d => d.Id == "inspector")!;
                var from = (IDock)tool.Owner!;
                var target = RegistryDockFactory.FindAll<IToolDock>(Root).First(d => d != from && d.Id is "slot-left" or "slot-center");
                move.Add(Samples.Time(() => { _factory.MoveDockable(from, target, tool, null); _win.UpdateLayout(); }));
                await NextFrame();
            }
            var moveFrames = _frames.Stop();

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

            // 5) Düzen kaydet / yükle (yazma + okuma + uzlaştırma + yerleşim).
            // Kaydedilen düzende bir yüzen pencere de olsun: Günlük dışarıda, Denetçi solda.
            _factory.FloatDockable(_factory.FindDockable(Root, d => d.Id == "log")!);
            for (int f = 0; f < 10; f++) await NextFrame();
            var save = new Samples();
            var load = new Samples();
            int bytes = 0;
            for (int i = 0; i < 30; i++)
            {
                save.Add(Samples.Time(() => _store.Save(Root)));
                bytes = (int)new System.IO.FileInfo(_store.Path).Length;
                load.Add(Samples.Time(() => { _win.ApplyLayout(_store.TryLoad()); _win.UpdateLayout(); }));
                await NextFrame();
            }
            var panelCount = RegistryDockFactory.FindAll<IToolDock>(Root).Sum(d => d.VisibleDockables?.Count ?? 0);
            var logFloating = Root.Windows?.Count == 1 && RegistryDockFactory.FindAll<IToolDock>((IDock)Root.Windows[0].Layout!).Any(d => d.VisibleDockables?.Any(x => x.Id == "log") == true);
            var roundTripOk = panelCount == _win.Registry.All.Count && logFloating;

            Console.WriteLine();
            Console.WriteLine("## Otomatik ölçüm (--bench)");
            Console.WriteLine($"- Açılış: Main→Opened {opened:0} ms, Main→ilk kare {firstFrame:0} ms, süreç başı→ilk kare {sinceProcess:0} ms");
            Console.WriteLine($"- Boşta kareler: {idle}");
            Console.WriteLine($"- Sekme taşıma işi (Move + yerleşim): {move}");
            Console.WriteLine($"- Sekme taşıma kareleri: {moveFrames}");
            Console.WriteLine($"- Bölme çizgisi işi (yerleşim): {split}");
            Console.WriteLine($"- Bölme çizgisi kareleri: {splitFrames}");
            Console.WriteLine($"- Yüzen pencere açma (Float + yerleşim): {floatT}");
            Console.WriteLine($"- Düzen kaydet: {save} | dosya {bytes} bayt");
            Console.WriteLine($"- Düzen yükle (+ uzlaştır + yerleşim): {load}");
            Console.WriteLine($"- Kaydet→yükle sonrası tüm paneller yerinde: {(roundTripOk ? "evet" : "HAYIR")} (panel {panelCount}/{_win.Registry.All.Count}, Günlük yüzen pencerede: {logFloating})");
            Console.WriteLine("```json");
            Console.WriteLine(System.IO.File.ReadAllText(_store.Path));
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
