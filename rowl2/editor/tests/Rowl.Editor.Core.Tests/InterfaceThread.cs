// SPDX-License-Identifier: FSL-1.1-MIT
using System.Collections.Concurrent;
using System.Diagnostics;

namespace Rowl.Editor.Core.Tests;

/// <summary>One thread that does what it is given in order, as that of a real interface.</summary>
internal sealed class InterfaceThread : SynchronizationContext
{
    private readonly BlockingCollection<(SendOrPostCallback Work, object? State)> waiting = [];

    public override void Post(SendOrPostCallback d, object? state) => waiting.Add((d, state));

    public static void Run(Func<Task> test)
    {
        var before = Current;
        var thread = new InterfaceThread();
        SetSynchronizationContext(thread);
        try
        {
            var done = test();
            while (!done.IsCompleted)
            {
                if (thread.waiting.TryTake(out var next, TimeSpan.FromSeconds(20)))
                {
                    next.Work(next.State);
                }
                else if (!done.IsCompleted)
                {
                    throw new TimeoutException("Nothing happens any more.");
                }
            }
            done.GetAwaiter().GetResult();
        }
        finally
        {
            SetSynchronizationContext(before);
        }
    }

    public static async Task Until(Func<bool> reached, string what)
    {
        for (var watch = Stopwatch.StartNew(); !reached(); await Task.Delay(2))
        {
            Assert.True(watch.Elapsed < TimeSpan.FromSeconds(10), $"never happened: {what}");
        }
    }
}
