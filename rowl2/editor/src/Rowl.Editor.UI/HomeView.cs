// SPDX-License-Identifier: FSL-1.1-MIT
using System.Collections.Specialized;
using System.ComponentModel;
using Avalonia;
using Avalonia.Automation;
using Avalonia.Controls;
using Avalonia.Controls.Templates;
using Avalonia.Data;
using Avalonia.Input;
using Avalonia.Interactivity;
using Avalonia.Layout;
using Avalonia.Media;
using Avalonia.Media.Imaging;
using Avalonia.Platform.Storage;
using Avalonia.Threading;
using Avalonia.VisualTree;
using Rowl.Editor.Core;
using Rowl.Editor.Core.Services;
using Rowl.Editor.Core.ViewModels;
using Rowl.Editor.Core.ViewModels.Lessons;
using Rowl.Editor.UI.Lessons;
using Rowl.Editor.UI.Panels;
using Rowl.Editor.UI.Theme;

namespace Rowl.Editor.UI;

/// <summary>The projects that there are, and how to begin a new one.</summary>
public sealed class HomeView : UserControl
{
    private readonly HomeViewModel model;
    private readonly IProjectPicker projects;
    private readonly StackPanel all = new() { Spacing = 14 };
    private readonly DockPanel side = new() { Name = "HomeMenu", Width = 220, LastChildFill = false };
    private readonly WrapPanel ways = new() { Name = "HomeWays", ItemSpacing = 8, LineSpacing = 8 };
    private readonly List<Button> links = [];
    private readonly DockPanel frame = new();
    private readonly Border page = new() { Classes = { "panel" }, ClipToBounds = true };
    private readonly Grid columns = Row();
    private readonly WrapPanel tools = new() { ItemSpacing = 8, LineSpacing = 8, HorizontalAlignment = HorizontalAlignment.Right };
    private readonly DockPanel head = new() { HorizontalSpacing = 12, VerticalSpacing = 10 };
    private readonly Panel front = new() { Name = "HomeFront", IsVisible = false };
    private readonly TextBlock refused = new() { Name = "MakeFailed", Classes = { "warning" }, TextWrapping = TextWrapping.Wrap };
    private readonly Image preview = new() { Stretch = Stretch.UniformToFill };
    private readonly Border shownPicture;
    private readonly TextBlock chosenAbout = new() { Classes = { "second" }, TextWrapping = TextWrapping.Wrap };
    private readonly Grid makerParts = new();
    private readonly StackPanel makerForm = new() { Spacing = 8 };
    private ItemsControl? choices;
    private bool narrow;
    private bool made;
    private readonly Border maker = new() { Classes = { "dialog" }, Padding = new Thickness(20), Margin = new Thickness(12), VerticalAlignment = VerticalAlignment.Center };
    private readonly TextBox name = new();
    private readonly TextBlock called = new() { Text = Words.Get("Home.Name"), Classes = { "second" } };
    private readonly StackPanel whose = new() { Spacing = 8 };
    private readonly Border joiner = new() { Name = "Joiner", Classes = { "dialog" }, Padding = new Thickness(20), Margin = new Thickness(12), MaxWidth = 560, VerticalAlignment = VerticalAlignment.Center };
    private readonly ShareFields shared;
    private readonly ProgressBar coming = new() { Name = "JoinProgress", Minimum = 0, Maximum = 1, Height = 4, MinWidth = 0 };
    private readonly Button stop = new() { Name = "JoinStop", Content = Words.Get("Share.Stop") };
    private readonly Button cancel = new() { Name = "JoinCancel", Content = Words.Get("Home.Cancel") };
    private readonly WrapPanel notice = new() { Name = "HomeNotice", ItemSpacing = 12, LineSpacing = 6 };
    private readonly TextBlock failed = new() { Name = "JoinFailed", Classes = { "warning" }, TextWrapping = TextWrapping.Wrap };
    private readonly TextBlock fetching = new() { Name = "JoinStep", Classes = { "second" }, TextWrapping = TextWrapping.Wrap };

