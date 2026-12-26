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
    private readonly StackPanel all = new() { Spacing = 14, MaxWidth = 992, Margin = new Thickness(24, 20, 24, 40) };
    private readonly Border maker = new() { Classes = { "panel" }, Padding = new Thickness(16) };
    private readonly TextBox name = new();
    private readonly TextBlock called = new() { Text = Words.Get("Home.Name"), Classes = { "second" } };
    private readonly StackPanel whose = new() { Spacing = 8 };
    private readonly Border joiner = new() { Name = "Joiner", Classes = { "panel" }, Padding = new Thickness(16) };
    private readonly ShareFields shared;
    private readonly ProgressBar coming = new() { Name = "JoinProgress", Minimum = 0, Maximum = 1, Height = 4, MinWidth = 0 };
    private readonly Button stop = new() { Name = "JoinStop", Content = Words.Get("Share.Stop") };
    private readonly Button cancel = new() { Name = "JoinCancel", Content = Words.Get("Home.Cancel") };
    private readonly WrapPanel notice = new() { Name = "HomeNotice", ItemSpacing = 12, LineSpacing = 6 };
    private readonly TextBlock failed = new() { Name = "JoinFailed", Classes = { "warning" }, TextWrapping = TextWrapping.Wrap };
    private readonly TextBlock fetching = new() { Name = "JoinStep", Classes = { "second" }, TextWrapping = TextWrapping.Wrap };

    public HomeView(HomeViewModel model, IProjectPicker projects, Action openFolder, LessonRoom lessons, Action showLessons)
    {
        (this.model, this.projects) = (model, projects);
        DataContext = model;
        var open = new Button { Name = "OpenFolder", Content = Words.Get("App.Open"), VerticalAlignment = VerticalAlignment.Top };
        open.Click += (_, _) => openFolder();
        var together = new Button { Name = "OpenShared", Content = Words.Get("Home.Shared"), Command = model.OpenSharedCommand };
        ToolTip.SetTip(together, Words.Get("Home.SharedHint"));
        AutomationProperties.SetHelpText(together, Words.Get("Home.SharedHint"));
        open.HorizontalAlignment = together.HorizontalAlignment = HorizontalAlignment.Stretch;
        var ways = new StackPanel { Spacing = 8, VerticalAlignment = VerticalAlignment.Top, Children = { open, together } };
        DockPanel.SetDock(ways, Dock.Right);
        shared = new(
            (nameof(model.ShareAddressText), nameof(model.ShareWho), nameof(model.ShareName), nameof(model.ShareSecret)),
            projects.IsOpen, "Share.JoinHint", () =>
            {
                if (model.JoinCommand.CanExecute(null))
                {
                    model.JoinCommand.Execute(null);
                }
            }, model.ForgetSecret);
        var head = new DockPanel
        {
            HorizontalSpacing = 12,
            Children =
            {
                ways,
                new StackPanel
                {
                    Spacing = 4,
                    Children =
                    {
                        Heading("Home.Title", "title"),
                        new TextBlock { Text = Words.Get("Home.About"), Classes = { "second" }, TextWrapping = TextWrapping.Wrap },
                    },
                },
            },
        };
        all.Children.AddRange([head, Notice(), new LessonOffer(lessons, showLessons), Maker(), Joiner(), Heading("Home.Recent", "heading"), Projects(), Heading("Home.Start", "heading"), Templates(), OtherGame()]);
        Content = new ScrollViewer { Content = all };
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
        all.Margin = e.NewSize.Width < 600 ? new Thickness(8, 8, 8, 32) : new Thickness(24, 20, 24, 40);
    }

    private void OnModel(object? sender, PropertyChangedEventArgs what)
    {
        switch (what.PropertyName)
        {
            case nameof(model.IsMaking):
                ShowMaker();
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
        (notice.IsVisible, failed.IsVisible) = (model.Notice is not null && !model.IsJoining, model.Notice is not null && model.IsJoining);
        failed.Text = model.Notice;
        if (failed.IsVisible)
        {
            Dispatcher.UIThread.Post(() => failed.BringIntoView());
        }
    }

    private void ShowJoiner()
    {
        joiner.IsVisible = model.IsJoining;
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
        joiner.Child = new StackPanel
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
        };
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
        maker.IsVisible = model.IsMaking;
        whose.IsVisible = model.ModOf is not null;
        called.Text = Words.Get(model.ModOf is null ? "Home.Name" : "Home.ModName");
        AutomationProperties.SetName(name, called.Text);
        if (maker.IsVisible)
        {
            Dispatcher.UIThread.Post(() =>
            {
                maker.BringIntoView();
                name.Focus();
                name.SelectAll();
            });
        }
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
        maker.Child = new StackPanel
        {
            Spacing = 8,
            Children =
            {
                new TextBlock { [!TextBlock.TextProperty] = new Binding(nameof(model.MakingWhat)), Classes = { "heading" }, TextWrapping = TextWrapping.Wrap },
                called,
                name,
                whose,
                Place(),
                new WrapPanel
                {
                    ItemSpacing = 8,
                    LineSpacing = 8,
                    Margin = new Thickness(0, 4, 0, 0),
                    Children =
                    {
                        new Button { Name = "Create", Content = Words.Get("Home.Create"), Classes = { "primary" }, Command = model.CreateCommand },
                        new Button { Content = Words.Get("Home.Cancel"), Command = model.CancelCommand },
                    },
                },
            },
        };
        return maker;
    }

    private static ItemsControl Wrapped(IDataTemplate template) => new()
    {
        ItemsPanel = new FuncTemplate<Panel?>(() => new Cards()),
        ItemTemplate = template,
    };

    private Panel Projects()
    {
        var cards = Wrapped(new FuncDataTemplate<ProjectCard>((card, _) => card is null ? null : new ProjectTile(card, model, projects)));
        cards.Name = "Projects";
        cards.Bind(ItemsControl.ItemsSourceProperty, new Binding(nameof(model.Projects)));
        var empty = new TextBlock { Text = Words.Get("Home.Empty"), Classes = { "second" }, TextWrapping = TextWrapping.Wrap };
        empty.Bind(IsVisibleProperty, new Binding(nameof(model.IsEmpty)));
        return new Panel { Children = { empty, cards } };
    }

    /// <summary>A mod of a game that somebody else made.</summary>
    private Button OtherGame()
    {
        var button = new Button { Name = "ModOfFile", Content = Words.Get("Home.ModOfFile"), Classes = { "tab" }, HorizontalAlignment = HorizontalAlignment.Left };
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

    private ItemsControl Templates()
    {
        var cards = Wrapped(new FuncDataTemplate<Template>((template, _) =>
        {
            if (template is null)
            {
                return null;
            }
            var tile = new Button
            {
                Classes = { "tile" },
                HorizontalAlignment = HorizontalAlignment.Stretch,
                VerticalAlignment = VerticalAlignment.Stretch,
                Command = model.ChooseCommand,
                CommandParameter = template,
                Content = new StackPanel
                {
                    Spacing = 6,
                    Margin = new Thickness(6),
                    Children =
                    {
                        new Icon { Kind = template.Icon, HorizontalAlignment = HorizontalAlignment.Left, Margin = new Thickness(0, 0, 0, 4) },
                        new TextBlock { Text = template.Name, FontWeight = FontWeight.SemiBold },
                        new TextBlock { Text = template.About, Classes = { "quiet" }, TextWrapping = TextWrapping.Wrap },
                    },
                },
            };
            AutomationProperties.SetName(tile, template.Name);
            AutomationProperties.SetHelpText(tile, template.About);
            return tile;
        }));
        cards.Name = "Templates";
        cards.ItemsSource = Core.Services.Template.All;
        return cards;
    }

    /// <summary>One project: a picture and its name to open it, and a menu for the rest.</summary>
    private sealed class ProjectTile : Panel
    {
        private readonly ProjectCard card;
        private readonly HomeViewModel home;
        private readonly IProjectPicker projects;
        private readonly Bitmap? cover;
        private readonly TextBox box = new() { MaxLength = 200, IsVisible = false };
        private readonly TextBlock title;

        public ProjectTile(ProjectCard card, HomeViewModel home, IProjectPicker projects)
        {
            (this.card, this.home, this.projects) = (card, home, projects);
            cover = Pictures.Load(card.Cover);
            title = new TextBlock { Text = card.Name, FontWeight = FontWeight.SemiBold, TextTrimming = TextTrimming.CharacterEllipsis };
            var picture = new Border
            {
                Height = 122,
                CornerRadius = new CornerRadius(7, 7, 0, 0),
                ClipToBounds = true,
                // The picture is the same from whichever side somebody reads.
                FlowDirection = FlowDirection.LeftToRight,
                Child = cover is null
                    ? new Icon { Kind = "Image", Width = 24, Height = 24, Opacity = 0.5, HorizontalAlignment = HorizontalAlignment.Center, VerticalAlignment = VerticalAlignment.Center }
                    : new Image { Source = cover, Stretch = Stretch.UniformToFill },
            };
            picture.Bind(Border.BackgroundProperty, picture.GetResourceObservable("Rowl.Canvas"));
            var open = new Button
            {
                Classes = { "tile" },
                Padding = new Thickness(0),
                HorizontalAlignment = HorizontalAlignment.Stretch,
                Command = card.OpenCommand,
                IsEnabled = card.IsThere,
                Content = new StackPanel
                {
                    Children =
                    {
                        picture,
                        new StackPanel
                        {
                            Spacing = 3,
                            // The menu is to the right of it.
                            Margin = new Thickness(12, 10, 44, 12),
                            Children = { title, new TextBlock { Text = card.Detail, Classes = { "quiet" }, TextTrimming = TextTrimming.CharacterEllipsis } },
                        },
                    },
                },
            };
            AutomationProperties.SetName(open, Words.Get("Home.Open", card.Name));
            AutomationProperties.SetHelpText(open, card.Detail);
            ToolTip.SetTip(open, card.Entry.Folder);
            var more = new Button
            {
                Classes = { "icon" },
                HorizontalAlignment = HorizontalAlignment.Right,
                VerticalAlignment = VerticalAlignment.Bottom,
                Margin = new Thickness(0, 0, 6, 10),
                Content = new Icon { Kind = "More" },
                Flyout = Menu(),
            };
            AutomationProperties.SetName(more, Words.Get("Home.More", card.Name));
            box.VerticalAlignment = VerticalAlignment.Bottom;
            box.Margin = new Thickness(6, 0, 6, 10);
            AutomationProperties.SetName(box, Words.Get("Home.Rename"));
            box.KeyDown += OnKey;
            box.LostFocus += (_, _) => Finish();
            Children.AddRange([open, more, box]);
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

/// <summary>Cards in columns that share the width; those beside each other are equally high.</summary>
internal sealed class Cards : Panel
{
    private const double Gap = 12;
    private const double Wide = 232;

    /// <summary>On a phone there are still two of them side by side.</summary>
    private const double Slim = 150;

    private static (int Count, double Width) Columns(double room)
    {
        var least = room < (2 * Wide) + Gap ? Slim : Wide;
        var count = Math.Max((int)((room + Gap) / (least + Gap)), 1);
        return (count, Math.Max((room - ((count - 1) * Gap)) / count, 0));
    }

    protected override Size MeasureOverride(Size availableSize)
    {
        var room = double.IsFinite(availableSize.Width) ? availableSize.Width : Wide;
        var (count, width) = Columns(room);
        foreach (var child in Children)
        {
            child.Measure(new Size(width, double.PositiveInfinity));
        }
        var rows = Children.Chunk(count).Select(row => row.Max(child => child.DesiredSize.Height)).ToList();
        return new Size(room, rows.Sum() + (Math.Max(rows.Count - 1, 0) * Gap));
    }

    protected override Size ArrangeOverride(Size finalSize)
    {
        var (count, width) = Columns(finalSize.Width);
        var y = 0.0;
        foreach (var row in Children.Chunk(count))
        {
            var height = row.Max(child => child.DesiredSize.Height);
            for (var at = 0; at < row.Length; at++)
            {
                row[at].Arrange(new Rect(at * (width + Gap), y, width, height));
            }
            y += height + Gap;
        }
        return finalSize;
    }
}
