using System.Linq;
using Avalonia.Controls;
using Avalonia.Media;
using EditorDockSpike.Bench;

namespace EditorDockSpike.Views;

/// <summary>OutputLogView'un sade kopyası: kaydırılabilir günlük satırları.</summary>
public sealed class LogView : ListBox
{
    public LogView()
    {
        ViewCounters.RecordConstructed("log");
        FontFamily = new FontFamily("monospace");
        ItemsSource = Enumerable.Range(1, 400).Select(i => $"[{i:0000}] {(i % 7 == 0 ? "UYARI" : "bilgi")}: sahne {i % 30} yüklendi, {i * 3 % 97} düğüm").ToList();
    }
}
