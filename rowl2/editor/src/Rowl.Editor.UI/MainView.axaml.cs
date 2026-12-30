// SPDX-License-Identifier: FSL-1.1-MIT
using System.ComponentModel;
using Avalonia;
using Avalonia.Automation;
using Avalonia.Controls;
using Avalonia.Controls.ApplicationLifetimes;
using Avalonia.Controls.Platform;
using Avalonia.Input;
using Avalonia.Interactivity;
using Avalonia.Media;
using Avalonia.Threading;
using Rowl.Editor.Core;
using Rowl.Editor.Core.Panels;
using Rowl.Editor.Core.Playing;
using Rowl.Editor.Core.Services;
using Rowl.Editor.Core.ViewModels;
using Rowl.Editor.Core.ViewModels.Lessons;
using Rowl.Editor.UI.Lessons;
using Rowl.Editor.UI.Panels;
using Rowl.Editor.UI.Settings;
using Rowl.Editor.UI.Theme;

namespace Rowl.Editor.UI;

/// <summary>The commands above and the panels below.</summary>
public sealed partial class MainView : UserControl
{
    private readonly ShellViewModel shell;
    private readonly PanelViewRegistry views;
    private readonly IPlatform platform;
    private readonly SettingsService settings;
    private readonly Look look;
    private readonly LanguageFolder languages;
    private readonly EditorUpdates updates;
    private readonly Func<Stream?> notices;
    private Control? returnTo;
    private readonly DispatcherTimer saving = new() { Interval = TimeSpan.FromSeconds(1) };
    private DeskView? desk;
    private readonly LessonRoom lessons;
    private readonly LessonLayer lesson;
    private readonly PanelHints hints;
    private readonly PluginList? plugins;
    private GameRoom? game;
    private bool wasOn;
    private string? cameFrom;
    private ApartWindows? apart;
    private TopLevel? window;
    private int before;
    private long pressed;
    private KeyEventArgs? escape;
    private bool narrow;
    private bool picking;

    /// <summary>
    /// There is only room for one panel at a time: a phone, also one that lies, or a small window.
    /// </summary>
    private static bool IsNarrow(Size size) => size.Width < 600 || (size.Width < 1000 && size.Height < 480);

    public MainView(ShellViewModel shell, PanelViewRegistry views, IPlatform platform, SettingsService settings, Look look, LanguageFolder languages, PluginList? plugins = null)
    {
        (this.languages, this.plugins, updates, notices) = (languages, plugins, platform.Updates, platform.Notices);
        (this.platform, this.settings, this.look) = (platform, settings, look);
        this.shell = shell;
        this.views = views;
        DataContext = shell;
        ControlWords.Speak(Application.Current!);
        InitializeComponent();
        shell.Settings ??= settings;
        shell.Lessons ??= new LessonRoom(shell, settings);
        lessons = shell.Lessons;
        hints = new PanelHints(shell, settings, lessons);
        lesson = new LessonLayer(lessons, hints, Everything, Front, Above, () => desk);
        Over.Child = lesson;
        Front.PropertyChanged += (_, what) =>
        {
            if (what.Property == Decorator.ChildProperty)
            {
                OnFront();
            }
        };
        // What nobody else wants goes into the project.
        Carried.Accept(this, _ => shell.Panels is not null && Front.Child is null, _ => false, (_, _) => { }, _ => shell.ImportAsync);
        AddHandler(KeyDownEvent, OnEscape, RoutingStrategies.Bubble, handledEventsToo: true);
        Tools.SizeChanged += (_, _) => FitTools();
        Workspaces.SizeChanged += (_, _) => FitTools();
        saving.Tick += (_, _) =>
        {
            Save();
        };
    }

    private void Save()
    {
        saving.Stop();
        shell.SaveLayout();
        settings.Save();
    }

    /// <summary>As large and as lively as the author wants it.</summary>
    private void Fit()
    {
        window?.Classes.Set("still", look.LessMotion);
        FitScale();
        // The device may have another theme now.
        (Front.Child?.DataContext as SettingsViewModel)?.Refresh();
        saving.Start();
    }

