using Avalonia.Controls;
using Avalonia.Layout;
using Avalonia.Media;
using EditorDockSpike.Bench;

namespace EditorDockSpike.Views;

/// <summary>SceneInspectorView'un sade kopyası: katlanır bölümlerde alan/değer satırları.</summary>
public sealed class InspectorView : ScrollViewer
{
    public InspectorView()
    {
        ViewCounters.RecordConstructed("inspector");
        var root = new StackPanel { Margin = new(8), Spacing = 6 };
        root.Children.Add(new TextBlock { Text = "Sahne 1.1 › Diyalog 3", FontWeight = FontWeight.SemiBold, FontSize = 15 });
        root.Children.Add(Section("Genel", Row("Ad", new TextBox { Text = "Diyalog 3" }), Row("Tür", Combo("Diyalog", "Seçim", "Geçiş")), Row("Etkin", new CheckBox { IsChecked = true })));
        root.Children.Add(Section("Konuşma", Row("Konuşan", Combo("Ayla", "Deniz", "Anlatıcı")), Row("Metin", new TextBox { Text = "Merhaba!", AcceptsReturn = true, Height = 64 }), Row("Hız", new Slider { Minimum = 0, Maximum = 100, Value = 40 })));
        root.Children.Add(Section("Dönüşüm", Row("X", new NumericUpDown { Value = 120 }), Row("Y", new NumericUpDown { Value = 340 }), Row("Ölçek", new Slider { Minimum = 0.1, Maximum = 3, Value = 1 })));
        root.Children.Add(Section("Görünüm", Row("Renk", new ColorBox()), Row("Saydamlık", new Slider { Minimum = 0, Maximum = 1, Value = 1 }), Row("Katman", new NumericUpDown { Value = 2 })));
        Content = root;
    }

    private static Expander Section(string title, params Control[] rows)
    {
        var body = new StackPanel { Spacing = 4 };
        foreach (var r in rows) body.Children.Add(r);
        return new Expander { Header = title, IsExpanded = true, HorizontalAlignment = HorizontalAlignment.Stretch, Content = body };
    }

    private static Grid Row(string label, Control editor)
    {
        var g = new Grid { ColumnDefinitions = new ColumnDefinitions("96,*") };
        g.Children.Add(new TextBlock { Text = label, VerticalAlignment = VerticalAlignment.Center, Opacity = 0.75 });
        Grid.SetColumn(editor, 1);
        g.Children.Add(editor);
        return g;
    }

    private static ComboBox Combo(params string[] items) => new() { ItemsSource = items, SelectedIndex = 0, HorizontalAlignment = HorizontalAlignment.Stretch };

    private sealed class ColorBox : Border
    {
        public ColorBox() { Height = 22; CornerRadius = new(3); Background = new SolidColorBrush(Color.Parse("#4F8CFF")); }
    }
}
