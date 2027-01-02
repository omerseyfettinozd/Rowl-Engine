// SPDX-License-Identifier: FSL-1.1-MIT
using System.ComponentModel;
using CommunityToolkit.Mvvm.ComponentModel;
using Rowl.Bridge;
using Rowl.Editor.Core.Models;
using Rowl.Editor.Core.Panels;
using Rowl.Editor.Core.Playing;
using Rowl.Editor.Core.Services;
using Rowl.Editor.Core.Sharing;

namespace Rowl.Editor.Core.ViewModels.Lessons;

public enum LessonPhase
{
    /// <summary>No lesson.</summary>
    None,

    /// <summary>It tells what it is about.</summary>
    Welcome,
    Steps,

    /// <summary>It tells what was learned.</summary>
    End,
}

/// <summary>
/// The lesson that somebody takes. It points at one thing after the other, sees by itself when that is
/// done, and remembers for the next time how far somebody came.
/// </summary>
public sealed partial class LessonRoom : ObservableObject, IDisposable
{
    private readonly ShellViewModel shell;
    private readonly SettingsService settings;
    private readonly List<IDisposable> listening = [];
    private IEditorServices? services;
    private StorySight story = StorySight.Nothing;
    private LessonSight? then;
    private bool isLooking;
    private bool wantsStory;
    private bool wantsLook;

    /// <summary>The panels are arranged for the lesson.</summary>
    private bool isLent;

    /// <summary>The furthest step; what is before it was done, or somebody did not want to do it.</summary>
    private int reached;

    /// <summary>What the step is about is still to be selected.</summary>
    private bool wantsFocus;

    /// <summary>What the step is about was selected, if it asks for that.</summary>
    public bool HasShown => !wantsFocus;

    /// <summary>Where the game was since it was started, and how often the player chose.</summary>
    private readonly List<string> seen = [];

    private int chosen;

    private GameState game = GameState.None;

    /// <summary>The game was over already when the step began. Whoever is to play plays once more.</summary>
    private bool wasOver;

    /// <summary>Counts what changes in the story.</summary>
    private int changes;

    /// <summary>Counts what begins, so that whatever was waiting for something older ends.</summary>
    private int turn;

    public LessonRoom(ShellViewModel shell, SettingsService settings)
    {
        (this.shell, this.settings) = (shell, settings);
        shell.PropertyChanged += OnShell;
        settings.Changed += OnSettings;
        Follow();
    }

    /// <summary>It is known how everything was when the step began; what is done from now on is seen.</summary>
    public bool IsWatching => then is not null;

    /// <summary>How long it is seen that something is done, before the next step comes.</summary>
    public TimeSpan Pause { get; init; } = TimeSpan.FromSeconds(1.2);

    [ObservableProperty]
    public partial Lesson? Now { get; private set; }

    [ObservableProperty]
    public partial LessonPhase Phase { get; private set; }

    /// <summary>The step that is seen, from 0.</summary>
    [ObservableProperty]
    public partial int At { get; private set; }

    /// <summary>What is to be done here is done.</summary>
    [ObservableProperty]
    public partial bool IsDone { get; private set; }

    /// <summary>The answer that somebody thinks is right, from 0; null until they have said so.</summary>
    [ObservableProperty]
    public partial int? Answer { get; private set; }

    /// <summary>What of a mission is there.</summary>
    [ObservableProperty]
    public partial IReadOnlyList<string> Reached { get; private set; } = [];

    /// <summary>A project is opened for it.</summary>
    [ObservableProperty]
    public partial bool IsBusy { get; private set; }

    /// <summary>There is only one panel at a time, as on a phone.</summary>
    public bool ShowsOne { get; set; }

    /// <summary>What covers the panels; whoever covers them tells it.</summary>
    public string? Front
    {
        get;
        set
        {
            if (field != value)
            {
                field = value;
                Look(story: false);
            }
        }
    }

