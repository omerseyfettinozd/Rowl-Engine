// SPDX-License-Identifier: FSL-1.1-MIT
using System.ComponentModel;
using Avalonia;
using Avalonia.Automation;
using Avalonia.Controls;
using Avalonia.Controls.Primitives;
using Avalonia.Input;
using Avalonia.Layout;
using Avalonia.Markup.Xaml.MarkupExtensions;
using Avalonia.Media;
using Avalonia.Platform.Storage;
using Rowl.Editor.Core;
using Rowl.Editor.Core.Exporting;
using Rowl.Editor.Core.Services;
using Rowl.Editor.Core.ViewModels;
using Rowl.Editor.UI.Theme;

namespace Rowl.Editor.UI.Panels;

/// <summary>Makes a game that players get: for whom, what it is called, and where it goes.</summary>
public sealed class ExportView : UserControl
{
    private readonly ExportViewModel model;
    private readonly Value name;
    private readonly Value version;
    private readonly Value appId;
    private readonly Control phone;
    private readonly Button icon = new() { Name = "ExportIcon", Width = 64, Height = 64, Padding = new Thickness(4), HorizontalContentAlignment = HorizontalAlignment.Center };
    private readonly StackPanel targets = new() { Spacing = 6 };
    private readonly TextBlock folder = new() { TextTrimming = TextTrimming.PrefixCharacterEllipsis, VerticalAlignment = VerticalAlignment.Center };
    private readonly Button start = new() { Name = "ExportStart", Classes = { "primary" } };
    private readonly Button stop = new() { Name = "ExportStop", Content = Words.Get("Export.Stop") };
    private readonly TextBlock step = new() { Classes = { "second" }, VerticalAlignment = VerticalAlignment.Center, TextTrimming = TextTrimming.CharacterEllipsis };
    private readonly ProgressBar progress = new() { Name = "ExportProgress", Minimum = 0, Maximum = 1, Height = 4 };
    private readonly TextBlock notice = new() { Name = "ExportNotice", Classes = { "warning" }, TextWrapping = TextWrapping.Wrap };
    private readonly DockPanel known;
    private readonly TextBlock count = new() { VerticalAlignment = VerticalAlignment.Center, TextWrapping = TextWrapping.Wrap };
    private readonly StackPanel mistakes = new() { Name = "ExportMistakes", Spacing = 2 };
    private readonly StackPanel made = new() { Name = "ExportMade", Spacing = 6 };
    private readonly DockPanel identity;
    private readonly ModSheetView mod;
    private readonly StackPanel all;
    private readonly TextBlock what = Label("Export.Targets");
    private readonly ToggleButton onlyOwn = new() { Name = "ExportOnlyOwn", Classes = { "tab" }, Content = Words.Get("Export.OnlyOwnMods"), HorizontalAlignment = HorizontalAlignment.Left };
    private readonly StackPanel key;
    private readonly Button noKey;