    public HomeView(HomeViewModel model, IProjectPicker projects, Action openFolder, LessonRoom lessons, Action showLessons, Action showSettings, string? version)
    {
        (this.model, this.projects) = (model, projects);
        DataContext = model;
        shownPicture = new Border { CornerRadius = new CornerRadius(8), ClipToBounds = true, Child = preview, FlowDirection = FlowDirection.LeftToRight };
        shared = new(
            (nameof(model.ShareAddressText), nameof(model.ShareWho), nameof(model.ShareName), nameof(model.ShareSecret)),
            projects.IsOpen, "Share.JoinHint", () =>
            {
                if (model.JoinCommand.CanExecute(null))
                {
                    model.JoinCommand.Execute(null);
                }
            }, model.ForgetSecret);

        var here = Link("Folder", "Home.Title", () => { });
        here.Classes.Add("front");
        AutomationProperties.SetItemStatus(here, Words.Get("Panel.Front"));
        var together = Link("People", "Home.Shared", null);
        (together.Name, together.Command) = ("OpenShared", model.OpenSharedCommand);
        ToolTip.SetTip(together, Words.Get("Home.SharedHint"));
        AutomationProperties.SetHelpText(together, Words.Get("Home.SharedHint"));
        var sample = Link("Play", "Home.Sample", null);
        (sample.Name, sample.Command, sample.CommandParameter) = ("Sample", model.ChooseCommand, Core.Services.Template.All.First(one => one.IsSample));
        var learn = Link("Book", "Action.lessons", showLessons);
        learn.Name = "Lessons";
        var set = Link("Settings", "App.SettingsShort", showSettings);
        set.Name = "HomeSettings";
        links.AddRange([here, learn, sample, together, OtherGame(), set]);
        AutomationProperties.SetName(side, Words.Get("Home.Menu"));

        var brand = new StackPanel
        {
            Orientation = Orientation.Horizontal,
            Spacing = 10,
            Margin = new Thickness(10, 12, 0, 20),
            Children =
            {
                new Image { Source = Pictures.Own("Theme/logo.png"), Width = 32, Height = 32 },
                new TextBlock { Text = "Rowl", FontSize = 17, FontWeight = FontWeight.SemiBold, VerticalAlignment = VerticalAlignment.Center },
            },
        };
        DockPanel.SetDock(brand, Dock.Top);
        side.Children.Add(brand);
        if (version is not null)
        {
            var said = new TextBlock { Text = version, Classes = { "quiet" }, Margin = new Thickness(12, 4, 0, 8) };
            DockPanel.SetDock(said, Dock.Bottom);
            side.Children.Add(said);
        }

        var search = new TextBox { Name = "HomeSearch", PlaceholderText = Words.Get("Home.Search"), Width = 220, MaxLength = 200, InnerLeftContent = new Icon { Kind = "Search", Margin = new Thickness(9, 0, 0, 0), Opacity = 0.6 } };
        search.Bind(TextBox.TextProperty, new Binding(nameof(model.Wanted)) { Mode = BindingMode.TwoWay });
        search.Bind(IsVisibleProperty, new Binding($"!{nameof(model.IsEmpty)}"));
        AutomationProperties.SetName(search, Words.Get("Home.Search"));
        var open = new Button { Name = "OpenFolder", Content = DeskView.Labelled("Folder", Words.Get("App.Open").TrimEnd('…')), MinHeight = 32 };
        open.Click += (_, _) => openFolder();
        var start = New("NewGame");
        // Without projects the same button is in the middle.
        start.Bind(IsVisibleProperty, new Binding($"!{nameof(model.IsEmpty)}"));
        tools.Children.AddRange([search, open, start]);
        var title = Heading("Home.Title", "title");
        title.FontSize = 22;
        title.VerticalAlignment = VerticalAlignment.Center;
        head.Children.AddRange([title, tools]);
        all.Children.AddRange([ways, head, Notice(), new LessonOffer(lessons, showLessons), Projects()]);
        page.Child = new ScrollViewer { Content = all };
        DockPanel.SetDock(side, Dock.Left);
        frame.Children.AddRange([side, page]);

        var behind = new Border { Background = new SolidColorBrush(Color.FromArgb(0x90, 0, 0, 0)) };
        behind.PointerPressed += (_, _) => Leave();
        front.Children.AddRange([behind, Maker(), Joiner()]);
        KeyboardNavigation.SetTabNavigation(front, KeyboardNavigationMode.Cycle);
        Content = new Panel { Children = { frame, front } };
        Fit(isNarrow: false);
    }

    /// <summary>One way to somewhere else, beside the projects or above them on a phone.</summary>
    private static Button Link(string icon, string word, Action? run)
    {
        var button = new Button
        {
            Classes = { "link" },
            Content = new StackPanel
            {
                Orientation = Orientation.Horizontal,
                Spacing = 11,
                Children = { new Icon { Kind = icon, Size = 17 }, new TextBlock { Text = Words.Get(word), VerticalAlignment = VerticalAlignment.Center } },
            },
        };
        AutomationProperties.SetName(button, Words.Get(word));
        if (run is not null)
        {
            button.Click += (_, _) => run();
        }
        return button;
    }

    private Button New(string called) => new()
    {
        Name = called,
        Content = DeskView.Labelled("Plus", Words.Get("Home.New")),
        Classes = { "primary" },
        MinHeight = 32,
        Command = model.ChooseCommand,
        CommandParameter = Core.Services.Template.All.First(one => one.Id == "novel"),
    };