    public LessonStep? Step => Phase == LessonPhase.Steps && Now is { } lesson && At < lesson.Steps.Count ? lesson.Steps[At] : null;

    /// <summary>Where the lesson was left last time; 0 for the beginning.</summary>
    public int Left => Now is { } lesson && settings.Now.Lessons.GetValueOrDefault(lesson.Id) is var at && at < lesson.Steps.Count ? at : 0;

    public IReadOnlyDictionary<string, int> Progress => settings.Now.Lessons;

    public int DoneCount => LessonBook.All.Count(IsLearned);

    public bool IsLearned(Lesson lesson) => LessonBook.IsDone(lesson, settings.Now.Lessons);

    /// <summary>The one after this that is still to be learned; else the first such.</summary>
    public Lesson? Next => Now is { } now
        ? LessonBook.All.SkipWhile(one => one != now).Skip(1).FirstOrDefault(one => !IsLearned(one)) ?? LessonBook.After(Progress)
        : LessonBook.After(Progress);

    /// <summary>Whether the list of projects tells of the lessons.</summary>
    public bool IsOffered
    {
        get => !settings.Now.HidesLessons;
        set
        {
            settings.Change(now => now with { HidesLessons = !value });
            settings.Save();
            OnPropertyChanged();
        }
    }

    /// <summary>Tells what a lesson is about.</summary>
    public void Choose(Lesson lesson)
    {
        // Nobody may take the new lesson for one that is at its end or in the middle.
        Leave();
        (Now, At) = (lesson, 0);
        Phase = LessonPhase.Welcome;
        OnPropertyChanged(nameof(Left));
    }

    /// <summary>Opens the story that the lessons are about, and goes to a step.</summary>
    public async Task BeginAsync(int at = 0)
    {
        if (Now is not { } lesson || IsBusy)
        {
            return;
        }
        var own = ++turn;
        IsBusy = true;
        (isAgain, isFresh) = (at == 0, false);
        try
        {
            var isThere = await OpenAsync(lesson, own);
            if (own != turn)
            {
                return;
            }
            if (!isThere)
            {
                Phase = LessonPhase.None;
                return;
            }
            // A game that still runs from before would do what the lesson is about to ask for.
            shell.Actions.Find("play-stop").TryRun();
            // The inspector does not go on showing what the lesson before was about.
            services?.Selection.SelectSubject(null);
            if (services is { Selection: { Scene: null } selection, Project: var project })
            {
                // The list of scenes does this, but not every lesson has one.
                selection.SelectScene((await StorySight.OfAsync(project)).Start);
                if (own != turn)
                {
                    return;
                }
            }
            // What the steps before have done is not in a project that has just been made.
            at = isFresh ? 0 : at;
            while (at > 0 && at < lesson.Steps.Count && lesson.Steps[at].Panel == BuiltInPanels.Game)
            {
                // Nobody can go on in a game that has to be started first.
                at--;
            }
            reached = at;
            isLent = false;
            if (lesson.Company == LessonCompany.Writes)
            {
                await OfferPlaceAsync();
                if (own != turn)
                {
                    return;
                }
            }
            if (LessonDesk.Of(lesson) is { } desk)
            {
                shell.Lend(desk);
                isLent = true;
            }
            Phase = LessonPhase.Steps;
            GoTo(Math.Clamp(at, 0, lesson.Steps.Count - 1));
        }
        catch (Exception error) when (error is IOException or UnauthorizedAccessException or BridgeException or ObjectDisposedException)
        {
            if (own == turn)
            {
                Phase = LessonPhase.None;
                shell.Tell(error is BridgeException told ? Mistakes.InWords(told) : error.Message);
            }
        }
        finally
        {
            IsBusy = false;
        }
    }

    /// <summary>Somebody knows this already, and goes on to what comes after it.</summary>
    public void Know()
    {
        if (Now is { } lesson)
        {
            Remember(lesson, lesson.Steps.Count);
            if (Next is { } next)
            {
                Choose(next);
            }
            else
            {
                Leave();
            }
        }
    }

