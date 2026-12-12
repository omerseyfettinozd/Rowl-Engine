using Avalonia;
using Avalonia.Controls;
using Avalonia.Layout;
using Avalonia.Media;

namespace EditorMobile;

/// <summary>Plain Fluent building blocks shared by both shells.</summary>
public static class Ui
{
    public static readonly IBrush SelectedBrush = new SolidColorBrush(Color.Parse("#3A4A5C"));
    public static readonly IBrush CardBrush = new SolidColorBrush(Color.Parse("#262626"));
    public static readonly IBrush BarBrush = new SolidColorBrush(Color.Parse("#1B1B1B"));
    public static readonly IBrush SheetBrush = new SolidColorBrush(Color.Parse("#242424"));
    public static readonly IBrush MutedBrush = new SolidColorBrush(Color.Parse("#9E9E9E"));
    public static readonly IBrush DividerBrush = new SolidColorBrush(Color.Parse("#404040"));

    /// <summary>Touch target of at least 48dp (Draft A asks for 44 or more).</summary>
    public static Button TouchButton(string text, Action? onClick = null, bool selected = false)
    {
        var button = new Button
        {
            Content = text,
            MinHeight = 48,
            Padding = new Thickness(14, 8),
            HorizontalAlignment = HorizontalAlignment.Stretch,
            HorizontalContentAlignment = HorizontalAlignment.Left,
            VerticalContentAlignment = VerticalAlignment.Center,
            Background = selected ? SelectedBrush : Brushes.Transparent,
            BorderThickness = new Thickness(0, 0, 0, 1),
            BorderBrush = DividerBrush,
        };
        if (onClick is not null) button.Click += (_, _) => onClick();
        return button;
    }

    public static Button ActionButton(string text, Action? onClick = null, bool selected = false)
    {
        var button = TouchButton(text, onClick, selected);
        button.HorizontalAlignment = HorizontalAlignment.Stretch;
        button.HorizontalContentAlignment = HorizontalAlignment.Center;
        return button;
    }

    public static TextBlock Header(string text) => new()
    {
        Text = text,
        FontSize = 17,
        FontWeight = FontWeight.Bold,
        Margin = new Thickness(0, 10, 0, 4),
    };

    public static TextBlock Muted(string text) => new()
    {
        Text = text,
        FontSize = 13,
        Foreground = MutedBrush,
        TextWrapping = TextWrapping.Wrap,
    };

    public static TextBlock Body(string text) => new()
    {
        Text = text,
        FontSize = 14,
        TextWrapping = TextWrapping.Wrap,
    };

    public static TextBlock FieldLabel(string text) => new()
    {
        Text = text,
        FontSize = 13,
        Foreground = MutedBrush,
        Margin = new Thickness(0, 8, 0, 2),
    };

    public static Border PaneBorder(Control content) => new()
    {
        Background = CardBrush,
        Padding = new Thickness(10),
        ClipToBounds = true,
        Child = content,
    };

    public static void Fill(Panel panel, IEnumerable<Control> rows)
    {
        panel.Children.Clear();
        foreach (var row in rows) panel.Children.Add(row);
    }
}
