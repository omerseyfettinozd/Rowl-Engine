// SPDX-License-Identifier: FSL-1.1-MIT
using System.Globalization;
using CommunityToolkit.Mvvm.ComponentModel;
using CommunityToolkit.Mvvm.Input;
using Rowl.Bridge;
using Rowl.Editor.Core.Services;

namespace Rowl.Editor.Core.ViewModels;

/// <summary>What is seen while no project is open: those that there are, and how to begin a new one.</summary>
public sealed partial class HomeViewModel : ObservableObject
{
    private readonly ShellViewModel shell;
    private readonly ProjectShelf shelf;
    private PutAway? away;

    public HomeViewModel(ShellViewModel shell, ProjectShelf shelf)
    {
        (this.shell, this.shelf) = (shell, shelf);
        Into = shelf.Home;
        Refresh();
    }

    [ObservableProperty]
    [NotifyPropertyChangedFor(nameof(IsEmpty))]
    public partial IReadOnlyList<ProjectCard> Projects { get; private set; } = [];

    public bool IsEmpty => Projects.Count == 0;

    /// <summary>What the new project begins with; null while nobody makes one.</summary>
    [ObservableProperty]
    public partial Template? Chosen { get; private set; }

    [ObservableProperty]
    [NotifyCanExecuteChangedFor(nameof(CreateCommand))]
    public partial string Name { get; set; } = "";

    /// <summary>Where the folder of the new project goes.</summary>
    [ObservableProperty]
    public partial string Into { get; set; }

    [ObservableProperty]
    public partial string? Notice { get; private set; }

    /// <summary>Whether what was taken away last can be brought back.</summary>
    [ObservableProperty]
    public partial bool CanBringBack { get; private set; }

    [ObservableProperty]
    [NotifyCanExecuteChangedFor(nameof(CreateCommand), nameof(ChooseCommand), nameof(BringBackCommand))]
    public partial bool IsBusy { get; private set; }

    public void Refresh() => Projects = [.. shelf.List().Select(entry => new ProjectCard(this, entry))];

    private bool IsFree => !IsBusy;

    [RelayCommand(CanExecute = nameof(IsFree))]
    private void Choose(Template template)
    {
        Tell(null);
        var taken = Projects.Select(one => one.Name).ToHashSet(StringComparer.CurrentCultureIgnoreCase);
        var name = Words.Get("Home.NewName");
        var free = name;
        for (var number = 2; taken.Contains(free); number++)
        {
            free = $"{name} {number}";
        }
        Name = free;
        Chosen = template;
    }

    [RelayCommand]
    private void Cancel() => Chosen = null;

    private bool CanCreate => !IsBusy && !string.IsNullOrWhiteSpace(Name);

    [RelayCommand(CanExecute = nameof(CanCreate))]
    private Task CreateAsync()
    {
        var (template, name, into) = (Chosen, Name.Trim(), Into);
        return template is null ? Task.CompletedTask : WorkAsync(async () =>
        {
            var folder = await Task.Run(() => ProjectShelf.Make(template, name, into));
            Chosen = null;
            await Open(folder);
        });
    }

    /// <summary>Opens the project in a folder that somebody chose. One of the old engine is converted first.</summary>
    /// <param name="isCopy">The folder was only made for this.</param>
    public Task TakeAsync(string folder, bool isCopy = false) => WorkAsync(async () =>
    {
        try
        {
            await Take(folder, isCopy);
        }
        finally
        {
            if (isCopy && Directory.Exists(folder))
            {
                await Task.Run(() => Directory.Delete(folder, recursive: true));
            }
        }
    });

    private async Task Take(string folder, bool isCopy)
    {
        if (ProjectShelf.IsProject(folder) || !File.Exists(Path.Combine(folder, ProjectShelf.OldProjectFile)))
        {
            await Open(isCopy && ProjectShelf.IsProject(folder) ? shelf.Adopt(folder) : folder);
            return;
        }
        Tell(Words.Get("Home.Converting"));
        var (made, notes) = await Task.Run(() => shelf.Convert(folder));
        await Open(made);
        if (shell.Folder == made)
        {
            shell.Tell(notes.Count == 0 ? Words.Get("Home.Converted") : Words.Get("Home.ConvertedNotes", notes.Count));
        }
    }