    /// <summary>What somebody thinks. Whether it is right only matters to them.</summary>
    public void Think(int answer)
    {
        if (Step?.Guess is not null && Answer is null)
        {
            Answer = answer;
        }
    }

    /// <summary>Only the author knows whether this is done.</summary>
    public void Tick(LessonGoal goal)
    {
        ArgumentNullException.ThrowIfNull(goal);
        if (goal.Done is null && Now is { } lesson)
        {
            Keep(lesson, goal.Id, !Reached.Contains(goal.Id));
            Reached = Reached.Contains(goal.Id) ? [.. Reached.Where(one => one != goal.Id)] : [.. Reached, goal.Id];
            Count();
        }
    }

    /// <summary>Somebody wants to know how a part of the mission is done.</summary>
    public void Help()
    {
        if (Now is { } lesson)
        {
            Keep(lesson, Helped, true);
        }
    }

    private const string Helped = "?";

    private void Keep(Lesson lesson, string what, bool isThere)
    {
        var key = $"{lesson.Id}.{what}";
        if (settings.Now.LessonGoals.Contains(key) != isThere)
        {
            settings.Change(now => now with { LessonGoals = isThere ? [.. now.LessonGoals, key] : [.. now.LessonGoals.Where(one => one != key)] });
            settings.Save();
        }
    }

    private bool IsKept(Lesson lesson, string what) => settings.Now.LessonGoals.Contains($"{lesson.Id}.{what}");

    /// <summary>A mission is done when all of it is there; it is not done any more when something went away again.</summary>
    private void Count() => IsDone = Step is { Goals: { Count: > 0 } goals } && goals.All(one => Reached.Contains(one.Id));

    /// <summary>To the next step, whether this one is done or not.</summary>
    public void Forward()
    {
        if (Now is not { } lesson || Phase != LessonPhase.Steps)
        {
            return;
        }
        if (At + 1 < lesson.Steps.Count)
        {
            GoTo(At + 1);
            return;
        }
        turn++;
        Remember(lesson, lesson.Steps.Count);
        if (lesson.Kind == LessonKind.Mission && IsDone && !IsKept(lesson, Helped))
        {
            // Who does all of it alone need not be shown how.
            foreach (var known in LessonBook.All.Where(one => one.Way == lesson.Way && !IsLearned(one)).ToList())
            {
                Remember(known, known.Steps.Count);
            }
        }
        // Its panel goes with the desk of the lesson, and nobody would see it run on.
        shell.Actions.Find("play-stop").TryRun();
        Phase = LessonPhase.End;
        shell.TakeBack();
        OnPropertyChanged(nameof(Next));
    }

    public void Back()
    {
        if (Phase == LessonPhase.Steps && At > 0)
        {
            GoTo(At - 1);
        }
    }

    /// <summary>Ends it here. It can go on from this step another time.</summary>
    public void Leave()
    {
        turn++;
        Phase = LessonPhase.None;
        (Now, then, IsDone, Answer, Reached) = (null, null, false, null, []);
        shell.TakeBack();
    }

    public void Dispose()
    {
        Leave();
        shell.PropertyChanged -= OnShell;
        settings.Changed -= OnSettings;
        Unfollow();
    }

    /// <summary>The panel of the step is somewhere else, because somebody went away from it.</summary>
    public bool IsElsewhere => Step?.Panel is { } panel && (!shell.Desk.IsSeen(panel) || (ShowsOne && shell.Desk.Now.Focus != panel));

    /// <summary>Where the step is done: a mistake brings whoever repairs it to another panel.</summary>
    public string? Place => Repairs && shell.Desk.Now.Focus is { } focus && Now!.Brings.Contains(focus) && shell.Desk.IsSeen(focus) ? focus : Step?.Panel;

    private bool Repairs => Now?.Kind == LessonKind.Repair && Step?.Panel == BuiltInPanels.Issues;