    /// <summary>A click beside the dialog closes it, but not while something is made.</summary>
    private void Leave()
    {
        if (model.IsMaking && model.CancelCommand.CanExecute(null))
        {
            model.CancelCommand.Execute(null);
        }
        else if (model.IsJoining && model.CloseSharedCommand.CanExecute(null))
        {
            model.CloseSharedCommand.Execute(null);
        }
    }

    private void Fit(bool isNarrow)
    {
        narrow = isNarrow;
        (side.IsVisible, ways.IsVisible, columns.IsVisible) = (!narrow, narrow, !narrow && !model.IsEmpty);
        foreach (var link in links)
        {
            (link.Parent as Panel)?.Children.Remove(link);
        }
        foreach (var (link, at) in links.Select((link, at) => (link, at)))
        {
            if (narrow)
            {
                // Where the author is needs no button there.
                if (at > 0)
                {
                    ways.Children.Add(link);
                }
                continue;
            }
            DockPanel.SetDock(link, at == links.Count - 1 ? Dock.Bottom : Dock.Top);
            side.Children.Add(link);
        }
        // On a phone there is no room for all of it beside each other.
        DockPanel.SetDock(head.Children[0], narrow ? Dock.Top : Dock.Left);
        tools.HorizontalAlignment = narrow ? HorizontalAlignment.Left : HorizontalAlignment.Right;
        all.Margin = narrow ? new Thickness(10, 10, 10, 32) : new Thickness(28, 24, 28, 40);
        // On a phone the choices are above what is asked, and beside it elsewhere.
        makerParts.ColumnDefinitions = new ColumnDefinitions(narrow ? "*" : "*,300");
        makerParts.RowDefinitions = new RowDefinitions(narrow ? "Auto,Auto" : "Auto");
        makerParts.ColumnSpacing = 20;
        makerParts.RowSpacing = 14;
        Grid.SetColumn(makerForm, narrow ? 0 : 1);
        Grid.SetRow(makerForm, narrow ? 1 : 0);
        shownPicture.IsVisible = chosenAbout.IsVisible = !narrow;
        ShowMaker();
    }

    protected override void OnAttachedToVisualTree(VisualTreeAttachmentEventArgs e)
    {
        base.OnAttachedToVisualTree(e);
        model.PropertyChanged += OnModel;
        model.Refresh();
        ShowMaker();
        ShowJoiner();
        ShowNotice();
    }

    protected override void OnDetachedFromVisualTree(VisualTreeAttachmentEventArgs e)
    {
        model.PropertyChanged -= OnModel;
        base.OnDetachedFromVisualTree(e);
    }

    protected override void OnSizeChanged(SizeChangedEventArgs e)
    {
        base.OnSizeChanged(e);
        if (narrow != e.NewSize.Width < 700)
        {
            Fit(!narrow);
            model.Refresh();
        }
    }

    private void OnModel(object? sender, PropertyChangedEventArgs what)
    {
        switch (what.PropertyName)
        {
            case nameof(model.IsMaking) or nameof(model.MakingWhat):
                ShowMaker();
                break;
            case nameof(model.IsEmpty):
                columns.IsVisible = !narrow && !model.IsEmpty;
                break;
            case nameof(model.IsJoining):
                ShowJoiner();
                ShowNotice();
                if (model.IsJoining)
                {
                    Dispatcher.UIThread.Post(() =>
                    {
                        joiner.BringIntoView();
                        shared.GetVisualDescendants().OfType<TextBox>().FirstOrDefault()?.Focus();
                    });
                }
                break;
            case nameof(model.Notice):
                ShowNotice();
                break;
            case nameof(model.ShareAddressText) or nameof(model.HasSecret) or nameof(model.JoinStep) or nameof(model.JoinProgress) or nameof(model.IsStopping):
                ShowJoiner();
                break;
        }
    }

    /// <summary>What went wrong is said where somebody just pressed.</summary>
    private void ShowNotice()
    {
        (notice.IsVisible, failed.IsVisible) = (model.Notice is not null && !model.IsJoining && !model.IsMaking, model.Notice is not null && model.IsJoining);
        failed.Text = refused.Text = model.Notice;
        refused.IsVisible = model.Notice is not null && model.IsMaking;
        if (failed.IsVisible)
        {
            Dispatcher.UIThread.Post(() => failed.BringIntoView());
        }
    }

