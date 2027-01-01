// SPDX-License-Identifier: FSL-1.1-MIT
using CommunityToolkit.Mvvm.ComponentModel;
using CommunityToolkit.Mvvm.Input;
using Rowl.Bridge;
using Rowl.Editor.Core.Models;
using Rowl.Editor.Core.Guides;
using Rowl.Editor.Core.Panels;
using Rowl.Editor.Core.Playing;
using Rowl.Editor.Core.Exporting;
using Rowl.Editor.Core.Services;
using Rowl.Editor.Core.ViewModels.Lessons;

namespace Rowl.Editor.Core.ViewModels;

/// <summary>The window around the panels. It knows which panels there are, but not what they show.</summary>
public sealed partial class ShellViewModel : ObservableObject, IDisposable
{
    private readonly ITextStore store;
    private ProjectSession? session;
    private int opening;
    private string? name;
    private EditorServices? services;

    /// <summary>The projects of this person; without it none are remembered.</summary>
    public ProjectShelf? Shelf { get; init; }

    /// <summary>What shows somebody how things are done; null where there is nothing of the kind.</summary>
    public Lessons.LessonRoom? Lessons { get; set; }

    /// <summary>What is seen while no project is open.</summary>
    public HomeViewModel? Home => Shelf is null ? null : home ??= new HomeViewModel(this, Shelf);

    private HomeViewModel? home;

    [ObservableProperty]
    public partial PanelSet? Panels { get; private set; }

    [ObservableProperty]
    public partial Desk Desk { get; private set; }

    /// <summary>How much room all panels have together.</summary>
    public Area Room { get; set; } = new(0, 0, 1280, 720);

    [ObservableProperty]
    public partial string Title { get; private set; } = Words.Get("App.Title");

    /// <summary>Where finished games come from and go.</summary>
    public ExportPlaces Places { get; init; } = new("", "", "");

    [ObservableProperty]
    public partial string? Notice { get; private set; }

    /// <summary>How many mistakes the project has.</summary>
    [ObservableProperty]
    public partial int MistakeCount { get; private set; }

    [ObservableProperty]
    [NotifyCanExecuteChangedFor(nameof(UndoCommand))]
    private partial bool CanUndo { get; set; }

    [ObservableProperty]
    [NotifyCanExecuteChangedFor(nameof(RedoCommand))]
    private partial bool CanRedo { get; set; }

    public ShellViewModel(IPanelRegistry registry, ITextStore store)
    {
        Registry = registry;
        this.store = store;
        var saved = store.Read();
        Desk = (saved is null ? null : Desk.Load(saved, id => registry.Find(id) is not null)) ?? BuiltInPanels.DefaultDesk;
        AddActions();
    }

    /// <summary>What somebody chose for the whole editor.</summary>
    public SettingsService? Settings { get; set; }

    /// <summary>What only the window can do: show the settings, a list, or a folder to choose.</summary>
    public event Action<string>? Asked;

    /// <summary>A panel wants somebody to choose something.</summary>
    public event Action<PickList>? Picking;

    /// <summary>Everything is said in another language from now on.</summary>
    public void Speak()
    {
        AddActions();
        Notice = null;
        home = null;
        Title = TitleOf(name);
        if (Panels is { } old)
        {
            // Their view models have words in them. What was written is in the project already.
            Panels = new PanelSet(Registry, services!);
            old.Dispose();
        }
    }

