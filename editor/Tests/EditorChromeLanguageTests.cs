using System;
using System.Linq;
using Avalonia.Controls;
using Avalonia.LogicalTree;
using Avalonia.Threading;
using RowlEngine.Editor.ViewModels;
using RowlEngine.Editor.Views;
using RowlEngine.Editor.Views.Panels;

namespace RowlEngine.Editor
{
    /// <summary>
    /// Faz 5 Dilim 5 kilidi: üst krom Türkçe birliği (menü + sekme
    /// başlıkları ilk faz). KRİTİK: yalnızca görünen metin çevrilir —
    /// CommandParameter kimlikleri (ShowPanel yönlendirme) İngilizce kalır;
    /// aşırı-çeviri menüyü sessizce öldürür.
    /// </summary>
    internal static class EditorChromeLanguageTests
    {
        public static void Run(MainWindowViewModel mainVm)
        {
            if (Avalonia.Application.Current != null && !Dispatcher.UIThread.CheckAccess())
            {
                Dispatcher.UIThread.Invoke(() => Run(mainVm));
                return;
            }

            Console.WriteLine("\n[Test 39]: Chrome language lock (TR headers, EN command identifiers)...");
            var window = new MainWindow(mainVm);
            try
            {
                string[] expectedHeaders = new[]
                {
                    "Hiyerarşi", "Denetçi", "Konsol", "Varlıklar",
                    "Diyalog Geçmişi", "Kayıt Slotları", "Sorunlar",
                    "Düğüm kütüphanesi", "Lua editörü", "Varlık Mağazası"
                };
                string[] expectedIds = new[]
                {
                    "Hierarchy", "Inspector", "Log", "Assets",
                    "Backlog", "SaveSlots", "ProjectIssues", "Library", "Lua", "Store"
                };

                var windowsMenu = window.FindControl<MenuItem>("WindowsMenu")
                    ?? throw new Exception("WindowsMenu not found");
                var items = windowsMenu.Items.OfType<MenuItem>().ToArray();
                string[] headers = items.Select(m => m.Header as string ?? string.Empty).ToArray();
                if (!headers.SequenceEqual(expectedHeaders))
                    throw new Exception($"Menu headers diverged: [{string.Join(", ", headers)}]");
                // Aşırı-çeviri koruması: kimlikler İngilizce kalmalı.
                string[] ids = items.Select(m => m.CommandParameter as string ?? string.Empty).ToArray();
                if (!ids.SequenceEqual(expectedIds))
                    throw new Exception($"Menu command identifiers must stay English: [{string.Join(", ", ids)}]");

                // Sekme başlıkları menüyle aynı sözlük (tek şerit:
                // Varlıklar ilk sekme — 5 sekme).
                string[] tabs = window.GetLogicalDescendants().OfType<TabItem>()
                    .Select(t => t.Header as string ?? string.Empty)
                    .Where(h => expectedHeaders.Contains(h) || h == "Log" || h == "Console" || h == "Assets"
                        || h == "Backlog" || h == "Save Slots" || h == "Issues")
                    .ToArray();
                string[] expectedTabs = new[]
                {
                    "Varlıklar", "Konsol", "Diyalog Geçmişi", "Kayıt Slotları", "Sorunlar"
                };
                if (!tabs.SequenceEqual(expectedTabs))
                    throw new Exception($"Tab headers diverged: [{string.Join(", ", tabs)}]");

                // Bölünmüş-ekran düğmesi + Reset eylemi Türkçe.
                string split = mainVm.SplitScreenButtonText;
                if (split != "Bölünmüş Ekran"
                    && !(split.StartsWith("Bölünmüş: ", StringComparison.Ordinal)
                         && (split.EndsWith("H", StringComparison.Ordinal) || split.EndsWith("V", StringComparison.Ordinal))))
                    throw new Exception($"Split button not Turkish: '{split}'.");
                var graphView = window.GetLogicalDescendants()
                    .OfType<NodeGraphView>().FirstOrDefault()
                    ?? throw new Exception("NodeGraphView not found");
                var reset = graphView.FindControl<Button>("ResetViewButton")
                    ?? throw new Exception("ResetViewButton not found");
                if ((reset.Content as string) != "Görünümü Sıfırla (0,0)")
                    throw new Exception($"Reset button diverged: '{reset.Content}'.");

                // Denetçi panel başlığı.
                var inspector = window.GetLogicalDescendants()
                    .OfType<NodeInspectorView>().FirstOrDefault()
                    ?? throw new Exception("NodeInspectorView not found");
                var titles = inspector.GetLogicalDescendants().OfType<TextBlock>()
                    .Select(t => t.Text ?? string.Empty).ToArray();
                if (!titles.Contains("Denetçi") || titles.Any(t => t == "Inspector"))
                    throw new Exception("Inspector panel title diverged.");

                // Faz 2b (K7): canlı dil değişimi — yeniden başlatmadan menü
                // başlıkları İngilizceye döner; kimlikler (CommandParameter) aynı kalır.
                var strings = RowlEngine.Editor.Services.Strings.EditorStrings.Instance;
                strings.SetLanguage("en");
                try
                {
                    string[] english = windowsMenu.Items.OfType<MenuItem>()
                        .Select(m => m.Header as string ?? string.Empty).ToArray();
                    string[] expectedEnglish = new[]
                    {
                        "Hierarchy", "Inspector", "Console", "Assets",
                        "Dialogue History", "Save Slots", "Issues",
                        "Node library", "Lua editor", "Assets Store"
                    };
                    if (!english.SequenceEqual(expectedEnglish))
                        throw new Exception($"Live language switch failed: [{string.Join(", ", english)}]");
                    string[] idsAfter = windowsMenu.Items.OfType<MenuItem>()
                        .Select(m => m.CommandParameter as string ?? string.Empty).ToArray();
                    if (!idsAfter.SequenceEqual(expectedIds))
                        throw new Exception("Language switch changed command identifiers.");
                }
                finally
                {
                    strings.SetLanguage("tr");
                }
                if (!windowsMenu.Items.OfType<MenuItem>().Select(m => m.Header as string).SequenceEqual(expectedHeaders))
                    throw new Exception("Switching back to Turkish did not restore the menu headers.");
            }
            finally
            {
                window.Close();
            }
            Console.WriteLine("  [PASS] Turkish top chrome with English command identifiers verified");
        }
    }
}
