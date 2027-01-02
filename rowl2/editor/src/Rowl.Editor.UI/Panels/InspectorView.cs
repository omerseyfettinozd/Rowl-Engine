// SPDX-License-Identifier: FSL-1.1-MIT
using System.Collections.ObjectModel;
using System.Collections.Specialized;
using System.ComponentModel;
using Avalonia;
using Avalonia.Automation;
using Avalonia.Controls;
using Avalonia.Controls.Primitives;
using Avalonia.Input;
using Avalonia.Layout;
using Avalonia.Markup.Xaml.MarkupExtensions;
using Avalonia.Media;
using Avalonia.Threading;
using Avalonia.VisualTree;
using Rowl.Editor.Core;
using Rowl.Editor.Core.ViewModels;
using Rowl.Editor.UI.Theme;

namespace Rowl.Editor.UI.Panels;

/// <summary>
/// The rows are made here and not by templates: those make everything anew whenever a panel moves, and
/// the author would lose the place they are writing at.
/// </summary>
public sealed class InspectorView : UserControl
{
    public InspectorView(InspectorViewModel model, ILongTextHost longText)
    {
        DataContext = model;
        var notice = new TextBlock { Classes = { "quiet" }, TextWrapping = TextWrapping.Wrap, Margin = new Thickness(12, 10) };
        var add = new Button { Content = DeskView.Labelled("Plus", Words.Get("Inspector.AddComponent")), Margin = new Thickness(12, 10, 12, 14) };
        AutomationProperties.SetName(add, Words.Get("Inspector.AddComponent"));
        add.Click += (_, _) => OfferMenu.Show(add, model.New(), model.KeysOf);
        var cards = new StackPanel();
        Rows.Follow(model.Components, cards, component => new ComponentCard(component, model, longText));
        void Show()
        {
            (notice.Text, notice.IsVisible) = (model.Notice, model.Notice is not null);
            add.IsVisible = model.HasObject || model.HasScene;
        }
        model.PropertyChanged += (_, _) => Show();
        Show();
        void Go(FieldViewModel field) => Dispatcher.UIThread.Post(() => Bring(field), DispatcherPriority.Input);
        // All of it if there is room, and in any case its beginning.
        void Come(FieldViewModel first, FieldViewModel last) => Dispatcher.UIThread.Post(() =>
        {
            Seen(last)?.BringIntoView();
            UpdateLayout();
            Seen(first)?.BringIntoView();
        }, DispatcherPriority.Input);
        AttachedToVisualTree += (_, _) =>
        {
            model.Went += Go;
            model.Came += Come;
        };
        DetachedFromVisualTree += (_, _) =>
        {
            model.Went -= Go;
            model.Came -= Come;
        };
        Content = new ScrollViewer { Content = new StackPanel { Children = { notice, cards, add } } };
    }

    private FieldView? Seen(FieldViewModel field) => this.GetVisualDescendants().OfType<FieldView>().FirstOrDefault(one => one.Field == field);

    /// <summary>Somebody can write there at once.</summary>
    private void Bring(FieldViewModel field)
    {
        if (Seen(field) is { } view)
        {
            view.BringIntoView();
            view.GetVisualDescendants().OfType<InputElement>().FirstOrDefault(one => one is { Focusable: true, IsEffectivelyVisible: true, IsEffectivelyEnabled: true })?.Focus();
        }
    }
}

internal static class Rows
{
    /// <summary>One control for each, for as long as it is in the list. The list does not live longer than its view.</summary>
    public static void Follow<T>(ObservableCollection<T> list, Panel panel, Func<T, Control> make)
    {
        panel.Children.AddRange(list.Select(make));
        list.CollectionChanged += (_, what) =>
        {
            switch (what.Action)
            {
                case NotifyCollectionChangedAction.Add:
                    panel.Children.InsertRange(what.NewStartingIndex, what.NewItems!.Cast<T>().Select(make));
                    break;
                case NotifyCollectionChangedAction.Remove:
                    panel.Children.RemoveRange(what.OldStartingIndex, what.OldItems!.Count);
                    break;
                default:
                    panel.Children.Clear();
                    panel.Children.AddRange(list.Select(make));
                    break;
            }
        };
    }

