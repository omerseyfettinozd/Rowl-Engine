// SPDX-License-Identifier: FSL-1.1-MIT
using System.Globalization;
using Avalonia.Automation;
using Avalonia.Controls;
using Avalonia.Media;
using Rowl.Editor.Core;
using Rowl.Editor.Core.Panels;
using Rowl.Editor.Core.Services;
using Rowl.Editor.UI.Plugins;

namespace WordCount;

/// <summary>Here the plugin begins.</summary>
public sealed class Plugin : IEditorPlugin
{
    public void Start(IPluginHost host)
    {
        ArgumentNullException.ThrowIfNull(host);
        host.AddPanel("words", () => In("Word count", "Kelime sayacı"), "Puzzle", services => new WordsView(services));
        host.AddCommand("tell", () => In("Count the words of the story", "Hikâyenin kelimelerini say"), "Ctrl+Alt+Shift+W", async services =>
        {
            var scenes = await Counter.CountAsync(services.Project);
            host.Tell(Counter.InWords(scenes.Sum(one => one.Words)));
        });
    }

    internal static string In(string english, string turkish) => Words.Language == "tr" ? turkish : english;
}

internal sealed record SceneWords(string Scene, string Title, int Words);

internal static class Counter
{
    /// <summary>Most people read about this many in a minute.</summary>
    private const int PerMinute = 200;

    public static async Task<IReadOnlyList<SceneWords>> CountAsync(IProject project)
    {
        // What the author wrote stands beside every translation, whatever the language is.
        var texts = await project.TranslationsAsync("en");
        return [.. texts.Where(one => one.Scene is not null).GroupBy(one => one.Scene!)
            .Select(one => new SceneWords(one.Key, one.First().Place, one.Sum(text => Count(text.Own))))];
    }

    private static int Count(string text) => text.Split((char[]?)null, StringSplitOptions.RemoveEmptyEntries).Length;

    public static string InWords(int words)
    {
        var minutes = Math.Ceiling((double)words / PerMinute);
        return Plugin.In($"{words:N0} words, about {minutes:N0} min", $"{words:N0} kelime, yaklaşık {minutes:N0} dk");
    }
}

/// <summary>A list that is always right: it counts again when the project has changed.</summary>
internal sealed class WordsView : DockPanel, IDisposable
{
    private readonly IEditorServices services;
    private readonly IDisposable listening;
    private readonly TextBlock all = new() { Margin = new(12, 8), FontWeight = FontWeight.Medium };
    private readonly ListBox scenes = new();
    private bool isCounting;
    private bool isOld;

    public WordsView(IEditorServices services)
    {
        this.services = services;
        SetDock(all, Dock.Top);
        AutomationProperties.SetName(scenes, Plugin.In("Scenes", "Sahneler"));
        Children.Add(all);
        Children.Add(scenes);
        scenes.SelectionChanged += (_, _) =>
        {
            if (scenes.SelectedItem is ListBoxItem { Tag: string scene })
            {
                services.Selection.SelectScene(scene);
            }
        };
        listening = services.Events.Subscribe<ProjectChanged>(_ => Count());
        Count();
    }

    public void Dispose() => listening.Dispose();

    private async void Count()
    {
        isOld = true;
        if (isCounting)
        {
            return;
        }
        isCounting = true;
        try
        {
            while (isOld)
            {
                isOld = false;
                Show(await Counter.CountAsync(services.Project));
            }
        }
        finally
        {
            isCounting = false;
        }
    }

    private void Show(IReadOnlyList<SceneWords> now)
    {
        all.Text = Counter.InWords(now.Sum(one => one.Words));
        scenes.ItemsSource = now.Select(one => new ListBoxItem
        {
            Tag = one.Scene,
            Content = $"{one.Title}  ·  {one.Words.ToString("N0", CultureInfo.CurrentCulture)}",
        }).ToList();
    }
}