    private void ShowJoiner()
    {
        joiner.IsVisible = model.IsJoining;
        front.IsVisible = model.IsJoining || model.IsMaking;
        shared.Show(model.NeedsSecret, model.NeedsShareName, model.HasSecret, model.TokenPage);
        var busy = model.JoinStep is not null;
        (coming.IsVisible, stop.IsVisible, cancel.IsVisible, shared.IsEnabled) = (busy, busy, !busy, !busy);
        stop.IsEnabled = !model.IsStopping;
        (fetching.Text, fetching.IsVisible) = (model.JoinStep, busy);
        (coming.IsIndeterminate, coming.Value) = (busy && model.JoinProgress is null, model.JoinProgress ?? 0);
    }

    /// <summary>Where a project is that others share, and where it goes here.</summary>
    private Border Joiner()
    {
        AutomationProperties.SetLiveSetting(fetching, AutomationLiveSetting.Polite);
        AutomationProperties.SetLiveSetting(failed, AutomationLiveSetting.Polite);
        AutomationProperties.SetName(coming, Words.Get("Home.Shared"));
        stop.Click += (_, _) => _ = model.StopJoiningAsync();
        cancel.Command = model.CloseSharedCommand;
        joiner.KeyDown += (_, what) =>
        {
            if (what.Key == Key.Escape && model.CloseSharedCommand.CanExecute(null))
            {
                what.Handled = true;
                model.CloseSharedCommand.Execute(null);
            }
        };
        joiner.Child = new ScrollViewer { Content = new StackPanel
        {
            Spacing = 12,
            Children =
            {
                new TextBlock { Text = Words.Get("Home.Shared").TrimEnd('…'), Classes = { "heading" }, TextWrapping = TextWrapping.Wrap },
                shared,
                Place(),
                failed,
                fetching,
                coming,
                new WrapPanel
                {
                    ItemSpacing = 8,
                    LineSpacing = 8,
                    Children =
                    {
                        new Button { Name = "Join", Content = Words.Get("Home.Fetch"), Classes = { "primary" }, Command = model.JoinCommand },
                        stop,
                        cancel,
                    },
                },
            },
        } };
        return joiner;
    }

    /// <summary>Where the folder of a project goes, and the way to another place.</summary>
    private DockPanel Place()
    {
        var place = new Button { Content = Words.Get("Home.Change") };
        place.Click += async (_, _) =>
        {
            try
            {
                if (TopLevel.GetTopLevel(this) is { } window && await projects.PickAsync(window, "Home.Into") is { } folder)
                {
                    model.Into = folder;
                }
            }
            catch (Exception error) when (error is IOException or UnauthorizedAccessException)
            {
                model.Tell(error.Message);
            }
        };
        DockPanel.SetDock(place, Dock.Right);
        return new DockPanel
        {
            IsVisible = projects.IsOpen,
            Children =
            {
                place,
                new TextBlock
                {
                    [!TextBlock.TextProperty] = new Binding(nameof(model.Into)) { StringFormat = Words.Get("Home.Into") + ": {0}" },
                    Classes = { "quiet" }, TextWrapping = TextWrapping.Wrap, VerticalAlignment = VerticalAlignment.Center, Margin = new Thickness(0, 0, 12, 0),
                },
            },
        };
    }

    private void ShowMaker()
    {
        var began = model.IsMaking && !made;
        made = model.IsMaking;
        maker.IsVisible = model.IsMaking;
        front.IsVisible = model.IsJoining || model.IsMaking;
        frame.IsEnabled = !front.IsVisible;
        var chosen = model.Chosen;
        whose.IsVisible = model.ModOf is not null;
        maker.MaxWidth = model.ModOf is null ? 880 : 480;
        if (choices is not null)
        {
            choices.IsVisible = model.ModOf is null;
            foreach (var tile in choices.GetVisualDescendants().OfType<Button>())
            {
                tile.Classes.Set("front", tile.CommandParameter == (object?)chosen);
                AutomationProperties.SetItemStatus(tile, tile.CommandParameter == (object?)chosen ? Words.Get("Panel.Front") : null);
            }
        }
        if (!narrow)
        {
            makerParts.ColumnDefinitions[0].Width = model.ModOf is null ? GridLength.Star : new GridLength(0);
            makerParts.ColumnDefinitions[1].Width = model.ModOf is null ? new GridLength(300) : GridLength.Star;
            makerParts.ColumnSpacing = model.ModOf is null ? 20 : 0;
        }
        shownPicture.IsVisible = chosenAbout.IsVisible = !narrow && chosen is not null;
        if (chosen is not null)
        {
            (preview.Source, chosenAbout.Text) = (PreviewOf(chosen), chosen.About);
        }
        called.Text = Words.Get(model.ModOf is null ? "Home.Name" : "Home.ModName");
        AutomationProperties.SetName(name, called.Text);
        ShowNotice();
        if (began)
        {
            Dispatcher.UIThread.Post(() =>
            {
                ShowMaker();
                name.Focus();
                name.SelectAll();
            });
        }
    }

