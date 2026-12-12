using Avalonia;
using Avalonia.Controls;
using Avalonia.Layout;
using Avalonia.Media;

namespace EditorMobile;

/// <summary>
/// Scene preview: embedded background image with a dialogue strip at the
/// bottom. On the phone this is the primary panel of the Sahne tab; on the
/// tablet it sits in the center scene pane. Display only — no native view.
/// </summary>
public static class ScenePreview
{
    public static Control Build(EditorState state, double height)
    {
        var scene = state.CurrentScene;
        var player = state.Player;
        var line = ReferenceEquals(player.Scene, scene) ? player.Current : null;
        line ??= scene.Lines.FirstOrDefault();

        var strip = new StackPanel
        {
            Spacing = 2,
            Children =
            {
                new TextBlock
                {
                    Text = line is null ? "" : line.Speaker.ToUpperInvariant(),
                    FontSize = 13,
                    FontWeight = FontWeight.Bold,
                    Foreground = Brushes.White,
                },
                new TextBlock
                {
                    Text = line?.Text ?? "Bu sahnede diyalog satırı yok.",
                    FontSize = 15,
                    Foreground = Brushes.White,
                    TextWrapping = TextWrapping.Wrap,
                },
            },
        };

        var grid = new Grid { Height = height, Background = new SolidColorBrush(Color.Parse("#141414")) };
        var image = new Image
        {
            Source = state.BitmapFor(scene.BackgroundImage),
            Stretch = Stretch.UniformToFill,
            HorizontalAlignment = HorizontalAlignment.Stretch,
            VerticalAlignment = VerticalAlignment.Stretch,
        };
        grid.Children.Add(image);
        grid.Children.Add(new Border
        {
            HorizontalAlignment = HorizontalAlignment.Left,
            VerticalAlignment = VerticalAlignment.Top,
            Margin = new Thickness(8),
            Padding = new Thickness(8, 4),
            CornerRadius = new CornerRadius(4),
            Background = new SolidColorBrush(Color.Parse("#AA000000")),
            Child = new TextBlock { Text = scene.Title, FontSize = 13, Foreground = Brushes.White },
        });
        grid.Children.Add(new Border
        {
            VerticalAlignment = VerticalAlignment.Bottom,
            Padding = new Thickness(12, 8),
            Background = new SolidColorBrush(Color.Parse("#D9000000")),
            Child = strip,
        });
        return grid;
    }
}
