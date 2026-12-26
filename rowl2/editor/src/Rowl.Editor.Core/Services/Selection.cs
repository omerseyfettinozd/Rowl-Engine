// SPDX-License-Identifier: FSL-1.1-MIT
namespace Rowl.Editor.Core.Services;

/// <summary>What all panels talk about.</summary>
public interface ISelectionService
{
    string? Scene { get; }

    /// <summary>The object that panels show which show only one: the last that was selected.</summary>
    string? Object { get; }

    /// <summary>All selected objects, <see cref="Object"/> as the last of them.</summary>
    IReadOnlyList<string> Objects { get; }

    /// <summary>The line that somebody is at, or the component with the options.</summary>
    string? Line { get; }

    /// <summary>A file of its own that somebody works on, such as a character; objects and lines take its place.</summary>
    Subject? Subject { get; }

    /// <summary>The language in which pictures of the game are seen; null for that of the author.</summary>
    string? Language { get; }

    /// <summary>The script that somebody was brought to the last time.</summary>
    ScriptPlace? Script { get; }

    /// <summary>
    /// Brings somebody to something in a panel, such as a character: the panel takes it, also one that is
    /// only made after this.
    /// </summary>
    void Bring(Subject subject, string panel);

    /// <summary>What somebody is to be brought to in this panel, if it is one of these; only once.</summary>
    Subject? Take(string panel, Func<string, bool> isHere);

    void SelectLanguage(string? language);

    void SelectScript(ScriptPlace script);

    void SelectSubject(Subject? subject);

    void SelectLine(string? line);

    void SelectScene(string? scene);

    void SelectObject(string? item);

    /// <summary>Selects several; the last one is the one that other panels show.</summary>
    void SelectObjects(IEnumerable<string> items);

    /// <summary>Selects one more, or one less if it was selected.</summary>
    void ToggleObject(string item) =>
        SelectObjects(Objects.Contains(item) ? Objects.Where(one => one != item) : Objects.Append(item));
}

/// <param name="Id">The id of the file.</param>
/// <param name="Part">The way to a part of it, such as <c>/layers/0</c>; empty for all of it.</param>
public sealed record Subject(string Id, string Part = "");

/// <param name="About">The file, such as <c>asset:scripts/a.luau</c>, or the id of the component.</param>
/// <param name="Line">Counted from one.</param>
public sealed record ScriptPlace(string About, int? Line = null);

public sealed class SelectionService(IEventBus events) : ISelectionService
{
    private (Subject Subject, string Panel)? brought;

    public void Bring(Subject subject, string panel)
    {
        brought = (subject, panel);
        events.Publish(new SubjectBrought());
    }

    public Subject? Take(string panel, Func<string, bool> isHere)
    {
        if (brought is not ({ } subject, { } wanted) || wanted != panel || !isHere(subject.Id))
        {
            return null;
        }
        brought = null;
        return subject;
    }

    public string? Scene { get; private set; }

    public string? Object => Objects.Count > 0 ? Objects[^1] : null;

    public IReadOnlyList<string> Objects { get; private set; } = [];

    public string? Line { get; private set; }

    public Subject? Subject { get; private set; }

    public string? Language { get; private set; }

    public ScriptPlace? Script { get; private set; }

    public void SelectScript(ScriptPlace script)
    {
        Script = script;
        events.Publish(new ScriptChosen(script));
    }

    public void SelectLanguage(string? language)
    {
        if (language != Language)
        {
            Language = language;
            events.Publish(new LanguageChosen(language));
        }
    }

    public void SelectSubject(Subject? subject)
    {
        if (subject != Subject)
        {
            Subject = subject;
            events.Publish(new SelectionChanged(Scene, Object));
        }
    }

    public void SelectLine(string? line)
    {
        if (line != Line)
        {
            (Line, Subject) = (line, null);
            events.Publish(new LineChanged(line));
        }
        else if (line is not null)
        {
            SelectSubject(null);
        }
    }

    public void SelectScene(string? scene)
    {
        if (scene != Scene)
        {
            (Scene, Objects, Line, Subject) = (scene, [], null, null);
            events.Publish(new SelectionChanged(Scene, Object));
        }
        else if (scene is not null)
        {
            SelectSubject(null);
        }
    }

    public void SelectObject(string? item) => SelectObjects(item is null ? [] : [item]);

    public void SelectObjects(IEnumerable<string> items)
    {
        List<string> all = [.. items.Reverse().Distinct().Reverse()];
        if (!all.SequenceEqual(Objects) || Subject is not null)
        {
            (Objects, Subject) = (all, null);
            events.Publish(new SelectionChanged(Scene, Object));
        }
    }
}
