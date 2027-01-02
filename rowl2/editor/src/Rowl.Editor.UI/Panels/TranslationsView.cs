// SPDX-License-Identifier: FSL-1.1-MIT
using System.ComponentModel;
using Avalonia;
using Avalonia.Automation;
using Avalonia.Controls;
using Avalonia.Controls.Primitives;
using Avalonia.Controls.Templates;
using Avalonia.Input;
using Avalonia.Interactivity;
using Avalonia.Layout;
using Avalonia.Markup.Xaml.MarkupExtensions;
using Avalonia.Media;
using Avalonia.Platform.Storage;
using Avalonia.VisualTree;
using Rowl.Editor.Core;
using Rowl.Editor.Core.Models;
using Rowl.Editor.Core.ViewModels;
using Rowl.Editor.UI.Theme;

namespace Rowl.Editor.UI.Panels;

/// <summary>All texts of the game in a list, and one of them below to translate it.</summary>
public sealed class TranslationsView : UserControl
{
    /// <summary>From here on the original and its translation stand side by side.</summary>
    private const double Wide = 560;

    /// <summary>No table of a game is larger; it is something else then.</summary>

    private static readonly FilePickerFileType Table = new("CSV")
    {
        Patterns = ["*.csv", "*.tsv", "*.txt"],
        MimeTypes = ["text/csv", "text/comma-separated-values", "text/plain"],
        AppleUniformTypeIdentifiers = ["public.comma-separated-values-text", "public.plain-text"],
    };

    private readonly TranslationsViewModel model;
    private readonly ListBox list = new() { Name = "Texts", Background = Brushes.Transparent };
    private readonly Button language = new() { Classes = { "tab" }, MaxWidth = 280 };
    private readonly TextBlock languageText = new() { TextTrimming = TextTrimming.CharacterEllipsis, FontWeight = FontWeight.SemiBold };
    private readonly List<(TranslationFilter Filter, ToggleButton Button, string Name)> filters = [];
    private readonly ToggleButton previews = new() { Classes = { "icon", "small" }, VerticalAlignment = VerticalAlignment.Center };
    private readonly Grid progress = new() { Height = 3, IsHitTestVisible = false };
    private readonly TextBlock progressText = new() { Classes = { "quiet" }, TextTrimming = TextTrimming.CharacterEllipsis, VerticalAlignment = VerticalAlignment.Center };
    private readonly TextBlock notice = new() { Classes = { "warning" }, TextWrapping = TextWrapping.Wrap, Margin = new Thickness(12, 4) };
    private readonly TextBlock emptyText = new() { Classes = { "second" }, TextWrapping = TextWrapping.Wrap, TextAlignment = TextAlignment.Center, MaxWidth = 360 };
    private readonly Button emptyAdd = new() { Classes = { "primary" }, HorizontalAlignment = HorizontalAlignment.Center, Content = Words.Get("Translate.PickFirst") };
    private readonly StackPanel empty;

    /// <summary>As long as there is only one language, what can be done stands above its words.</summary>
    private readonly DockPanel begin;
    private readonly Control head;
    private readonly DeskOfOne desk;
    private bool isWide = true;
    private bool showing;

