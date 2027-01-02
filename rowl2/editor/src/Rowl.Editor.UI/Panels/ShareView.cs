// SPDX-License-Identifier: FSL-1.1-MIT
using System.ComponentModel;
using System.Globalization;
using Avalonia;
using Avalonia.Automation;
using Avalonia.Controls;
using Avalonia.Controls.Primitives;
using Avalonia.Data;
using Avalonia.Layout;
using Avalonia.Markup.Xaml.MarkupExtensions;
using Avalonia.Media;
using Avalonia.Media.Imaging;
using Avalonia.Threading;
using Rowl.Editor.Core;
using Rowl.Editor.Core.Sharing;
using Rowl.Editor.Core.ViewModels;
using Rowl.Editor.UI.Theme;

namespace Rowl.Editor.UI.Panels;

/// <summary>Works on the project with others: where the common place is, taking, sending, and deciding.</summary>
public sealed class ShareView : UserControl
{
    private readonly ShareViewModel model;
    private readonly ShareFields fields;
    private readonly StackPanel form = new() { Spacing = 12 };
    private readonly StackPanel join = new() { Name = "ShareJoin", Spacing = 14 };
    private readonly Button connect = new() { Name = "ShareConnect", Classes = { "primary" }, HorizontalAlignment = HorizontalAlignment.Left };
    private readonly StackPanel common = new() { Name = "ShareCommon", Spacing = 12 };
    private readonly StackPanel whoAsked;
    private readonly Button take = Big("ShareTake", "Share.Take", "Share.TakeHint", "Down");
    private readonly Button send = Big("ShareSend", "Share.Send", "Share.SendHint", "Up");
    private readonly TextBox note = new() { Name = "ShareNote", PlaceholderText = Words.Get("Share.NoteHint"), MaxLength = 200 };
    private readonly TextBlock waiting = new() { Name = "ShareWaiting", Classes = { "second" }, TextWrapping = TextWrapping.Wrap };
    private readonly StackPanel clash = new() { Name = "ShareConflicts", Spacing = 12 };
    private readonly TextBlock left = new() { Name = "ShareLeft", Classes = { "second" }, VerticalAlignment = VerticalAlignment.Center };
    private readonly StackPanel cards = new() { Spacing = 10 };
    private readonly Button carryOn = new() { Name = "ShareContinue", Content = Words.Get("Share.Continue"), Classes = { "primary" } };
    private readonly Button giveUp = new() { Name = "ShareGiveUp", Content = Words.Get("Share.GiveUp") };
    private readonly Button allMine = new() { Name = "ShareAllMine", Content = Words.Get("Share.AllMine") };
    private readonly Button allTheirs = new() { Name = "ShareAllTheirs", Content = Words.Get("Share.AllTheirs") };
    private readonly List<Action> answered = [];
    private readonly Button stop = new() { Name = "ShareStop", Content = Words.Get("Share.Stop") };
    private readonly DockPanel running;
    private readonly TextBlock step = new() { Name = "ShareStep", Classes = { "second" }, VerticalAlignment = VerticalAlignment.Center };
    private readonly ProgressBar progress = new() { Name = "ShareProgress", Minimum = 0, Maximum = 1, Height = 4, MinWidth = 0 };
    private readonly StackPanel state = new() { Spacing = 8 };
    private readonly DockPanel done;
    private readonly TextBlock came = new() { Name = "ShareDone", TextWrapping = TextWrapping.Wrap };
    private readonly TextBlock quiet = new() { Name = "ShareQuiet", Classes = { "quiet" }, TextWrapping = TextWrapping.Wrap };
    private readonly TextBlock notice = new() { Name = "ShareNotice", Classes = { "warning" }, TextWrapping = TextWrapping.Wrap };
    private readonly StackPanel below = new() { Spacing = 16 };
    private readonly StackPanel coming = new() { Name = "ShareComing", Spacing = 6 };
    private readonly TextBlock found = new() { Name = "ShareFound", TextWrapping = TextWrapping.Wrap, VerticalAlignment = VerticalAlignment.Center };
    private readonly Button look = new() { Name = "ShareLook", Content = Words.Get("Share.Look") };
    private readonly StackPanel arriving = new() { Spacing = 6 };
    private readonly StackPanel last = new() { Name = "ShareLast", Spacing = 6 };
    private readonly ToggleButton settings = new() { Name = "ShareSettings", Classes = { "tab" }, Content = Words.Get("Share.Settings"), HorizontalAlignment = HorizontalAlignment.Left };
    private readonly StackPanel options = new() { Spacing = 14 };
    private readonly Button leave = new() { Name = "ShareLeave", Content = Words.Get("Share.Leave"), Classes = { "danger" } };
    private object? shownRows;

