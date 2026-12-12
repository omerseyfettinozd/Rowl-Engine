using System.Collections.Generic;
using System.Linq;
using Avalonia.Controls;
using Avalonia.Controls.Templates;
using Avalonia.Layout;
using EditorDockSpike.Bench;

namespace EditorDockSpike.Views;

/// <summary>NodeHierarchyView'un sade kopyası: bölüm → sahne → düğüm ağacı, üstte arama kutusu.</summary>
public sealed class HierarchyView : DockPanel
{
    public sealed record Item(string Kind, string Name, IReadOnlyList<Item> Children);

    public HierarchyView()
    {
        ViewCounters.RecordConstructed("hierarchy");
        var search = new TextBox { PlaceholderText = "Ara…", Margin = new(6) };
        SetDock(search, Avalonia.Controls.Dock.Top);
        var tree = new TreeView
        {
            ItemsSource = Build(),
            ItemTemplate = new FuncTreeDataTemplate<Item>(
                (i, _) => new StackPanel
                {
                    Orientation = Orientation.Horizontal,
                    Spacing = 6,
                    Children =
                    {
                        new TextBlock { Text = i.Kind, Opacity = 0.6, Width = 64 },
                        new TextBlock { Text = i.Name },
                    },
                },
                i => i.Children),
        };
        Children.Add(search);
        Children.Add(tree);
    }

    private static List<Item> Build() =>
        Enumerable.Range(1, 6).Select(c => new Item("Bölüm", $"Bölüm {c}",
            Enumerable.Range(1, 5).Select(s => new Item("Sahne", $"Sahne {c}.{s}",
                Enumerable.Range(1, 10).Select(n => new Item(Kinds[n % Kinds.Length], $"{Kinds[n % Kinds.Length]} {n}", [])).ToList())).ToList())).ToList();

    private static readonly string[] Kinds = { "Diyalog", "Seçim", "Arka plan", "Karakter", "Ses", "Geçiş" };
}