    /// <summary>Goes to the panel that the step is about.</summary>
    public void ShowPanel()
    {
        if (IsElsewhere || Repairs)
        {
            services?.Events.Publish(new PanelAsked(Step!.Panel!));
        }
    }

    private void GoTo(int at)
    {
        var lesson = Now!;
        turn++;
        // All that follows makes it look, and the story that it knows can be an old one.
        wantsStory = true;
        reached = Math.Max(reached, at);
        (then, Answer, wantsFocus, wasOver) = (null, null, true, game.Over);
        IsDone = at < reached && lesson.Steps[at].Goals.Count == 0;
        Reached = [.. lesson.Steps[at].Goals.Where(one => IsKept(lesson, one.Id)).Select(one => one.Id)];
        At = at;
        OnPropertyChanged(nameof(Step));
        // Somebody who learns it again does not have to begin again if they stop.
        if (!IsLearned(lesson))
        {
            Remember(lesson, at);
        }
        // Whoever writes somewhere else keeps the keyboard, unless they would not see what this is about.
        if (isLent && !ShowsOne)
        {
            // What went away for the last step is there again, or it would be looked for in another workspace.
            shell.Arrange(desk => LessonDesk.For(desk, lesson, null));
        }
        ShowPanel();
        if (lesson.Steps[at].Panel == BuiltInPanels.Inspector && shell.Panels?.Get(BuiltInPanels.Inspector) is InspectorViewModel inspector)
        {
            inspector.Unfold();
        }
        if (isLent && !ShowsOne)
        {
            shell.Arrange(desk => LessonDesk.For(desk, lesson, lesson.Steps[at]));
        }
        if (lesson.Steps[at].HasFriend)
        {
            _ = MeetAsync();
        }
        Watch(lesson.Steps[at].Panel == BuiltInPanels.Assets ? shell.Panels?.Get(BuiltInPanels.Assets) as AssetsViewModel : null);
        Look(story: true);
    }

    /// <summary>What is filtered in the list of files is known there only.</summary>
    private AssetsViewModel? watched;

    private void Watch(AssetsViewModel? files)
    {
        if (!ReferenceEquals(files, watched))
        {
            watched?.PropertyChanged -= OnRoom;
            files?.PropertyChanged += OnRoom;
            watched = files;
        }
    }

    // --- Somebody else ---

    private bool isMeeting;

    /// <summary>Nobody has to look for a folder before they know what it is for.</summary>
    private async Task OfferPlaceAsync()
    {
        if (services is { } open && shell.Panels?.Get(BuiltInPanels.Share) is ShareViewModel share)
        {
            await share.Room.RefreshAsync();
            if (!share.IsConnected && share.Address.Length == 0 && ReferenceEquals(open, services))
            {
                var place = await Task.Run(() => LessonFriend.PlaceFor(open.Project.Folder));
                share.Address = place;
            }
        }
    }

    /// <summary>The friend writes something. Only into a folder: nothing of a lesson goes to a server.</summary>
    private async Task MeetAsync()
    {
        if (isMeeting || services is not { } open)
        {
            return;
        }
        if (open.Shares.Address is null)
        {
            // The lesson goes on where it was left, and nobody has asked yet whether the project is shared.
            await open.Shares.RefreshAsync();
        }
        if (isMeeting || !ReferenceEquals(open, services) || open.Shares.Address is not { } common || ShareAddress.HostOf(common) is not null || !Directory.Exists(common))
        {
            return;
        }
        isMeeting = true;
        try
        {
            await LessonFriend.WriteAsync(common);
            if (ReferenceEquals(open, services))
            {
                await open.Shares.LookAsync();
            }
        }
        catch (Exception error) when (error is IOException or UnauthorizedAccessException or BridgeException or ObjectDisposedException)
        {
            shell.Tell(error is BridgeException told ? Mistakes.InWords(told) : error.Message);
        }
        finally
        {
            isMeeting = false;
        }
    }