    /// <summary>Where not everything fits beside each other, the workspaces have a row of their own below the rest.</summary>
    private void FitTools()
    {
        if (narrow)
        {
            return;
        }
        var rest = Tools.Children.Where(one => one != Workspaces && one != Notice && one.IsVisible).Sum(one => one.DesiredSize.Width + Tools.ItemSpacing);
        var fits = rest + Workspaces.DesiredSize.Width <= Tools.Bounds.Width;
        var last = Tools.Children.IndexOf(Notice) - 1;
        var (now, wanted) = (Tools.Children.IndexOf(Workspaces), fits ? Tools.Children.IndexOf(Redo) + 1 : last);
        // Behind Redo it counts itself, unless it is there already.
        if (now != wanted && Tools.Bounds.Width > 0)
        {
            Tools.Children.Move(now, wanted);
        }
    }

    /// <summary>A phone shows only what is used all the time; the rest is in a list.</summary>
    private void ShowTools()
    {
        var (open, wide) = (shell.Panels is not null, !narrow);
        (Export.IsVisible, Workspaces.IsVisible, AddPanel.IsVisible) = (open && wide, open && wide, open && wide);
        // What is needed most is where the thumb is.
        Tools.FarFrom = narrow ? Play : null;
        // Without a project there is nothing else in the row.
        (Settings.IsVisible, Search.IsVisible, More.IsVisible) = (wide || !open, wide || !open, open && narrow);
        Mistakes.IsVisible = wide && shell.MistakeCount > 0;
        Places.IsUpright = Bounds.Width < Bounds.Height;
        ShowPlaces();
        DockPanel.SetDock(Places, Places.IsUpright ? Dock.Bottom : Dock.Left);
        Dispatcher.UIThread.Post(FitTools);
    }

    /// <summary>Who writes on the screen needs the room between the keyboard and the panel.</summary>
    private void ShowPlaces() => Places.IsVisible = shell.Panels is not null && narrow && desk?.IsBare != true && !(Places.IsUpright && Everything.Margin.Bottom > 0);

    private void OnMore(object? sender, RoutedEventArgs what)
    {
        var menu = new MenuFlyout();
        if (shell.MistakeCount > 0)
        {
            menu.Items.Add(DeskView.Item("Warn", Words.Get("Issues.Count", shell.MistakeCount), "", () => OnMistakes(null, what)));
        }
        menu.Items.Add(DeskView.Item("Search", Words.Get("Action.palette"), "", () => OnAsked("palette")));
        menu.Items.Add(DeskView.Item("Popout", Words.Get("Action.export"), "", () => OnExport(null, what)));
        menu.Items.Add(DeskView.Item("Settings", Words.Get("App.Settings"), "", () => OnAsked("settings")));
        menu.Items.Add(DeskView.Item("Book", Words.Get("Action.guide"), "", () => shell.Actions.Find("guide").TryRun()));
        menu.Items.Add(DeskView.Item("Flag", Words.Get("Action.lessons"), "", () => OnAsked("lessons")));
        menu.ShowAt(More);
    }

    /// <summary>Not so large that a phone could not show a whole row any more.</summary>
    private void FitScale()
    {
        const double Least = 320;
        var scale = Bounds.Width > 0 ? Math.Min(look.Scale, Math.Max(Bounds.Width / Least, 1)) : look.Scale;
        if (Scaled.LayoutTransform is not ScaleTransform now || Math.Abs(now.ScaleX - scale) > 0.001)
        {
            Scaled.LayoutTransform = new ScaleTransform(scale, scale);
        }
    }

    /// <summary>Plays where the author is, or ends the game.</summary>
    private void OnPlay(object? sender, RoutedEventArgs what) => shell.Actions.Find(game?.IsOn == true ? "play-stop" : "play").TryRun();

    private void OnExport(object? sender, RoutedEventArgs what) => shell.Actions.Find("export").TryRun();

