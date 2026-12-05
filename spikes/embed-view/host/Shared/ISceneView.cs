using System;

namespace K24;

/// <summary>Kare başına örnek: RAF zamanı (Stopwatch), Rust render/sunum ms, C# kare işi ms.</summary>
public readonly record struct FrameSample(long RafTs, double RenderMs, double ReadbackMs, double CsMs);

/// <summary>
/// Ölçülen sahne görünümü (copy: WriteableBitmap kopyası; native: Android SurfaceView'e doğrudan sunum).
/// Bench yalnız bu arayüzü kullanır; iki kipte gecikme aynı aşamada biter:
/// "değişikliği içeren kare sisteme teslim edildi" (copy: Avalonia derleyicisi çizdi; native: wgpu present döndü).
/// </summary>
public interface ISceneView
{
    string Mode { get; }
    uint PixelWidth { get; }
    uint PixelHeight { get; }
    /// <summary>Her kare sonunda (UI iş parçacığı).</summary>
    Action<FrameSample>? OnFrame { get; set; }
    /// <summary>set_field → değişikliği içeren karenin teslimi (ms).</summary>
    Action<double>? OnLatency { get; set; }
    /// <summary>set_field → teslimden sonraki ilk vsync geri çağrısı (ms); kipte yoksa çağrılmaz.</summary>
    Action<double>? OnLatencyVsync { get; set; }
    void SetMarker(float x);
    /// <summary>Sahnenin tek karesi (RGBA8, sRGB, satır = genişlik*4); her kipte çalışır.</summary>
    byte[] Snapshot();
}