    private void Remember(Lesson lesson, int at)
    {
        settings.Change(now => now with { Lessons = new Dictionary<string, int>(now.Lessons) { [lesson.Id] = at } });
        settings.Save();
        OnPropertyChanged(nameof(DoneCount));
    }

    // --- The story of the lessons ---

    /// <summary>
    /// All lessons go on with one story. Whoever begins with a later one gets another, in which there is
    /// already what that lesson needs.
    /// </summary>
    private async Task<bool> OpenAsync(Lesson lesson, int own)
    {
        if (lesson.Template is { } only)
        {
            return await OpenOwnAsync(lesson, only, own);
        }
        var known = settings.Now.LessonStories.Where(ProjectShelf.IsProject).ToList();
        foreach (var folder in known)
        {
            if (own != turn)
            {
                return false;
            }
            if ((shell.Folder == folder || await shell.OpenAsync(folder)) && await FitsAsync(lesson))
            {
                return true;
            }
        }
        if (own != turn)
        {
            return false;
        }
        if (shell.Shelf is not { } shelf)
        {
            // There is no place for another one, so it must do with what is open.
            return shell.Folder is not null && await FitsAsync(lesson);
        }
        var isFirst = known.Count == 0 && lesson.Needs is LessonNeeds.None or LessonNeeds.Images or LessonNeeds.Sounds;
        var (template, name) = isFirst ? (Template.Story, "Lesson.Story")
            : (lesson.Needs.HasFlag(LessonNeeds.Variable) ? Template.Remembers : Template.Example, "Lesson.Example");
        var made = await Task.Run(() => ProjectShelf.Make(template, Words.Get(name), shelf.Home));
        settings.Change(now => now with { LessonStories = [.. known, made] });
        settings.Save();
        // Whoever left meanwhile stays where they are; the story is there for the next time.
        return own == turn && await shell.OpenAsync(made);
    }

    /// <summary>A lesson with a project of its own; whoever repairs it again gets it broken again.</summary>
    private async Task<bool> OpenOwnAsync(Lesson lesson, Template template, int own)
    {
        var known = settings.Now.LessonProjects.GetValueOrDefault(lesson.Id);
        if (known is not null && ProjectShelf.IsProject(known) && !(isAgain && lesson.Kind == LessonKind.Repair))
        {
            return shell.Folder == known || await shell.OpenAsync(known);
        }
        if (shell.Shelf is not { } shelf)
        {
            return shell.Folder is not null;
        }
        var called = Words.Get("Lesson.Copy", lesson.Title);
        var made = await Task.Run(() => lesson.IsMod ? LessonFriend.MakeMod(template, lesson.Changes, called, shelf.Home) : ProjectShelf.Make(template, called, shelf.Home));
        if (lesson.Company == LessonCompany.Clashes)
        {
            await LessonFriend.ClashAsync(made);
        }
        isFresh = own == turn;
        settings.Change(now => now with { LessonProjects = new Dictionary<string, string>(now.LessonProjects) { [lesson.Id] = made } });
        settings.Save();
        return own == turn && await shell.OpenAsync(made);
    }

    /// <summary>It begins at the first step, although it was left at a later one.</summary>
    private bool isAgain;

    /// <summary>The project of this lesson has just been made, perhaps because somebody has deleted the one before.</summary>
    private bool isFresh;

    private async Task<bool> FitsAsync(Lesson lesson) =>
        shell.Services is { } open && (await StorySight.OfAsync(open.Project)).Has(lesson.Needs);

    // --- What becomes of it ---

    private void OnSettings() => Look(story: false);

    private void OnShell(object? sender, PropertyChangedEventArgs what)
    {
        if (what.PropertyName == nameof(shell.Panels) && !ReferenceEquals(services, shell.Panels is null ? null : shell.Services))
        {
            Follow();
            if (Phase == LessonPhase.Steps && !IsBusy)
            {
                // The author went on with something else.
                Leave();
            }
        }
        else if (what.PropertyName == nameof(shell.Desk))
        {
            Look(story: false);
        }
    }