    public TranslationsView(TranslationsViewModel model)
    {
        (DataContext, this.model) = (model, model);
        AutomationProperties.SetLiveSetting(notice, AutomationLiveSetting.Polite);
        AutomationProperties.SetName(list, Words.Get("Translate.Texts"));

        language.Content = new StackPanel { Orientation = Orientation.Horizontal, Spacing = 6, Children = { new Icon { Kind = "Translate", Size = 14 }, languageText, new Icon { Kind = "Down", Size = 11 } } };
        ToolTip.SetTip(language, Words.Get("Translate.Language"));
        language.Click += (_, _) => OfferMenu.Show(language, model.LanguageOffers(), model.KeysOf);
        previews.Content = new Icon { Kind = "Eye", Size = 14 };
        ToolTip.SetTip(previews, Words.Get("Translate.PreviewHint"));
        AutomationProperties.SetName(previews, Words.Get("Translate.Preview"));
        previews.IsCheckedChanged += (_, _) => model.Previews = previews.IsChecked == true;
        Button? more = null;
        more = Rows.Small("More", Words.Get("Action.menu"), () => OfferMenu.Show(more!, model.Offers(), model.KeysOf));
        var right = new StackPanel { Orientation = Orientation.Horizontal, Children = { previews, more } };
        DockPanel.SetDock(right, Dock.Right);
        DockPanel.SetDock(language, Dock.Left);
        var first = new DockPanel { HorizontalSpacing = 8, Children = { right, language, progressText } };

        var search = new TextBox { PlaceholderText = Words.Get("Translate.Search"), MinWidth = 180 };
        AutomationProperties.SetName(search, Words.Get("Translate.Search"));
        search.TextChanged += (_, _) => model.Query = search.Text ?? "";
        search.KeyDown += (_, pressed) =>
        {
            if (pressed.Key == Key.Escape && search.Text is { Length: > 0 })
            {
                pressed.Handled = true;
                search.Text = "";
            }
        };
        var second = new WrapPanel { ItemSpacing = 4, LineSpacing = 4 };
        foreach (var filter in Enum.GetValues<TranslationFilter>())
        {
            var button = new ToggleButton { Name = $"Only{filter}", Classes = { "tab" } };
            button.Click += (_, _) =>
            {
                model.Filter = filter;
                Show();
            };
            filters.Add((filter, button, Words.Get($"Translate.{filter}")));
            second.Children.Add(button);
        }
        ToolTip.SetTip(filters[2].Button, Words.Get("Translate.OldHint"));
        head = new StackPanel { Spacing = 6, Margin = new Thickness(8, 6), Children = { first, second, search } };

        list.ItemTemplate = new FuncDataTemplate<TranslationLine>((line, _) => line is null ? new Panel() : new TranslationRowView(line, () => isWide));
        ScrollViewer.SetHorizontalScrollBarVisibility(list, ScrollBarVisibility.Disabled);
        list.ItemsSource = model.Lines;
        list.SelectionChanged += (_, _) =>
        {
            if (!showing && list.SelectedItem is TranslationLine line)
            {
                model.Choose(line);
            }
        };
        list.AddHandler(KeyDownEvent, (_, pressed) =>
        {
            if (pressed is { Key: Key.Enter, KeyModifiers: KeyModifiers.None } && model.Selected is not null)
            {
                pressed.Handled = true;
                desk!.Take();
            }
        }, RoutingStrategies.Tunnel);
        emptyAdd.Click += (_, _) => model.AskForLanguage();
        empty = new StackPanel { Spacing = 14, Margin = new Thickness(24), VerticalAlignment = VerticalAlignment.Center, HorizontalAlignment = HorizontalAlignment.Center, Children = { emptyText, emptyAdd } };

        var add = new Button { Classes = { "primary" }, VerticalAlignment = VerticalAlignment.Center, Content = Words.Get("Translate.Add") };
        add.Click += (_, _) => model.AskForLanguage();
        DockPanel.SetDock(add, Dock.Right);
        begin = new DockPanel
        {
            HorizontalSpacing = 12,
            Margin = new Thickness(12, 10),
            Children = { add, new TextBlock { Classes = { "second" }, TextWrapping = TextWrapping.Wrap, VerticalAlignment = VerticalAlignment.Center, Text = Words.Get("Translate.OnlyWords") } },
        };
        DockPanel.SetDock(begin, Dock.Top);

        desk = new DeskOfOne(model);
        var foot = new Border { BorderThickness = new Thickness(0, 1, 0, 0), Child = desk };
        foot[!Border.BorderBrushProperty] = new DynamicResourceExtension("Rowl.LineThin");
        DockPanel.SetDock(head, Dock.Top);
        DockPanel.SetDock(progress, Dock.Top);
        DockPanel.SetDock(foot, Dock.Bottom);
        DockPanel.SetDock(notice, Dock.Bottom);
        Content = new DockPanel { Children = { head, progress, begin, foot, notice, new Panel { Children = { list, empty } } } };
        foot.Bind(IsVisibleProperty, desk.GetObservable(IsVisibleProperty));
        SizeChanged += (_, size) =>
        {
            // What somebody writes at is never higher than half of the panel.
            desk.MaxHeight = Math.Max(120, size.NewSize.Height * 0.55);
            if (size.NewSize.Width >= Wide != isWide)
            {
                isWide = !isWide;
                foreach (var row in list.GetRealizedContainers().Select(one => (one as ListBoxItem)?.Presenter?.Child).OfType<TranslationRowView>())
                {
                    row.Arrange(isWide);
                }
            }
        };
    }

    protected override void OnAttachedToVisualTree(VisualTreeAttachmentEventArgs e)
    {
        base.OnAttachedToVisualTree(e);
        model.PropertyChanged += OnChanged;
        model.Changed += Show;
        model.Asked += OnAsked;
        model.See(true);
        Show();
    }

    protected override void OnDetachedFromVisualTree(VisualTreeAttachmentEventArgs e)
    {
        base.OnDetachedFromVisualTree(e);
        model.PropertyChanged -= OnChanged;
        model.Changed -= Show;
        model.Asked -= OnAsked;
        model.See(false);
    }

