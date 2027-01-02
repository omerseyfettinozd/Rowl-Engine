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
    private IReadOnlyList<Issue> texts = [];
    private int turn;
    private bool isClosed;

    public IssueWatch(IProject project, IEventBus events)
    {
        this.project = project;
        listening = events.Subscribe<ProjectChanged>(_ =>
        {
            IsFresh = false;
            Look(Pause);
        });
        Look(TimeSpan.Zero);
    }

    /// <summary>Mistakes first; null until somebody has looked.</summary>
    public IReadOnlyList<Issue>? All { get; private set; }

    /// <summary>Nothing changed since somebody looked.</summary>
    public bool IsFresh { get; private set; }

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

    private void Tell(IReadOnlyList<Issue> all, ProjectOutline outline)
    {
        (All, Outline) = ([.. all.Concat(texts).OrderBy(one => !one.IsMistake)], outline);
        Changed?.Invoke();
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
            if (own != turn || isClosed)
            {
                return;
            }
            IsFresh = true;
            Tell(all, outline);
            // To read every text takes longer; until then what was found in them before stays.
            var found = await project.TextIssuesAsync();
            if (own == turn && !isClosed && !found.SequenceEqual(texts))
            {
                texts = found;
                Tell(all, outline);
            }
        }
        catch (Exception error) when (error is BridgeException or ObjectDisposedException)
        {
            // What was found stays. After a new start of the engine this is asked again.
        }
    }
}