    private void Follow()
    {
        Unfollow();
        services = shell.Panels is null ? null : shell.Services;
        story = StorySight.Nothing;
        (game, chosen) = (GameState.None, 0);
        seen.Clear();
        if (services is null)
        {
            return;
        }
        listening.Add(services.Events.Subscribe<ProjectChanged>(_ =>
        {
            changes++;
            Look(story: true);
        }));
        listening.Add(services.Events.Subscribe<HistoryChanged>(_ => Look(story: true)));
        listening.Add(services.Events.Subscribe<SelectionChanged>(_ => Look(story: false)));
        listening.Add(services.Events.Subscribe<GameMoved>(_ => Look(story: false)));
        listening.Add(services.Events.Subscribe<LineChanged>(_ => Look(story: false)));
        services.Issues.Changed += OnIssues;
        services.Game.PropertyChanged += OnRoom;
        services.Sounds.PropertyChanged += OnRoom;
        services.Exports.PropertyChanged += OnRoom;
        services.Shares.PropertyChanged += OnRoom;
    }

    private void Unfollow()
    {
        listening.ForEach(one => one.Dispose());
        listening.Clear();
        if (services is { } old)
        {
            old.Issues.Changed -= OnIssues;
            old.Game.PropertyChanged -= OnRoom;
            old.Sounds.PropertyChanged -= OnRoom;
            old.Exports.PropertyChanged -= OnRoom;
            old.Shares.PropertyChanged -= OnRoom;
        }
        Watch(null);
        services = null;
    }

    private void OnRoom(object? sender, PropertyChangedEventArgs what)
    {
        if (what.PropertyName == nameof(GameRoom.State) && services is { } open && ReferenceEquals(sender, open.Game))
        {
            Travel(open.Game.State);
        }
        Look(story: false);
    }

    private void OnIssues() => Look(story: false);

    /// <summary>Remembers where the player was.</summary>
    private void Travel(GameState now)
    {
        if (now.Running && !game.Running)
        {
            seen.Clear();
            chosen = 0;
        }
        if (now.Scene is { } scene && (seen.Count == 0 || seen[^1] != scene))
        {
            seen.Add(scene);
        }
        if (now.Running && game.Options.Count > 0 && now.Options.Count == 0)
        {
            chosen++;
        }
        game = now;
        // What the menus of the game show after the end is something new.
        wasOver = wasOver && now is { Over: true, Screen: null };
    }

    /// <summary>Looks whether the step is done. Whatever changes meanwhile is looked at right after.</summary>
    private async void Look(bool story)
    {
        if (Step is null || services is null)
        {
            return;
        }
        (wantsStory, wantsLook) = (wantsStory || story, true);
        if (isLooking)
        {
            return;
        }
        isLooking = true;
        try
        {
            while (wantsLook && services is { } open && Step is { } step)
            {
                var own = turn;
                wantsLook = false;
                if (wantsStory)
                {
                    wantsStory = false;
                    var seen = await StorySight.OfAsync(open.Project);
                    if (!ReferenceEquals(open, services))
                    {
                        wantsLook = wantsStory = true;
                        continue;
                    }
                    this.story = seen;
                }
                if (own != turn)
                {
                    wantsLook = true;
                    continue;
                }
                var now = Sight(open);
                if (wantsFocus)
                {
                    wantsFocus = false;
                    if (step.Shows?.Invoke(now) is { } focus)
                    {
                        Select(open.Selection, focus, step.Panel);
                        now = Sight(open);
                    }
                }
                then ??= now;
                if (step.Goals.Count > 0)
                {
                    Judge(step, now, then);
                }
                else if (!IsDone && !(wasOver && step is { Panel: BuiltInPanels.Game, At: null }) && step.Done?.Invoke(now, then) == true && (step.Panel != BuiltInPanels.Code || (open.Issues.IsFresh && !now.HasIssue("editor.script_syntax"))))
                {
                    IsDone = true;
                    _ = GoOnAsync(own);
                }
            }
        }
        catch (Exception error) when (error is BridgeException or ObjectDisposedException)
        {
            // The next change is looked at again.
        }
        finally
        {
            isLooking = false;
        }
    }

