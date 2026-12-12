using System;
using System.Collections.Generic;
using System.Diagnostics;
using System.Linq;
using Avalonia.Controls;

namespace EditorDockSpike.Bench;

/// <summary>
/// Kare aralıklarını RequestAnimationFrame ile kaydeder (kullanıcının gördüğü kare süresi).
/// Kayıt açıkken her kare bir sonrakini ister, böylece boşta kalınan kareler de sayılır.
/// </summary>
public sealed class FrameRecorder
{
    private readonly TopLevel _top;
    private readonly List<double> _intervals = new();
    private TimeSpan? _last;
    private bool _running;

    public FrameRecorder(TopLevel top) => _top = top;

    public bool IsRunning => _running;

    public void Start()
    {
        _intervals.Clear();
        _last = null;
        _running = true;
        _top.RequestAnimationFrame(OnFrame);
    }

    public FrameStats Stop()
    {
        _running = false;
        return FrameStats.From(_intervals);
    }

    private void OnFrame(TimeSpan t)
    {
        if (!_running) return;
        if (_last is { } l) _intervals.Add((t - l).TotalMilliseconds);
        _last = t;
        _top.RequestAnimationFrame(OnFrame);
    }
}

public readonly record struct FrameStats(int Frames, double Min, double P50, double P95, double P99, double Max, int Over16, int Over25)
{
    public static FrameStats From(IReadOnlyList<double> ms)
    {
        if (ms.Count == 0) return default;
        var s = ms.OrderBy(x => x).ToArray();
        double P(double q) => s[Math.Min(s.Length - 1, (int)Math.Ceiling(q * s.Length) - 1)];
        return new(s.Length, s[0], P(0.50), P(0.95), P(0.99), s[^1], s.Count(x => x > 16.7), s.Count(x => x > 25));
    }

    public override string ToString() =>
        $"{Frames} kare | min {Min:0.0} ms | p50 {P50:0.0} ms | p95 {P95:0.0} ms | p99 {P99:0.0} ms | en kötü {Max:0.0} ms | >16.7 ms: {Over16} | >25 ms: {Over25}";
}

/// <summary>Percentile summary of a sample set, in milliseconds. Serialized into the bench JSON.</summary>
public sealed record SampleStats(int Count, double Min, double Median, double P95, double P99, double Mean, double Max);

/// <summary>Tek işlemin süre örneklerini toplar (medyan / p99 / min / max).</summary>
public sealed class Samples
{
    private readonly List<double> _ms = new();
    public void Add(double ms) => _ms.Add(ms);

    private double[] Sorted() => _ms.OrderBy(x => x).ToArray();

    private static double PercentileOf(double[] sorted, double q)
    {
        if (sorted.Length == 0) return 0;
        int index = (int)Math.Ceiling(q * sorted.Length) - 1;
        return sorted[Math.Clamp(index, 0, sorted.Length - 1)];
    }

    public SampleStats Stats
    {
        get
        {
            if (_ms.Count == 0) return new SampleStats(0, 0, 0, 0, 0, 0, 0);
            var s = Sorted();
            return new SampleStats(s.Length, s[0], PercentileOf(s, 0.50), PercentileOf(s, 0.95),
                PercentileOf(s, 0.99), s.Average(), s[^1]);
        }
    }

    public double Median => Stats.Median;
    public double P95 => Stats.P95;
    public double P99 => Stats.P99;
    public double Min => Stats.Min;
    public double Max => Stats.Max;
    public int Count => _ms.Count;
    public override string ToString() =>
        $"medyan {Median:0.00} ms | p95 {P95:0.00} ms | p99 {P99:0.00} ms | min {Min:0.00} ms | en kötü {Max:0.00} ms (n={Count})";

    public static double Time(Action a)
    {
        var sw = Stopwatch.StartNew();
        a();
        return sw.Elapsed.TotalMilliseconds;
    }
}
