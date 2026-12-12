using Avalonia;
using Avalonia.Controls;
using Avalonia.Layout;
using Avalonia.Media;

namespace EditorMobile;

/// <summary>Selectable list rows shared by the phone sheet/lists and tablet panes.</summary>
public static class RowBuilders
{
    public static Button ObjectRow(EditorState state, SceneObject obj)
    {
        var selected = state.Selected?.Object == obj;
        var types = string.Join(" · ", obj.Components.Select(c => c.Type.Replace("rowl.", "")));
        var button = Ui.TouchButton("", () =>
            state.Select(new Selection(SelectionKind.Object, Object: obj),
                $"Nesne seçildi: {obj.Name} ({state.CurrentScene.Title})"), selected);
        button.Content = new StackPanel
        {
            Spacing = 2,
            Children =
            {
                new TextBlock { Text = obj.Name + (obj.Active ? "" : " (kapalı)"), FontSize = 15, FontWeight = FontWeight.Bold },
                new TextBlock { Text = types, FontSize = 13, Foreground = Ui.MutedBrush, TextWrapping = TextWrapping.Wrap },
            },
        };
        return button;
    }

    public static Button LineRow(EditorState state, DialogueLine line, int index)
    {
        var selected = state.Selected?.Line == line;
        var button = Ui.TouchButton("", () =>
            state.Select(new Selection(SelectionKind.Dialogue, Line: line),
                $"Satır seçildi: {line.Speaker} ({line.Scene.Title})"), selected);
        button.Content = new StackPanel
        {
            Spacing = 2,
            Children =
            {
                new TextBlock { Text = $"{index + 1}. {line.Speaker}", FontSize = 15, FontWeight = FontWeight.Bold },
                new TextBlock { Text = line.Text, FontSize = 14, TextWrapping = TextWrapping.Wrap, MaxLines = 3 },
            },
        };
        return button;
    }

    public static Button ChoiceRow(EditorState state, ChoiceOption choice, int index)
    {
        var selected = state.Selected?.Choice == choice;
        var target = state.SceneTitle(choice.To);
        var meta = $"Hedef: {target}"
            + (string.IsNullOrWhiteSpace(choice.When) ? "" : $" · Koşul: {choice.When}")
            + (string.IsNullOrWhiteSpace(choice.LockedHint) ? "" : $" · {choice.LockedHint}");
        var button = Ui.TouchButton("", () =>
            state.Select(new Selection(SelectionKind.Choice, Choice: choice),
                $"Seçim seçildi: {choice.Text} ({choice.Scene.Title})"), selected);
        button.Content = new StackPanel
        {
            Spacing = 2,
            Children =
            {
                new TextBlock { Text = $"{index + 1}. {choice.Text}", FontSize = 15, FontWeight = FontWeight.Bold },
                new TextBlock { Text = meta, FontSize = 13, Foreground = Ui.MutedBrush, TextWrapping = TextWrapping.Wrap },
            },
        };
        return button;
    }

    /// <summary>Plain (non-selectable) padded text row for assets/log/issues/history.</summary>
    public static Control TextRow(string text, bool muted = false)
    {
        var block = new TextBlock
        {
            Text = text,
            FontSize = muted ? 13 : 14,
            Foreground = muted ? Ui.MutedBrush : Brushes.White,
            TextWrapping = TextWrapping.Wrap,
            Margin = new Thickness(10, 8),
        };
        return new Border
        {
            BorderThickness = new Thickness(0, 0, 0, 1),
            BorderBrush = Ui.DividerBrush,
            Child = block,
        };
    }
}