    private void OnGame(object? sender, PropertyChangedEventArgs? what)
    {
        var isOn = game?.IsOn == true;
        PlayIcon.Kind = isOn ? "Stop" : "Play";
        var name = Words.Get(isOn ? "Action.play-stop" : "Game.FromHere");
        ToolTip.SetTip(Play, name);
        AutomationProperties.SetName(Play, name);
        // On a phone the game covers what was being written; afterwards the author is there again.
        if (narrow && !isOn && wasOn && shell.Desk.Now is { Focus: BuiltInPanels.Game } now
            && (cameFrom is not null && now.Panels.Contains(cameFrom) ? cameFrom : BuiltInPanels.MainOf(now)) is { } panel)
        {
            shell.Arrange(desk => desk.FocusOn(panel));
        }
        wasOn = isOn;
        Bare();
    }

    /// <summary>On a phone a game has the whole screen while it is played.</summary>
    private void Bare()
    {
        var focus = shell.Desk.Now.Focus;
        cameFrom = focus == BuiltInPanels.Game ? cameFrom : focus;
        var bare = narrow && game?.IsOn == true && focus == BuiltInPanels.Game;
        if (desk is not null && desk.IsBare != bare)
        {
            desk.IsBare = bare;
        }
        // Without a project there is no desk, but the row is needed.
        if (Tools.IsVisible == bare)
        {
            Tools.IsVisible = !bare;
            ShowPlaces();
        }
    }

    /// <summary>The button of phones that leads back: out of what is open, step by step.</summary>
    private int InFront => OpenLists.Count(window) + (Front.Child is null ? 0 : 1);

    /// <summary>
    /// Android sends the button that leads back twice: as Escape when it goes down, which closes what is open, and
    /// as itself when it comes up.
    /// </summary>
    private void OnPressed(TopLevel? where, RoutedEventArgs what)
    {
        if (where != window || ReferenceEquals(escape, what))
        {
            return;
        }
        // A button that is held down comes again and again.
        if (what is not KeyEventArgs { Key: Key.Escape } key)
        {
            (escape, before) = (null, 0);
        }
        else if (!IsBackDone)
        {
            (escape, before) = (key, InFront);
        }
        pressed = Environment.TickCount64;
    }

    /// <summary>Whether the press that comes up now has done something already. A real Escape is long over.</summary>
    private bool IsBackDone => escape is not null && (escape.Handled || InFront < before) && Environment.TickCount64 - pressed < 1000;

    private void OnBack(object? sender, RoutedEventArgs what)
    {
        if (what.Handled)
        {
            return;
        }
        what.Handled = true;
        var isDone = IsBackDone;
        (escape, before) = (null, 0);
        if (isDone || OpenLists.Close(window))
        {
            // Nothing else goes with it.
        }
        else if (Front.Child is PaletteView list)
        {
            list.Quit();
        }
        else if (Front.Child is LessonDialog)
        {
            lessons.Leave();
        }
        else if (Front.Child is not null)
        {
            CloseFront();
        }
        else if (game?.IsOn == true)
        {
            game.Stop();
        }
        else if (narrow && shell.Panels is not null && BuiltInPanels.MainOf(shell.Desk.Now) is { } main && shell.Desk.Now.Focus != main)
        {
            shell.Arrange(desk => desk.FocusOn(main));
        }
        else
        {
            // The system goes to where the author came from; everything is saved.
            what.Handled = false;
        }
    }

    /// <summary>Another project has another game.</summary>
    private void FollowGame()
    {
        if (game is not null)
        {
            game.PropertyChanged -= OnGame;
        }
        // While a project closes, what belongs to it is still there for a moment.
        game = shell.Panels is null ? null : shell.Services?.Game;
        if (game is not null)
        {
            game.PropertyChanged += OnGame;
        }
        OnGame(null, null);
    }

    private void OnMistakes(object? sender, RoutedEventArgs what) => shell.Services?.Events.Publish(new PanelAsked(BuiltInPanels.Issues));

    /// <summary>Only seen while there are any.</summary>
    private void ShowMistakes()
    {
        Mistakes.IsVisible = shell.MistakeCount > 0 && !narrow;
        More.Classes.Set("mistaken", shell.MistakeCount > 0);
        var name = Words.Get("Issues.Count", shell.MistakeCount);
        ToolTip.SetTip(Mistakes, name);
        AutomationProperties.SetName(Mistakes, name);
    }

    private void OnSettings(object? sender, RoutedEventArgs what) => ShowSettings(0);

