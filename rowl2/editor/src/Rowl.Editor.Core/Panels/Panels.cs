// SPDX-License-Identifier: FSL-1.1-MIT
using System.ComponentModel;
using Rowl.Editor.Core.Commands;
using Rowl.Editor.Core.Playing;
using Rowl.Editor.Core.Exporting;
using Rowl.Editor.Core.Services;
using Rowl.Editor.Core.Sharing;
using Rowl.Editor.Core.Sound;

namespace Rowl.Editor.Core.Panels;

/// <summary>What a panel is, without knowing how it looks. Panels of plugins are described the same way.</summary>
public interface IPanelDescriptor
{
    /// <summary>Stays the same for ever: layouts are saved with it.</summary>
    string Id { get; }

    string TitleKey { get; }

    /// <summary>What people read, in the language that is used now.</summary>
    string Title => Words.Get(TitleKey);

    /// <summary>The name of its picture.</summary>
    string Icon { get; }

    IPanelViewModel CreateViewModel(IEditorServices services);
}

/// <summary>What a panel shows. Disposing of it ends all it listens to.</summary>
public interface IPanelViewModel : INotifyPropertyChanged, IDisposable;

/// <summary>All a panel gets; panels do not know each other.</summary>
public interface IEditorServices
{
    IProject Project { get; }

    ICommandBus Commands { get; }

    IEventBus Events { get; }

    ISelectionService Selection { get; }

    /// <summary>What the author hears now.</summary>
    SoundRoom Sounds { get; }

    /// <summary>The game while the author plays it.</summary>
    GameRoom Game { get; }

    /// <summary>What is not right in the project.</summary>
    IssueWatch Issues { get; }

    /// <summary>Where finished games come from and go.</summary>
    ExportPlaces Places { get; }

    /// <summary>The games that are made for players.</summary>
    ExportRoom Exports { get; }

    /// <summary>Working on the project with others.</summary>
    ShareRoom Shares { get; }

    /// <summary>The keys that an action has now, by its id; people can choose others.</summary>
    Func<string, string> KeysOf { get; }

    /// <summary>Everything that can be done now. Languages, plugins and authors change it.</summary>
    Func<IReadOnlyList<NamedKeys>> Actions { get; }

    /// <summary>What somebody chose for the whole editor; null where nothing is kept.</summary>
    SettingsService? Settings { get; }
}

public sealed record EditorServices(
    IProject Project, ICommandBus Commands, IEventBus Events, ISelectionService Selection) : IEditorServices, IDisposable
{
    public SoundRoom Sounds { get; } = new(Project);

    private GameRoom? game;

    public GameRoom Game => game ??= new(Project, Events, Sounds);

    private IssueWatch? issues;

    /// <summary>Nobody looks before somebody wants to know.</summary>
    public IssueWatch Issues => issues ??= new(Project, Events);

    public ExportPlaces Places { get; init; } = new("", "", "");

    private ExportRoom? exports;

    public ExportRoom Exports => exports ??= new(Project, Events, Places);

    private ShareRoom? shares;

    public ShareRoom Shares => shares ??= new(Project, Events, ShareKeys.Beside(Places.Key));

    public Func<IReadOnlyList<NamedKeys>> Actions { get; init; } = () => [];

    public Func<string, string> KeysOf { get; init; } = _ => "";

    public SettingsService? Settings { get; init; }

    public void Dispose()
    {
        issues?.Dispose();
        game?.Dispose();
        exports?.Dispose();
        shares?.Dispose();
        Sounds.Dispose();
    }
}

public sealed record PanelDescriptor(
    string Id, string TitleKey, string Icon, Func<IEditorServices, IPanelViewModel> Create)
    : IPanelDescriptor
{
    public IPanelViewModel CreateViewModel(IEditorServices services) => Create(services);
}

/// <summary>The one list of all panels there are.</summary>
public interface IPanelRegistry
{
    IReadOnlyList<IPanelDescriptor> All { get; }

    IPanelDescriptor? Find(string id);

    void Add(IPanelDescriptor panel);
}

public sealed class PanelRegistry : IPanelRegistry
{
    private readonly List<IPanelDescriptor> panels = [];

    public IReadOnlyList<IPanelDescriptor> All => panels;

    public IPanelDescriptor? Find(string id) => panels.Find(panel => panel.Id == id);

    public void Add(IPanelDescriptor panel)
    {
        if (Find(panel.Id) is not null)
        {
            throw new ArgumentException($"There is a panel {panel.Id} already.", nameof(panel));
        }
        panels.Add(panel);
    }
}

/// <summary>
/// The panels of an open project. Each is made once, when it is first needed, and lives until the
/// project is closed: another layout only shows it at another place.
/// </summary>
public sealed class PanelSet(IPanelRegistry registry, IEditorServices services) : IDisposable
{
    private readonly Dictionary<string, IPanelViewModel> open = [];

    public IPanelViewModel Get(string id)
    {
        if (!open.TryGetValue(id, out var panel))
        {
            var descriptor = registry.Find(id) ?? throw new KeyNotFoundException($"There is no panel {id}.");
            open[id] = panel = descriptor.CreateViewModel(services);
        }
        return panel;
    }

    public void Dispose()
    {
        foreach (var panel in open.Values)
        {
            panel.Dispose();
        }
        open.Clear();
    }
}
