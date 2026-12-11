using System;
using System.Collections.Generic;
using System.Diagnostics;
using System.Linq;
using Avalonia.Controls;

namespace EditorDockSpike.Bench;

/// <summary>
/// View-construction instrumentation. Two independent signals per panel id:
/// (1) constructor invocations, counted at the top of each view constructor via
/// <see cref="RecordConstructed"/>; (2) factory build time, measured by
/// <see cref="CreateTimed"/> which wraps the panel factories in EditorPanels.
/// The bench takes snapshots around individual phases (Move, Measure, Arrange,
/// layout load), so a delta tells exactly which phase rebuilt which panel view
/// and how long that construction took. All access happens on the UI thread in
/// practice; the lock only keeps the counters honest if a view is ever built
/// off-thread.
/// </summary>
public static class ViewCounters
{
    private static readonly object Gate = new();
    private static readonly Dictionary<string, int> Constructions = new(StringComparer.Ordinal);
    private static readonly Dictionary<string, int> Builds = new(StringComparer.Ordinal);
    private static readonly Dictionary<string, double> BuildMilliseconds = new(StringComparer.Ordinal);

    /// <summary>Called as the first statement of every panel view constructor.</summary>
    public static void RecordConstructed(string panelId)
    {
        lock (Gate)
        {
            Constructions[panelId] = Constructions.TryGetValue(panelId, out var n) ? n + 1 : 1;
        }
    }

    /// <summary>Times one factory call (view constructor plus its child tree) and accumulates it per panel id.</summary>
    public static Control CreateTimed(string panelId, Func<Control> create)
    {
        var sw = Stopwatch.StartNew();
        var control = create();
        sw.Stop();
        lock (Gate)
        {
            Builds[panelId] = Builds.TryGetValue(panelId, out var n) ? n + 1 : 1;
            BuildMilliseconds[panelId] =
                (BuildMilliseconds.TryGetValue(panelId, out var ms) ? ms : 0) + sw.Elapsed.TotalMilliseconds;
        }
        return control;
    }

    public static Snapshot TakeSnapshot()
    {
        lock (Gate)
        {
            return new Snapshot(
                new Dictionary<string, int>(Constructions),
                new Dictionary<string, int>(Builds),
                new Dictionary<string, double>(BuildMilliseconds));
        }
    }

    public static void Reset()
    {
        lock (Gate)
        {
            Constructions.Clear();
            Builds.Clear();
            BuildMilliseconds.Clear();
        }
    }

    /// <summary>Point-in-time copy of all counters. Deltas between two snapshots attribute work to a phase.</summary>
    public sealed record Snapshot(
        IReadOnlyDictionary<string, int> Constructions,
        IReadOnlyDictionary<string, int> BuildCalls,
        IReadOnlyDictionary<string, double> BuildMilliseconds)
    {
        public double BuildMillisecondsTotal => BuildMilliseconds.Values.Sum();
    }
}
