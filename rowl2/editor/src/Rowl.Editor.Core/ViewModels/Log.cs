// SPDX-License-Identifier: FSL-1.1-MIT
using System.Collections.ObjectModel;
using System.Globalization;
using CommunityToolkit.Mvvm.ComponentModel;
using Rowl.Editor.Core.Panels;
using Rowl.Editor.Core.Services;

namespace Rowl.Editor.Core.ViewModels;

public enum LogFilter
{
    /// <summary>What went wrong.</summary>
    Mistakes,

    /// <summary>What was done, too.</summary>
    Events,

    /// <summary>Everything, such as each question to the engine and how long it took.</summary>
    Everything,
}

public sealed record LogRow(ActivityRecord Record)
{
    public string Time { get; } = Record.Time.ToString("HH:mm:ss", CultureInfo.InvariantCulture);

    public bool IsMistake => Record.Level == "error";

    public bool IsWarning => Record.Level == "warn";

    /// <summary>What it is, for people; what nobody has words for says it itself.</summary>
    public string Text { get; } = Words.Has($"Log.Kind.{Record.Kind}") ? Words.Get($"Log.Kind.{Record.Kind}") : Record.Message is { } told ? Problems.Known(told) ?? told : Record.Kind;

    /// <summary>The rest in one line.</summary>
    public string Detail => string.Join(" · ", Rest.Where(one => one.Name != "trace").Select(one => one.Name == "message" ? one.Value.ReplaceLineEndings(" ") : $"{one.Name}: {one.Value}"));

    private IEnumerable<(string Name, string Value)> Rest => Record.Data.Where(one => one.Name != "message" || one.Value != Text);

    /// <summary>All of it, to send it to somebody.</summary>
    public string Whole => string.Join('\n', [$"{Record.Time:O} {Record.Level} {Record.Kind}", .. Record.Data.Select(one => $"  {one.Name}: {one.Value}")]);
}

/// <summary>What the engine and the editor did, as it happens.</summary>
public sealed partial class LogViewModel : PanelViewModel
{
    private const int Most = 2000;
    private readonly List<LogRow> all = [];
    private ulong last;
    private bool reading;

    [ObservableProperty]
    public partial LogFilter Filter { get; set; } = LogFilter.Events;

    [ObservableProperty]
    public partial string Query { get; set; } = "";

    /// <summary>Nothing new comes while somebody reads.</summary>
    [ObservableProperty]
    public partial bool IsPaused { get; set; }

    [ObservableProperty]
    public partial LogRow? Selected { get; set; }

    /// <summary>Where the files are; null if there are none.</summary>
    [ObservableProperty]
    public partial string? Folder { get; private set; }

    public LogViewModel(IEditorServices services)
        : base(services) => _ = ReadAsync();

    public ObservableCollection<LogRow> Rows { get; } = [];

    public int CountOf(LogFilter filter) => all.Count(row => Fits(row, filter));

    /// <summary>Asks for what is new. Whoever shows this does it as long as it is seen.</summary>
    public async Task ReadAsync()
    {
        if (reading || IsPaused || IsClosed)
        {
            return;
        }
        reading = true;
        var after = last;
        ActivityNews page;
        try
        {
            page = await Task.Run(() => Activity.After(after));
        }
        finally
        {
            reading = false;
        }
        if (IsClosed || after != last)
        {
            return;
        }
        (last, Folder) = (page.Last, page.Folder);
        if (page.Records.Count == 0)
        {
            return;
        }
        var added = page.Records.Select(record => new LogRow(record)).ToList();
        all.AddRange(added);
        var words = Words.Fold(Query.Trim());
        foreach (var row in added.Where(row => IsWanted(row, words)))
        {
            Rows.Add(row);
        }
        if (all.Count > Most)
        {
            foreach (var row in all.Take(all.Count - Most))
            {
                // The oldest one is the first here too, if it is seen at all.
                if (Rows.Count > 0 && ReferenceEquals(Rows[0], row))
                {
                    Rows.RemoveAt(0);
                }
            }
            all.RemoveRange(0, all.Count - Most);
        }
        OnPropertyChanged(nameof(Rows));
    }

    public void Clear()
    {
        all.Clear();
        Rows.Clear();
        Selected = null;
        OnPropertyChanged(nameof(Rows));
    }

    /// <summary>All that is seen, or what is selected, as a text.</summary>
    public string Copied() => string.Join('\n', (Selected is { } row ? [row] : Rows).Select(one => one.Whole));

    partial void OnFilterChanged(LogFilter value) => Fill();

    partial void OnQueryChanged(string value) => Fill();

    partial void OnIsPausedChanged(bool value) => _ = ReadAsync();

    private static bool Fits(LogRow row, LogFilter filter) => filter switch
    {
        LogFilter.Mistakes => row.IsMistake || row.IsWarning,
        LogFilter.Events => row.Record.Level != "debug",
        _ => true,
    };

    private bool IsWanted(LogRow row, string words) => Fits(row, Filter)
        && (words.Length == 0 || Words.Fold($"{row.Text} {row.Record.Kind} {row.Detail}").Contains(words, StringComparison.Ordinal));

    private void Fill()
    {
        var words = Words.Fold(Query.Trim());
        var before = Selected;
        Rows.Clear();
        foreach (var row in all.Where(row => IsWanted(row, words)))
        {
            Rows.Add(row);
        }
        Selected = before is not null && Rows.Contains(before) ? before : null;
        OnPropertyChanged(nameof(Rows));
    }
}