    public ShareView(ShareViewModel model)
    {
        (DataContext, this.model) = (model, model);
        fields = new(
            (nameof(model.Address), nameof(model.Who), nameof(model.Name), nameof(model.Secret)),
            model.IsOpen, "Share.AddressHint", () => _ = model.ConnectAsync(), model.ForgetSecret);
        connect.Click += (_, _) => _ = model.ConnectAsync();
        form.Children.AddRange([fields, new WrapPanel { ItemSpacing = 8, LineSpacing = 8, Children = { connect, leave } }]);
        join.Children.Add(new TextBlock { Text = Words.Get("Share.About"), TextWrapping = TextWrapping.Wrap });

        var who = new TextBox { Name = "ShareOwnName", MaxLength = 200 };
        who.Bind(TextBox.TextProperty, new Binding(nameof(model.Who)) { Mode = BindingMode.TwoWay });
        AutomationProperties.SetName(who, Words.Get("Share.Who"));
        whoAsked = ShareFields.Field("Share.Who", who, ShareFields.Hint("Share.WhoHint"));
        take.Click += (_, _) => _ = model.TakeAsync();
        send.Click += (_, _) => _ = model.SendAsync();
        var both = new Grid { ColumnDefinitions = new ColumnDefinitions("*,*"), ColumnSpacing = 8, Children = { take, send } };
        Grid.SetColumn(send, 1);
        note.Bind(TextBox.TextProperty, new Binding($"{nameof(model.Room)}.{nameof(ShareRoom.Note)}") { Mode = BindingMode.TwoWay });
        AutomationProperties.SetName(note, Words.Get("Share.Note"));
        common.Children.AddRange([whoAsked, both, note, waiting]);

        allMine.Click += (_, _) => model.ChooseAll(mine: true);
        allTheirs.Click += (_, _) => model.ChooseAll(mine: false);
        carryOn.Click += (_, _) => _ = model.Room.ContinueAsync();
        giveUp.Click += (_, _) => model.Room.GiveUp();
        var title = new TextBlock { Text = Words.Get("Share.Both"), Classes = { "title" }, TextWrapping = TextWrapping.Wrap };
        AutomationProperties.SetHeadingLevel(title, 2);
        clash.Children.AddRange([
            new StackPanel { Spacing = 4, Children = { title, ShareFields.Hint("Share.BothHint") } },
            new WrapPanel { ItemSpacing = 4, LineSpacing = 4, Children = { left, allMine, allTheirs } },
            cards,
            new WrapPanel { ItemSpacing = 8, LineSpacing = 8, Children = { carryOn, giveUp } },
        ]);
        left.Margin = new Thickness(0, 0, 8, 0);

        stop.Click += (_, _) => model.Room.Stop();
        DockPanel.SetDock(stop, Dock.Right);
        DockPanel.SetDock(progress, Dock.Bottom);
        running = new DockPanel { VerticalSpacing = 6, HorizontalSpacing = 8, Children = { progress, stop, step } };
        AutomationProperties.SetName(progress, Words.Get("Panel.Share"));
        var check = new Icon { Kind = "Check", Size = 14, VerticalAlignment = VerticalAlignment.Top, Margin = new Thickness(0, 2, 0, 0) };
        check[!TextBlock.ForegroundProperty] = new DynamicResourceExtension("Rowl.Success");
        DockPanel.SetDock(check, Dock.Left);
        done = new DockPanel { HorizontalSpacing = 8, Children = { check, came } };
        foreach (var said in new[] { came, quiet, notice, step })
        {
            AutomationProperties.SetLiveSetting(said, AutomationLiveSetting.Polite);
        }
        state.Children.AddRange([running, done, quiet, notice]);

        look.Click += (_, _) => _ = model.LookAsync();
        ToolTip.SetTip(look, Words.Get("Share.LookHint"));
        AutomationProperties.SetHelpText(look, Words.Get("Share.LookHint"));
        DockPanel.SetDock(look, Dock.Right);
        coming.Children.AddRange([new DockPanel { HorizontalSpacing = 8, Children = { look, found } }, arriving]);
        settings.Click += (_, _) => model.IsSettingsOpen = settings.IsChecked == true;
        leave.Click += (_, _) => _ = model.LeaveAsync();
        ToolTip.SetTip(leave, Words.Get("Share.LeaveHint"));
        AutomationProperties.SetHelpText(leave, Words.Get("Share.LeaveHint"));
        below.Children.AddRange([coming, last, new StackPanel { Spacing = 10, Children = { settings, options } }]);

        Content = new ScrollViewer
        {
            HorizontalScrollBarVisibility = ScrollBarVisibility.Disabled,
            Content = new StackPanel
            {
                Spacing = 14,
                Margin = new Thickness(16, 14),
                MaxWidth = 640,
                Children = { join, common, clash, state, below },
            },
        };
    }