    private void OnChanged(object? sender, PropertyChangedEventArgs what)
    {
        if (what.PropertyName is nameof(model.Notice) or nameof(model.Language) or nameof(model.Languages) or nameof(model.Previews) or nameof(model.IsUnsaid))
        {
            Show();
        }
    }

    private void Show()
    {
        var now = model.Language;
        languageText.Text = now?.Name ?? "";
        (notice.Text, notice.IsVisible) = (model.Notice, model.Notice is not null);
        previews.IsChecked = model.Previews;
        previews.IsVisible = now is { IsFirst: false };
        progressText.Text = now is null ? "" : Words.Get("Translate.Progress", now.Done, now.Missing, now.Old) + (now.IsShown || now.IsFirst ? "" : $" · {Words.Get("Translate.Hidden")}");
        foreach (var (filter, button, name) in filters)
        {
            var count = model.Count(filter);
            button.Content = $"{name} {count}";
            button.IsChecked = model.Filter == filter;
            // A mistake is seen when there is one.
            button.IsVisible = filter is TranslationFilter.All or TranslationFilter.Missing || count > 0 || model.Filter == filter;
        }
        ShowProgress(now);
        var unsaid = model.IsUnsaid;
        head.IsVisible = progress.IsVisible = !unsaid && now is not null;
        begin.IsVisible = !unsaid && model.Languages.Count == 1;
        // Before the first answer nobody knows whether there is nothing.
        empty.IsVisible = unsaid || (now is not null && model.IsSettled && model.Lines.Count == 0);
        list.IsVisible = !empty.IsVisible;
        emptyAdd.IsVisible = unsaid;
        emptyText.Text = Words.Get(unsaid ? "Translate.NoLanguage" : "Translate.Nothing");
        if (list.SelectedItem != model.Selected)
        {
            showing = true;
            list.SelectedItem = model.Selected;
            showing = false;
            if (model.Selected is { } line)
            {
                list.ScrollIntoView(line);
            }
        }
        desk.Show(model.Selected);
    }

    private void ShowProgress(GameLanguage? now)
    {
        progress.Children.Clear();
        progress.ColumnDefinitions.Clear();
        foreach (var (count, color) in new[] { (now?.Done ?? 0, "Rowl.Success"), (now?.Old ?? 0, "Rowl.Warning"), (now?.Missing ?? 0, "Rowl.LineThin") })
        {
            var part = new Border { [Grid.ColumnProperty] = progress.ColumnDefinitions.Count };
            part[!Border.BackgroundProperty] = new DynamicResourceExtension(color);
            progress.ColumnDefinitions.Add(new ColumnDefinition(count, GridUnitType.Star));
            progress.Children.Add(part);
        }
    }

    private async void OnAsked(string what)
    {
        switch (what)
        {
            case "write":
                desk.Take();
                return;
            case "menu":
                OfferMenu.Show(language, model.Offers(), model.KeysOf);
                return;
        }
        if (TopLevel.GetTopLevel(this)?.StorageProvider is not { } storage)
        {
            return;
        }
        try
        {
            await (what == "export" ? ExportAsync(storage) : ImportAsync(storage));
        }
        catch (Exception error) when (error is not OutOfMemoryException)
        {
            model.Tell(error);
        }
    }

    private async Task ExportAsync(IStorageProvider storage)
    {
        if (!storage.CanSave || await model.ExportAsync() is not var (name, text))
        {
            return;
        }
        using var file = await storage.SaveFilePickerAsync(new FilePickerSaveOptions { Title = Words.Get("Translate.Export"), SuggestedFileName = name, DefaultExtension = "csv", FileTypeChoices = [Table] });
        if (file is null)
        {
            return;
        }
        await using var stream = await file.OpenWriteAsync();
        if (stream.CanSeek)
        {
            stream.SetLength(0);
        }
        await using var writer = new StreamWriter(stream);
        await writer.WriteAsync(text);
    }

    private async Task ImportAsync(IStorageProvider storage)
    {
        if (!storage.CanOpen)
        {
            return;
        }
        var picked = await storage.OpenFilePickerAsync(new FilePickerOpenOptions { Title = Words.Get("Translate.Import"), FileTypeFilter = [Table] });
        foreach (var file in picked)
        {
            using (file)
            {
                await using var stream = await file.OpenReadAsync();
                using var read = new MemoryStream();
                var piece = new byte[64 * 1024];
                int length;
                while (read.Length <= TranslationsViewModel.LongestTable && (length = await stream.ReadAsync(piece)) > 0)
                {
                    read.Write(piece, 0, length);
                }
                read.Position = 0;
                using var reader = new StreamReader(read);
                await model.ImportAsync(read.Length <= TranslationsViewModel.LongestTable ? await reader.ReadToEndAsync() : "");
            }
        }
    }
}

