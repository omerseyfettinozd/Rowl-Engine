// SPDX-License-Identifier: FSL-1.1-MIT
using System.Text.RegularExpressions;
using Rowl.Editor.Core.Services;

namespace Rowl.Editor.Core.ViewModels.Lessons;

/// <summary>What a story must have before a lesson can go on with it.</summary>
[Flags]
public enum LessonNeeds
{
    None = 0,
    Character = 1,
    Scenes = 2,
    Choice = 4,
    Images = 8,
    Sounds = 16,

    /// <summary>A variable that says yes or no, and a scene that sets it.</summary>
    Variable = 32,
}

/// <summary>One thing to look at or to do. Its words are <c>Lesson.{lesson}.{step}</c> and, for what is to be done, <c>….Task</c>.</summary>
/// <param name="Panel">The panel that it is about; it is brought to the front.</param>
/// <param name="At">What is pointed at: names of controls or keys of the words on them, the first that is seen counts.</param>
/// <param name="Done">Compares now with the moment when the step began; null if there is only something to read.</param>
public sealed record LessonStep(string Id, string? Panel, string? At, Func<LessonSight, LessonSight, bool>? Done)
{
    /// <summary>Not everybody can do it: there may be no players on this device, or nobody hears anything.</summary>
    public bool IsOptional { get; init; }

    /// <summary>What has to be selected for anybody to see what it is about; null if that is so already.</summary>
    public Func<LessonSight, LessonFocus?>? Shows { get; init; }

    /// <summary>The friend of the lesson does their part as soon as this step is seen.</summary>
    public bool HasFriend { get; init; }

    /// <summary>The panel where somebody sees what it does, if that is another one.</summary>
    public string? Beside { get; init; }

    /// <summary>A question to think about, with no points for it: how many answers it has, and which is right, from 0.</summary>
    public (int Count, int Right)? Guess { get; init; }

    /// <summary>What has to be there in the end; how is left to the author.</summary>
    public IReadOnlyList<LessonGoal> Goals { get; init; } = [];
}

/// <summary>Part of a mission. Its words are <c>Lesson.{lesson}.{goal}</c> and, for whoever asks, <c>….Hint</c>.</summary>
/// <param name="Done">Compares now with the moment when the mission was opened; null if only the author knows.</param>
/// <param name="Stays">It happened once, such as a game that was played; the others are to be there in the end.</param>
public sealed record LessonGoal(string Id, Func<LessonSight, LessonSight, bool>? Done, bool Stays = false);

/// <summary>Something to select.</summary>
/// <param name="Script">A script: its file, or the component that it is written in.</param>
public sealed record LessonFocus(string? Scene = null, string? Object = null, string? Line = null, string? File = null, string? Part = null, string? Script = null);

/// <summary>How a lesson teaches.</summary>
public enum LessonKind
{
    /// <summary>One step after the other.</summary>
    Steps,

    /// <summary>Only what has to be there in the end.</summary>
    Mission,

    /// <summary>Something that does not work, to find out why.</summary>
    Repair,
}

/// <summary>Where the panels are while a lesson is taken.</summary>
public enum LessonPlace
{
    /// <summary>Only what the lesson needs.</summary>
    Calm,

    /// <summary>As the editor comes, for lessons about the panels themselves.</summary>
    Usual,

    /// <summary>As the author has them, because what is done with them is to stay.</summary>
    Own,
}

/// <param name="Way">The lessons that belong together, such as <c>1</c>; its name is <c>Lesson.Way.{way}</c>.</param>
public sealed partial record Lesson(string Id, string Way, int Minutes, LessonNeeds Needs, IReadOnlyList<LessonStep> Steps)
{
    public LessonPlace Place { get; init; }

    public LessonKind Kind { get; init; }

    /// <summary>It is about a project of its own, made from this.</summary>
    public Template? Template { get; init; }

    /// <summary>Its project is not that game but a mod of it.</summary>
    public bool IsMod { get; init; }

    /// <summary>What the mod changes already; null while it is still the game.</summary>
    public Template? Changes { get; init; }

    /// <summary>What somebody else does with that project.</summary>
    public LessonCompany Company { get; init; }

    /// <summary>The lessons that it builds on. Nobody has to take them first.</summary>
    public IReadOnlyList<string> After { get; init; } = [];

    /// <summary>Panels that no step is about, but without which nobody would see what they do.</summary>
    public IReadOnlyList<string> Brings { get; init; } = [];

    /// <summary>The workspace that it begins in, if that is not the one in which most of it is done.</summary>
    public string? In { get; init; }

    public string Title => Words.Get($"Lesson.{Id}");

    public string About => Words.Get($"Lesson.{Id}.About");

    /// <summary>What somebody can do now, one below the other.</summary>
    public IReadOnlyList<string> Learned => Words.Get($"Lesson.{Id}.Learned").Split('\n');

    /// <summary>Something to try alone.</summary>
    public string Try => Named(Words.Get($"Lesson.{Id}.Try"));

    public string TextOf(LessonStep step)
    {
        ArgumentNullException.ThrowIfNull(step);
        return Named(Words.Get($"Lesson.{Id}.{step.Id}"));
    }

    public string TextOf(LessonGoal goal)
    {
        ArgumentNullException.ThrowIfNull(goal);
        return Named(Words.Get($"Lesson.{Id}.{goal.Id}"));
    }

    public string HintOf(LessonGoal goal)
    {
        ArgumentNullException.ThrowIfNull(goal);
        return Named(Words.Get($"Lesson.{Id}.{goal.Id}.Hint"));
    }

    /// <summary>The answers to choose from, one below the other in the words.</summary>
    public IReadOnlyList<string> AnswersOf(LessonStep step)
    {
        ArgumentNullException.ThrowIfNull(step);
        return Named(Words.Get($"Lesson.{Id}.{step.Id}.Answers")).Split('\n');
    }

    /// <summary>Why it is so, whatever somebody thought.</summary>
    public string WhyOf(LessonStep step)
    {
        ArgumentNullException.ThrowIfNull(step);
        return Named(Words.Get($"Lesson.{Id}.{step.Id}.Why"));
    }

    /// <summary>Something long to write exactly so, which is there to be copied; null if there is none.</summary>
    public string? SampleOf(LessonStep step)
    {
        ArgumentNullException.ThrowIfNull(step);
        var key = $"Lesson.{Id}.{step.Id}.Sample";
        return Words.Has(key) ? Words.Get(key) : null;
    }

    public string? TaskOf(LessonStep step)
    {
        ArgumentNullException.ThrowIfNull(step);
        return step.Done is null ? null : Named(Words.Get($"Lesson.{Id}.{step.Id}.Task"));
    }

    /// <summary>
    /// What stands on buttons is not written into the lessons but named there, such as <c>{Script.End}</c>, so
    /// that they always say what is really to be seen.
    /// </summary>
    private static string Named(string text) => Key().Replace(text, found => $"“{Words.Get(found.Groups[1].Value).TrimEnd('…')}”");

    [GeneratedRegex(@"\{([A-Z][\w-]*\.[\w.,<>=-]+)\}")]
    private static partial Regex Key();
}
