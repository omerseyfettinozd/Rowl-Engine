// SPDX-License-Identifier: FSL-1.1-MIT
using System.Collections.Concurrent;

namespace Rowl.Editor.Core.Services;

/// <summary>One thread that does one thing after the other.</summary>
internal sealed class WorkQueue : IDisposable
{
    private readonly BlockingCollection<Action> waiting = [];
    private readonly Thread thread;

    public WorkQueue(string name)
    {
        thread = new Thread(() =>
        {
            foreach (var work in waiting.GetConsumingEnumerable())
            {
                work();
            }
        })
        { Name = name, IsBackground = true };
        thread.Start();
    }

    public Task Run(Action work) => Run(() =>
    {
        work();
        return true;
    });

    public Task<T> Run<T>(Func<T> work)
    {
        var done = new TaskCompletionSource<T>(TaskCreationOptions.RunContinuationsAsynchronously);
        try
        {
            waiting.Add(() =>
            {
                try
                {
                    done.SetResult(work());
                }
                catch (Exception error)
                {
                    done.SetException(error);
                }
            });
        }
        catch (InvalidOperationException)
        {
            done.SetException(new ObjectDisposedException(nameof(ProjectSession)));
        }
        return done.Task;
    }

    /// <summary>
    /// Takes nothing new, and is over when what waits is done: a program that ended while the engine
    /// still gives its graphics card back would crash.
    /// </summary>
    public void Dispose()
    {
        waiting.CompleteAdding();
        if (Thread.CurrentThread != thread)
        {
            thread.Join();
        }
    }
}