    [System.Diagnostics.CodeAnalysis.MemberNotNull(nameof(Actions))]
    private void AddActions()
    {
        Actions = new ActionRegistry { Chosen = Actions?.Chosen ?? new Dictionary<string, string>() };
        foreach (var (id, keys) in new[] { ("palette", "Ctrl+K"), ("open", "Ctrl+O"), ("settings", "Ctrl+OemComma"), ("lessons", "Shift+F1") })
        {
            Actions.Add(id, keys, () => Asked?.Invoke(id));
        }
        Actions.Add("guide", "F1", ShowGuide);
        Actions.Add("home", "", Leave, () => session is not null && Shelf is not null);
        Actions.Add("undo", "Ctrl+Z", () => UndoCommand.Execute(null), () => UndoCommand.CanExecute(null));
        Actions.Add("redo", "Ctrl+Y|Ctrl+Shift+Z", () => RedoCommand.Execute(null), () => RedoCommand.CanExecute(null));
        foreach (var (id, keys) in new[]
        {
            ("menu", "Ctrl+OemPeriod"), ("move-up", "Ctrl+Shift+Up"), ("move-down", "Ctrl+Shift+Down"), ("duplicate", "Ctrl+D"),
            ("remove", "Ctrl+Shift+K"), ("follow", "Ctrl+Enter"), ("scene-new", "Ctrl+N"), ("scene-next", "Ctrl+PageDown"), ("scene-before", "Ctrl+PageUp"),
            ("copy", "Ctrl+C"), ("cut", "Ctrl+X"), ("paste", "Ctrl+V"), ("select-all", "Ctrl+A"), ("select-others", "Ctrl+Shift+I"), ("rename", "F2"),
            ("tidy", ""), ("note", ""), ("group", "Ctrl+G"), ("fit", "Ctrl+0"), ("larger", "Ctrl+OemPlus"), ("smaller", "Ctrl+OemMinus"),
        })
        {
            // The panel that somebody is in does it, in its own way.
            IDoes? Here() => Desk.Now.Focus is { } focus && Desk.Now.Has(focus) ? Panels?.Get(focus) as IDoes : null;
            Actions.Add(id, keys, () => Here()?.Do(id), () => Here()?.Can(id) == true);
        }
        GameRoom? Game() => services?.Game;
        Actions.Add("play", "F5", PlayOrPause, () => session is not null);
        Actions.Add("play-start", "Ctrl+F5", () => GameViewModel.PlayFrom(services!, null, null), () => session is not null);
        Actions.Add("play-stop", "Shift+F5", () => Game()?.Stop(), () => Game()?.IsOn == true);
        Actions.Add("play-step", "F10", () => Game()?.Step(), () => Game()?.State.Running == true);
        Actions.Add("play-back", "Shift+F10", () => Game()?.Back(), () => Game()?.State.Running == true);
        Actions.Add("play-mark", "F9", () => GameViewModel.Mark(services!), () => services?.Selection.Scene is not null);
        // Everything is on the disk already, so what others call saving is to give this moment a name.
        Actions.Add("point", "Ctrl+S", () =>
        {
            services!.Selection.Bring(new Subject("point"), BuiltInPanels.History);
            services.Events.Publish(new PanelAsked(BuiltInPanels.History));
        }, () => session is not null);
        Actions.Add("export", "Ctrl+E", () => ShowBeside(BuiltInPanels.Export), () => session is not null);
        Actions.Add("share", "", () => ShowBeside(BuiltInPanels.Share), () => session is not null);
        DeskActions.AddTo(Actions, this);
        foreach (var command in Commands)
        {
            // What the editor does with a key is not another thing after somebody added a plugin.
            var taken = Actions.All.SelectMany(action => action.Keys.Split('|')).ToHashSet();
            Actions.Add(new EditorAction(
                command.Id, command.Name(), string.Join('|', command.Keys.Split('|').Where(one => !taken.Contains(one))),
                () => command.Run(services!), () => session is not null && command.CanRun()));
        }
    }

    /// <summary>What plugins can do.</summary>
    public IReadOnlyList<PluginCommand> Commands
    {
        get;
        set
        {
            field = value;
            AddActions();
        }
    } = [];

    /// <summary>In the box of whatever this workspace is for: there is room, and it is out of the way afterwards.</summary>
    private void ShowBeside(string panel) => Arrange(desk =>
    {
        var main = BuiltInPanels.MainOf(desk.Now);
        return main is null || desk.Now.Has(panel) ? desk.Open(panel, Room) : desk.OpenIn(panel, main);
    });

