using Avalonia;
using Avalonia.Controls;
using Avalonia.Layout;

namespace EditorMobile;

/// <summary>
/// Inspector fields for the current selection. Used inside the phone bottom
/// sheet and in the tablet right pane. "Uygula" writes back to the in-memory
/// sample data only; nothing touches disk.
/// </summary>
public static class InspectorView
{
    public static Control Build(EditorState state, Action onClose)
    {
        var panel = new StackPanel { Spacing = 6 };
        panel.Children.Add(Ui.Header("Denetçi"));
        if (state.Selected is null)
        {
            panel.Children.Add(Ui.Muted(
                "Bir diyalog satırı, seçenek ya da nesne seçin. Telefonda seçim bu sayfayı yarı açar."));
            return panel;
        }

        panel.Children.Add(Ui.Muted(state.Selected.Title));
        switch (state.Selected.Kind)
        {
            case SelectionKind.Dialogue:
                BuildDialogue(state, state.Selected.Line!, panel, onClose);
                break;
            case SelectionKind.Choice:
                BuildChoice(state, state.Selected.Choice!, panel, onClose);
                break;
            default:
                BuildObject(state, state.Selected.Object!, panel, onClose);
                break;
        }
        return panel;
    }

    private static (Button Apply, Button Back) Buttons(Action apply, Action back)
    {
        var applyButton = Ui.ActionButton("Uygula", apply);
        applyButton.MinWidth = 120;
        var backButton = Ui.ActionButton("Geri", back);
        backButton.MinWidth = 96;
        return (applyButton, backButton);
    }

    private static StackPanel ButtonRow(Button apply, Button back) => new()
    {
        Orientation = Orientation.Horizontal,
        Spacing = 8,
        Margin = new Thickness(0, 12, 0, 0),
        Children = { apply, back },
    };

    private static void BuildDialogue(EditorState state, DialogueLine line, StackPanel panel, Action onClose)
    {
        var speakers = state.Project.CharacterNames.ToList();
        if (!speakers.Contains(line.Speaker)) speakers.Insert(0, line.Speaker);
        var speakerBox = new ComboBox
        {
            ItemsSource = speakers,
            SelectedItem = line.Speaker,
            MinHeight = 48,
            HorizontalAlignment = HorizontalAlignment.Stretch,
        };
        var textBox = new TextBox
        {
            Text = line.Text,
            AcceptsReturn = true,
            TextWrapping = Avalonia.Media.TextWrapping.Wrap,
            MinHeight = 76,
            FontSize = 15,
        };
        (Button apply, Button back) = (null!, null!);
        (apply, back) = Buttons(() =>
        {
            line.Speaker = speakerBox.SelectedItem?.ToString() ?? line.Speaker;
            line.Text = textBox.Text ?? "";
            state.AddLog($"Denetçi uygulandı (satır): {line.Speaker}");
            state.AddHistory($"Satır düzenlendi: {line.Speaker} ({line.Scene.Title})");
            state.Notify();
        }, onClose);
        panel.Children.Add(Ui.FieldLabel("Konuşmacı"));
        panel.Children.Add(speakerBox);
        panel.Children.Add(Ui.FieldLabel("Metin"));
        panel.Children.Add(textBox);
        panel.Children.Add(ButtonRow(apply, back));
    }

    private static void BuildChoice(EditorState state, ChoiceOption choice, StackPanel panel, Action onClose)
    {
        var textBox = new TextBox { Text = choice.Text, MinHeight = 48, FontSize = 15 };
        var targets = state.Project.Scenes.Select(s => s.Title).ToList();
        var targetBox = new ComboBox
        {
            ItemsSource = targets,
            SelectedItem = state.SceneTitle(choice.To),
            MinHeight = 48,
            HorizontalAlignment = HorizontalAlignment.Stretch,
        };
        var whenBox = new TextBox { Text = choice.When ?? "", MinHeight = 48, FontSize = 15 };
        (Button apply, Button back) = Buttons(() =>
        {
            choice.Text = textBox.Text ?? "";
            var title = targetBox.SelectedItem?.ToString();
            var scene = state.Project.Scenes.FirstOrDefault(s => s.Title == title);
            if (scene is not null) choice.To = scene.Id;
            var when = whenBox.Text?.Trim();
            choice.When = string.IsNullOrWhiteSpace(when) ? null : when;
            state.AddLog($"Denetçi uygulandı (seçim): {choice.Text}");
            state.AddHistory($"Seçim düzenlendi: {choice.Text} ({choice.Scene.Title})");
            state.Notify();
        }, onClose);
        panel.Children.Add(Ui.FieldLabel("Seçenek metni"));
        panel.Children.Add(textBox);
        panel.Children.Add(Ui.FieldLabel("Hedef sahne"));
        panel.Children.Add(targetBox);
        panel.Children.Add(Ui.FieldLabel("Koşul (boş = her zaman)"));
        panel.Children.Add(whenBox);
        panel.Children.Add(ButtonRow(apply, back));
    }

    private static void BuildObject(EditorState state, SceneObject obj, StackPanel panel, Action onClose)
    {
        var nameBox = new TextBox { Text = obj.Name, MinHeight = 48, FontSize = 15 };
        var activeBox = new CheckBox
        {
            Content = "Etkin",
            IsChecked = obj.Active,
            MinHeight = 48,
            FontSize = 15,
        };
        (Button apply, Button back) = Buttons(() =>
        {
            obj.Name = nameBox.Text ?? obj.Name;
            obj.Active = activeBox.IsChecked == true;
            state.AddLog($"Denetçi uygulandı (nesne): {obj.Name}");
            state.AddHistory($"Nesne düzenlendi: {obj.Name} ({state.CurrentScene.Title})");
            state.Notify();
        }, onClose);
        panel.Children.Add(Ui.FieldLabel("Ad"));
        panel.Children.Add(nameBox);
        panel.Children.Add(activeBox);
        panel.Children.Add(Ui.FieldLabel($"Bileşenler ({obj.Components.Count})"));
        foreach (var component in obj.Components)
            panel.Children.Add(Ui.Body($"· {component.Type}"));
        panel.Children.Add(ButtonRow(apply, back));
    }
}
