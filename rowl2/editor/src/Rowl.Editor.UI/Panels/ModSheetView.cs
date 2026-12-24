// SPDX-License-Identifier: FSL-1.1-MIT
using Avalonia;
using Avalonia.Automation;
using Avalonia.Controls;
using Avalonia.Controls.Primitives;
using Avalonia.Layout;
using Avalonia.Media;
using Rowl.Editor.Core;
using Rowl.Editor.Core.ViewModels;
using Rowl.Editor.UI.Theme;

namespace Rowl.Editor.UI.Panels;

/// <summary>What a mod or an additional package says about itself, and what goes into it.</summary>
internal sealed class ModSheetView : StackPanel
{
    /// <summary>More of them say nothing more.</summary>
    private const int Shown = 12;

    private readonly ExportViewModel model;
    private readonly StackPanel texts = new() { Spacing = 8 };
    private readonly Dictionary<string, (ExportView.Value Name, ExportView.Value About)> boxes = [];
    private readonly ExportView.Value author;
    private readonly ExportView.Value version;
    private readonly ExportView.Value id;
    private readonly ExportView.Value depends;
    private readonly ExportView.Value conflicts;
    private readonly Button script = new() { Name = "ModScript", HorizontalAlignment = HorizontalAlignment.Stretch, HorizontalContentAlignment = HorizontalAlignment.Left };
    private readonly Button plugin = new() { Name = "ModPlugin", HorizontalAlignment = HorizontalAlignment.Stretch, HorizontalContentAlignment = HorizontalAlignment.Left };
    private readonly ToggleButton persistent = new() { Name = "ModPersistent", Classes = { "tab" }, Content = Words.Get("Export.Mod.Persistent"), HorizontalAlignment = HorizontalAlignment.Left };
    private readonly StackPanel more = new() { Name = "ModMore", Spacing = 8, IsVisible = false };
    private readonly StackPanel changes = new() { Name = "ModChanges", Spacing = 2 };

    public ModSheetView(ExportViewModel model)
    {
        this.model = model;
        Spacing = 12;
        author = new ExportView.Value("Export.Mod.Author", model.SetModAuthorAsync);
        version = new ExportView.Value("Export.Version", model.SetModVersionAsync);
        id = new ExportView.Value("Export.Mod.Id", model.SetModIdAsync);
        depends = new ExportView.Value("Export.Mod.Depends", others => model.SetModOthersAsync(true, others)) { PlaceholderText = "ada.lib ^1.0, ada.extra" };
        conflicts = new ExportView.Value("Export.Mod.Conflicts", others => model.SetModOthersAsync(false, others));
        script.Click += (_, _) => model.PickModCode(false);
        plugin.Click += (_, _) => model.PickModCode(true);
        persistent.Click += (_, _) => _ = model.SetModPersistentAsync(persistent.IsChecked == true);
        ToolTip.SetTip(persistent, Words.Get("Export.Mod.PersistentHint"));
        AutomationProperties.SetHelpText(persistent, Words.Get("Export.Mod.PersistentHint"));

        var who = new Grid { ColumnDefinitions = new ColumnDefinitions("*,100"), ColumnSpacing = 8 };
        var number = Field("Export.Version", version);
        Grid.SetColumn(number, 1);
        who.Children.AddRange([Field("Export.Mod.Author", author), number]);

        more.Children.AddRange([
            Field("Export.Mod.Script", script), Field("Export.Mod.Plugin", plugin), persistent,
            Field("Export.Mod.Depends", depends), Field("Export.Mod.Conflicts", conflicts),
            Field("Export.Mod.Id", id), Quiet(Words.Get("Export.Mod.IdHint")),
        ]);
        var unfold = new ToggleButton
        {
            Name = "ModUnfold",
            Classes = { "tab" },
            HorizontalAlignment = HorizontalAlignment.Left,
            Content = new StackPanel
            {
                Orientation = Orientation.Horizontal,
                Spacing = 6,
                Children = { new Icon { Kind = "Down", Size = 12, VerticalAlignment = VerticalAlignment.Center }, new TextBlock { Text = Words.Get("Export.Mod.More") } },
            },
        };
        AutomationProperties.SetName(unfold, Words.Get("Export.Mod.More"));
        unfold.Click += (_, _) => more.IsVisible = unfold.IsChecked == true;
        Children.AddRange([texts, who, unfold, more, changes]);
    }