    internal void ShowSettings(int? open)
    {
        if (Front.Child is null && open is { } page)
        {
            var model = new SettingsViewModel(settings, () => look.Device, shell.Actions, languages, updates, plugins, notices);
            model.Page = model.Pages[Math.Min(page, model.Pages.Count - 1)];
            Front.Child = new SettingsView(model, CloseFront);
        }
    }

    /// <summary>What became of a new version is said once.</summary>
    internal void ShowUpdate() => ShowSettings(5);

    /// <summary>Something of the editor was asked for with keys or from the list.</summary>
    private void OnAsked(string what)
    {
        switch (what)
        {
            case "settings":
                ShowSettings(0);
                break;
            case "open":
                OpenFolder();
                break;
            case "lessons" when Front.Child is null:
                returnTo = window?.FocusManager?.GetFocusedElement() as Control;
                Front.Child = new LessonList(lessons, CloseFront);
                break;
            case "guide" when Front.Child is null:
                returnTo = window?.FocusManager?.GetFocusedElement() as Control;
                Front.Child = new GuideDialog(new GuideViewModel(() => shell.Actions.Named), CloseFront);
                break;
            case "palette" when Front.Child is null:
                returnTo = window?.FocusManager?.GetFocusedElement() as Control;
                Front.Child = new PaletteView(new PaletteList(shell), CloseFront);
                break;
        }
    }

    /// <summary>The lesson sees by itself that somebody opened the settings, or searches for something.</summary>
    private void OnFront()
    {
        lessons.Front = Front.Child switch
        {
            null => null,
            PaletteView { DataContext: PaletteList } => "palette",
            SettingsView => "settings",
            _ => "other",
        };
        ShowLesson();
    }

    private void OnLesson(object? sender, PropertyChangedEventArgs what)
    {
        if (what.PropertyName is nameof(lessons.Phase) or nameof(lessons.Now))
        {
            ShowLesson();
        }
    }

    /// <summary>What a lesson begins and ends with is in front of everything, like the settings.</summary>
    private void ShowLesson()
    {
        var wanted = lessons.Phase is LessonPhase.Welcome or LessonPhase.End ? lessons.Phase : LessonPhase.None;
        if (Front.Child is LessonDialog open)
        {
            if (open.Phase != wanted || open.Lesson != lessons.Now)
            {
                CloseFront();
            }
        }
        else if (Front.Child is null && wanted != LessonPhase.None && window is not null)
        {
            returnTo = window.FocusManager?.GetFocusedElement() as Control;
            Front.Child = new LessonDialog(lessons);
        }
    }

    private void OnPicking(PickList list)
    {
        if (Front.Child is not null)
        {
            list.Leave();
            return;
        }
        returnTo = window?.FocusManager?.GetFocusedElement() as Control;
        Front.Child = new PaletteView(list, CloseFront);
    }

    /// <summary>The page of the settings that is open; null if they are closed.</summary>
    internal int? SettingsPage => Front.Child is SettingsView { DataContext: SettingsViewModel model } ? model.Pages.ToList().IndexOf(model.Page) : null;

    private void CloseFront()
    {
        if (Front.Child is not { } view)
        {
            return;
        }
        // Half a code counts when somebody leaves its box.
        (returnTo ?? (Control)(Settings.IsVisible ? Settings : More)).Focus();
        Front.Child = null;
        (view.DataContext as IDisposable)?.Dispose();
        // Where they were may be gone.
        if (returnTo?.Focus() != true)
        {
            if (desk is not null)
            {
                desk.TakeFocus();
            }
            else
            {
                (Settings.IsVisible ? Settings : More).Focus();
            }
        }
        returnTo = null;
    }

    private void OnShell(object? sender, PropertyChangedEventArgs what)
    {
        switch (what.PropertyName)
        {
            case nameof(shell.Panels):
                ShowPanels();
                ShowTools();
                break;
            case nameof(shell.MistakeCount):
                ShowMistakes();
                break;
            case nameof(shell.Desk):
                ShowDesk();
                Bare();
                // Moving something changes this many times in a second.
                saving.Stop();
                saving.Start();
                break;
        }
    }

