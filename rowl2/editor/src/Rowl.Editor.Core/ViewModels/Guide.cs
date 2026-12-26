// SPDX-License-Identifier: FSL-1.1-MIT
using CommunityToolkit.Mvvm.ComponentModel;
using CommunityToolkit.Mvvm.Input;
using Rowl.Editor.Core.Guides;
using Rowl.Editor.Core.Panels;
using Rowl.Editor.Core.Services;

namespace Rowl.Editor.Core.ViewModels;

/// <summary>Reading the guide: which page is open, where it was found, and the way back.</summary>
public sealed partial class GuideViewModel : ObservableObject
{
    private const int MostFound = 60;
    private readonly Stack<(string Page, int At)> before = [];
    private readonly Func<IReadOnlyList<NamedKeys>> actions;
    private IReadOnlyList<NamedKeys> of;
    private GuideBook book;

    public GuideViewModel(Func<IReadOnlyList<NamedKeys>> actions)
    {
        this.actions = actions;
        book = new GuideBook(of = actions());
        Page = book.Pages[0];
    }

    public IReadOnlyList<GuidePage> Pages => book.Pages;

    /// <summary>The pages name the keys, and somebody may have chosen others since.</summary>
    private void Renew()
    {
        if (actions() is var now && !of.SequenceEqual(now))
        {
            book = new GuideBook(of = now);
        }
    }

    [ObservableProperty]
    public partial GuidePage Page { get; private set; }

    /// <summary>The heading that somebody came for, as its place among the blocks of the page; -1 for the top.</summary>
    public int At { get; private set; } = -1;

    [ObservableProperty]
    public partial string Query { get; set; } = "";

    /// <summary>Where it stands; null as long as nobody searches.</summary>
    [ObservableProperty]
    public partial IReadOnlyList<GuideFound>? Found { get; private set; }

    /// <summary>What to read after this page.</summary>
    public GuidePage? Next => Pages.SkipWhile(one => one.Id != Page.Id).Skip(1).FirstOrDefault() is { } next && next.Group == Page.Group ? next : null;

    public void Go(GuidePage page, int at = -1)
    {
        ArgumentNullException.ThrowIfNull(page);
        if (page.Id != Page.Id)
        {
            before.Push((Page.Id, At));
        }
        Open(page.Id, at);
    }

    /// <summary>Whether there is such a page.</summary>
    public bool Go(string id)
    {
        if (book.Find(id) is not { } page)
        {
            return false;
        }
        Go(page);
        return true;
    }

    [RelayCommand(CanExecute = nameof(CanGoBack))]
    private void Back()
    {
        var (page, at) = before.Pop();
        Open(page, at);
    }

    private bool CanGoBack => before.Count > 0;

    private void Open(string id, int at)
    {
        Renew();
        var page = book.Find(id)!;
        At = at;
        var isSame = Page == page;
        Page = page;
        Query = "";
        if (isSame)
        {
            // Another place of the same page.
            OnPropertyChanged(nameof(Page));
        }
        BackCommand.NotifyCanExecuteChanged();
    }

    /// <summary>Shows the keys as they are now, on the page that is open.</summary>
    public void Refresh()
    {
        Renew();
        Page = book.Find(Page.Id)!;
    }

    partial void OnQueryChanged(string value)
    {
        Renew();
        Found = value.Trim().Length < 2 ? null : [.. book.Search(value).Take(MostFound)];
    }
}

/// <summary>The guide beside the work.</summary>
public sealed class GuidePanelViewModel : PanelViewModel
{
    public GuidePanelViewModel(IEditorServices services)
        : base(services)
    {
        Guide = new GuideViewModel(services.Actions);
        On<SubjectBrought>(_ => Arrive());
        Arrive();
    }

    public GuideViewModel Guide { get; }

    private void Arrive()
    {
        if (Services.Selection.Take(BuiltInPanels.Guide, _ => true) is { } wanted)
        {
            Guide.Go(wanted.Id);
        }
    }
}
