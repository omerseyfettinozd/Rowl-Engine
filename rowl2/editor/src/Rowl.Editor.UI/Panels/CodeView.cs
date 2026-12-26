// SPDX-License-Identifier: FSL-1.1-MIT
using System.ComponentModel;
using Avalonia;
using Avalonia.Automation;
using Avalonia.Controls;
using Avalonia.Controls.Primitives;
using Avalonia.Controls.Templates;
using Avalonia.Layout;
using Avalonia.Markup.Xaml.MarkupExtensions;
using Avalonia.Media;
using Rowl.Editor.Core;
using Rowl.Editor.Core.Models;
using Rowl.Editor.Core.ViewModels;
using Rowl.Editor.UI.Theme;

namespace Rowl.Editor.UI.Panels;

/// <summary>The scripts of the game beside each other, one of them to write in, and below what is not right with it.</summary>
public sealed class CodeView : UserControl
{
    /// <summary>From here on there is room for the list beside the text.</summary>
    private const double Wide = 560;

    private readonly CodeViewModel model;
    private readonly ListBox list = new() { Name = "Scripts", Width = 200, Background = Brushes.Transparent };
    private readonly Border side;
    private readonly Button picker = new() { Classes = { "tab" }, MaxWidth = 280 };
    private readonly TextBlock name = new() { TextTrimming = TextTrimming.CharacterEllipsis, FontWeight = FontWeight.SemiBold };
    private readonly Icon pickerDown = new() { Kind = "Down", Size = 11 };
    private readonly TextBlock use = new() { Classes = { "quiet" }, TextTrimming = TextTrimming.CharacterEllipsis, VerticalAlignment = VerticalAlignment.Center };
    private readonly Button insert;
    private readonly Button more;
    private readonly TextBlock notice = new() { Classes = { "warning" }, TextWrapping = TextWrapping.Wrap, Margin = new Thickness(12, 4) };
    private readonly StackPanel mistakes = new() { Name = "Mistakes" };
    private readonly TextBlock fine = new() { Classes = { "quiet" }, Margin = new Thickness(12, 5), Text = Words.Get("Code.Fine") };
    private readonly Border foot;
    private readonly DockPanel work;
    private readonly StackPanel empty;
    private readonly InlineName writing;
    private readonly Control text;
    private readonly BlocksView blocks;
    private readonly ToggleButton asBlocks = Way("Puzzle", "Block.Show");
    private readonly ToggleButton asCode = Way("Terminal", "Block.ShowCode");
    private bool isWide = true;
    private bool showing;