    private void ShowPanels()
    {
        CloseWindows();
        FollowGame();
        var panels = shell.Panels is { } open ? new PanelViews(views, open) : null;
        desk = panels is null ? null : new DeskView(shell, panels, CanSetApart) { Narrow = narrow };
        apart = panels is not null && CanSetApart ? new ApartWindows(shell, panels, look) : null;
        Place.Child = desk is not null ? desk : shell.Home is { } home ? new HomeView(home, platform.Projects, OpenFolder, lessons, () => OnAsked("lessons")) : null;
        ShowDesk();
        // What was clicked to open the project is gone.
        Dispatcher.UIThread.Post(() =>
        {
            if (window?.FocusManager?.GetFocusedElement() is null && Front.Child is null)
            {
                desk?.TakeFocus();
            }
        });
    }

    /// <summary>Phones and tablets have one window.</summary>
    private static bool CanSetApart => Application.Current?.ApplicationLifetime is not ISingleViewApplicationLifetime;

    private void ShowDesk()
    {
        Workspaces.Show(shell);
        Places.Show(shell);
        // A panel that got its own window must be let go of first, and the other way round.
        apart?.Leave(shell.Desk);
        desk?.Show(shell.Desk);
        apart?.Show(shell.Desk, window as Window);
    }

    private void CloseWindows()
    {
        apart?.Dispose();
        apart = null;
    }

    private void OnSearch(object? sender, RoutedEventArgs what) => OnAsked("palette");

    private void OnPanels(object? sender, RoutedEventArgs what) =>
        desk?.PanelMenu(AddPanel, id => shell.Arrange(now => now.Open(id, shell.Room)));

    /// <summary>
    /// Keys that are held together with others come before what is written in, or a box would undo only
    /// its own letters; single ones come after it.
    /// </summary>
    private void OnKeyFirst(object? sender, KeyEventArgs what)
    {
        // Where nothing has the focus yet, no box is asked, and it would never come here again.
        var isAlone = what.Source == window;
        if ((isAlone || (what.KeyModifiers & ~KeyModifiers.Shift) != KeyModifiers.None) && Front.Child is null)
        {
            Run(what);
        }
    }

    protected override void OnKeyDown(KeyEventArgs e)
    {
        base.OnKeyDown(e);
        if (e.Handled || Front.Child is not null)
        {
            return;
        }
        Run(e);
    }

    /// <summary>Boxes to write in also want this key, though most often for nothing.</summary>
    private void OnEscape(object? sender, KeyEventArgs what)
    {
        if (what is { Key: Key.Escape, KeyModifiers: KeyModifiers.None } && Front.Child is null && shell.Desk.Now.Full is not null && !(what.Source is GameSurface && game?.State.Running == true))
        {
            shell.Arrange(now => now.LeaveFull());
            what.Handled = true;
        }
    }

    private void Run(KeyEventArgs what) => what.Handled |= Keyboard.Find(shell.Actions, what)?.TryRun() == true;

    protected override void OnSizeChanged(SizeChangedEventArgs e)
    {
        base.OnSizeChanged(e);
        FitScale();
        lesson.IsDocked = IsNarrow(e.NewSize);
        lesson.IsLow = e.NewSize.Height < 480;
        if (narrow != IsNarrow(e.NewSize))
        {
            narrow = !narrow;
            hints.IsOff = lessons.ShowsOne = narrow;
            if (desk is not null)
            {
                desk.Narrow = narrow;
            }
        }
        Bare();
        ShowTools();
        Dispatcher.UIThread.Post(FitKeyboard);
    }