    public ExportView(ExportViewModel model)
    {
        (DataContext, this.model) = (model, model);
        name = new Value("Export.Name", model.RenameAsync);
        version = new Value("Export.Version", model.SetVersionAsync);
        appId = new Value("Export.AppId", model.SetAppIdAsync);
        phone = new StackPanel
        {
            Spacing = 4,
            Children = { Label("Export.AppId"), appId, new TextBlock { Text = Words.Get("Export.AppIdHint"), Classes = { "quiet" }, TextWrapping = TextWrapping.Wrap } },
        };
        var about = Words.Get("Export.Icon");
        ToolTip.SetTip(icon, about);
        AutomationProperties.SetName(icon, about);
        icon.Click += (_, _) => model.PickIcon();
        DockPanel.SetDock(icon, Dock.Left);
        var texts = new Grid { ColumnDefinitions = new ColumnDefinitions("*,80"), ColumnSpacing = 8, RowDefinitions = new RowDefinitions("Auto,Auto"), RowSpacing = 4, VerticalAlignment = VerticalAlignment.Bottom };
        Put(texts, Label("Export.Name"), 0, 0);
        Put(texts, Label("Export.Version"), 0, 1);
        Put(texts, name, 1, 0);
        Put(texts, version, 1, 1);
        identity = new DockPanel { HorizontalSpacing = 12, Children = { icon, texts } };

        mod = new ModSheetView(model);
        ToolTip.SetTip(onlyOwn, Words.Get("Export.OnlyOwnModsHint"));
        AutomationProperties.SetHelpText(onlyOwn, Words.Get("Export.OnlyOwnModsHint"));
        onlyOwn.Click += (_, _) => _ = model.SetOnlyOwnModsAsync(onlyOwn.IsChecked == true);

        var change = Rows.Small("Edit", Words.Get("Export.Change"), ChangeFolder);
        var open = Rows.Small("Folder", Words.Get("Export.Open"), () => _ = OpenAsync(model.Folder));
        var buttons = new StackPanel { Orientation = Orientation.Horizontal, Children = { change, open } };
        DockPanel.SetDock(buttons, Dock.Right);
        var place = new Border { Classes = { "field" }, Child = new DockPanel { Children = { buttons, folder } } };

        var show = new Button { Content = Words.Get("Export.ShowMistakes"), Classes = { "tab" } };
        show.Click += (_, _) => model.ShowMistakes();
        DockPanel.SetDock(show, Dock.Right);
        var warns = new Icon { Kind = "Warn", Size = 14, VerticalAlignment = VerticalAlignment.Center };
        warns[!TextBlock.ForegroundProperty] = new DynamicResourceExtension("Rowl.Warning");
        DockPanel.SetDock(warns, Dock.Left);
        known = new DockPanel { HorizontalSpacing = 8, Children = { warns, show, count } };

        AutomationProperties.SetLiveSetting(notice, AutomationLiveSetting.Polite);
        AutomationProperties.SetLiveSetting(step, AutomationLiveSetting.Polite);
        AutomationProperties.SetName(progress, Words.Get("Panel.Export"));
        start.Click += (_, _) => model.Start(model.IsWarned);
        stop.Click += (_, _) => model.Stop();
        var run = new StackPanel
        {
            Spacing = 8,
            Children = { new StackPanel { Orientation = Orientation.Horizontal, Spacing = 12, Children = { start, stop, step } }, progress },
        };

        var secret = new TextBlock { Text = Words.Get("Export.Key"), Classes = { "quiet" }, TextWrapping = TextWrapping.Wrap };
        var reveal = new Button { Name = "ExportKeepKey", Content = Words.Get(model.IsOpen ? "Export.KeyShow" : "Export.KeySave"), Classes = { "tab" }, HorizontalAlignment = HorizontalAlignment.Left };
        reveal.Click += (_, _) => _ = model.IsOpen ? OpenAsync(Path.GetDirectoryName(model.KeyFile)) : SaveAsync(model.KeyFile, "Export.KeySave");
        key = new StackPanel { Spacing = 4, Children = { secret, reveal } };
        noKey = new Button { Name = "ExportTakeKey", Content = Words.Get("Export.KeyTake"), Classes = { "tab" }, HorizontalAlignment = HorizontalAlignment.Left };
        noKey.Click += (_, _) => _ = TakeKeyAsync();

        all = new StackPanel
        {
            Spacing = 14,
            Margin = new Thickness(16, 14),
            MaxWidth = 620,
            Children =
            {
                identity,
                new StackPanel { Spacing = 6, Children = { what, targets } },
                phone, onlyOwn,
                new StackPanel { Spacing = 4, IsVisible = model.IsOpen, Children = { Label("Export.Folder"), place } },
                known, run, notice, mistakes, made, key, noKey,
            },
        };
        Content = new ScrollViewer { HorizontalScrollBarVisibility = ScrollBarVisibility.Disabled, Content = all };
    }

    protected override void OnAttachedToVisualTree(VisualTreeAttachmentEventArgs e)
    {
        base.OnAttachedToVisualTree(e);
        model.PropertyChanged += OnChanged;
        Show();
    }

    protected override void OnDetachedFromVisualTree(VisualTreeAttachmentEventArgs e)
    {
        base.OnDetachedFromVisualTree(e);
        model.PropertyChanged -= OnChanged;
    }