    /// <summary>A small button with a picture.</summary>
    public static Button Small(string icon, string name, Action run)
    {
        var button = new Button { Classes = { "icon", "small" }, Content = new Icon { Kind = icon, Size = 14 }, VerticalAlignment = VerticalAlignment.Center };
        ToolTip.SetTip(button, name);
        AutomationProperties.SetName(button, name);
        button.Click += (_, _) => run();
        return button;
    }
}

/// <summary>A component: its name, which opens and closes it, and its values.</summary>
internal sealed class ComponentCard : Border
{
    public ComponentCard(ComponentViewModel component, InspectorViewModel model, ILongTextHost longText)
    {
        var chevron = new Icon { Kind = "Down", Size = 12 };
        var title = new TextBlock { FontWeight = FontWeight.SemiBold };
        var off = new TextBlock { Classes = { "quiet" }, Text = Words.Get("Inspector.Off"), VerticalAlignment = VerticalAlignment.Center };
        var head = new Button
        {
            Classes = { "row" },
            Content = new StackPanel
            {
                Orientation = Orientation.Horizontal,
                Spacing = 8,
                Children = { chevron, new Icon { Kind = component.Icon, Size = 14 }, title, off },
            },
        };
        head.Click += (_, _) => component.Toggle();
        var bar = new DockPanel();
        if (component.IsPart)
        {
            Button? more = null;
            more = Rows.Small("More", $"{component.Title}: {Words.Get("Action.menu")}", () => OfferMenu.Show(more!, component.Offers(), model.KeysOf));
            DockPanel.SetDock(more, Dock.Right);
            bar.Children.Add(more);
        }
        bar.Children.Add(head);
        var fields = new StackPanel { Margin = new Thickness(6, 0, 6, 8) };
        Rows.Follow(component.Fields, fields, field => new FieldView(field, model.KeysOf, longText));
        void Show()
        {
            title.Text = component.Title;
            AutomationProperties.SetName(head, component.Title);
            chevron.Kind = component.IsOpen ? "Down" : "Chev";
            AutomationProperties.SetItemStatus(head, Words.Get(component.IsOpen ? "Panel.Opened" : "Panel.Closed"));
            (fields.IsVisible, off.IsVisible) = (component.IsOpen, !component.IsEnabled);
            fields.Opacity = component.IsEnabled ? 1 : 0.6;
        }
        component.PropertyChanged += (_, _) => Show();
        Show();
        Padding = new Thickness(6, 4);
        BorderThickness = new Thickness(0, 0, 0, 1);
        this[!BorderBrushProperty] = new DynamicResourceExtension("Rowl.LineThin");
        Child = new StackPanel { Children = { bar, fields } };
    }
}

/// <summary>One value with its name and what is wrong with it.</summary>
public sealed class FieldView : UserControl
{
    private const double Indent = 12;

    /// <summary>How wide a panel has to be for names beside their values.</summary>
    private const double Wide = 260;

    internal FieldViewModel Field { get; }