    public void Show()
    {
        IsVisible = model.IsMod;
        if (model.Mod is not { } mod)
        {
            return;
        }
        if (!boxes.Keys.SequenceEqual(mod.Texts.Select(one => one.Language)))
        {
            ShowLanguages(mod);
        }
        foreach (var one in mod.Texts)
        {
            boxes[one.Language].Name.Show(one.Name);
            boxes[one.Language].About.Show(one.About);
        }
        author.Show(mod.Author);
        version.Show(mod.Version);
        id.Show(mod.Id);
        depends.Show(mod.Depends);
        conflicts.Show(mod.Conflicts);
        Pick(script, "Export.Mod.Script", mod.Script);
        Pick(plugin, "Export.Mod.Plugin", mod.Plugin);
        persistent.IsChecked = mod.IsPersistent;
        ShowChanges();
    }

    private static void Pick(Button button, string key, string file)
    {
        button.Content = new TextBlock { Text = file.Length > 0 ? file : Words.Get("Export.Mod.None"), TextTrimming = TextTrimming.PrefixCharacterEllipsis };
        AutomationProperties.SetName(button, $"{Words.Get(key)}: {(file.Length > 0 ? file : Words.Get("Export.Mod.None"))}");
    }

    private static StackPanel Field(string key, Control what) =>
        new() { Spacing = 4, Children = { new TextBlock { Text = Words.Get(key), Classes = { "second" }, TextWrapping = TextWrapping.Wrap }, what } };

    private static TextBlock Quiet(string text) => new() { Text = text, Classes = { "quiet" }, TextWrapping = TextWrapping.Wrap };

    private void ShowLanguages(ModSheet mod)
    {
        boxes.Clear();
        texts.Children.Clear();
        foreach (var one in mod.Texts)
        {
            // With one language nobody has to be told which.
            string Label(string key) => mod.Texts.Count > 1 ? $"{Words.Get(key)} ({one.Label})" : Words.Get(key);
            var name = new ExportView.Value(Label("Export.Mod.Name"), text => model.SetModNameAsync(one.Language, text));
            var about = new ExportView.Value(Label("Export.Mod.About"), text => model.SetModAboutAsync(one.Language, text)) { TextWrapping = TextWrapping.Wrap };
            boxes[one.Language] = (name, about);
            foreach (var (key, box) in new[] { ("Export.Mod.Name", name), ("Export.Mod.About", about) })
            {
                texts.Children.Add(new StackPanel { Spacing = 4, Children = { new TextBlock { Text = Label(key), Classes = { "second" } }, box } });
            }
        }
    }

    private void ShowChanges()
    {
        if (ReferenceEquals(changes.Tag, model.Changes))
        {
            return;
        }
        changes.Tag = model.Changes;
        changes.Children.Clear();
        if (model.Changes is not { } now)
        {
            return;
        }
        changes.Children.Add(new TextBlock
        {
            Text = now.Files.Count == 0 ? Words.Get("Export.Mod.Nothing", now.Game) : Words.Get("Export.Mod.Changed", now.Game, now.Files.Count),
            TextWrapping = TextWrapping.Wrap,
            Margin = new Thickness(0, 0, 0, 4),
        });
        foreach (var file in now.Files.Take(Shown))
        {
            changes.Children.Add(new TextBlock { Text = file, Classes = { "quiet" }, TextTrimming = TextTrimming.PrefixCharacterEllipsis });
        }
        if (now.Files.Count > Shown)
        {
            changes.Children.Add(Quiet(Words.Get("Export.Mod.AndMore", now.Files.Count - Shown)));
        }
        if (now.HasSettings)
        {
            changes.Children.Add(Warning(Words.Get("Export.Mod.Settings")));
        }
        if (now.Gone.Count > 0)
        {
            changes.Children.Add(Warning(Words.Get("Export.Mod.Gone", string.Join(", ", now.Gone.Take(Shown)) + (now.Gone.Count > Shown ? " +" + (now.Gone.Count - Shown) : ""))));
        }
    }

    private static TextBlock Warning(string text) => new() { Text = text, Classes = { "warning" }, TextWrapping = TextWrapping.Wrap, Margin = new Thickness(0, 4, 0, 0) };
}