    private static readonly Dictionary<string, Bitmap?> Previews = [];

    /// <summary>What a template looks like; they are only read once.</summary>
    private static Bitmap? PreviewOf(Template template)
    {
        if (!Previews.TryGetValue(template.Id, out var picture))
        {
            Previews[template.Id] = picture = Pictures.Own($"Templates/{template.Id}.png") ?? Pictures.Own($"Templates/{template.Id}.jpg");
        }
        return picture;
    }

    private static TextBlock Heading(string key, string kind)
    {
        var heading = new TextBlock { Text = Words.Get(key), Classes = { kind }, Margin = new Thickness(0, kind == "heading" ? 12 : 0, 0, 0) };
        AutomationProperties.SetHeadingLevel(heading, kind == "heading" ? 2 : 1);
        return heading;
    }

    private WrapPanel Notice()
    {
        var text = new TextBlock { [!TextBlock.TextProperty] = new Binding(nameof(model.Notice)), TextWrapping = TextWrapping.Wrap, VerticalAlignment = VerticalAlignment.Center };
        AutomationProperties.SetLiveSetting(text, AutomationLiveSetting.Polite);
        notice.Children.AddRange([
            text,
            new Button { Name = "BringBack", Content = Words.Get("Home.BringBack"), Command = model.BringBackCommand, [!IsVisibleProperty] = new Binding(nameof(model.CanBringBack)) },
        ]);
        return notice;
    }

    /// <summary>What a new project needs: a name, and a place where there is more than one.</summary>
    private Border Maker()
    {
        name.Name = "NewName";
        name.MaxLength = 200;
        name.Bind(TextBox.TextProperty, new Binding(nameof(model.Name)) { Mode = BindingMode.TwoWay });
        void OnEnter(object? sender, KeyEventArgs what)
        {
            if (what.Key == Key.Enter && model.CreateCommand.CanExecute(null))
            {
                what.Handled = true;
                model.CreateCommand.Execute(null);
            }
        }
        name.KeyDown += OnEnter;
        AutomationProperties.SetName(name, Words.Get("Home.Name"));
        var author = new TextBox { Name = "NewAuthor", MaxLength = 200 };
        author.Bind(TextBox.TextProperty, new Binding(nameof(model.Author)) { Mode = BindingMode.TwoWay });
        author.KeyDown += OnEnter;
        AutomationProperties.SetName(author, Words.Get("Home.Author"));
        whose.Children.AddRange([
            new TextBlock { Text = Words.Get("Home.Author"), Classes = { "second" } },
            author,
            new TextBlock { Text = Words.Get("Home.ModHint"), Classes = { "quiet" }, TextWrapping = TextWrapping.Wrap },
        ]);
        maker.KeyDown += (_, what) =>
        {
            if (what.Key == Key.Escape && model.CancelCommand.CanExecute(null))
            {
                what.Handled = true;
                model.CancelCommand.Execute(null);
            }
        };
        choices = Templates();
        shownPicture.Height = 169;
        makerForm.Children.AddRange([
            shownPicture,
            new TextBlock { [!TextBlock.TextProperty] = new Binding(nameof(model.MakingWhat)), Classes = { "heading" }, TextWrapping = TextWrapping.Wrap },
            chosenAbout,
            called,
            name,
            whose,
            Place(),
            refused,
        ]);
        AutomationProperties.SetLiveSetting(refused, AutomationLiveSetting.Polite);
        makerParts.Children.AddRange([choices, makerForm]);
        var title = Heading("Home.New", "title");
        title.Margin = new Thickness(0, 0, 0, 14);
        DockPanel.SetDock(title, Dock.Top);
        var buttons = new WrapPanel
        {
            ItemSpacing = 8,
            LineSpacing = 8,
            HorizontalAlignment = HorizontalAlignment.Right,
            Margin = new Thickness(0, 16, 0, 0),
            Children =
            {
                new Button { Content = Words.Get("Home.Cancel"), MinHeight = 32, Command = model.CancelCommand },
                new Button { Name = "Create", Content = Words.Get("Home.Create"), MinHeight = 32, Classes = { "primary" }, Command = model.CreateCommand },
            },
        };
        DockPanel.SetDock(buttons, Dock.Bottom);
        maker.Child = new DockPanel { Children = { title, buttons, new ScrollViewer { Content = makerParts } } };
        return maker;
    }

    /// <summary>What stands where in a row: picture and name, scenes, when it was open, and what can be done.</summary>
    internal static Grid Row() => new() { ColumnDefinitions = new ColumnDefinitions("*,80,160,92,36"), ColumnSpacing = 12 };

