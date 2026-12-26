// SPDX-License-Identifier: FSL-1.1-MIT
using System.ComponentModel;
using Avalonia;
using Avalonia.Automation;
using Avalonia.Controls;
using Avalonia.Controls.Documents;
using Avalonia.Controls.Primitives;
using Avalonia.Input;
using Avalonia.Layout;
using Avalonia.Markup.Xaml.MarkupExtensions;
using Avalonia.Media;
using Avalonia.Threading;
using Rowl.Editor.Core;
using Rowl.Editor.Core.Guides;
using Rowl.Editor.Core.ViewModels;
using Rowl.Editor.UI.Lessons;
using Rowl.Editor.UI.Theme;

namespace Rowl.Editor.UI.Panels;

/// <summary>The guide: its contents beside the page, or in its place where there is no room for both.</summary>
public sealed class GuideView : UserControl
{
    private const double Wide = 640;
    private const double ContentsWidth = 200;

    /// <summary>Below this a table with more than two columns has only a few letters in each line.</summary>
    private const double Slim = 480;
    private const double MostText = 760;

    private readonly GuideViewModel model;
    private readonly TextBox search = new() { Name = "GuideSearch", PlaceholderText = Words.Get("Guide.Search") };
    private readonly Button back;
    private readonly ToggleButton contents;
    private readonly StackPanel names = new() { Margin = new Thickness(8, 4, 8, 16) };
    private readonly ScrollViewer list;
    private readonly StackPanel page = new() { Spacing = 10, MaxWidth = MostText, Margin = new Thickness(20, 8, 20, 32) };
    private readonly ScrollViewer paper;
    private readonly Grid both = new() { ColumnDefinitions = new ColumnDefinitions("Auto,*") };
    private readonly Dictionary<int, Control> headings = [];
    private readonly Dictionary<string, Button> entries = [];
    private GuidePage? shown;
    private bool isWide;
    private bool isSlim;

    public GuideView(GuideViewModel model)
    {
        (DataContext, this.model) = (model, model);
        AutomationProperties.SetName(search, Words.Get("Guide.Search"));
        search.TextChanged += (_, _) => model.Query = search.Text ?? "";
        search.KeyDown += (_, key) =>
        {
            if (key is { Key: Key.Enter } && model.Found is [var first, ..])
            {
                key.Handled = true;
                model.Go(first.Page, first.At);
            }
            else if (key is { Key: Key.Escape } && model.Query.Length > 0)
            {
                key.Handled = true;
                search.Text = "";
            }
        };
        back = Rows.Small("Back", Words.Get("Guide.Back"), () => model.BackCommand.Execute(null));
        back.Name = "GuideBack";
        contents = new ToggleButton { Name = "GuideContents", Classes = { "tab" }, Content = Words.Get("Guide.Contents"), VerticalAlignment = VerticalAlignment.Center };
        contents.Click += (_, _) => Arrange();
        DockPanel.SetDock(back, Dock.Left);
        DockPanel.SetDock(contents, Dock.Left);
        var head = new DockPanel { HorizontalSpacing = 6, Margin = new Thickness(8, 6), Children = { back, contents, search } };
        DockPanel.SetDock(head, Dock.Top);
        foreach (var group in model.Pages.GroupBy(one => one.Group))
        {
            var heading = new TextBlock { Text = Words.Get($"Guide.Group.{group.Key}"), Classes = { "quiet" }, Margin = new Thickness(8, 12, 8, 4) };
            AutomationProperties.SetHeadingLevel(heading, 2);
            names.Children.Add(heading);
            foreach (var one in group)
            {
                var id = one.Id;
                var entry = new Button
                {
                    Classes = { "row" },
                    Content = new TextBlock { Text = one.Title, TextWrapping = TextWrapping.Wrap },
                    HorizontalAlignment = HorizontalAlignment.Stretch,
                    HorizontalContentAlignment = HorizontalAlignment.Left,
                    Padding = new Thickness(8, 5),
                };
                AutomationProperties.SetName(entry, one.Title);
                entry.Click += (_, _) => Go(id);
                entries[id] = entry;
                names.Children.Add(entry);
            }
        }
        list = new ScrollViewer { Content = names, HorizontalScrollBarVisibility = ScrollBarVisibility.Disabled };
        paper = new ScrollViewer { Name = "GuidePage", Content = page, HorizontalScrollBarVisibility = ScrollBarVisibility.Disabled, Focusable = true };
        Grid.SetColumn(paper, 1);
        both.Children.AddRange([list, paper]);
        Content = new DockPanel { Children = { head, both } };
        SizeChanged += (_, _) =>
        {
            if (Bounds.Width >= Wide != isWide)
            {
                isWide = Bounds.Width >= Wide;
                Arrange();
            }
            var room = isWide ? Bounds.Width - ContentsWidth : Bounds.Width;
            if (room < Slim != isSlim)
            {
                isSlim = room < Slim;
                shown = null;
                Show();
            }
        };
        // Somebody may have chosen other keys in the meantime.
        PointerEntered += (_, _) => model.Refresh();
        Arrange();
        Show();
    }