    /// <summary>The guide, at what helps where the author is. Without a project there are no panels, so it stands in front.</summary>
    private void ShowGuide()
    {
        if (services is null)
        {
            Asked?.Invoke("guide");
            return;
        }
        if (Desk.Now.Focus is { } focus && focus != BuiltInPanels.Guide)
        {
            services.Selection.Bring(new Subject(GuideBook.PageOf(focus)), BuiltInPanels.Guide);
        }
        ShowBeside(BuiltInPanels.Guide);
    }

    /// <summary>Begins where the author is; a game that runs stands still or goes on.</summary>
    private void PlayOrPause()
    {
        if (services!.Game.IsStarting)
        {
            return;
        }
        if (services.Game.State.Running)
        {
            services.Game.TogglePause();
            return;
        }
        services.Events.Publish(new PanelAsked(BuiltInPanels.Game, Here: true));
        _ = GameViewModel.PlayHereAsync(services);
    }

    public IPanelRegistry Registry { get; }

    /// <summary>Everything that can be done from the keyboard.</summary>
    public ActionRegistry Actions { get; private set; }

    /// <summary>Puts panels somewhere else.</summary>
    public void Arrange(Func<Desk, Desk> change) => Desk = change(Desk);

    /// <summary>The folder of the open project.</summary>
    public string? Folder => session?.Folder;

    /// <summary>Says something that is not about the project itself.</summary>
    public void Tell(string notice) => Notice = notice;

    /// <summary>Phones end programs without telling them, so this is done whenever nobody looks.</summary>
    public void SaveLayout() => store.Write((own ?? Desk).Save());

    /// <summary>What the author arranged, while a lesson arranges the panels.</summary>
    private Desk? own;

    /// <summary>Other panels for a while. What the author arranged is kept, also when the editor ends meanwhile.</summary>
    public void Lend(Desk desk)
    {
        own ??= Desk;
        Desk = desk;
    }

    /// <summary>Everything is again where the author had it.</summary>
    public void TakeBack()
    {
        if (own is { } before)
        {
            own = null;
            Desk = LessonDesk.Back(before, Desk);
        }
    }