/// <summary>A text in the list with what it is in the other language.</summary>
internal sealed class TranslationRowView : Grid
{
    private readonly TranslationLine line;
    private readonly TextBlock where = new() { Classes = { "quiet" }, TextTrimming = TextTrimming.CharacterEllipsis };
    private readonly TextBlock own = new() { TextTrimming = TextTrimming.CharacterEllipsis, MaxLines = 2, TextWrapping = TextWrapping.Wrap };
    private readonly TextBlock said = new() { TextTrimming = TextTrimming.CharacterEllipsis, MaxLines = 2, TextWrapping = TextWrapping.Wrap };
    private readonly Icon state = new() { Size = 13, VerticalAlignment = VerticalAlignment.Center };

    public TranslationRowView(TranslationLine line, Func<bool> isWide)
    {
        this.line = line;
        (ColumnSpacing, RowSpacing) = (10, 1);
        Margin = new Thickness(2, 4);
        Children.AddRange([state, where, own, said]);
        said[!TextBlock.ForegroundProperty] = new DynamicResourceExtension("Rowl.TextSecond");
        Arrange(isWide());
        Show();
    }

    public void Arrange(bool wide)
    {
        ColumnDefinitions = new ColumnDefinitions(wide ? "Auto,*,*" : "Auto,*");
        RowDefinitions = new RowDefinitions(wide ? "Auto,Auto" : "Auto,Auto,Auto");
        SetRowSpan(state, wide ? 2 : 3);
        foreach (var (part, column, row) in new[] { (where, 1, 0), (own, 1, 1), (said, wide ? 2 : 1, wide ? 1 : 2) })
        {
            SetColumn(part, column);
            SetRow(part, row);
        }
        SetColumnSpan(where, wide ? 2 : 1);
    }

    protected override void OnAttachedToVisualTree(VisualTreeAttachmentEventArgs e)
    {
        base.OnAttachedToVisualTree(e);
        line.PropertyChanged += OnChanged;
        Show();
    }

    protected override void OnDetachedFromVisualTree(VisualTreeAttachmentEventArgs e)
    {
        base.OnDetachedFromVisualTree(e);
        line.PropertyChanged -= OnChanged;
    }

    private void OnChanged(object? sender, PropertyChangedEventArgs what) => Show();

    private void Show()
    {
        (where.Text, own.Text, said.Text) = (line.Where, line.Own, line.Said.Length > 0 ? line.Said : "—");
        var (kind, color, name) = line.Row switch
        {
            { Wrong: not null } => ("Warn", "Rowl.Error", "Translate.Wrong"),
            { State: "old" } => ("History", "Rowl.Warning", "Translate.Old"),
            { State: "missing" } when line.Said.Trim().Length == 0 => ("Minus", "Rowl.TextFaint", "Translate.Missing"),
            _ => ("Check", "Rowl.Success", ""),
        };
        state.Kind = kind;
        state[!TextBlock.ForegroundProperty] = new DynamicResourceExtension(color);
        if (this.FindAncestorOfType<ListBoxItem>() is { } item)
        {
            AutomationProperties.SetName(item, string.Join(". ", new[] { line.Where, line.Own, name.Length > 0 ? Words.Get(name) : "", line.Said }.Where(text => text.Length > 0)));
        }
    }
}

/// <summary>The text that somebody translates now.</summary>
internal sealed class DeskOfOne : UserControl
{
    private readonly TranslationsViewModel model;
    private readonly SelectableTextBlock own = new() { TextWrapping = TextWrapping.Wrap };
    private readonly TextBlock before = new() { Classes = { "warning" }, TextWrapping = TextWrapping.Wrap };
    private readonly TextBlock wrong = new() { Classes = { "mistake" }, TextWrapping = TextWrapping.Wrap };
    private readonly TextBlock speakerName = new() { Classes = { "quiet" }, TextWrapping = TextWrapping.Wrap };
    private readonly TextBlock altName = new() { Classes = { "quiet" }, TextWrapping = TextWrapping.Wrap };
    private readonly TextBox text;
    private readonly TextBox speaker;
    private readonly TextBox alt;
    private readonly Button confirm = new() { Content = Words.Get("Translate.Confirm") };
    private readonly Button copy = new() { Content = Words.Get("Translate.TakeOwn"), Classes = { "ghost" } };
    private readonly Dictionary<TextBox, string> shown = [];
    private TranslationLine? line;