    /// <summary>Where somebody begins who came with the keys.</summary>
    internal Control First => search;

    protected override void OnAttachedToVisualTree(VisualTreeAttachmentEventArgs e)
    {
        base.OnAttachedToVisualTree(e);
        model.PropertyChanged += OnModel;
        model.Refresh();
        search.Text = model.Query;
        Show();
    }

    protected override void OnDetachedFromVisualTree(VisualTreeAttachmentEventArgs e)
    {
        model.PropertyChanged -= OnModel;
        base.OnDetachedFromVisualTree(e);
    }

    private void OnModel(object? sender, PropertyChangedEventArgs what)
    {
        switch (what.PropertyName)
        {
            case nameof(GuideViewModel.Page):
                contents.IsChecked = false;
                Arrange();
                Show();
                ToHeading();
                break;
            case nameof(GuideViewModel.Query) when model.Query.Length == 0 && search.Text is { Length: > 0 }:
                search.Text = "";
                break;
            case nameof(GuideViewModel.Found):
                Show();
                if (model.Found is null)
                {
                    ToHeading();
                }
                break;
        }
    }

    private void Go(string id)
    {
        contents.IsChecked = false;
        model.Go(id);
        Arrange();
    }

    /// <summary>Where both do not fit, the contents are there only as long as somebody looks for something in them.</summary>
    private void Arrange()
    {
        var asks = contents.IsChecked == true;
        contents.IsVisible = !isWide;
        (list.IsVisible, paper.IsVisible) = (isWide || asks, isWide || !asks);
        list.Width = isWide ? ContentsWidth : double.NaN;
        both.ColumnDefinitions = new ColumnDefinitions(isWide || !asks ? "Auto,*" : "*,0");
    }

    private void Show()
    {
        back.IsEnabled = model.BackCommand.CanExecute(null);
        if (model.Found is { } found)
        {
            shown = null;
            headings.Clear();
            contents.IsChecked = false;
            Arrange();
            page.Children.Clear();
            var count = new TextBlock { Classes = { "quiet" }, TextWrapping = TextWrapping.Wrap, Text = found.Count == 0 ? Words.Get("Guide.Nothing", model.Query.Trim()) : Words.Get("Guide.Found", found.Count) };
            AutomationProperties.SetLiveSetting(count, AutomationLiveSetting.Polite);
            AutomationProperties.SetName(paper, count.Text);
            page.Children.Add(count);
            page.Children.AddRange(found.Select(RowOf));
            paper.Offset = default;
            return;
        }
        if (shown == model.Page)
        {
            return;
        }
        shown = model.Page;
        AutomationProperties.SetName(paper, shown.Title);
        foreach (var (id, entry) in entries)
        {
            entry.Classes.Set("front", id == shown.Id);
            AutomationProperties.SetItemStatus(entry, id == shown.Id ? Words.Get("Guide.Open") : "");
        }
        headings.Clear();
        page.Children.Clear();
        var title = new TextBlock { Text = shown.Title, Classes = { "title" }, FontSize = 22, TextWrapping = TextWrapping.Wrap, Margin = new Thickness(0, 4, 0, 2) };
        AutomationProperties.SetHeadingLevel(title, 1);
        page.Children.Add(title);
        for (var at = 0; at < shown.Blocks.Count; at++)
        {
            var made = Made(shown.Blocks[at]);
            if (shown.Blocks[at].Kind is GuideBlockKind.Heading or GuideBlockKind.Smaller)
            {
                headings[at] = made;
            }
            page.Children.Add(made);
        }
        if (model.Next is { } next)
        {
            var on = new Button { Name = "GuideNext", Content = Words.Get("Guide.Next", next.Title), Margin = new Thickness(0, 16, 0, 0) };
            on.Click += (_, _) => model.Go(next.Id);
            page.Children.Add(on);
        }
        paper.Offset = default;
    }