    private StackPanel Projects()
    {
        columns.Margin = new Thickness(12, 4, 12, 0);
        foreach (var (word, at) in new[] { ("Home.ColumnName", 0), ("Home.ColumnScenes", 1), ("Home.ColumnOpened", 2) })
        {
            var text = new TextBlock { Text = Words.Get(word), Classes = { "quiet" } };
            Grid.SetColumn(text, at);
            columns.Children.Add(text);
        }
        var rows = new ItemsControl
        {
            Name = "Projects",
            ItemsPanel = new FuncTemplate<Panel?>(() => new StackPanel { Spacing = 2 }),
            ItemTemplate = new FuncDataTemplate<ProjectCard>((card, _) => card is null ? null : new ProjectRow(card, model, projects, narrow)),
        };
        rows.Bind(ItemsControl.ItemsSourceProperty, new Binding(nameof(model.Shown)));
        var missing = new TextBlock { Classes = { "second" }, TextWrapping = TextWrapping.Wrap, Margin = new Thickness(12, 8) };
        missing.Bind(TextBlock.TextProperty, new Binding(nameof(model.Wanted)) { StringFormat = Words.Get("Home.NotFound") });
        missing.Bind(IsVisibleProperty, new Binding(nameof(model.IsNotFound)));
        var begin = New("FirstGame");
        begin.HorizontalAlignment = HorizontalAlignment.Center;
        begin.Margin = new Thickness(0, 10, 0, 0);
        var empty = new StackPanel
        {
            Spacing = 6,
            Margin = new Thickness(0, 72, 0, 0),
            HorizontalAlignment = HorizontalAlignment.Center,
            Children =
            {
                new Image { Source = Pictures.Own("Lessons/ayaz-selam.png"), Height = 132, Margin = new Thickness(0, 0, 0, 10) },
                new TextBlock { Text = Words.Get("Home.EmptyTitle"), Classes = { "title" }, TextAlignment = TextAlignment.Center, TextWrapping = TextWrapping.Wrap },
                new TextBlock { Text = Words.Get("Home.Empty"), Classes = { "second" }, TextAlignment = TextAlignment.Center, TextWrapping = TextWrapping.Wrap },
                begin,
            },
        };
        empty.Bind(IsVisibleProperty, new Binding(nameof(model.IsEmpty)));
        return new StackPanel { Spacing = 8, Children = { columns, rows, missing, empty } };
    }

    /// <summary>A mod of a game that somebody else made.</summary>
    private Button OtherGame()
    {
        var button = Link("Puzzle", "Home.ModOfFile", null);
        button.Name = "ModOfFile";
        ToolTip.SetTip(button, Words.Get("Home.ModOfFileHint"));
        AutomationProperties.SetHelpText(button, Words.Get("Home.ModOfFileHint"));
        button.Click += async (_, _) =>
        {
            try
            {
                if (TopLevel.GetTopLevel(this)?.StorageProvider is { CanOpen: true } storage
                    && await storage.OpenFilePickerAsync(new FilePickerOpenOptions
                    {
                        Title = Words.Get("Home.ModOfFile"),
                        // Phones know no such kind of file.
                        FileTypeFilter = projects.IsOpen ? [new FilePickerFileType(".rowlpkg") { Patterns = ["*.rowlpkg"] }] : null,
                    }) is [var file, ..])
                {
                    using (file)
                    {
                        await TakeGameAsync(file);
                    }
                }
            }
            catch (Exception error) when (error is not OutOfMemoryException)
            {
                // What gives the files on phones is another program, which can fail with anything.
                model.Tell(error.Message);
            }
        };
        return button;
    }

    /// <summary>The engine needs a path, and phones have none for the files of other programs.</summary>
    private async Task TakeGameAsync(IStorageFile file)
    {
        var name = Path.GetFileNameWithoutExtension(file.Name);
        if (file.TryGetLocalPath() is { } path)
        {
            // Each game has it under the same name; its folder says more.
            var folder = Path.GetFileName(Path.GetDirectoryName(path));
            model.ChooseGame(new ModSource(path, name == "game" && !string.IsNullOrEmpty(folder) ? folder : name));
            return;
        }
        var copy = new ModSource(Path.Combine(Path.GetTempPath(), $"{Guid.NewGuid():N}.rowlpkg"), name, IsCopy: true);
        var isWhole = false;
        await model.WorkAsync(async () =>
        {
            try
            {
                await using var from = await file.OpenReadAsync();
                await using var to = File.Create(copy.From);
                await from.CopyToAsync(to);
                isWhole = true;
            }
            finally
            {
                if (!isWhole)
                {
                    copy.Forget();
                }
            }
        });
        if (isWhole)
        {
            model.ChooseGame(copy);
        }
    }

