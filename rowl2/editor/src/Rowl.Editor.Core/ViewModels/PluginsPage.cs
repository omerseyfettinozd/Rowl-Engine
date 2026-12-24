// SPDX-License-Identifier: FSL-1.1-MIT
using CommunityToolkit.Mvvm.ComponentModel;
using CommunityToolkit.Mvvm.Input;
using Rowl.Editor.Core.Services;

namespace Rowl.Editor.Core.ViewModels;

/// <summary>The plugins that somebody added to their editor.</summary>
public sealed partial class PluginsPage : SettingsPage, IDisposable
{
    private readonly PluginList list;

    public PluginsPage(PluginList list)
        : base("Plugins", "Puzzle")
    {
        this.list = list;
        list.Changed += Refresh;
        Refresh();
    }

    [ObservableProperty]
    [NotifyPropertyChangedFor(nameof(IsEmpty))]
    public partial IReadOnlyList<PluginRow> Rows { get; private set; } = [];

    public bool IsEmpty => Rows.Count == 0;

    /// <summary>Somebody has to say whether they trust it.</summary>
    [ObservableProperty]
    [NotifyPropertyChangedFor(nameof(GuestText))]
    [NotifyPropertyChangedFor(nameof(CanLook))]
    [NotifyCanExecuteChangedFor(nameof(AcceptCommand))]
    [NotifyCanExecuteChangedFor(nameof(RefuseCommand))]
    public partial PluginGuest? Guest { get; private set; }

    public string GuestText => Guest is { About: var about } ? Words.Get("Settings.Plugins.Guest", PluginRow.Headline(about)) : "";

    [ObservableProperty]
    [NotifyPropertyChangedFor(nameof(CanLook))]
    public partial bool IsBusy { get; private set; }

    public bool CanLook => !IsBusy && Guest is null;

    [ObservableProperty]
    public partial string? Notice { get; private set; }

    /// <summary>A file could not be chosen.</summary>
    public void Tell(string notice) => Notice = notice;

    /// <summary>Asks about the plugin in a file.</summary>
    public async Task LookAsync(string file)
    {
        if (!CanLook)
        {
            return;
        }
        (IsBusy, Notice) = (true, null);
        try
        {
            var guest = await list.LookAsync(file);
            if (isClosed)
            {
                PluginList.Forget(guest);
                return;
            }
            Guest = guest;
        }
        catch (PluginException error)
        {
            Notice = error.InWords;
        }
        finally
        {
            IsBusy = false;
        }
    }

    private bool HasGuest => Guest is not null;

    [RelayCommand(CanExecute = nameof(HasGuest))]
    private void Accept()
    {
        var guest = Guest!;
        Guest = null;
        try
        {
            list.Add(guest);
            Notice = Words.Get("Settings.Plugins.Added", guest.About.Title);
        }
        catch (PluginException error)
        {
            Notice = error.InWords;
        }
    }

    [RelayCommand(CanExecute = nameof(HasGuest))]
    private void Refuse()
    {
        PluginList.Forget(Guest!);
        Guest = null;
    }

    public override void Refresh()
    {
        IReadOnlyList<PluginRow> now = [.. list.All.Select(one => new PluginRow(one, list))];
        // A switch that is being used must not be replaced by another one.
        if (now.Select(one => one.Entry.About.Id).SequenceEqual(Rows.Select(one => one.Entry.About.Id)))
        {
            foreach (var (row, next) in Rows.Zip(now))
            {
                row.Show(next.Entry);
            }
            return;
        }
        Rows = now;
    }

    private bool isClosed;

    public void Dispose()
    {
        isClosed = true;
        list.Changed -= Refresh;
        if (Guest is not null)
        {
            Refuse();
        }
    }
}

public sealed partial class PluginRow(PluginEntry entry, PluginList list) : ObservableObject
{
    public PluginEntry Entry { get; private set; } = entry;

    public string Title => Headline(Entry.About);

    internal static string Headline(PluginAbout about) =>
        string.Join(" · ", new[] { about.Title, about.Version, about.Author }.Where(one => one.Length > 0));

    public string Name => Entry.About.Title;

    public string About => Entry.About.Text;

    public string RemoveName => Words.Get("Settings.Plugins.Remove", Name);

    /// <summary>One that cannot be read cannot be used either.</summary>
    public bool CanTurn => Entry.About.File.Length > 0;

    public bool IsOn
    {
        get => Entry.IsOn;
        set
        {
            if (value != IsOn)
            {
                list.Turn(Entry.About.Id, value);
            }
        }
    }

    public string? Error => Entry.Error;

    public string? Later => !Entry.Waits ? null : Words.Get(Entry.IsOn ? "Settings.Plugins.Begins" : "Settings.Plugins.Ends");

    internal void Show(PluginEntry next)
    {
        Entry = next;
        OnPropertyChanged(string.Empty);
    }

    [RelayCommand]
    private void Remove() => list.Remove(Entry.About.Id);
}
