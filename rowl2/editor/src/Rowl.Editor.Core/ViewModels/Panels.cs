// SPDX-License-Identifier: FSL-1.1-MIT
using System.Collections.ObjectModel;
using CommunityToolkit.Mvvm.ComponentModel;
using Rowl.Bridge;
using Rowl.Editor.Core.Models;
using Rowl.Editor.Core.Panels;
using Rowl.Editor.Core.Services;

namespace Rowl.Editor.Core.ViewModels;

/// <summary>A panel where the keys do something of its own.</summary>
public interface IDoes
{
    /// <param name="what">The id of an action, such as <c>duplicate</c>.</param>
    bool Can(string what);

    void Do(string what);
}

/// <summary>Something that can be done with what is there, for a menu.</summary>
/// <param name="Action">The action that does the same, for its keys; empty if there is none.</param>
/// <param name="Color">One of <see cref="Flow.FlowMap.Colors"/> that is chosen with it.</param>
public sealed record Offer(string Icon, string Name, string Action, Action? Run, IReadOnlyList<Offer>? Inside = null, bool IsDanger = false, string? Color = null);

/// <summary>Another panel is wanted; what it shows is selected already.</summary>
public sealed record PanelAsked(string Panel);

/// <summary>A panel that listens until it is closed.</summary>
public abstract class PanelViewModel(IEditorServices services) : ObservableObject, IPanelViewModel
{
    private readonly List<IDisposable> listening = [];
    /// <summary>Nobody sees it any more.</summary>
    protected bool IsClosed { get; private set; }

    protected IEditorServices Services { get; } = services;

    public virtual void Dispose()
    {
        IsClosed = true;
        listening.ForEach(one => one.Dispose());
        listening.Clear();
        GC.SuppressFinalize(this);
    }

    protected void On<T>(Action<T> listener)
        where T : notnull => listening.Add(Services.Events.Subscribe(listener));

    /// <summary>
    /// Asks the project and shows the answer. Whatever is not there any more is shown as nothing: it was
    /// taken away while this asked. After every other mistake the panel stays as it is.
    /// </summary>
    protected async void Show<T>(Func<IProject, Task<T>> ask, Action<T?> show)
        where T : class
    {
        T? answer = null;
        try
        {
            answer = await ask(Services.Project);
        }
        catch (BridgeException error) when (error.Code == BridgeError.NotFound)
        {
        }
        catch (Exception error) when (error is BridgeException or ObjectDisposedException)
        {
            // The panel for issues tells what is wrong, and a new start of the engine shows everything anew.
            return;
        }
        if (!IsClosed)
        {
            show(answer);
        }
    }
}

/// <summary>Turns mistakes of the engine into words for authors.</summary>
public static class Mistakes
{
    public static string InWords(BridgeException error) => error.Code switch
    {
        BridgeError.Refused or BridgeError.InvalidJson => Words.Get("Error.Refused"),
        BridgeError.Changed => Words.Get("Error.Changed"),
        BridgeError.NotFound => Words.Get("Error.NotFound"),
        BridgeError.File => Words.Get("Error.File"),
        BridgeError.Panic => Words.Get("App.EngineRestarted"),
        _ => Words.Get("Error.Other", error.Message),
    };
}

/// <summary>Everything that is not right in the project; looked for when the author pauses.</summary>
public sealed partial class IssuesViewModel : PanelViewModel
{
    private static readonly TimeSpan Pause = TimeSpan.FromMilliseconds(300);
    private int changes;

    [ObservableProperty]
    public partial IReadOnlyList<Issue> Issues { get; private set; } = [];

    [ObservableProperty]
    public partial bool IsEmpty { get; private set; } = true;

    public IssuesViewModel(IEditorServices services)
        : base(services)
    {
        On<ProjectChanged>(_ => Later());
        Reload();
    }

    private async void Later()
    {
        var change = ++changes;
        await Task.Delay(Pause);
        if (change == changes)
        {
            Reload();
        }
    }

    private void Reload() => Show(project => project.IssuesAsync(), issues =>
    {
        Issues = issues ?? [];
        IsEmpty = Issues.Count == 0;
    });
}