    [RelayCommand(CanExecute = nameof(IsFree))]
    private void BringBack()
    {
        if (away is not { } what)
        {
            return;
        }
        try
        {
            ProjectShelf.BringBack(what);
            Tell(null);
        }
        catch (Exception error) when (error is IOException or UnauthorizedAccessException)
        {
            // It may work later.
            Notice = error.Message;
        }
        Refresh();
    }

    /// <summary>Says something; what was taken away before cannot be brought back from here any more.</summary>
    public void Tell(string? notice)
    {
        (Notice, away, CanBringBack) = (notice, null, false);
    }

    internal Task OpenAsync(ProjectCard card) => WorkAsync(() => Open(card.Entry.Folder));

    internal Task RenameAsync(ProjectCard card, string name) => WorkAsync(async () =>
    {
        await Task.Run(() => ProjectShelf.Rename(card.Entry.Folder, name));
        Refresh();
    });

    internal void Remove(ProjectCard card)
    {
        if (IsBusy)
        {
            return;
        }
        Tell(null);
        try
        {
            if (card.Entry is { IsOwn: true, IsThere: true })
            {
                var what = shelf.PutAway(card.Entry.Folder);
                (Notice, away, CanBringBack) = (Words.Get("Home.Deleted", what.Name), what, true);
            }
            else
            {
                shelf.Forget(card.Entry.Folder);
            }
        }
        catch (Exception error) when (error is IOException or UnauthorizedAccessException)
        {
            Tell(error.Message);
        }
        Refresh();
    }

    private async Task Open(string folder)
    {
        if (!await shell.OpenAsync(folder))
        {
            Tell(shell.Notice);
            Refresh();
        }
    }

    /// <summary>One thing after the other: nothing else is done to the projects meanwhile.</summary>
    public async Task WorkAsync(Func<Task> work)
    {
        if (IsBusy)
        {
            return;
        }
        IsBusy = true;
        Tell(null);
        try
        {
            await work();
        }
        catch (BridgeException error)
        {
            Tell(Mistakes.InWords(error));
        }
        catch (Exception error) when (error is IOException or UnauthorizedAccessException)
        {
            Tell(error.Message);
        }
        finally
        {
            IsBusy = false;
        }
    }
}

/// <summary>A project on the shelf.</summary>
public sealed partial class ProjectCard(HomeViewModel home, ShelfEntry entry) : ObservableObject
{
    public ShelfEntry Entry { get; } = entry;

    public string Name => Entry.Name;

    public string? Cover => Entry.Cover;

    public bool IsThere => Entry.IsThere;

    /// <summary>When it was open last, or why it cannot be opened.</summary>
    public string Detail => !Entry.IsThere ? Words.Get("Home.Missing")
        : Entry.Opened is { } opened ? Words.Get("Home.Opened", opened.LocalDateTime.ToString("g", CultureInfo.CurrentCulture))
        : Words.Get("Home.NeverOpened");

    public string RemoveName => Words.Get(Entry is { IsOwn: true, IsThere: true } ? "Home.Delete" : "Home.Forget");

    /// <summary>The name while somebody writes another one.</summary>
    [ObservableProperty]
    public partial string? NewName { get; set; }

    [RelayCommand]
    private Task OpenAsync() => Entry.IsThere ? home.OpenAsync(this) : Task.CompletedTask;

    [RelayCommand]
    private void Remove() => home.Remove(this);

    /// <summary>Takes the name that was written.</summary>
    public Task FinishAsync()
    {
        var name = NewName?.Trim();
        NewName = null;
        return string.IsNullOrEmpty(name) || name == Name ? Task.CompletedTask : home.RenameAsync(this, name);
    }
}