    /// <summary>Only shows something; whoever has selected the right thing keeps it.</summary>
    private static void Select(ISelectionService selection, LessonFocus focus, string? panel)
    {
        if (focus.Scene is { } scene)
        {
            selection.SelectScene(scene);
            if (focus is { Object: null, Line: null })
            {
                // It is about the scene itself.
                selection.SelectObject(null);
            }
        }
        if (focus.Object is { } item)
        {
            selection.SelectObject(item);
        }
        if (focus.Line is { } line)
        {
            var isIn = selection.Line == line;
            selection.SelectLine(line);
            if (panel == BuiltInPanels.Script && !isIn)
            {
                // A long scene is moved to where the line is. Whoever is in it already may still write.
                selection.Bring(new Subject(line), panel);
            }
        }
        if (focus is { File: { } whole, Part: { } part })
        {
            selection.Bring(new Subject(whole, part), part.StartsWith('/') ? BuiltInPanels.Characters : BuiltInPanels.Screens);
        }
        else if (focus.File is { } file)
        {
            selection.SelectSubject(new Subject(file));
        }
        if (focus.Script is { } script && selection.Script?.About != script)
        {
            selection.SelectScript(new ScriptPlace(script));
        }
    }

    /// <summary>What of the mission is there now.</summary>
    private void Judge(LessonStep step, LessonSight now, LessonSight before)
    {
        var there = new List<string>();
        foreach (var goal in step.Goals)
        {
            var isHere = goal.Done?.Invoke(now, before) == true;
            if (goal.Stays && isHere)
            {
                Keep(Now!, goal.Id, true);
            }
            if (isHere || ((goal.Stays || goal.Done is null) && Reached.Contains(goal.Id)))
            {
                there.Add(goal.Id);
            }
        }
        if (!there.SequenceEqual(Reached))
        {
            Reached = there;
        }
        Count();
    }

    private LessonSight Sight(IEditorServices open) => new(
        story, shell.Desk, settings.Now, open.Game.State, open.Game.IsOn, open.Game.StopCount > 0, open.Sounds.IsPlaying || open.Sounds.Scene is not null, open.Exports.Made.Count, Front, open.Selection.Scene, open.Selection.Object)
    {
        Line = open.Selection.Line,
        File = open.Selection.Subject?.Id,
        Part = open.Selection.Subject?.Part,
        Issues = open.Issues.All,
        Seen = [.. seen],
        Chosen = chosen,
        Shape = open.Game.Shape,
        Speaks = open.Game.Language,
        Exported = [.. open.Exports.Made.Select(one => one.Target.Id)],
        IsShared = open.Shares.Address is not null,
        IsSent = open.Shares is { Address: not null, Files: 0, Unsent: 0, IsBusy: false, Last: [{ IsSent: true }, ..] },
        Clashes = open.Shares.Conflicts?.All.Count ?? 0,
        Decided = [.. open.Shares.Answers.Values],
        ShowsUnused = watched?.OnlyUnused == true,
    };

    private async Task GoOnAsync(int own)
    {
        // The first letter is enough for the lesson, but not for whoever writes.
        int seen;
        do
        {
            seen = changes;
            await Task.Delay(Pause);
        }
        while (seen != changes && own == turn);
        // What came of the last step is there to be looked at, for as long as anybody likes.
        // Whoever plays still presses keys, and elsewhere they would write with them.
        if (own == turn && IsDone && Now is { } lesson && At < lesson.Steps.Count - 1 && !(Step?.Panel == BuiltInPanels.Game && lesson.Steps[At + 1].Panel is { } next && next != BuiltInPanels.Game))
        {
            Forward();
        }
    }
}
