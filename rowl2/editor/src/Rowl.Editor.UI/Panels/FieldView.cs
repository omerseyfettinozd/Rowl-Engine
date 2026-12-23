// SPDX-License-Identifier: FSL-1.1-MIT
using System.ComponentModel;
using Avalonia;
using Avalonia.Automation;
using Avalonia.Controls;
using Avalonia.Media;
using Rowl.Editor.Core;
using Rowl.Editor.Core.ViewModels;

namespace Rowl.Editor.UI.Panels;

/// <summary>One value with its name and what is wrong with it.</summary>
public sealed class FieldView : UserControl
{
    private const double Indent = 12;

    public FieldView(FieldViewModel field, ILongTextHost longText)
    {
        var name = new TextBlock { Text = field.Label, TextWrapping = TextWrapping.Wrap };
        var rows = new StackPanel { Spacing = 2, Margin = new Thickness(field.Depth * Indent, 4, 0, 0) };
        rows.Children.Add(name);
        Content = rows;
        if (field.IsHeading)
        {
            name.FontWeight = FontWeight.SemiBold;
            return;
        }
        name.Classes.Add("quiet");
        var editor = Editor(field, longText);
        AutomationProperties.SetName(editor, field.Label);
        rows.Children.Add(editor);
        var mistake = new TextBlock { Classes = { "mistake" }, TextWrapping = TextWrapping.Wrap };
        rows.Children.Add(mistake);
        Follow(field, nameof(field.Error), () => (mistake.Text, mistake.IsVisible) = (field.Error, field.Error is not null));
    }

    /// <summary>One line, or the beginning of many.</summary>
    internal static TextBox Box(FieldViewModel field)
    {
        // The project has its own steps to take back; two kinds of them would fight each other.
        var box = new TextBox { IsUndoEnabled = false };
        Follow(field, nameof(field.Text), () =>
        {
            if (box.Text != field.Text)
            {
                box.Text = field.Text;
            }
        });
        box.TextChanged += (_, _) => field.Text = box.Text ?? "";
        box.LostFocus += (_, _) => field.Leave();
        return box;
    }

    private static Control Editor(FieldViewModel field, ILongTextHost longText)
    {
        switch (field.Kind)
        {
            case FieldKind.LongText:
                return longText.Create(field);
            case FieldKind.Switch:
                var mark = new CheckBox();
                Follow(field, nameof(field.IsOn), () => mark.IsChecked = field.IsOn);
                mark.IsCheckedChanged += (_, _) => field.IsOn = mark.IsChecked == true;
                return mark;
            case FieldKind.Choice:
                var list = new ComboBox { ItemsSource = field.Choices };
                Follow(field, nameof(field.Text), () => list.SelectedItem = field.Text);
                list.SelectionChanged += (_, _) => field.Text = list.SelectedItem as string ?? field.Text;
                return list;
            case FieldKind.ReadOnly:
                var value = new TextBlock { TextTrimming = TextTrimming.CharacterEllipsis };
                ToolTip.SetTip(value, Words.Get("Inspector.ReadOnly"));
                Follow(field, nameof(field.Text), () => value.Text = field.Text.Length == 0 ? "—" : field.Text);
                return value;
            default:
                return Box(field);
        }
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