    public FieldView(FieldViewModel field, Func<string, string> keysOf, ILongTextHost longText)
    {
        Field = field;
        Margin = new Thickness(6 + (field.Depth * Indent), 3, 6, 3);
        if (field.IsHeading)
        {
            Content = Heading(field, keysOf);
            return;
        }
        var name = new TextBlock { Text = field.Label, Classes = { "quiet" }, TextWrapping = TextWrapping.Wrap, VerticalAlignment = VerticalAlignment.Center };
        ToolTip.SetTip(name, field.Label);
        var reset = Rows.Small("Undo", $"{field.Name}: {Words.Get("Inspector.Reset")}", field.Reset);
        Follow(field, nameof(field.CanReset), () => reset.IsVisible = field.CanReset);
        var editor = Editor(field, longText);
        AutomationProperties.SetName(editor, field.Name);
        var mistake = new TextBlock { Classes = { "mistake" }, TextWrapping = TextWrapping.Wrap };
        AutomationProperties.SetLiveSetting(mistake, AutomationLiveSetting.Polite);
        Follow(field, nameof(field.Error), () => (mistake.Text, mistake.IsVisible) = (field.Error, field.Error is not null));

        // Its place stays empty, so that all values stand below each other.
        var tail = new StackPanel { Orientation = Orientation.Horizontal, Children = { new Panel { Width = 28, Children = { reset } } } };
        if (field.IsItem)
        {
            tail.Children.Add(More(field, keysOf));
        }
        DockPanel.SetDock(tail, Dock.Right);
        if (field.Kind is FieldKind.LongText or FieldKind.Json)
        {
            Content = new StackPanel { Spacing = 3, Children = { new DockPanel { Children = { tail, name } }, editor, mistake } };
            return;
        }
        // Beside each other when there is room, and below each other in a small panel.
        Grid.SetColumn(editor, 1);
        var row = new Grid { ColumnDefinitions = new ColumnDefinitions("2*,3*"), RowDefinitions = new RowDefinitions("Auto,Auto"), Children = { name, editor } };
        name.Margin = new Thickness(0, 0, 8, 0);
        SizeChanged += (_, size) =>
        {
            var beside = size.NewSize.Width >= Wide;
            Grid.SetColumn(editor, beside ? 1 : 0);
            Grid.SetRow(editor, beside ? 0 : 1);
            Grid.SetColumnSpan(editor, beside ? 1 : 2);
            Grid.SetColumnSpan(name, beside ? 1 : 2);
        };
        Content = new StackPanel { Spacing = 2, Children = { new DockPanel { Children = { tail, row } }, mistake } };
    }

    private static Button More(FieldViewModel field, Func<string, string> keysOf)
    {
        Button? more = null;
        more = Rows.Small("More", $"{field.Name}: {Words.Get("Action.menu")}", () => OfferMenu.Show(more!, field.Offers(), keysOf));
        return more;
    }

    private static StackPanel Heading(FieldViewModel field, Func<string, string> keysOf)
    {
        var chevron = new Icon { Kind = "Down", Size = 11 };
        var name = new TextBlock { Text = field.Label, FontWeight = FontWeight.Medium, VerticalAlignment = VerticalAlignment.Center };
        var summary = new TextBlock { Classes = { "quiet" }, TextTrimming = TextTrimming.CharacterEllipsis, VerticalAlignment = VerticalAlignment.Center };
        var head = new Button { Classes = { "row" }, Content = new DockPanel { HorizontalSpacing = 7, Children = { chevron, name, summary } } };
        AutomationProperties.SetName(head, field.Name);
        head.Click += (_, _) => field.Toggle();
        var tail = new StackPanel { Orientation = Orientation.Horizontal };
        if (field.IsList)
        {
            tail.Children.Add(Rows.Small("Plus", Words.Get("Inspector.AddItem", field.Name), field.Add));
        }
        if (field.IsItem)
        {
            tail.Children.Add(More(field, keysOf));
        }
        DockPanel.SetDock(tail, Dock.Right);
        var all = new Button { Classes = { "ghost" }, HorizontalAlignment = HorizontalAlignment.Left };
        all.Click += (_, _) => field.ShowAll();
        Follow(field, nameof(field.IsOpen), () =>
        {
            chevron.Kind = field.IsOpen ? "Down" : "Chev";
            AutomationProperties.SetItemStatus(head, Words.Get(field.IsOpen ? "Panel.Opened" : "Panel.Closed"));
        });
        Follow(field, nameof(field.Summary), () => summary.Text = field.Summary);
        Follow(field, nameof(field.HasMore), () => (all.IsVisible, all.Content) = (field.HasMore, Words.Get("Inspector.ShowAll", field.Summary)));
        return new StackPanel { Children = { new DockPanel { Children = { tail, head } }, all } };
    }