    public DeskOfOne(TranslationsViewModel model)
    {
        this.model = model;
        text = Box("text", Words.Get("Translate.Box"));
        (text.PlaceholderText, text.AcceptsReturn, text.TextWrapping, text.MinHeight) = (Words.Get("Translate.BoxHint"), true, TextWrapping.Wrap, 54);
        speaker = Box("speaker", Words.Get("Translate.Speaker", ""));
        alt = Box("alt_text", Words.Get("Translate.AltText", ""));
        AutomationProperties.SetLiveSetting(wrong, AutomationLiveSetting.Polite);
        confirm.Click += (_, _) => model.Confirm();
        copy.Click += (_, _) =>
        {
            model.TakeOwn();
            Take();
        };
        var next = new Button { Content = Words.Get("Translate.Next"), Classes = { "primary" } };
        ToolTip.SetTip(next, model.KeysOf("follow"));
        next.Click += (_, _) => model.Next();
        var buttons = new WrapPanel { ItemSpacing = 8, LineSpacing = 6, HorizontalAlignment = HorizontalAlignment.Right, Children = { copy, confirm, next } };
        var values = new StackPanel { Spacing = 6, Children = { own, before, text, wrong, speakerName, speaker, altName, alt } };
        DockPanel.SetDock(buttons, Dock.Bottom);
        Content = new DockPanel { Margin = new Thickness(12, 10), VerticalSpacing = 8, Children = { buttons, new ScrollViewer { Content = values } } };
        IsVisible = false;
    }

    private TextBox Box(string field, string name)
    {
        // The project has its own steps to take back.
        var box = new TextBox { IsUndoEnabled = false };
        AutomationProperties.SetName(box, name);
        box.TextChanged += (_, _) => Catch(box, field);
        box.LostFocus += (_, _) => Catch(box, field);
        shown[box] = "";
        return box;
    }

    /// <summary>A box tells a little later what was written in it.</summary>
    private void Catch(TextBox box, string field)
    {
        var now = box.Text ?? "";
        if (line is { } to && now != shown[box])
        {
            shown[box] = now;
            model.Write(to, field, now);
            Say(to.Row);
        }
    }

    private void Put(TextBox box, string value)
    {
        if (shown[box] != value)
        {
            shown[box] = value;
            box.Text = value;
        }
    }

    /// <summary>Goes to the box, behind what is there.</summary>
    public void Take()
    {
        if (line is not null)
        {
            var box = line.Row.Own.Length > 0 ? text : alt;
            box.Focus();
            box.CaretIndex = box.Text?.Length ?? 0;
        }
    }

    public void Show(TranslationLine? now)
    {
        if (now != line)
        {
            foreach (var (box, field) in new[] { (text, "text"), (speaker, "speaker"), (alt, "alt_text") })
            {
                // The last letters belong to the text that was here.
                Catch(box, field);
            }
            line = now;
        }
        IsVisible = now is not null;
        if (now is null)
        {
            return;
        }
        var row = now.Row;
        text.FlowDirection = speaker.FlowDirection = alt.FlowDirection = model.IsFromRight ? FlowDirection.RightToLeft : FlowDirection.LeftToRight;
        Put(text, row.Text);
        Put(speaker, row.Speaker);
        Put(alt, row.AltText);
        text.PlaceholderText = row.Usual is { Length: > 0 } usual ? usual : Words.Get("Translate.BoxHint");
        (own.Text, own.IsVisible, text.IsVisible) = (row.Own, row.Own.Length > 0, row.Own.Length > 0);
        copy.IsVisible = row.Own.Length > 0;
        // The name of a character is translated once, and not at every line.
        speaker.IsVisible = speakerName.IsVisible = (row.OwnSpeaker.Length > 0 && !row.IsKnown) || row.Speaker.Length > 0;
        speakerName.Text = Words.Get("Translate.Speaker", row.OwnSpeaker);
        alt.IsVisible = altName.IsVisible = row.OwnAlt.Length > 0 || row.AltText.Length > 0;
        altName.Text = Words.Get("Translate.AltText", row.OwnAlt);
        AutomationProperties.SetName(speaker, speakerName.Text);
        AutomationProperties.SetName(alt, altName.Text);
        Say(row);
    }

    private void Say(TranslationRow row)
    {
        before.IsVisible = confirm.IsVisible = row.State == "old";
        before.Text = Words.Get("Translate.Before", row.Source ?? "");
        wrong.IsVisible = row.Wrong is not null;
        wrong.Text = row.Wrong is { } fault ? Words.Get($"Translate.Fault.{fault.Why}", fault.What) : "";
    }
}