    private ItemsControl Templates() => new()
    {
        Name = "Templates",
        ItemsPanel = new FuncTemplate<Panel?>(() => new StackPanel { Spacing = 2 }),
        ItemsSource = Core.Services.Template.All,
        ItemTemplate = new FuncDataTemplate<Template>((template, _) =>
        {
            if (template is null)
            {
                return null;
            }
            var picture = new Border
            {
                Width = 107,
                Height = 60,
                CornerRadius = new CornerRadius(6),
                ClipToBounds = true,
                FlowDirection = FlowDirection.LeftToRight,
                Child = new Image { Source = PreviewOf(template), Stretch = Stretch.UniformToFill },
            };
            DockPanel.SetDock(picture, Dock.Left);
            var tile = new Button
            {
                Classes = { "row" },
                Command = model.ChooseCommand,
                CommandParameter = template,
                Content = new DockPanel
                {
                    HorizontalSpacing = 14,
                    Children =
                    {
                        picture,
                        new StackPanel
                        {
                            Spacing = 3,
                            VerticalAlignment = VerticalAlignment.Center,
                            Children =
                            {
                                new TextBlock { Text = template.Name, FontWeight = FontWeight.SemiBold },
                                new TextBlock { Text = template.About, Classes = { "quiet" }, TextWrapping = TextWrapping.Wrap },
                            },
                        },
                    },
                },
            };
            AutomationProperties.SetName(tile, template.Name);
            AutomationProperties.SetHelpText(tile, template.About);
            return tile;
        }),
    };

    /// <summary>One project: a picture and its name to open it, and a menu for the rest.</summary>
    private sealed class ProjectRow : Panel
    {
        private readonly ProjectCard card;
        private readonly HomeViewModel home;
        private readonly IProjectPicker projects;
        private readonly Bitmap? cover;
        private readonly TextBox box = new() { MaxLength = 200, IsVisible = false };
        private readonly TextBlock title;

        public ProjectRow(ProjectCard card, HomeViewModel home, IProjectPicker projects, bool narrow)
        {
            (this.card, this.home, this.projects) = (card, home, projects);
            cover = Pictures.Load(card.Cover);
            title = new TextBlock { Text = card.Name, FontSize = 14, FontWeight = FontWeight.SemiBold, TextTrimming = TextTrimming.CharacterEllipsis };
            var picture = new Border
            {
                Width = narrow ? 96 : 128,
                Height = narrow ? 54 : 72,
                CornerRadius = new CornerRadius(7),
                ClipToBounds = true,
                // The picture is the same from whichever side somebody reads.
                FlowDirection = FlowDirection.LeftToRight,
                Child = cover is null
                    ? new TextBlock
                    {
                        Text = card.Name,
                        FontSize = 12,
                        FontWeight = FontWeight.SemiBold,
                        Margin = new Thickness(8),
                        MaxLines = 2,
                        TextWrapping = TextWrapping.Wrap,
                        TextTrimming = TextTrimming.CharacterEllipsis,
                        TextAlignment = TextAlignment.Center,
                        VerticalAlignment = VerticalAlignment.Center,
                    }
                    : new Image { Source = cover, Stretch = Stretch.UniformToFill },
            };
            picture.Bind(Border.BackgroundProperty, picture.GetResourceObservable(cover is null ? "Rowl.AccentSoft" : "Rowl.Canvas"));
            DockPanel.SetDock(picture, Dock.Left);
            var about = card.Entry.IsMod ? $"{Words.Get("Home.IsMod")}, {card.Entry.Folder}" : card.Entry.Folder;
            var who = new DockPanel
            {
                HorizontalSpacing = 14,
                Children =
                {
                    picture,
                    new StackPanel
                    {
                        Spacing = 3,
                        VerticalAlignment = VerticalAlignment.Center,
                        Children = { title, new TextBlock { Text = narrow ? card.Detail : about, Classes = { "quiet" }, TextTrimming = TextTrimming.CharacterEllipsis } },
                    },
                },
            };
            Control inside = who;
            if (narrow)
            {
                // The menu is to the right of it.
                who.Margin = new Thickness(0, 0, 40, 0);
            }
            else
            {
                var row = Row();
                row.Children.Add(who);
                foreach (var (text, at) in new[] { (card.IsThere ? card.Entry.Scenes.ToString(System.Globalization.CultureInfo.CurrentCulture) : "", 1), (card.When, 2) })
                {
                    var said = new TextBlock { Text = text, Classes = { "second" }, VerticalAlignment = VerticalAlignment.Center, TextTrimming = TextTrimming.CharacterEllipsis };
                    Grid.SetColumn(said, at);
                    row.Children.Add(said);
                }
                inside = row;
            }
            var open = new Button { Classes = { "row" }, Command = card.OpenCommand, IsEnabled = card.IsThere, Content = inside };
            AutomationProperties.SetName(open, Words.Get("Home.Open", card.Name));
            AutomationProperties.SetHelpText(open, card.Detail);
            var more = new Button
            {
                Classes = { "icon" },
                HorizontalAlignment = HorizontalAlignment.Right,
                VerticalAlignment = VerticalAlignment.Center,
                Margin = new Thickness(0, 0, 12, 0),
                Content = new Icon { Kind = "More" },
                Flyout = Menu(),
            };
            AutomationProperties.SetName(more, Words.Get("Home.More", card.Name));
            box.VerticalAlignment = VerticalAlignment.Center;
            box.Margin = new Thickness(narrow ? 114 : 148, 0, 60, 0);
            AutomationProperties.SetName(box, Words.Get("Home.Rename"));
            box.KeyDown += OnKey;
            box.LostFocus += (_, _) => Finish();
            Children.AddRange([open, more]);
            if (!narrow && card.IsThere)
            {
                var play = new Button
                {
                    Classes = { "onhover" },
                    Content = DeskView.Labelled("Play", Words.Get("Home.Play")),
                    HorizontalAlignment = HorizontalAlignment.Right,
                    VerticalAlignment = VerticalAlignment.Center,
                    Margin = new Thickness(0, 0, 56, 0),
                    Command = card.PlayCommand,
                };
                AutomationProperties.SetName(play, Words.Get("Home.PlayThis", card.Name));
                Children.Add(play);
            }
            Classes.Add("project");
            Children.Add(box);
        }