    protected override void OnAttachedToVisualTree(VisualTreeAttachmentEventArgs e)
    {
        base.OnAttachedToVisualTree(e);
        model.PropertyChanged += OnChanged;
        Show();
        _ = model.OpenedAsync();
    }

    protected override void OnDetachedFromVisualTree(VisualTreeAttachmentEventArgs e)
    {
        base.OnDetachedFromVisualTree(e);
        model.PropertyChanged -= OnChanged;
        // The pictures are gone, too.
        shownRows = null;
    }

    /// <summary>One of the two things that are done all the time.</summary>
    private static Button Big(string name, string text, string hint, string icon)
    {
        var button = new Button
        {
            Name = name,
            MinHeight = 40,
            HorizontalAlignment = HorizontalAlignment.Stretch,
            Content = new StackPanel
            {
                Orientation = Orientation.Horizontal,
                Spacing = 8,
                Children = { new Icon { Kind = icon, Size = 16, VerticalAlignment = VerticalAlignment.Center }, new TextBlock { Text = Words.Get(text), VerticalAlignment = VerticalAlignment.Center } },
            },
        };
        if (name == "ShareSend")
        {
            button.Classes.Add("primary");
        }
        ToolTip.SetTip(button, Words.Get(hint));
        AutomationProperties.SetName(button, Words.Get(text));
        AutomationProperties.SetHelpText(button, Words.Get(hint));
        return button;
    }

    private void OnChanged(object? sender, PropertyChangedEventArgs what)
    {
        switch (what.PropertyName)
        {
            case nameof(ShareRoom.Step) or nameof(ShareRoom.Progress):
                ShowProgress();
                break;
            case nameof(ShareRoom.Answers):
                ShowAnswers();
                break;
            case nameof(ShareRoom.Note):
                break;
            default:
                Show();
                break;
        }
    }

    private void ShowProgress()
    {
        step.Text = model.Room.Step;
        (progress.IsIndeterminate, progress.Value) = (model.Room.IsBusy && model.Room.Progress is null, model.Room.Progress ?? 0);
    }

    private void Show()
    {
        var room = model.Room;
        var (busy, connected, deciding) = (room.IsBusy, model.IsConnected, room.Conflicts is not null);
        join.IsVisible = room.IsKnown && !connected;
        common.IsVisible = connected && !deciding;
        clash.IsVisible = connected && deciding;
        below.IsVisible = connected && !deciding;
        // The form is in one place at a time.
        var home = connected ? options : join;
        if (form.Parent != home)
        {
            (form.Parent as Panel)?.Children.Remove(form);
            home.Children.Add(form);
        }
        leave.IsVisible = connected;
        connect.Content = Words.Get(connected ? "Share.Save" : "Share.Connect");
        fields.Show(model.NeedsSecret, model.NeedsName, model.HasSecret, model.TokenPage);
        (settings.IsChecked, options.IsVisible) = (model.IsSettingsOpen, model.IsSettingsOpen);
        whoAsked.IsVisible = model.AsksWho;
        leave.IsEnabled = !busy;
        connect.IsEnabled = !busy && !string.IsNullOrWhiteSpace(model.Who);
        take.IsEnabled = send.IsEnabled = look.IsEnabled = !busy && model.HasWho;
        giveUp.IsEnabled = allMine.IsEnabled = allTheirs.IsEnabled = cards.IsEnabled = !busy;
        stop.IsEnabled = !room.IsStopping;
        waiting.Text = model.Waiting;
        ShowProgress();
        running.IsVisible = busy;
        (came.Text, done.IsVisible) = (room.Done, room.Done is not null);
        (quiet.Text, quiet.IsVisible) = (room.Quiet, room.Quiet is not null);
        (notice.Text, notice.IsVisible) = (room.Notice, room.Notice is not null);
        state.IsVisible = busy || room.Done is not null || room.Quiet is not null || room.Notice is not null;
        (found.Text, found.IsVisible) = (model.Coming, model.Coming is not null);
        Fill(arriving, room.Coming ?? [], null);
        Fill(last, room.Last, "Share.Last");
        ShowCards();
        ShowAnswers();
    }