    private static TextBlock Label(string key) => new() { Text = Words.Get(key), Classes = { "second" } };

    private static void Put(Grid grid, Control what, int row, int column)
    {
        Grid.SetRow(what, row);
        Grid.SetColumn(what, column);
        grid.Children.Add(what);
    }

    private void OnChanged(object? sender, PropertyChangedEventArgs what)
    {
        if (what.PropertyName is nameof(model.Step) or nameof(model.Progress))
        {
            ShowProgress();
            return;
        }
        Show();
    }

    private void ShowProgress()
    {
        step.Text = model.Now is { } now ? $"{now.Name}: {model.Step}" : "";
        (progress.IsIndeterminate, progress.Value) = (model.IsBusy && model.Progress is null, model.Progress ?? 0);
    }

    private void Show()
    {
        what.Text = Words.Get(model.IsMod ? "Export.Mod.What" : "Export.Targets");
        name.Show(model.Name);
        version.Show(model.Version);
        appId.Show(model.AppId);
        // What a mod is called is written elsewhere, and the game around it cannot be changed.
        (identity.IsVisible, onlyOwn.IsVisible, onlyOwn.IsChecked) = (!model.IsMod, !model.IsMod && model.Targets.Count > 0, model.OnlyOwnMods);
        if (model.IsMod && !all.Children.Contains(mod))
        {
            all.Children.Insert(1, mod);
        }
        mod.Show();
        icon.Content = model.IconFile is { } file ? new Thumb(file, "Image", 54) : new Icon { Kind = "Image", Size = 22 };
        ShowTargets();
        phone.IsVisible = model.Targets.Any(one => one.Id is "android" or "play" && model.IsChosen(one));
        folder.Text = model.Folder;
        ToolTip.SetTip(folder, model.Folder);
        count.Text = Words.Get(model.IsWarned && model.Mistakes.Count == 0 ? "Export.Warned" : "Export.Mistakes", model.KnownMistakes);
        known.IsVisible = model.KnownMistakes > 0 && model.Mistakes.Count == 0;
        start.Content = Words.Get(model.IsWarned ? "Export.Anyway" : model.IsMod ? "Export.Mod.Start" : "Export.Start");
        var hadFocus = start.IsFocused || stop.IsFocused;
        (start.IsVisible, start.IsEnabled, stop.IsVisible, progress.IsVisible) = (!model.IsBusy, model.CanStart, model.IsBusy, model.IsBusy);
        if (hadFocus)
        {
            // One takes the place of the other, for the keyboard too.
            (model.IsBusy ? stop : start).Focus();
        }
        ShowProgress();
        (notice.Text, notice.IsVisible) = (model.Notice, model.Notice is not null);
        ShowMistakes();
        ShowMade();
        (key.IsVisible, noKey.IsVisible) = (model.HasKey, !model.HasKey && !model.IsBusy);
    }

    private void ShowTargets()
    {
        if (targets.Children.Count != model.Targets.Count || !targets.Children.Select(one => one.Tag).SequenceEqual(model.Targets))
        {
            targets.Children.Clear();
            foreach (var target in model.Targets)
            {
                targets.Children.Add(TargetOf(target));
            }
        }
        foreach (var button in targets.Children.OfType<ToggleButton>())
        {
            button.IsChecked = model.IsChosen((ExportTarget)button.Tag!);
            button.IsEnabled = ((ExportTarget)button.Tag!).IsThere && !model.IsBusy;
        }
    }

    private ToggleButton TargetOf(ExportTarget target)
    {
        var picture = new Icon { Kind = target.Icon, Size = 18, VerticalAlignment = VerticalAlignment.Center };
        DockPanel.SetDock(picture, Dock.Left);
        var button = new ToggleButton
        {
            Tag = target,
            Classes = { "tab", "option" },
            HorizontalAlignment = HorizontalAlignment.Stretch,
            HorizontalContentAlignment = HorizontalAlignment.Stretch,
            Content = new DockPanel
            {
                HorizontalSpacing = 12,
                Children =
                {
                    picture,
                    new StackPanel
                    {
                        Children =
                        {
                            new TextBlock { Text = target.Name, FontWeight = FontWeight.SemiBold },
                            new TextBlock { Text = target.Detail, Classes = { "quiet" }, TextWrapping = TextWrapping.Wrap },
                        },
                    },
                },
            },
        };
        AutomationProperties.SetName(button, target.Name);
        AutomationProperties.SetHelpText(button, target.Detail);
        button.Click += (_, _) => model.Toggle(target);
        return button;
    }