    /// <summary>Opens the folder of a project; the one before is closed if that worked.</summary>
    public async Task<bool> OpenAsync(string folder)
    {
        var turn = ++opening;
        var events = new EventBus();
        ProjectSession? next = null;
        string? called;
        try
        {
            next = await ProjectSession.OpenAsync(folder, events);
            called = ModFile.NameOf(folder) ?? (await next.OutlineAsync()).Project?.Name;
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
        events.Subscribe<PanelAsked>(what => Arrange(desk =>
        {
            // Rather to the workspace that is made for it than into this one.
            var there = what.Here || desk.Now.Has(what.Panel) ? null : desk.Workspaces.FirstOrDefault(one => one.Has(what.Panel));
            return (there is null ? desk : desk.GoTo(there.Id)).Open(what.Panel, Room);
        }));
        events.Subscribe<RoomAsked>(what => Arrange(desk => what.All == (desk.Now.Full == what.Panel) ? desk : desk.ToggleFull(what.Panel)));
        events.Subscribe<PickAsked>(what =>
        {
            if (Picking is { } show)
            {
                show(what.List);
            }
            else
            {
                what.List.Leave();
            }
        });
        events.Subscribe<Noticed>(what => Tell(what.Text));
        events.Subscribe<EngineRestarted>(_ =>
            Notice = session == next ? Words.Get("App.EngineRestarted") : Notice);
        Notice = null;
        name = called ?? Path.GetFileName(folder);
        Title = TitleOf(name);
        services = new EditorServices(next, next, events, new SelectionService(events))
        {
            Places = Places,
            Settings = Settings,
            Actions = () => Actions.Named,
            KeysOf = id => Actions.All.FirstOrDefault(one => one.Id == id) is { } action ? Actions.KeysOf(action) : "",
        };
        var issues = services.Issues;
        issues.Changed += () => MistakeCount = session == next ? issues.Mistakes : MistakeCount;
        Panels = new PanelSet(Registry, services);
        Shelf?.Opened(folder, name);
        _ = PictureAsync(next);
        return true;
    }

    /// <summary>What the open project is called.</summary>
    public string? ProjectName => session is null ? null : name;

    /// <summary>Goes back to where no project is open.</summary>
    public void Leave()
    {
        opening++;
        if (session is { } open)
        {
            // It is asked before the project is closed, so it is still answered.
            _ = PictureAsync(open);
        }
        Close();
        Notice = null;
        Title = TitleOf(null);
        home?.Tell(null);
        home?.Refresh();
    }

    /// <summary>The first scene, for the list of projects.</summary>
    private async Task PictureAsync(ProjectSession project)
    {
        const int Width = 480;
        if (Shelf is not { Draw: not null } shelf)
        {
            return;
        }
        try
        {
            if (await project.CoverAsync(Width) is var (height, pixels))
            {
                await Task.Run(() => shelf.Picture(project.Folder, Width, height, pixels));
                if (session is null)
                {
                    home?.Refresh();
                }
            }
        }
        catch (Exception error) when (error is BridgeException or ObjectDisposedException)
        {
            // It keeps the picture that it has.
        }
    }

    /// <summary>Files that were dropped where nothing else wants them go to the folders of their kinds.</summary>
    public async Task ImportAsync(IReadOnlyList<string> paths)
    {
        if (services is not { } open)
        {
            return;
        }
        try
        {
            var done = await AssetImport.RunAsync(open.Commands, paths, "", text => Notice = text);
            Notice = AssetsViewModel.InWords(done) ?? Words.Get("Assets.Taken", done.Assets.Count);
        }
        catch (Exception error) when (error is BridgeException or ObjectDisposedException)
        {
            Notice = error is BridgeException told ? Mistakes.InWords(told) : null;
        }
    }

    /// <summary>The author has come back from another program that may have changed files.</summary>
    public async Task ReturnAsync()
    {
        try
        {
            await (session?.RefreshAsync() ?? Task.CompletedTask);
            services?.Events.Publish(new Returned());
        }
        catch (Exception error) when (error is BridgeException or ObjectDisposedException)
        {
            Notice = error is BridgeException told ? Mistakes.InWords(told) : null;
        }
    }

    public void Dispose()
    {
        opening++;
        Lessons?.Dispose();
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

    private static string TitleOf(string? project) =>
        project is null ? Words.Get("App.Title") : $"{project} — {Words.Get("App.Title")}";

    /// <summary>What the open project offers; nothing if there is none.</summary>
    public IEditorServices? Services => services;

    private void Close()
    {
        Panels?.Dispose();
        Panels = null;
        services?.Dispose();
        session?.Dispose();
        (session, services, name) = (null, null, null);
        (CanUndo, CanRedo, MistakeCount) = (false, false, 0);
    }

    partial void OnNoticeChanged(string? value)
    {
        if (value is not null)
        {
            Activity.Note("info", "editor.notice", ("message", value));
        }
    }

    partial void OnDeskChanged(Desk oldValue, Desk newValue)
    {
        if (oldValue is { } before && before.Now.Id != newValue.Now.Id)
        {
            Activity.Note("info", "editor.workspace", ("workspace", newValue.Now.Id));
        }
    }
}

/// <summary>The panels that come with the editor. They are added like those of anybody else.</summary>
public static class BuiltInPanels
{
    public const string Scenes = "rowl.scenes";
    public const string Objects = "rowl.objects";
    public const string Script = "rowl.script";
    public const string Flow = "rowl.flow";
    public const string Scene = "rowl.scene";
    public const string Inspector = "rowl.inspector";
    public const string Issues = "rowl.issues";
    public const string Assets = "rowl.assets";
    public const string Characters = "rowl.characters";
    public const string Sounds = "rowl.sound";
    public const string Motion = "rowl.motion";
    public const string Screens = "rowl.screens";
    public const string Styles = "rowl.styles";
    public const string Variables = "rowl.variables";
    public const string Achievements = "rowl.achievements";
    public const string Items = "rowl.items";
    public const string Chats = "rowl.chats";
    public const string Gallery = "rowl.gallery";
    public const string MusicRoom = "rowl.music_room";
    public const string Endings = "rowl.endings";
    public const string Translations = "rowl.translations";
    public const string Code = "rowl.code";
    public const string Log = "rowl.log";
    public const string History = "rowl.history";
    public const string Game = "rowl.game";
    public const string Export = "rowl.export";
    public const string Share = "rowl.share";
    public const string Guide = "rowl.guide";

    /// <summary>The panel that a workspace is there for.</summary>
    public static string? MainOf(Workspace one) => Main.FirstOrDefault(one.Has);

    /// <summary>What workspaces are for, the largest first.</summary>
    internal static IReadOnlyList<string> Main { get; } = [Script, Flow, Characters, Sounds, Motion, Screens, Translations, Scene];

    /// <summary>The workspaces that the editor comes with.</summary>
    public static Desk DefaultDesk => new(
        For("write", WriteLayout), For("flow", FlowLayout), For("scene", DefaultLayout),
        For("cast", CastLayout), For("sound", SoundLayout),
        For("motion", MotionLayout), For("screens", ScreensLayout),
        For("translate", TranslateLayout));

    /// <summary>The author begins in the panel that the workspace is there for.</summary>
    private static Workspace For(string id, PanelLayout tiles)
    {
        var one = new Workspace(id, tiles);
        return one with { Focus = MainOf(one) ?? one.Focus };
    }

    private static PanelLayout WriteLayout { get; } = new SplitLayout(
        false, 0.2, new TabsLayout(Scenes),
        new SplitLayout(false, 0.66, new TabsLayout(Script, Code), new SplitLayout(true, 0.4, new TabsLayout(Scene, Game), new TabsLayout(Inspector, Issues, History, Log))));

    private static PanelLayout FlowLayout { get; } = new SplitLayout(
        false, 0.18, new TabsLayout(Scenes),
        new SplitLayout(false, 0.7, new TabsLayout(Flow), new SplitLayout(true, 0.4, new TabsLayout(Scene, Game, Variables), new TabsLayout(Inspector, Issues))));

    private static PanelLayout DefaultLayout { get; } = new SplitLayout(
        false, 0.22, new SplitLayout(true, 0.45, new TabsLayout(Scenes), new TabsLayout(Objects)),
        new SplitLayout(false, 0.64, new SplitLayout(true, 0.66, new TabsLayout(Scene, Game), new TabsLayout(Assets)), new TabsLayout(Inspector, Issues)));

    private static PanelLayout CastLayout { get; } = new SplitLayout(false, 0.72, new TabsLayout(Characters), new TabsLayout(Inspector, Assets));

    private static PanelLayout SoundLayout { get; } = new SplitLayout(
        false, 0.68, new TabsLayout(Sounds), new SplitLayout(true, 0.4, new TabsLayout(Scene), new TabsLayout(Inspector, Assets)));

    private static PanelLayout MotionLayout { get; } = new SplitLayout(
        false, 0.2, new SplitLayout(true, 0.45, new TabsLayout(Scenes), new TabsLayout(Objects)), new TabsLayout(Motion, Inspector));

    private static PanelLayout ScreensLayout { get; } = new SplitLayout(false, 0.72, new TabsLayout(Screens, Styles), new TabsLayout(Inspector, Assets));

    private static PanelLayout TranslateLayout { get; } = new SplitLayout(
        false, 0.66, new TabsLayout(Translations), new SplitLayout(true, 0.45, new TabsLayout(Scene, Screens), new TabsLayout(Inspector, Issues)));

    public static void AddTo(IPanelRegistry registry)
    {
        registry.Add(new PanelDescriptor(
            Scenes, "Panel.Scenes", "Folder", services => new ScenesViewModel(services)));
        registry.Add(new PanelDescriptor(
            Objects, "Panel.Objects", "Layers", services => new ObjectsViewModel(services)));
        registry.Add(new PanelDescriptor(
            Assets, "Panel.Assets", "Bag", services => new AssetsViewModel(services)));
        registry.Add(new PanelDescriptor(
            Characters, "Panel.Characters", "Person", services => new CharactersViewModel(services)));
        registry.Add(new PanelDescriptor(
            Sounds, "Panel.Sound", "Sound", services => new SoundsViewModel(services)));
        registry.Add(new PanelDescriptor(
            Motion, "Panel.Motion", "Speed", services => new MotionViewModel(services)));
        registry.Add(new PanelDescriptor(
            Screens, "Panel.Screens", "UiPanel", services => new ScreensViewModel(services)));
        registry.Add(new PanelDescriptor(
            Styles, "Panel.Styles", "Sliders", services => new StylesViewModel(services)));
        registry.Add(new PanelDescriptor(
            Variables, "Panel.Variables", "Var", services => new VariablesViewModel(services)));
        registry.Add(new PanelDescriptor(
            Achievements, "Panel.Achievements", "Cup", services => new AchievementsViewModel(services)));
        registry.Add(new PanelDescriptor(
            Items, "Panel.Items", "Key", services => new ItemsViewModel(services)));
        registry.Add(new PanelDescriptor(
            Chats, "Panel.Chats", "Chat", services => new ChatsViewModel(services)));
        registry.Add(new PanelDescriptor(
            Gallery, "Panel.Gallery", "Image", services => new GalleryViewModel(services)));
        registry.Add(new PanelDescriptor(
            MusicRoom, "Panel.MusicRoom", "Music", services => new MusicRoomViewModel(services)));
        registry.Add(new PanelDescriptor(
            Endings, "Panel.Endings", "Flag", services => new EndingsViewModel(services)));
        registry.Add(new PanelDescriptor(
            Translations, "Panel.Translations", "Translate", services => new TranslationsViewModel(services)));
        registry.Add(new PanelDescriptor(
            Code, "Panel.Code", "Code", services => new CodeViewModel(services)));
        registry.Add(new PanelDescriptor(
            Script, "Panel.Script", "Book", services => new ScriptViewModel(services)));
        registry.Add(new PanelDescriptor(
            Flow, "Panel.Flow", "Branch", services => new FlowViewModel(services)));
        registry.Add(new PanelDescriptor(
            Scene, "Panel.Scene", "Image", services => new SceneViewModel(services)));
        registry.Add(new PanelDescriptor(
            Game, "Panel.Game", "Play", services => new GameViewModel(services)));
        registry.Add(new PanelDescriptor(
            Inspector, "Panel.Inspector", "Sliders", services => new InspectorViewModel(services)));
        registry.Add(new PanelDescriptor(
            Issues, "Panel.Issues", "Warn", services => new IssuesViewModel(services)));
        registry.Add(new PanelDescriptor(
            History, "Panel.History", "History", services => new HistoryViewModel(services)));
        registry.Add(new PanelDescriptor(
            Export, "Panel.Export", "Popout", services => new ExportViewModel(services)));
        registry.Add(new PanelDescriptor(
            Share, "Panel.Share", "People", services => new ShareViewModel(services)));
        registry.Add(new PanelDescriptor(
            Log, "Panel.Log", "Terminal", services => new LogViewModel(services)));
        registry.Add(new PanelDescriptor(
            Guide, "Panel.Guide", "Book", services => new GuidePanelViewModel(services)));
    }
}