    private void ToHeading()
    {
        if (!headings.TryGetValue(model.At, out var heading))
        {
            return;
        }
        // It has a place only after the page was laid out.
        Dispatcher.UIThread.Post(() =>
        {
            if (heading.TranslatePoint(default, page) is { } place)
            {
                paper.Offset = new Vector(0, place.Y);
            }
        }, DispatcherPriority.Background);
    }

    private Button RowOf(GuideFound one)
    {
        var where = one.At < 0 ? one.Page.Title : $"{one.Page.Title} › {one.Heading}";
        var row = new Button
        {
            Classes = { "tile" },
            Padding = new Thickness(12, 8),
            HorizontalAlignment = HorizontalAlignment.Stretch,
            HorizontalContentAlignment = HorizontalAlignment.Stretch,
            Content = new StackPanel
            {
                Spacing = 2,
                Children =
                {
                    new TextBlock { Text = where, FontWeight = FontWeight.Medium, TextWrapping = TextWrapping.Wrap },
                    new TextBlock { Text = one.Text.Split('\n')[0], Classes = { "quiet" }, TextWrapping = TextWrapping.Wrap, MaxLines = 2, TextTrimming = TextTrimming.CharacterEllipsis },
                },
            },
        };
        AutomationProperties.SetName(row, where);
        row.Click += (_, _) => model.Go(one.Page, one.At);
        return row;
    }

    private Control Made(GuideBlock block)
    {
        switch (block.Kind)
        {
            case GuideBlockKind.Heading or GuideBlockKind.Smaller:
                var isLarge = block.Kind == GuideBlockKind.Heading;
                var heading = new TextBlock { Text = block.Said, Classes = { "heading" }, TextWrapping = TextWrapping.Wrap, Margin = new Thickness(0, isLarge ? 14 : 6, 0, 0) };
                heading.FontSize = isLarge ? 17 : 14;
                AutomationProperties.SetHeadingLevel(heading, isLarge ? 2 : 3);
                return heading;
            case GuideBlockKind.Item:
                return Marked("•", block);
            case GuideBlockKind.Step:
                return Marked($"{block.Number}.", block);
            case GuideBlockKind.Note:
                var note = new Border { BorderThickness = new Thickness(3, 0, 0, 0), Padding = new Thickness(12, 4), Child = Text(block.Pieces) };
                note[!Border.BorderBrushProperty] = new DynamicResourceExtension("Rowl.Accent");
                return note;
            case GuideBlockKind.Code:
                return Code(block.Said);
            case GuideBlockKind.Table:
                return isSlim && block.Rows![0].Count > 2 ? Cards(block.Rows) : Table(block.Rows!);
            default:
                return Text(block.Pieces);
        }
    }

    private DockPanel Marked(string mark, GuideBlock block)
    {
        var sign = new TextBlock { Text = mark, Classes = { "second" }, MinWidth = 20, Margin = new Thickness(4, 0, 4, 0), LineHeight = 20 };
        DockPanel.SetDock(sign, Dock.Left);
        return new DockPanel { Children = { sign, Text(block.Pieces) } };
    }

    /// <summary>Text can be copied; where it leads somewhere, the way there is a button that the keys reach too.</summary>
    private TextBlock Text(IReadOnlyList<GuidePiece> pieces)
    {
        var text = pieces.Any(one => one.Link is not null) ? new TextBlock() : new SelectableTextBlock();
        text.TextWrapping = TextWrapping.Wrap;
        text.LineHeight = 20;
        text.Inlines!.AddRange(pieces.Select(Made));
        return text;
    }

    private Inline Made(GuidePiece piece)
    {
        if (piece.Link is { } link)
        {
            var words = new TextBlock { Text = piece.Text, TextDecorations = TextDecorations.Underline };
            words[!TextBlock.ForegroundProperty] = new DynamicResourceExtension("Rowl.AccentText");
            var button = new Button { Classes = { "link" }, Content = words };
            AutomationProperties.SetName(button, piece.Text);
            button.Click += (_, _) => model.Go(link);
            // Where its letters stand within a line of this height, so that they are level with the words beside it.
            TextBlock.SetBaselineOffset(button, 14.8);
            return new InlineUIContainer(button);
        }
        var run = new Run(piece.Text);
        if (piece.IsStrong)
        {
            run.FontWeight = FontWeight.SemiBold;
        }
        if (piece.IsCode)
        {
            (run.FontFamily, run.FontSize) = (CodeLook.Font, 12);
            run[!TextElement.BackgroundProperty] = new DynamicResourceExtension("Rowl.Raised");
        }
        return run;
    }

