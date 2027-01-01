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
using Rowl.Editor.Core;
using Rowl.Editor.Core.ViewModels;
using Rowl.Editor.UI.Theme;

namespace Rowl.Editor.UI.Panels;

/// <summary>What is not right in the project. A click or Enter goes there.</summary>
public sealed class IssuesView : UserControl
{
    private readonly IssuesViewModel model;
    private readonly ListBox list = new() { Name = "IssueList", Background = Brushes.Transparent };
    private readonly TextBlock empty = new() { Classes = { "quiet" }, TextWrapping = TextWrapping.Wrap, Margin = new Thickness(12) };
    private readonly TextBlock notice = new() { Classes = { "warning" }, TextWrapping = TextWrapping.Wrap, Margin = new Thickness(12, 4) };
    private readonly List<(IssueFilter Filter, ToggleButton Button)> filters = [];
    private readonly WrapPanel head = new() { Margin = new Thickness(8, 6), ItemSpacing = 4, LineSpacing = 4 };

    public IssuesView(IssuesViewModel model)
    {
        (DataContext, this.model) = (model, model);
        AutomationProperties.SetName(list, Words.Get("Panel.Issues"));
        AutomationProperties.SetLiveSetting(notice, AutomationLiveSetting.Polite);
        ScrollViewer.SetHorizontalScrollBarVisibility(list, ScrollBarVisibility.Disabled);
        list.ItemTemplate = new FuncDataTemplate<IssueRow>((row, _) => row is null ? new Panel() : RowOf(row));
        list.Tapped += (_, what) =>
        {
            if ((what.Source as StyledElement)?.DataContext is IssueRow row)
            {
                _ = model.GoAsync(row);
            }
        };
        // The list takes this key for itself otherwise.
        list.AddHandler(KeyDownEvent, OnKey, RoutingStrategies.Tunnel);
        foreach (var filter in Enum.GetValues<IssueFilter>())
        {
            var button = new ToggleButton { Classes = { "tab" } };
            button.Click += (_, _) =>
            {
                model.Filter = filter;
                Show();
            };
            filters.Add((filter, button));
            head.Children.Add(button);
        }
        DockPanel.SetDock(head, Dock.Top);
        DockPanel.SetDock(notice, Dock.Bottom);
        Content = new DockPanel { Children = { head, notice, new Panel { Children = { empty, list } } } };
    }

    private void OnKey(object? sender, KeyEventArgs what)
    {
        if (what is { Key: Key.Enter, KeyModifiers: KeyModifiers.None } && list.SelectedItem is IssueRow row)
        {
            what.Handled = true;
            _ = model.GoAsync(row);
        }
    }

    protected override void OnAttachedToVisualTree(VisualTreeAttachmentEventArgs e)
    {
        base.OnAttachedToVisualTree(e);
        model.PropertyChanged += OnChanged;
        Show();
    }

    protected override void OnDetachedFromVisualTree(VisualTreeAttachmentEventArgs e)
    {
        base.OnDetachedFromVisualTree(e);
        model.PropertyChanged -= OnChanged;
    }

    private void OnChanged(object? sender, PropertyChangedEventArgs what) => Show();

    private void Show()
    {
        if (!ReferenceEquals(list.ItemsSource, model.Rows))
        {
            // Whoever goes through the list stays where they are.
            var at = list.SelectedIndex;
            list.ItemsSource = model.Rows;
            list.SelectedIndex = Math.Min(at, model.Rows.Count - 1);
        }
        foreach (var (filter, button) in filters)
        {
            button.IsChecked = model.Filter == filter;
            button.Content = $"{Words.Get($"Issues.{filter}")}  {model.CountOf(filter)}";
        }
        head.IsVisible = model.CountOf(IssueFilter.All) > 0;
        (empty.Text, empty.IsVisible, list.IsVisible) = (model.Empty, model.Rows.Count == 0, model.Rows.Count > 0);
        (notice.Text, notice.IsVisible) = (model.Notice, model.Notice is not null);
    }

    private static DockPanel RowOf(IssueRow row)
    {
        var icon = new Icon { Kind = row.IsMistake ? "Close" : "Warn", Size = 13, VerticalAlignment = VerticalAlignment.Top, Margin = new Thickness(0, 3, 0, 0) };
        icon[!TextBlock.ForegroundProperty] = new DynamicResourceExtension(row.IsMistake ? "Rowl.Error" : "Rowl.Warning");
        DockPanel.SetDock(icon, Dock.Left);
        var panel = new DockPanel
        {
            Name = row.Issue.Code,
            HorizontalSpacing = 8,
            Margin = new Thickness(0, 5),
            // All of the row can be clicked.
            Background = Brushes.Transparent,
            Children =
            {
                icon,
                new StackPanel
                {
                    Children =
                    {
                        new TextBlock { Text = row.Text, TextWrapping = TextWrapping.Wrap },
                        new TextBlock { Text = row.Where, Classes = { "quiet" }, TextTrimming = TextTrimming.PrefixCharacterEllipsis },
                    },
                },
            },
        };
        // The words of the engine help those who write to the developers.
        ToolTip.SetTip(panel, $"{row.Issue.File}\n{row.Issue.Message}");
        AutomationProperties.SetName(panel, $"{Words.Get(row.IsMistake ? "Issues.Mistake" : "Issues.Warning")}: {row.Text}, {row.Where}");
        return panel;
    }
}
