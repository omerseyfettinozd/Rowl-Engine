// SPDX-License-Identifier: FSL-1.1-MIT
namespace Rowl.Editor.Core.Services;

/// <summary>Tells everybody who wants to know, one after the other, on the thread of the interface.</summary>
public interface IEventBus
{
    void Publish<T>(T what)
        where T : notnull;

    /// <summary>Until the answer is disposed of.</summary>
    IDisposable Subscribe<T>(Action<T> listener)
        where T : notnull;
}

public sealed class EventBus : IEventBus
{
    private readonly Dictionary<Type, List<Delegate>> listeners = [];

    public void Publish<T>(T what)
        where T : notnull
    {
        if (!listeners.TryGetValue(typeof(T), out var list))
        {
            return;
        }
        // Whoever leaves while this goes on is not told any more.
        foreach (var listener in list.ToArray())
        {
            if (list.Contains(listener))
            {
                ((Action<T>)listener)(what);
            }
        }
    }

    public IDisposable Subscribe<T>(Action<T> listener)
        where T : notnull
    {
        if (!listeners.TryGetValue(typeof(T), out var list))
        {
            listeners[typeof(T)] = list = [];
        }
        // Its own object: the same method may be on the list twice.
        Action<T> own = what => listener(what);
        list.Add(own);
        return new Leaving(() => list.Remove(own));
    }

    private sealed class Leaving(Action leave) : IDisposable
    {
        public void Dispose() => leave();
    }
}

/// <summary>Something in the project is different now.</summary>
/// <param name="Id">What was changed; null when it may be anything.</param>
public sealed record ProjectChanged(string? Id);

/// <summary>Somebody takes a step back or does it again now; what is written after that is a step of its own.</summary>
public sealed record HistoryTurned;

/// <summary>The author has come back from other programs, which may have changed images and sounds.</summary>
public sealed record Returned;

/// <summary>Something was done that cannot be seen by itself.</summary>
public sealed record Noticed(string Text);

/// <summary>How many steps can be taken back or done again.</summary>
public sealed record HistoryChanged(int Undo, int Redo);

/// <summary>The engine broke down and was started again; the steps to take back are gone.</summary>
public sealed record EngineRestarted(string Reason);

public sealed record SelectionChanged(string? Scene, string? Object);

/// <summary>There is something to <see cref="ISelectionService.Take"/>.</summary>
public sealed record SubjectBrought;

/// <summary>Somebody wants to see a script.</summary>
public sealed record ScriptChosen(ScriptPlace Script);

/// <summary>The game is seen in another language.</summary>
public sealed record LanguageChosen(string? Language);

/// <summary>Somebody is at another line of the scene.</summary>
public sealed record LineChanged(string? Line);