    /// <summary>One line, or the beginning of many.</summary>
    internal static TextBox Box(FieldViewModel field)
    {
        // The project has its own steps to take back; two kinds of them would fight each other.
        var box = new TextBox { IsUndoEnabled = false };
        Bind(box, field, nameof(field.Text), () => field.Text, text => field.Text = text);
        return box;
    }

    private static void Bind(TextBox box, FieldViewModel field, string property, Func<string> get, Action<string> set)
    {
        var shown = get();
        box.Text = shown;
        // A box tells a little later what was written in it; nothing may take its place before that.
        void Catch()
        {
            var now = box.Text ?? "";
            if (now != shown)
            {
                shown = now;
                set(now);
            }
        }
        Follow(field, property, () =>
        {
            if (shown != get())
            {
                box.Text = shown = get();
            }
        });
        field.Changing += Catch;
        box.TextChanged += (_, _) => Catch();
        box.LostFocus += (_, _) =>
        {
            Catch();
            field.Leave();
        };
    }

    private static Control Editor(FieldViewModel field, ILongTextHost longText)
    {
        switch (field.Kind)
        {
            case FieldKind.LongText:
                // Every platform has its own way of writing, and all of them stand in the same frame.
                var text = longText.Create(field);
                AutomationProperties.SetName(text, field.Name);
                return new Border { Classes = { "field" }, Child = text };
            case FieldKind.Json:
                var json = Box(field);
                (json.AcceptsReturn, json.TextWrapping, json.FontFamily) = (true, TextWrapping.Wrap, FontFamily.Parse("monospace"));
                return json;
            case FieldKind.Switch:
                var mark = new ToggleButton { HorizontalAlignment = HorizontalAlignment.Left, Margin = new Thickness(-14, 0, 0, 0) };
                mark[!ThemeProperty] = new DynamicResourceExtension("Rowl.Switch");
                Follow(field, nameof(field.IsOn), () => mark.IsChecked = field.IsOn);
                mark.IsCheckedChanged += (_, _) => field.IsOn = mark.IsChecked == true;
                return mark;
            case FieldKind.Choice:
                var list = new ComboBox { HorizontalAlignment = HorizontalAlignment.Stretch, PlaceholderText = Words.Get("Inspector.Usual") };
                Follow(field, nameof(field.Choices), () =>
                {
                    list.ItemsSource = field.Choices;
                    list.SelectedItem = field.Choices.FirstOrDefault(one => one.Value == field.Text);
                });
                Follow(field, nameof(field.Text), () => list.SelectedItem = field.Choices.FirstOrDefault(one => one.Value == field.Text));
                list.SelectionChanged += (_, _) => field.Text = (list.SelectedItem as FieldChoice)?.Value ?? field.Text;
                return list;
            case FieldKind.Pair:
                var (one, other) = (Box(field), new TextBox { IsUndoEnabled = false });
                Bind(other, field, nameof(field.Second), () => field.Second, text => field.Second = text);
                AutomationProperties.SetName(one, $"{field.Name} X");
                AutomationProperties.SetName(other, $"{field.Name} Y");
                Grid.SetColumn(other, 2);
                return new Grid { ColumnDefinitions = new ColumnDefinitions("*,6,*"), Children = { one, other } };
            case FieldKind.Color:
                var color = new ColorBox { Label = field.Name };
                Follow(field, nameof(field.Text), () =>
                {
                    color.Color = Core.Theme.Rgba.Parse(field.Text) ?? color.Color;
                    // One that is not written is not seen as if it were.
                    color.Opacity = field.IsOptional && field.Text.Length == 0 ? 0.45 : 1;
                });
                color.PropertyChanged += (_, what) =>
                {
                    if (what.Property == ColorBox.ColorProperty && Core.Theme.Rgba.Parse(field.Text) != color.Color)
                    {
                        field.Text = color.Color.ToString();
                    }
                };
                color.LostFocus += (_, _) => field.Leave();
                return color;
            case FieldKind.Pick:
                return Picker(field);
            case FieldKind.Number when field is { Min: { } least, Max: { } most }:
                var (slider, number) = (new Slider { Minimum = least, Maximum = most, SmallChange = (most - least) / 100, LargeChange = (most - least) / 10 }, Box(field));
                var showing = false;
                Follow(field, nameof(field.Text), () =>
                {
                    if (double.TryParse(field.Text.Replace(',', '.'), System.Globalization.CultureInfo.InvariantCulture, out var now) && double.IsFinite(now) && Math.Abs(now - slider.Value) > (most - least) / 1000)
                    {
                        // Only what somebody does with it is written.
                        showing = true;
                        slider.Value = now;
                        showing = false;
                    }
                });
                slider.PropertyChanged += (_, what) =>
                {
                    if (what.Property == Slider.ValueProperty && !showing && slider.IsKeyboardFocusWithin)
                    {
                        field.Text = Math.Round(slider.Value, 2).ToString(System.Globalization.CultureInfo.InvariantCulture);
                    }
                };
                slider.LostFocus += (_, _) => field.Leave();
                AutomationProperties.SetName(slider, field.Name);
                AutomationProperties.SetName(number, field.Name);
                (number.Width, number.MinWidth, number.VerticalAlignment) = (58, 0, VerticalAlignment.Center);
                DockPanel.SetDock(number, Dock.Right);
                return new DockPanel { HorizontalSpacing = 8, Children = { number, slider } };
            case FieldKind.Text when field.IsCondition:
                return new ConditionBox(field.AsCondition(), field.Name, Box(field));
            default:
                var line = Box(field);
                line.PlaceholderText = field.IsOptional && field.Kind != FieldKind.Text ? Words.Get("Inspector.Usual") : null;
                return line;
        }
    }