    private void ShowMistakes()
    {
        mistakes.IsVisible = model.Mistakes.Count > 0;
        if (ReferenceEquals(mistakes.Tag, model.Mistakes))
        {
            return;
        }
        mistakes.Tag = model.Mistakes;
        mistakes.Children.Clear();
        mistakes.Children.Add(new TextBlock { Text = Words.Get("Export.Breaks"), TextWrapping = TextWrapping.Wrap, Margin = new Thickness(0, 0, 0, 4) });
        foreach (var one in model.Mistakes)
        {
            var row = new Button
            {
                Classes = { "row" },
                HorizontalAlignment = HorizontalAlignment.Stretch,
                HorizontalContentAlignment = HorizontalAlignment.Stretch,
                Content = new StackPanel
                {
                    Children =
                    {
                        new TextBlock { Text = one.Text, TextWrapping = TextWrapping.Wrap },
                        new TextBlock { Text = one.Where, Classes = { "quiet" } },
                    },
                },
            };
            ToolTip.SetTip(row, one.Message);
            AutomationProperties.SetName(row, $"{one.Text}, {one.Where}");
            row.Click += (_, _) => model.Go(one);
            mistakes.Children.Add(row);
        }
    }

    private void ShowMade()
    {
        made.IsVisible = model.Made.Count > 0;
        if (ReferenceEquals(made.Tag, model.Made))
        {
            return;
        }
        made.Tag = model.Made;
        made.Children.Clear();
        foreach (var game in model.Made)
        {
            var picture = new Icon { Kind = "Check", Size = 14, VerticalAlignment = VerticalAlignment.Center };
            picture[!TextBlock.ForegroundProperty] = new DynamicResourceExtension("Rowl.Success");
            DockPanel.SetDock(picture, Dock.Left);
            var open = model.IsOpen
                ? Rows.Small("Folder", Words.Get("Export.Open"), () => _ = OpenAsync(Path.GetDirectoryName(game.File)))
                : Saving(game);
            DockPanel.SetDock(open, Dock.Right);
            var play = new Button { Name = "ExportPlay", Classes = { "tab" }, Content = Words.Get("Export.Play"), IsVisible = game.IsWeb, VerticalAlignment = VerticalAlignment.Center };
            play.Click += (_, _) => _ = PlayAsync(game);
            DockPanel.SetDock(play, Dock.Right);
            var row = new DockPanel
            {
                HorizontalSpacing = 8,
                Children =
                {
                    picture, open, play,
                    new StackPanel
                    {
                        Children =
                        {
                            new TextBlock { Text = game.Name, TextTrimming = TextTrimming.CharacterEllipsis },
                            new TextBlock { Text = $"{game.Target.Name}, {game.InWords}", Classes = { "quiet" } },
                            new TextBlock { Text = Words.Get("Export.Long"), Classes = { "warning" }, TextWrapping = TextWrapping.Wrap, IsVisible = game.IsLong },
                        },
                    },
                },
            };
            ToolTip.SetTip(row, game.File);
            made.Children.Add(row);
        }
    }

    private async void ChangeFolder()
    {
        if (TopLevel.GetTopLevel(this) is not { } window)
        {
            return;
        }
        using var chosen = await FolderPicker.AskAsync(window, "Export.Change");
        if (chosen?.Path is { IsAbsoluteUri: true, IsFile: true } path)
        {
            model.MoveTo(path.LocalPath);
        }
    }