    private Border Code(string code)
    {
        var copy = Rows.Small("Copy", Words.Get("Guide.Copy"), () => _ = Board.WriteAsync(this, code, _ => { }));
        copy.VerticalAlignment = VerticalAlignment.Top;
        DockPanel.SetDock(copy, Dock.Right);
        var box = new Border
        {
            CornerRadius = new CornerRadius(8),
            BorderThickness = new Thickness(1),
            Padding = new Thickness(12, 8, 6, 8),
            Child = new DockPanel
            {
                Children =
                {
                    copy,
                    new SelectableTextBlock { Text = code, FontFamily = CodeLook.Font, FontSize = 12, LineHeight = 18, TextWrapping = TextWrapping.Wrap },
                },
            },
        };
        box[!Border.BorderBrushProperty] = new DynamicResourceExtension("Rowl.LineThin");
        box[!Border.BackgroundProperty] = new DynamicResourceExtension("Rowl.Raised");
        return box;
    }

    /// <summary>A table where there is no room for its columns: each row by itself, with the names of the columns in it.</summary>
    private StackPanel Cards(IReadOnlyList<IReadOnlyList<IReadOnlyList<GuidePiece>>> rows)
    {
        var all = new StackPanel();
        foreach (var row in rows.Skip(1))
        {
            var lines = new StackPanel { Spacing = 2 };
            var first = Text(row[0]);
            first.FontWeight = FontWeight.SemiBold;
            lines.Children.Add(first);
            for (var column = 1; column < row.Count; column++)
            {
                if (row[column].Count > 0 && row[column] is not [{ Text: "–" }])
                {
                    lines.Children.Add(Text([.. rows[0][column], new(": "), .. row[column]]));
                }
            }
            var card = new Border { BorderThickness = new Thickness(0, 0, 0, 1), Padding = new Thickness(0, 6), Child = lines };
            card[!Border.BorderBrushProperty] = new DynamicResourceExtension("Rowl.LineThin");
            all.Children.Add(card);
        }
        return all;
    }

    private Grid Table(IReadOnlyList<IReadOnlyList<IReadOnlyList<GuidePiece>>> rows)
    {
        var grid = new Grid();
        // As wide as what stands in it needs, within reason; no column is left with a letter for each line.
        for (var column = 0; column < rows[0].Count; column++)
        {
            var longest = rows.Max(row => column < row.Count ? row[column].Sum(piece => piece.Text.Length) : 0);
            grid.ColumnDefinitions.Add(new ColumnDefinition(Math.Clamp(Math.Sqrt(longest), 2.5, 8), GridUnitType.Star));
        }
        for (var number = 0; number < rows.Count; number++)
        {
            grid.RowDefinitions.Add(new RowDefinition(GridLength.Auto));
            var line = new Border { BorderThickness = new Thickness(0, 0, 0, 1) };
            line[!Border.BorderBrushProperty] = new DynamicResourceExtension("Rowl.LineThin");
            Grid.SetRow(line, number);
            Grid.SetColumnSpan(line, grid.ColumnDefinitions.Count);
            grid.Children.Add(line);
            for (var column = 0; column < rows[number].Count; column++)
            {
                var cell = Text(rows[number][column]);
                cell.Margin = new Thickness(0, 5, 12, 5);
                if (number == 0)
                {
                    cell.Classes.Add("quiet");
                }
                Grid.SetRow(cell, number);
                Grid.SetColumn(cell, column);
                grid.Children.Add(cell);
            }
        }
        return grid;
    }
}

/// <summary>The guide where no project is open, so that there are no panels.</summary>
public sealed class GuideDialog : MiddleDialog
{
    private readonly GuideView view;

    public GuideDialog(GuideViewModel model, Action close)
        : base(1000, close)
    {
        AutomationProperties.SetName(this, Words.Get("Panel.Guide"));
        view = new GuideView(model);
        var shut = Rows.Small("Close", Words.Get("App.Close"), close);
        DockPanel.SetDock(shut, Dock.Right);
        var head = new DockPanel { Margin = new Thickness(20, 12, 12, 0), Children = { shut, Said(Words.Get("Panel.Guide"), "title") } };
        DockPanel.SetDock(head, Dock.Top);
        Body = new DockPanel { Children = { head, view } };
        IsTall = true;
    }

    protected override Control First => view.First;
}
