// SPDX-License-Identifier: FSL-1.1-MIT
using Rowl.Bridge;
using Rowl.Editor.Core.Models;

namespace Rowl.Editor.Core.Services;

/// <summary>Everything that is not right in the project; looked for when the author pauses.</summary>
public sealed class IssueWatch : IDisposable
{
    private static readonly TimeSpan Pause = TimeSpan.FromMilliseconds(300);
    private readonly IProject project;
    private readonly IDisposable listening;
    private int turn;
    private bool isClosed;

    public IssueWatch(IProject project, IEventBus events)
    {
        this.project = project;
        listening = events.Subscribe<ProjectChanged>(_ => Look(Pause));
        Look(TimeSpan.Zero);
    }

    /// <summary>Mistakes first; null until somebody has looked.</summary>
    public IReadOnlyList<Issue>? All { get; private set; }

    /// <summary>What the scenes are called.</summary>
    public ProjectOutline? Outline { get; private set; }

    public int Mistakes => All?.Count(one => one.IsMistake) ?? 0;

    /// <summary>Somebody has looked again.</summary>
    public event Action? Changed;

    public void Dispose()
    {
        isClosed = true;
        listening.Dispose();
    }

    private async void Look(TimeSpan pause)
    {
        var own = ++turn;
        await Task.Delay(pause);
        if (own != turn || isClosed)
        {
            return;
        }
        try
        {
            var all = await project.IssuesAsync();
            var outline = await project.OutlineAsync();
            if (own == turn && !isClosed)
            {
                (All, Outline) = ([.. all.OrderBy(one => !one.IsMistake)], outline);
                Changed?.Invoke();
            }
        }
        catch (Exception error) when (error is BridgeException or ObjectDisposedException)
        {
            // What was found stays. After a new start of the engine this is asked again.
        }
    }
}