        protected override void OnDetachedFromVisualTree(VisualTreeAttachmentEventArgs e)
        {
            base.OnDetachedFromVisualTree(e);
            // The list is made anew each time, and with it the pictures.
            Dispatcher.UIThread.Post(() => cover?.Dispose(), DispatcherPriority.Background);
        }

        private MenuFlyout Menu()
        {
            var menu = new MenuFlyout { Placement = PlacementMode.BottomEdgeAlignedRight };
            void Add(string icon, string text, Action run)
            {
                var item = new MenuItem { Header = text, Icon = new Icon { Kind = icon } };
                item.Click += (_, _) => run();
                menu.Items.Add(item);
            }
            if (card.IsThere)
            {
                Add("Edit", Words.Get("Home.Rename"), Rename);
                if (projects.IsOpen)
                {
                    Add("Folder", Words.Get("Home.Show"), Show);
                }
                Add("Popout", Words.Get("Home.Give"), Give);
                if (card.CanBeModded)
                {
                    Add("Puzzle", Words.Get("Home.MakeMod"), card.MakeMod);
                }
            }
            Add("Trash", card.RemoveName, () => card.RemoveCommand.Execute(null));
            return menu;
        }

        private void Rename()
        {
            box.Text = card.Name;
            box.IsVisible = true;
            // The menu gives the keyboard back when it is gone.
            Dispatcher.UIThread.Post(() =>
            {
                box.Focus();
                box.SelectAll();
            }, DispatcherPriority.Background);
        }

        private void OnKey(object? sender, KeyEventArgs what)
        {
            if (what.Key is Key.Enter or Key.Escape)
            {
                what.Handled = true;
                box.Text = what.Key == Key.Escape ? "" : box.Text;
                Finish();
            }
        }

        private void Finish()
        {
            if (box.IsVisible)
            {
                box.IsVisible = false;
                card.NewName = box.Text;
                _ = card.FinishAsync();
            }
        }

        private async void Show()
        {
            try
            {
                if (TopLevel.GetTopLevel(this) is { } window)
                {
                    await window.Launcher.LaunchDirectoryInfoAsync(new DirectoryInfo(card.Entry.Folder));
                }
            }
            catch (Exception error) when (error is not OutOfMemoryException)
            {
                // Every system fails in its own way when it has no program for folders.
                home.Tell(error.Message);
            }
        }

        private void Give() => _ = home.WorkAsync(GiveAsync);

        private async Task GiveAsync()
        {
            if (TopLevel.GetTopLevel(this) is not { } window)
            {
                return;
            }
            try
            {
                using var folder = await FolderPicker.AskAsync(window, "Home.Give");
                if (folder is not null)
                {
                    await FolderCopy.GiveAsync(card.Entry.Folder, folder);
                    home.Tell(Words.Get("App.Given"));
                }
            }
            catch (Exception error) when (error is not OutOfMemoryException)
            {
                // On a phone the program that keeps the folder says no in its own way.
                home.Tell(Words.Get("App.CopyFailed", error.Message));
            }
        }
    }
}