    private static DockPanel Picker(FieldViewModel field)
    {
        var text = new TextBlock { TextTrimming = TextTrimming.CharacterEllipsis };
        var pick = new Button { Content = text, HorizontalAlignment = HorizontalAlignment.Stretch, HorizontalContentAlignment = HorizontalAlignment.Left };
        pick.Click += (_, _) => field.Pick();
        var clear = Rows.Small("Close", $"{field.Name}: {Words.Get("Inspector.Clear")}", field.Clear);
        DockPanel.SetDock(clear, Dock.Right);
        Follow(field, nameof(field.Summary), () =>
        {
            var isEmpty = field.Summary.Length == 0;
            text.Text = isEmpty ? Words.Get("Inspector.Pick") : field.Summary;
            text.Classes.Set("quiet", isEmpty);
            clear.IsVisible = !isEmpty;
            AutomationProperties.SetName(pick, $"{field.Name}: {text.Text}");
            // Of a file it is good to see where it is; the id of something says nothing to anybody.
            ToolTip.SetTip(pick, isEmpty ? null : field.Text.StartsWith("asset:", StringComparison.Ordinal) ? field.Text : field.Summary);
        });
        var row = new DockPanel { HorizontalSpacing = 6, Children = { clear } };
        if (field.Takes() is { } kind)
        {
            if (kind == "image")
            {
                var thumb = new Thumb(null, "Image") { Width = 40, Height = 30 };
                DockPanel.SetDock(thumb, Dock.Left);
                row.Children.Add(thumb);
                Follow(field, nameof(field.Text), () => (thumb.IsVisible, thumb.File) = (field.Picture is not null, field.Picture));
            }
            if (kind == "audio")
            {
                var hear = new HearButton(() => field.Sound);
                DockPanel.SetDock(hear, Dock.Left);
                row.Children.Add(hear);
                Follow(field, nameof(field.Text), hear.Refresh);
            }
            Carried.Accept(row, _ => true, tiles => tiles is [var one] && field.Takes(one.Kind), (_, tiles) => field.Take(tiles[0].Asset), _ => paths => field.TakeFileAsync(paths[0]));
        }
        row.Children.Add(pick);
        return row;
    }

    /// <summary>Now and whenever it changes. The model does not live longer than its view.</summary>
    private static void Follow(FieldViewModel field, string property, Action show)
    {
        show();
        field.PropertyChanged += (object? _, PropertyChangedEventArgs what) =>
        {
            if (what.PropertyName == property)
            {
                show();
            }
        };
    }
}
