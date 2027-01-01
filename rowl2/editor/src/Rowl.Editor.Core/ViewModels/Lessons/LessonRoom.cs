// SPDX-License-Identifier: FSL-1.1-MIT
using System.ComponentModel;
using CommunityToolkit.Mvvm.ComponentModel;
using Rowl.Bridge;
using Rowl.Editor.Core.Models;
using Rowl.Editor.Core.Panels;
using Rowl.Editor.Core.Playing;
using Rowl.Editor.Core.Services;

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
            reached = at;
            isLent = false;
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
        (Now, then, IsDone) = (null, null, false);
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

    /// <summary>Goes to the panel that the step is about.</summary>
    public void ShowPanel()
    {
        if (IsElsewhere)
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
        (then, IsDone) = (null, at < reached);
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
        if (isLent && !ShowsOne)
        {
            shell.Arrange(desk => LessonDesk.For(desk, lesson, lesson.Steps[at]));
        }
        Look(story: true);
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
        var (template, name) = isFirst ? (Template.Story, "Lesson.Story") : (Template.Example, "Lesson.Example");
        var made = await Task.Run(() => ProjectShelf.Make(template, Words.Get(name), shelf.Home));
        settings.Change(now => now with { LessonStories = [.. known, made] });
        settings.Save();
        // Whoever left meanwhile stays where they are; the story is there for the next time.
        return own == turn && await shell.OpenAsync(made);
    }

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
        services.Game.PropertyChanged += OnRoom;
        services.Sounds.PropertyChanged += OnRoom;
        services.Exports.PropertyChanged += OnRoom;
    }

    private void Unfollow()
    {
        listening.ForEach(one => one.Dispose());
        listening.Clear();
        if (services is { } old)
        {
            old.Game.PropertyChanged -= OnRoom;
            old.Sounds.PropertyChanged -= OnRoom;
            old.Exports.PropertyChanged -= OnRoom;
        }
        services = null;
    }

    private void OnRoom(object? sender, PropertyChangedEventArgs what) => Look(story: false);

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
                then ??= now;
                if (!IsDone && step.Done?.Invoke(now, then) == true)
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

    private LessonSight Sight(IEditorServices open) => new(
        story, shell.Desk, settings.Now, open.Game.State, open.Game.IsOn, open.Game.StopCount > 0, open.Sounds.IsPlaying || open.Sounds.Scene is not null, open.Exports.Made.Count, Front, open.Selection.Scene, open.Selection.Object);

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
        if (own == turn && IsDone)
        {
            Forward();
        }
    }
}