    protected override void OnAttachedToVisualTree(VisualTreeAttachmentEventArgs e)
    {
        base.OnAttachedToVisualTree(e);
        // On a phone the editor lives longer than its window, and must not hold on to old ones.
        shell.PropertyChanged += OnShell;
        shell.Asked += OnAsked;
        shell.Picking += OnPicking;
        lessons.PropertyChanged += OnLesson;
        hints.Begin();
        window = TopLevel.GetTopLevel(this);
        // Here and not at this view: nobody has the keyboard after what had it went away.
        window?.AddHandler(KeyDownEvent, OnKeyFirst, RoutingStrategies.Tunnel);
        window?.BackRequested += OnBack;
        OpenLists.Watch();
        OpenLists.Pressed += OnPressed;
        ShowPanels();
        ShowMistakes();
        ShowTools();
        ShowLesson();
        window?.Classes.Set("touch", platform.IsTouch);
        FlowDirection = Words.IsRightToLeft ? FlowDirection.RightToLeft : FlowDirection.LeftToRight;
        look.Changed += Fit;
        Fit();
        if (window?.InputPane is { } keyboard)
        {
            keyboard.StateChanged += OnKeyboard;
        }
        if (window?.InsetsManager is { } edges)
        {
            // As on new phones: elsewhere the system would make room for the keyboard by itself, and twice.
            edges.DisplayEdgeToEdgePreference = true;
            edges.SafeAreaChanged += OnEdges;
        }
    }

    protected override void OnDetachedFromVisualTree(VisualTreeAttachmentEventArgs e)
    {
        if (window?.InputPane is { } keyboard)
        {
            keyboard.StateChanged -= OnKeyboard;
        }
        if (window?.InsetsManager is { } edges)
        {
            edges.SafeAreaChanged -= OnEdges;
        }
        window?.RemoveHandler(KeyDownEvent, OnKeyFirst);
        window?.BackRequested -= OnBack;
        OpenLists.Pressed -= OnPressed;
        shell.PropertyChanged -= OnShell;
        look.Changed -= Fit;
        CloseFront();
        shell.Asked -= OnAsked;
        shell.Picking -= OnPicking;
        lessons.PropertyChanged -= OnLesson;
        hints.End();
        if (saving.IsEnabled)
        {
            Save();
        }
        CloseWindows();
        Place.Child = desk = null;
        window = null;
        base.OnDetachedFromVisualTree(e);
    }

    /// <summary>
    /// Newer phones only tell of a keyboard that slides; one that is gone after the phone was turned is
    /// only seen when it is looked for. What the system tells is not true before it has finished telling.
    /// </summary>
    private void OnEdges(object? sender, SafeAreaChangedArgs what) => Dispatcher.UIThread.Post(FitKeyboard);

    private void OnKeyboard(object? sender, InputPaneStateEventArgs what) => Dispatcher.UIThread.Post(FitKeyboard);

    /// <summary>The panels end above the keyboard of the screen, or nobody could see what they write.</summary>
    private void FitKeyboard()
    {
        if (window?.InputPane is not { } keyboard)
        {
            return;
        }
        var bottom = this.TranslatePoint(new Point(0, Bounds.Height), window)?.Y ?? 0;
        var covered = keyboard is { State: InputPaneState.Open, OccludedRect.Height: > 0 } ? Math.Max(bottom - keyboard.OccludedRect.Top, 0) : 0;
        if (Math.Abs(Everything.Margin.Bottom - covered) < 0.5)
        {
            return;
        }
        var opened = covered > Everything.Margin.Bottom;
        Everything.Margin = new Thickness(0, 0, 0, covered);
        lesson.IsShort = covered > 0;
        ShowPlaces();
        if (opened)
        {
            Dispatcher.UIThread.Post(
                () => (window?.FocusManager?.GetFocusedElement() as Control)?.BringIntoView(),
                DispatcherPriority.Background);
        }
    }

    private void OnHome(object? sender, RoutedEventArgs what)
    {
        if (shell.Home is not null)
        {
            shell.Leave();
        }
    }

    /// <summary>Opens a project from a folder; an old one becomes a new one first.</summary>
    private async void OpenFolder()
    {
        if (picking || window is not { } top || shell.Home is not { IsBusy: false } home)
        {
            return;
        }
        picking = true;
        try
        {
            if (await platform.Projects.PickAsync(top, "App.Open") is { } folder)
            {
                // Another language may have been chosen since.
                home = shell.Home ?? home;
                await home.TakeAsync(folder, isCopy: !platform.Projects.IsOpen);
            }
        }
        catch (Exception error) when (error is IOException or UnauthorizedAccessException)
        {
            home.Tell(Words.Get("App.CopyFailed", error.Message));
        }
        finally
        {
            picking = false;
        }
        if (shell.Panels is not null && home.Notice is { } notice)
        {
            shell.Tell(notice);
        }
    }
}