    public CodeView(CodeViewModel model, ILongTextHost longText)
    {
        (DataContext, this.model) = (model, model);
        AutomationProperties.SetLiveSetting(notice, AutomationLiveSetting.Polite);
        picker.Bind(AutomationProperties.NameProperty, name.GetObservable(TextBlock.TextProperty));
        AutomationProperties.SetName(list, Words.Get("Panel.Code"));
        list.ItemTemplate = new FuncDataTemplate<ScriptEntry>((script, _) => script is null ? new Panel() : RowOf(script));
        ScrollViewer.SetHorizontalScrollBarVisibility(list, ScrollBarVisibility.Disabled);
        list.SelectionChanged += (_, _) =>
        {
            if (!showing && list.SelectedItem is ScriptEntry script)
            {
                model.Go(script.About);
            }
        };
        side = new Border { BorderThickness = new Thickness(0, 0, 1, 0), Child = list };
        side[!Border.BorderBrushProperty] = new DynamicResourceExtension("Rowl.LineThin");
        DockPanel.SetDock(side, Dock.Left);

        picker.Content = new StackPanel { Orientation = Orientation.Horizontal, Spacing = 6, Children = { new Icon { Kind = "Code", Size = 14 }, name, pickerDown } };
        picker.Click += (_, _) => OfferMenu.Show(picker, model.Choices(), model.KeysOf);
        ToolTip.SetTip(picker, Words.Get("Panel.Code"));
        insert = Rows.Small("Sparkle", Words.Get("Code.Insert"), model.PickBeginning);
        Button? menu = null;
        more = menu = Rows.Small("More", Words.Get("Action.menu"), () => OfferMenu.Show(menu!, model.Offers(), model.KeysOf));
        asBlocks.Click += (_, _) => ShowAs(true);
        asCode.Click += (_, _) => ShowAs(false);
        var right = new StackPanel { Orientation = Orientation.Horizontal, Children = { asBlocks, asCode, Rows.Small("Plus", Words.Get("Code.Add"), () => _ = model.AddAsync()), insert, more } };
        DockPanel.SetDock(right, Dock.Right);
        DockPanel.SetDock(picker, Dock.Left);
        var head = new DockPanel { HorizontalSpacing = 8, Margin = new Thickness(8, 6), Children = { right, picker, use } };
        DockPanel.SetDock(head, Dock.Top);

        var above = new Canvas { ClipToBounds = true };
        writing = new InlineName(above);
        AutomationProperties.SetName(mistakes, Words.Get("Code.Mistakes"));
        foot = new Border { BorderThickness = new Thickness(0, 1, 0, 0), Child = new Panel { Children = { fine, new ScrollViewer { Content = mistakes, MaxHeight = 120 } } } };
        foot[!Border.BorderBrushProperty] = new DynamicResourceExtension("Rowl.LineThin");
        DockPanel.SetDock(foot, Dock.Bottom);
        text = longText.CreateCode(model.Code);
        blocks = new BlocksView(model.Blocks);
        AutomationProperties.SetName(text, Words.Get("Code.Editor"));
        work = new DockPanel { Children = { foot, new Panel { Children = { text, blocks } } } };

        var add = new Button { Classes = { "primary" }, HorizontalAlignment = HorizontalAlignment.Center, Content = Words.Get("Code.Add") };
        add.Click += (_, _) => _ = model.AddAsync();
        empty = new StackPanel
        {
            Spacing = 14,
            Margin = new Thickness(24),
            VerticalAlignment = VerticalAlignment.Center,
            HorizontalAlignment = HorizontalAlignment.Center,
            Children = { new TextBlock { Classes = { "second" }, TextWrapping = TextWrapping.Wrap, TextAlignment = TextAlignment.Center, MaxWidth = 360, Text = Words.Get("Code.Empty") }, add },
        };
        DockPanel.SetDock(notice, Dock.Bottom);
        Content = new Panel { Children = { new DockPanel { Children = { side, head, notice, new Panel { Children = { work, empty } } } }, above } };
        SizeChanged += (_, size) =>
        {
            isWide = size.NewSize.Width >= Wide;
            Show();
        };
    }

    protected override void OnAttachedToVisualTree(VisualTreeAttachmentEventArgs e)
    {
        base.OnAttachedToVisualTree(e);
        model.PropertyChanged += OnChanged;
        model.Code.PropertyChanged += OnCodeChanged;
        model.Asked += OnAsked;
        Show();
        ShowMistakes();
    }

    protected override void OnDetachedFromVisualTree(VisualTreeAttachmentEventArgs e)
    {
        base.OnDetachedFromVisualTree(e);
        model.PropertyChanged -= OnChanged;
        model.Code.PropertyChanged -= OnCodeChanged;
        model.Asked -= OnAsked;
    }

    private void OnChanged(object? sender, PropertyChangedEventArgs what) => Show();

    private void OnCodeChanged(object? sender, PropertyChangedEventArgs what)
    {
        if (what.PropertyName == nameof(model.Code.Mistakes))
        {
            ShowMistakes();
        }
    }

    private void OnAsked(string what)
    {
        if (what == "rename" && model.Selected is { } script && picker.TranslatePoint(default, this) is { } at)
        {
            writing.Open(new Rect(at, picker.Bounds.Size), Math.Max(picker.Bounds.Width, 160), CodeViewModel.NameOf(script), next => _ = model.RenameAsync(next), _ => (picker.Focusable ? picker : (Control)list).Focus());
        }
    }

