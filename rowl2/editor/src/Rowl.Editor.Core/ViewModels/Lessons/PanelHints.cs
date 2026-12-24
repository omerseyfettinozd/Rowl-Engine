// SPDX-License-Identifier: FSL-1.1-MIT
using System.ComponentModel;
using CommunityToolkit.Mvvm.ComponentModel;
using Rowl.Editor.Core.Panels;
using Rowl.Editor.Core.Services;

namespace Rowl.Editor.Core.ViewModels.Lessons;

/// <summary>Tells once what a panel is for, when somebody opens it for the first time. Lessons do that themselves.</summary>
public sealed partial class PanelHints : ObservableObject
{
    private readonly ShellViewModel shell;
    private readonly SettingsService settings;
    private readonly LessonRoom lessons;

    /// <summary>What was there already; null while no project is open.</summary>
    private HashSet<string>? there;

    public PanelHints(ShellViewModel shell, SettingsService settings, LessonRoom lessons)
    {
        (this.shell, this.settings, this.lessons) = (shell, settings, lessons);
    }

    /// <summary>For as long as there is a window to tell it in.</summary>
    public void Begin()
    {
        there = shell.Panels is null ? null : Seen();
        shell.PropertyChanged += OnShell;
        lessons.PropertyChanged += OnLesson;
    }

    /// <summary>The panel that is told about; null for none.</summary>
    [ObservableProperty]
    public partial string? Panel { get; private set; }

    /// <summary>There is no room for it, as on a phone.</summary>
    public bool IsOff { get; set; }

    public static string TextOf(string panel)
    {
        ArgumentNullException.ThrowIfNull(panel);
        return Words.Get(KeyOf(panel));
    }

    public void Close() => Panel = null;

    /// <summary>Never again, until somebody wants them back in the settings.</summary>
    public void TurnOff()
    {
        settings.Change(now => now with { HidesHints = true });
        settings.Save();
        Close();
    }

    public void End()
    {
        shell.PropertyChanged -= OnShell;
        lessons.PropertyChanged -= OnLesson;
    }

    private static string KeyOf(string panel) => $"Hint.{panel[(panel.LastIndexOf('.') + 1)..]}";

    private HashSet<string> Seen() => [.. shell.Registry.All.Select(one => one.Id).Where(shell.Desk.IsSeen)];

    private void OnLesson(object? sender, PropertyChangedEventArgs what)
    {
        if (lessons.Phase != LessonPhase.None)
        {
            Close();
        }
    }

    private void OnShell(object? sender, PropertyChangedEventArgs what)
    {
        if (what.PropertyName is not (nameof(shell.Panels) or nameof(shell.Desk)))
        {
            return;
        }
        if (shell.Panels is null)
        {
            there = null;
            Close();
            return;
        }
        var seen = Seen();
        if (Panel is not null && !seen.Contains(Panel))
        {
            Close();
        }
        var (before, now) = (there, seen);
        there = [.. seen.Concat(there ?? [])];
        // During a lesson the lesson tells; the panel does it another time.
        if (before is null || IsOff || lessons.Phase != LessonPhase.None)
        {
            return;
        }
        var opened = now.Where(one => !before.Contains(one) && !settings.Now.SeenHints.Contains(one) && Words.Has(KeyOf(one))).ToList();
        // The one that the author is in; a workspace opens many at once.
        if ((opened.Contains(shell.Desk.Now.Focus ?? "") ? shell.Desk.Now.Focus : opened.FirstOrDefault()) is not { } panel || settings.Now.HidesHints)
        {
            return;
        }
        settings.Change(old => old with { SeenHints = [.. old.SeenHints, panel] });
        settings.Save();
        Panel = panel;
    }
}
