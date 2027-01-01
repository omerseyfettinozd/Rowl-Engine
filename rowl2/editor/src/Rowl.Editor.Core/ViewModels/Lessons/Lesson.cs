// SPDX-License-Identifier: FSL-1.1-MIT
using System.Text.RegularExpressions;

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
}

/// <summary>One thing to look at or to do. Its words are <c>Lesson.{lesson}.{step}</c> and, for what is to be done, <c>….Task</c>.</summary>
/// <param name="Panel">The panel that it is about; it is brought to the front.</param>
/// <param name="At">What is pointed at: names of controls or keys of the words on them, the first that is seen counts.</param>
/// <param name="Done">Compares now with the moment when the step began; null if there is only something to read.</param>
public sealed record LessonStep(string Id, string? Panel, string? At, Func<LessonSight, LessonSight, bool>? Done)
{
    /// <summary>Not everybody can do it: there may be no players on this device, or nobody hears anything.</summary>
    public bool IsOptional { get; init; }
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

/// <param name="Level">From 1, the first steps, to 4.</param>
public sealed partial record Lesson(string Id, int Level, int Minutes, LessonNeeds Needs, IReadOnlyList<LessonStep> Steps)
{
    public LessonPlace Place { get; init; }

    /// <summary>Panels that no step is about, but without which nobody would see what they do.</summary>
    public IReadOnlyList<string> Brings { get; init; } = [];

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

    [GeneratedRegex(@"\{([A-Z][\w-]*\.[\w.-]+)\}")]
    private static partial Regex Key();
}