    /// <summary>One of the two ways to see a script.</summary>
    private static ToggleButton Way(string icon, string word)
    {
        var button = new ToggleButton { Classes = { "icon", "small" }, Content = new Icon { Kind = icon, Size = 14 }, VerticalAlignment = VerticalAlignment.Center };
        ToolTip.SetTip(button, Words.Get(word));
        AutomationProperties.SetName(button, Words.Get(word));
        return button;
    }

    private void ShowAs(bool isBlocks)
    {
        model.ShowBlocks(isBlocks);
        // The one that is chosen stays so, however often somebody clicks it.
        Show();
    }

    private static StackPanel RowOf(ScriptEntry script)
    {
        var line = new StackPanel { Margin = new Thickness(2, 3), Children = { new TextBlock { Text = CodeViewModel.NameOf(script), TextTrimming = TextTrimming.CharacterEllipsis } } };
        if (CodeViewModel.UseOf(script) is { Length: > 0 } use)
        {
            line.Children.Add(new TextBlock { Classes = { "quiet" }, Text = use, TextTrimming = TextTrimming.CharacterEllipsis });
        }
        return line;
    }

    private void Show()
    {
        var script = model.Selected;
        name.Text = script is null ? "" : CodeViewModel.NameOf(script);
        use.Text = script is null ? "" : CodeViewModel.UseOf(script);
        (notice.Text, notice.IsVisible) = (model.Notice, model.Notice is not null);
        side.IsVisible = isWide && script is not null;
        pickerDown.IsVisible = picker.IsHitTestVisible = picker.Focusable = !isWide;
        picker.IsVisible = work.IsVisible = insert.IsVisible = more.IsVisible = script is not null;
        asBlocks.IsVisible = asCode.IsVisible = script is not null;
        (asBlocks.IsChecked, asCode.IsChecked) = (model.ShowsBlocks, !model.ShowsBlocks);
        (blocks.IsVisible, text.IsVisible) = (model.ShowsBlocks, !model.ShowsBlocks);
        // Before the first answer nobody knows whether there is nothing.
        empty.IsVisible = script is null && model.IsSettled;
        showing = true;
        if (!ReferenceEquals(list.ItemsSource, model.Scripts))
        {
            list.ItemsSource = model.Scripts;
        }
        if (!Equals(list.SelectedItem, script))
        {
            list.SelectedItem = script;
        }
        showing = false;
    }

    private void ShowMistakes()
    {
        mistakes.Children.Clear();
        foreach (var one in model.Code.Mistakes)
        {
            var where = new TextBlock { Classes = { "quiet" }, Text = Words.Get("Code.Line", one.Line), VerticalAlignment = VerticalAlignment.Center };
            var icon = new Icon { Kind = "Warn", Size = 13, VerticalAlignment = VerticalAlignment.Center };
            icon[!TextBlock.ForegroundProperty] = new DynamicResourceExtension(one.IsBroken ? "Rowl.Error" : "Rowl.Warning");
            DockPanel.SetDock(icon, Dock.Left);
            DockPanel.SetDock(where, Dock.Left);
            var row = new Button
            {
                Classes = { "row" },
                HorizontalAlignment = HorizontalAlignment.Stretch,
                HorizontalContentAlignment = HorizontalAlignment.Stretch,
                Content = new DockPanel { HorizontalSpacing = 8, Children = { icon, where, new TextBlock { Text = one.InWords, TextWrapping = TextWrapping.Wrap } } },
            };
            AutomationProperties.SetName(row, $"{where.Text}: {one.InWords}");
            row.Click += (_, _) => model.GoTo(one.Line);
            mistakes.Children.Add(row);
        }
        fine.IsVisible = model.Code.Mistakes.Count == 0;
    }
}
