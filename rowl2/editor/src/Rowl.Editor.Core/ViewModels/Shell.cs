// SPDX-License-Identifier: FSL-1.1-MIT
using CommunityToolkit.Mvvm.ComponentModel;
using CommunityToolkit.Mvvm.Input;
using Rowl.Bridge;
using Rowl.Editor.Core.Panels;
using Rowl.Editor.Core.Services;

namespace Rowl.Editor.Core.ViewModels;

/// <summary>The window around the panels. It knows which panels there are, but not what they show.</summary>
public sealed partial class ShellViewModel : ObservableObject, IDisposable
{
    private readonly ILayoutStore store;
    private ProjectSession? session;
    private int opening;

    [ObservableProperty]
    public partial PanelSet? Panels { get; private set; }

    [ObservableProperty]
    public partial PanelLayout Layout { get; set; }

    [ObservableProperty]
    public partial string Title { get; private set; } = Words.Get("App.Title");

    [ObservableProperty]
    public partial string? Notice { get; private set; } = Words.Get("App.Welcome");

    [ObservableProperty]
    [NotifyCanExecuteChangedFor(nameof(UndoCommand))]
    private partial bool CanUndo { get; set; }

    [ObservableProperty]
    [NotifyCanExecuteChangedFor(nameof(RedoCommand))]
    private partial bool CanRedo { get; set; }

    public ShellViewModel(IPanelRegistry registry, ILayoutStore store)
    {
        Registry = registry;
        this.store = store;
        var saved = store.Read();
        Layout = (saved is null ? null : PanelLayout.Load(saved, id => registry.Find(id) is not null))
            ?? BuiltInPanels.DefaultLayout;
    }

    public IPanelRegistry Registry { get; }

    /// <summary>The folder of the open project.</summary>
    public string? Folder => session?.Folder;

    /// <summary>Says something that is not about the project itself.</summary>
    public void Tell(string notice) => Notice = notice;

    /// <summary>Phones end programs without telling them, so this is done whenever nobody looks.</summary>
    public void SaveLayout() => store.Write(Layout.Save());

    /// <summary>Opens the folder of a project; the one before is closed if that worked.</summary>
    public async Task<bool> OpenAsync(string folder)
    {
        var turn = ++opening;
        var events = new EventBus();
        ProjectSession? next = null;
        string? name;
        try
        {
            next = await ProjectSession.OpenAsync(folder, events);
            name = (await next.OutlineAsync()).Project?.Name;
        }
        catch (BridgeException error)
        {
            next?.Dispose();
            if (turn == opening)
            {
                Notice = Words.Get("App.OpenFailed", error.Message);
            }
            return false;
        }
        if (turn != opening)
        {
            // Another one was opened since, or the window was closed.
            next.Dispose();
            return false;
        }
        Close();
        session = next;
        // What a project still had to tell when it was closed does not concern the next one.
        events.Subscribe<HistoryChanged>(history =>
        {
            if (session == next)
            {
                (CanUndo, CanRedo) = (history.Undo > 0, history.Redo > 0);
            }
        });
        events.Subscribe<EngineRestarted>(_ =>
            Notice = session == next ? Words.Get("App.EngineRestarted") : Notice);
        Notice = null;
        Title = $"{name ?? Path.GetFileName(folder)} — {Words.Get("App.Title")}";
        Panels = new PanelSet(Registry, new EditorServices(next, next, events, new SelectionService(events)));
        return true;
    }

    /// <summary>The author has come back from another program that may have changed files.</summary>
    public async Task ReturnAsync()
    {
        try
        {
            await (session?.RefreshAsync() ?? Task.CompletedTask);
        }
        catch (Exception error) when (error is BridgeException or ObjectDisposedException)
        {
            Notice = error is BridgeException told ? Mistakes.InWords(told) : null;
        }
    }

    public void Dispose()
    {
        opening++;
        SaveLayout();
        Close();
    }

    [RelayCommand(CanExecute = nameof(CanUndo))]
    private Task UndoAsync() => Step(session!.UndoAsync());

    [RelayCommand(CanExecute = nameof(CanRedo))]
    private Task RedoAsync() => Step(session!.RedoAsync());

    private async Task Step(Task step)
    {
        try
        {
            await step;
            Notice = null;
        }
        catch (BridgeException error)
        {
            Notice = Mistakes.InWords(error);
        }
        catch (ObjectDisposedException)
        {
            // The project was closed meanwhile.
        }
    }

    private void Close()
    {
        Panels?.Dispose();
        Panels = null;
        session?.Dispose();
        session = null;
        (CanUndo, CanRedo) = (false, false);
    }
}

/// <summary>The panels that come with the editor. They are added like those of anybody else.</summary>
public static class BuiltInPanels
{
    public const string Scenes = "rowl.scenes";
    public const string Scene = "rowl.scene";
    public const string Inspector = "rowl.inspector";
    public const string Issues = "rowl.issues";

    public static PanelLayout DefaultLayout { get; } = new SplitLayout(
        false, 0.22, new TabsLayout(Scenes),
        new SplitLayout(false, 0.64, new TabsLayout(Scene), new TabsLayout(Inspector, Issues)));

    public static void AddTo(IPanelRegistry registry)
    {
        registry.Add(new PanelDescriptor(
            Scenes, "Panel.Scenes", PhonePanelBehavior.PrimaryTab, services => new ScenesViewModel(services)));
        registry.Add(new PanelDescriptor(
            Scene, "Panel.Scene", PhonePanelBehavior.PrimaryTab, services => new SceneViewModel(services)));
        registry.Add(new PanelDescriptor(
            Inspector, "Panel.Inspector", PhonePanelBehavior.BottomSheet, services => new InspectorViewModel(services)));
        registry.Add(new PanelDescriptor(
            Issues, "Panel.Issues", PhonePanelBehavior.ModeOnly, services => new IssuesViewModel(services)));
    }
}