    private static void Fill(StackPanel list, IReadOnlyList<ShareExchange> all, string? heading)
    {
        list.IsVisible = all.Count > 0;
        if (ReferenceEquals(list.Tag, all))
        {
            return;
        }
        list.Tag = all;
        list.Children.Clear();
        if (heading is not null)
        {
            var title = new TextBlock { Text = Words.Get(heading), Classes = { "heading" } };
            AutomationProperties.SetHeadingLevel(title, 2);
            list.Children.Add(title);
        }
        foreach (var one in all)
        {
            var when = new TextBlock { Text = one.When.LocalDateTime.ToString("g", CultureInfo.CurrentCulture), Classes = { "quiet" }, VerticalAlignment = VerticalAlignment.Center };
            DockPanel.SetDock(when, Dock.Right);
            var files = Words.Get("Share.Files", one.Files);
            var about = one.IsSent ? files : $"{files} · {Words.Get("Share.NotSent")}";
            var sent = new TextBlock { Text = about, Classes = { "quiet" }, TextWrapping = TextWrapping.Wrap };
            if (!one.IsSent)
            {
                sent.Classes.Add("warning");
            }
            var row = new Border
            {
                Padding = new Thickness(10, 8),
                CornerRadius = new CornerRadius(8),
                BorderThickness = new Thickness(1),
                Child = new StackPanel
                {
                    Spacing = 2,
                    Children =
                    {
                        new DockPanel { HorizontalSpacing = 8, Children = { when, new TextBlock { Text = one.Who, FontWeight = FontWeight.SemiBold, TextTrimming = TextTrimming.CharacterEllipsis } } },
                        new TextBlock { Text = one.Note, TextWrapping = TextWrapping.Wrap, IsVisible = one.Note.Length > 0 },
                        sent,
                    },
                },
            };
            row[!Border.BorderBrushProperty] = new DynamicResourceExtension("Rowl.LineThin");
            list.Children.Add(row);
        }
    }

    private void ShowCards()
    {
        if (ReferenceEquals(shownRows, model.Rows))
        {
            return;
        }
        shownRows = model.Rows;
        cards.Children.Clear();
        answered.Clear();
        foreach (var row in model.Rows)
        {
            cards.Children.Add(CardOf(row));
        }
    }

    private void ShowAnswers()
    {
        answered.ForEach(one => one());
        var count = model.Left;
        left.Text = count == 0 ? Words.Get("Share.AllDecided") : Words.Get("Share.Left", count);
        carryOn.IsEnabled = count == 0 && model.Rows.Count > 0 && !model.Room.IsBusy;
    }

    private Border CardOf(ConflictRow row)
    {
        var mine = Choice("ShareMine", row, Words.Get("Share.Mine"), row.Mine);
        mine.Click += (_, _) => model.Choose(row.Key, mine: true);
        var theirs = Choice("ShareTheirs", row, model.Theirs, row.Theirs);
        theirs.Click += (_, _) => model.Choose(row.Key, mine: false);
        var before = new Border
        {
            Padding = new Thickness(12, 8),
            CornerRadius = new CornerRadius(6),
            Child = SideOf(Words.Get("Share.Before"), row.Before),
        };
        before[!Border.BackgroundProperty] = new DynamicResourceExtension("Rowl.LineThin");
        var where = new TextBlock { Text = row.Where, FontWeight = FontWeight.SemiBold, TextWrapping = TextWrapping.Wrap };
        var all = new StackPanel { Spacing = 8, Children = { where, new Sides { Children = { before, mine, theirs } } } };
        var written = new TextBox { Name = "ShareWritten", AcceptsReturn = true, TextWrapping = TextWrapping.Wrap, MaxHeight = 160, IsVisible = false };
        AutomationProperties.SetName(written, $"{Words.Get("Share.OwnText")}: {row.Where}");
        var own = new ToggleButton { Name = "ShareOwn", Classes = { "tab" }, Content = Words.Get("Share.Own"), HorizontalAlignment = HorizontalAlignment.Left, IsVisible = row.Written is not null };
        own.Click += (_, _) =>
        {
            model.Write(row.Key, written.Text ?? "");
            // Whoever wants to write writes at once.
            Dispatcher.UIThread.Post(() =>
            {
                written.Focus();
                written.SelectAll();
            });
        };
        written.Text = model.WrittenFor(row.Key) ?? row.Written;
        written.TextChanged += (_, _) =>
        {
            if (model.ChoiceOf(row.Key) == "value" && written.Text != model.WrittenFor(row.Key))
            {
                model.Write(row.Key, written.Text ?? "");
            }
        };
        all.Children.AddRange([own, written]);
        answered.Add(() =>
        {
            var choice = model.ChoiceOf(row.Key);
            (mine.IsChecked, theirs.IsChecked, own.IsChecked, written.IsVisible) = (choice == "mine", choice == "theirs", choice == "value", choice == "value");
        });
        return new Border { Classes = { "panel" }, Padding = new Thickness(12), Child = all };
    }

