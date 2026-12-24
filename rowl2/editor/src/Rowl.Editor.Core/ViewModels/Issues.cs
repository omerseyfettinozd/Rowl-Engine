// SPDX-License-Identifier: FSL-1.1-MIT
using CommunityToolkit.Mvvm.ComponentModel;
using Rowl.Bridge;
using Rowl.Editor.Core.Models;
using Rowl.Editor.Core.Panels;

namespace Rowl.Editor.Core.ViewModels;

public enum IssueFilter
{
    All,
    Mistakes,
    Warnings,
}

/// <param name="Where">The scene or the file, and the line.</param>
public sealed record IssueRow(Issue Issue, string Text, string Where)
{
    public bool IsMistake => Issue.IsMistake;
}

/// <summary>Everything that is not right in the project, to go there.</summary>
public sealed partial class IssuesViewModel : PanelViewModel
{
    private IReadOnlyList<IssueRow> all = [];

    [ObservableProperty]
    public partial IReadOnlyList<IssueRow> Rows { get; private set; } = [];

    [ObservableProperty]
    public partial IssueFilter Filter { get; set; }

    /// <summary>Why nobody could be brought there.</summary>
    [ObservableProperty]
    public partial string? Notice { get; private set; }

    public IssuesViewModel(IEditorServices services)
        : base(services)
    {
        services.Issues.Changed += Fill;
        Fill();
    }

    /// <summary>What was found, or why there is nothing to see.</summary>
    public string Empty => Words.Get(!IsKnown ? "Issues.Looking" : all.Count == 0 ? "Issues.Empty" : "Issues.NoneOfThese");

    /// <summary>Somebody has looked already.</summary>
    public bool IsKnown => Services.Issues.All is not null;

    public int CountOf(IssueFilter filter) => all.Count(row => Fits(row, filter));

    public override void Dispose()
    {
        Services.Issues.Changed -= Fill;
        base.Dispose();
    }

    partial void OnFilterChanged(IssueFilter value) => Fill();

    private static bool Fits(IssueRow row, IssueFilter filter) => filter switch
    {
        IssueFilter.Mistakes => row.IsMistake,
        IssueFilter.Warnings => !row.IsMistake,
        _ => true,
    };

    private void Fill()
    {
        all = [.. (Services.Issues.All ?? []).Select(issue => new IssueRow(issue, issue.InWords, WhereOf(issue)))];
        var rows = all.Where(row => Fits(row, Filter)).ToList();
        // The list does not jump when nothing is different.
        Rows = Rows.SequenceEqual(rows) ? Rows : rows;
        OnPropertyChanged(nameof(Empty));
    }

    private string WhereOf(Issue issue)
    {
        var outline = Services.Issues.Outline;
        var name = outline?.Scenes.FirstOrDefault(one => one.Id == issue.Scene)?.Title
            ?? outline?.Characters.FirstOrDefault(one => one.Id == issue.About)?.Name
            ?? outline?.Styles.FirstOrDefault(one => one.Id == issue.About)?.Name ?? issue.File;
        return issue.Line is { } line ? Words.Get("Issues.AtLine", name, line) : name;
    }

    public async Task GoAsync(IssueRow row)
    {
        Notice = null;
        try
        {
            if (!await Places.GoAsync(Services, row.Issue) && !IsClosed)
            {
                Notice = Words.Get("Issues.NoPanel", row.Issue.File);
            }
        }
        catch (BridgeException error)
        {
            Notice = Mistakes.InWords(error);
        }
        catch (ObjectDisposedException)
        {
        }
    }
}