    /// <summary>Where nobody can look into the folder, the author says where the game goes.</summary>
    private Button Saving(ExportedGame game)
    {
        var save = new Button { Classes = { "primary" }, Content = Words.Get("Export.Save") };
        AutomationProperties.SetName(save, Words.Get("Export.SaveThis", game.Name));
        save.Click += (_, _) => _ = SaveAsync(game.File, "Export.Save");
        return save;
    }

    private async Task SaveAsync(string from, string title)
    {
        try
        {
            if (TopLevel.GetTopLevel(this)?.StorageProvider is not { CanSave: true } storage)
            {
                return;
            }
            var end = Path.GetExtension(from);
            var kind = new FilePickerFileType(end)
            {
                Patterns = [$"*{end}"],
                MimeTypes = [end switch { ".apk" => "application/vnd.android.package-archive", ".zip" => "application/zip", _ => "application/octet-stream" }],
            };
            using var file = await storage.SaveFilePickerAsync(new FilePickerSaveOptions
            {
                Title = Words.Get(title),
                // With a DefaultExtension as well, phones would write it twice.
                SuggestedFileName = Path.GetFileName(from),
                FileTypeChoices = [kind],
            });
            if (file is null)
            {
                return;
            }
            await using var game = File.OpenRead(from);
            await using var into = await file.OpenWriteAsync();
            if (into.CanSeek)
            {
                into.SetLength(0);
            }
            await game.CopyToAsync(into);
        }
        catch (Exception error) when (error is not OutOfMemoryException)
        {
            // The program that keeps the files fails in its own ways.
            model.Tell(error);
        }
    }

    private async Task TakeKeyAsync()
    {
        try
        {
            if (TopLevel.GetTopLevel(this)?.StorageProvider is { CanOpen: true } storage
                && await storage.OpenFilePickerAsync(new FilePickerOpenOptions { Title = Words.Get("Export.KeyTake") }) is [var file, ..])
            {
                using (file)
                {
                    await using var copy = await file.OpenReadAsync();
                    await model.TakeKeyAsync(copy);
                }
            }
        }
        catch (Exception error) when (error is not OutOfMemoryException)
        {
            model.Tell(error);
        }
    }

    private async Task PlayAsync(ExportedGame game)
    {
        try
        {
            if (TopLevel.GetTopLevel(this) is { } window)
            {
                await window.Launcher.LaunchUriAsync(model.Show(game));
            }
        }
        catch (Exception error) when (error is not OutOfMemoryException)
        {
            // Every system fails in its own way when it has no browser.
            model.Tell(error);
        }
    }

    private async Task OpenAsync(string? place)
    {
        try
        {
            if (place is not null && Directory.Exists(place) && TopLevel.GetTopLevel(this) is { } window)
            {
                await window.Launcher.LaunchDirectoryInfoAsync(new DirectoryInfo(place));
            }
        }
        catch (Exception error) when (error is not OutOfMemoryException)
        {
            // Every system fails in its own way when it has no program for folders.
            Activity.Note(error);
        }
    }

    /// <summary>A box that writes when somebody leaves it or presses Enter, but only what they changed.</summary>
    internal sealed class Value : TextBox
    {
        private readonly Func<string, Task> write;
        private string shown = "";

        public Value(string key, Func<string, Task> write)
        {
            this.write = write;
            AutomationProperties.SetName(this, Words.Has(key) ? Words.Get(key) : key);
        }

        protected override Type StyleKeyOverride => typeof(TextBox);

        /// <summary>Nobody takes away what somebody is writing.</summary>
        public void Show(string text)
        {
            if (!IsFocused || Text == shown)
            {
                Text = text;
            }
            shown = text;
        }

        protected override void OnLostFocus(FocusChangedEventArgs e)
        {
            base.OnLostFocus(e);
            Write();
        }

        protected override void OnKeyDown(KeyEventArgs e)
        {
            if (e.Key == Key.Enter)
            {
                e.Handled = true;
                Write();
            }
            else if (e.Key == Key.Escape && Text != shown)
            {
                e.Handled = true;
                Text = shown;
            }
            base.OnKeyDown(e);
        }

        private void Write()
        {
            var text = Text ?? "";
            if (text != shown)
            {
                shown = text;
                _ = write(text);
            }
        }
    }
}