    private static ToggleButton Choice(string name, ConflictRow row, string caption, ShareSide side)
    {
        var button = new ToggleButton { Name = name, Classes = { "option", "side" }, Content = SideOf(caption, side) };
        AutomationProperties.SetName(button, $"{caption}: {side.Text}, {row.Where}");
        return button;
    }

    private static StackPanel SideOf(string caption, ShareSide side)
    {
        var all = new StackPanel { Spacing = 4, Children = { new TextBlock { Text = caption, Classes = { "quiet" }, FontWeight = FontWeight.SemiBold, TextWrapping = TextWrapping.Wrap } } };
        var text = new TextBlock { Text = side.Text, TextWrapping = TextWrapping.Wrap };
        if (side.IsMissing)
        {
            text.Classes.Add("quiet");
        }
        if (side.Picture is { } file && Pictures.Load(file) is { } picture)
        {
            all.Children.Add(Thumbnail(picture));
            text.Classes.Add("quiet");
            all.Children.Add(text);
        }
        else if (side.Color is { } code && Color.TryParse(code.Length == 9 ? $"#{code[7..]}{code[1..7]}" : code, out var color))
        {
            var swatch = new Border { Width = 14, Height = 14, CornerRadius = new CornerRadius(4), BorderThickness = new Thickness(1), Background = new SolidColorBrush(color) };
            swatch[!Border.BorderBrushProperty] = new DynamicResourceExtension("Rowl.LineStrong");
            all.Children.Add(new StackPanel { Orientation = Orientation.Horizontal, Spacing = 6, Children = { swatch, text } });
        }
        else
        {
            all.Children.Add(new ScrollViewer { MaxHeight = 120, HorizontalScrollBarVisibility = ScrollBarVisibility.Disabled, Content = text });
        }
        return all;
    }

    private static Image Thumbnail(Bitmap picture)
    {
        var image = new Image { Source = picture, MaxHeight = 96, Stretch = Stretch.Uniform, HorizontalAlignment = HorizontalAlignment.Left };
        image.DetachedFromVisualTree += (_, _) => Avalonia.Threading.Dispatcher.UIThread.Post(
            () =>
            {
                // Another layout only takes it for a moment.
                if (TopLevel.GetTopLevel(image) is null)
                {
                    image.Source = null;
                    picture.Dispose();
                }
            },
            Avalonia.Threading.DispatcherPriority.Background);
        return image;
    }

    /// <summary>Beside each other where there is room, else one below the other.</summary>
    private sealed class Sides : Panel
    {
        private const double Wide = 420;
        private const double Gap = 8;

        protected override Size MeasureOverride(Size availableSize)
        {
            var beside = availableSize.Width >= Wide;
            var width = beside ? (availableSize.Width - ((Children.Count - 1) * Gap)) / Children.Count : availableSize.Width;
            foreach (var child in Children)
            {
                child.Measure(new Size(width, double.PositiveInfinity));
            }
            return new Size(
                double.IsFinite(availableSize.Width) ? availableSize.Width : Wide,
                beside ? Children.Max(child => child.DesiredSize.Height) : Children.Sum(child => child.DesiredSize.Height) + ((Children.Count - 1) * Gap));
        }

        protected override Size ArrangeOverride(Size finalSize)
        {
            var beside = finalSize.Width >= Wide;
            var width = beside ? (finalSize.Width - ((Children.Count - 1) * Gap)) / Children.Count : finalSize.Width;
            var at = 0.0;
            foreach (var child in Children)
            {
                child.Arrange(beside ? new Rect(at, 0, width, finalSize.Height) : new Rect(0, at, width, child.DesiredSize.Height));
                at += (beside ? width : child.DesiredSize.Height) + Gap;
            }
            return finalSize;
        }
    }
}
