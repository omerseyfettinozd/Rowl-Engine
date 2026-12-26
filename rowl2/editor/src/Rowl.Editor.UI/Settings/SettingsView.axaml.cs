// SPDX-License-Identifier: FSL-1.1-MIT
using Avalonia;
using Avalonia.Controls;
using Avalonia.Input;
using Avalonia.Interactivity;
using Avalonia.Platform.Storage;
using Avalonia.Threading;
using Rowl.Editor.Core;
using Rowl.Editor.Core.Services;
using Rowl.Editor.Core.ViewModels;

namespace Rowl.Editor.UI.Settings;

/// <summary>The settings in front of everything else, until somebody closes them.</summary>
public sealed partial class SettingsView : UserControl
{
    private const double Narrow = 600;
    private readonly Action close;

    public SettingsView(SettingsViewModel model, Action close)
    {
        this.close = close;
        DataContext = model;
        InitializeComponent();
        KeyboardNavigation.SetTabNavigation(this, KeyboardNavigationMode.Cycle);
        Close.Click += (_, _) => close();
        Behind.PointerPressed += (_, _) => close();
        Pages.SelectionChanged += (_, _) => Scroll.Offset = default;
    }

    protected override void OnAttachedToVisualTree(VisualTreeAttachmentEventArgs e)
    {
        base.OnAttachedToVisualTree(e);
        Dispatcher.UIThread.Post(() => (Pages.ContainerFromIndex(Pages.SelectedIndex) ?? Close).Focus());
    }

    protected override void OnKeyDown(KeyEventArgs e)
    {
        base.OnKeyDown(e);
        if (e is { Key: Key.Escape, Handled: false })
        {
            e.Handled = true;
            close();
        }
    }

    private static readonly FilePickerFileType Json = new("JSON") { Patterns = ["*.json"], MimeTypes = ["application/json"] };

    private async void OnSaveLanguage(object? sender, RoutedEventArgs what)
    {
        var (name, text) = LanguagePage.Template;
        if (TopLevel.GetTopLevel(this)?.StorageProvider is not { CanSave: true } storage)
        {
            return;
        }
        await Try(sender, async _ =>
        {
            using var file = await storage.SaveFilePickerAsync(new FilePickerSaveOptions
            {
                Title = Words.Get("Settings.Language.Save"),
                SuggestedFileName = name,
                DefaultExtension = "json",
                FileTypeChoices = [Json],
            });
            if (file is not null)
            {
                await using var stream = await file.OpenWriteAsync();
                if (stream.CanSeek)
                {
                    stream.SetLength(0);
                }
                await using var writer = new StreamWriter(stream);
                await writer.WriteAsync(text);
            }
        });
    }

    private async void OnLicenses(object? sender, VisualTreeAttachmentEventArgs what)
    {
        if (sender is Control { DataContext: LicensesPage page })
        {
            await page.ReadAsync();
        }
    }

    private static readonly FilePickerFileType Updates = new("Rowl") { Patterns = ["*.rowlupdate"] };

    private async void OnUpdate(object? sender, RoutedEventArgs what)
    {
        if ((sender as Control)?.DataContext is not UpdatePage page
            || TopLevel.GetTopLevel(this)?.StorageProvider is not { CanOpen: true } storage)
        {
            return;
        }
        try
        {
            var options = new FilePickerOpenOptions { Title = Words.Get("Settings.Update.Choose"), FileTypeFilter = [Updates] };
            foreach (var file in await storage.OpenFilePickerAsync(options))
            {
                using (file)
                {
                    if (file.TryGetLocalPath() is { } path)
                    {
                        await page.InstallAsync(path);
                    }
                }
            }
        }
        catch (Exception error) when (error is not OutOfMemoryException)
        {
            page.Tell(error.Message);
        }
    }

    private static readonly FilePickerFileType Plugins = new("Rowl") { Patterns = ["*.rowlplugin", "*.zip"] };

    private async void OnAddPlugin(object? sender, RoutedEventArgs what)
    {
        if ((sender as Control)?.DataContext is not PluginsPage page
            || TopLevel.GetTopLevel(this)?.StorageProvider is not { CanOpen: true } storage)
        {
            return;
        }
        try
        {
            var options = new FilePickerOpenOptions { Title = Words.Get("Settings.Plugins.Add"), FileTypeFilter = [Plugins] };
            foreach (var file in await storage.OpenFilePickerAsync(options))
            {
                using (file)
                {
                    if (file.TryGetLocalPath() is { } path)
                    {
                        await page.LookAsync(path);
                    }
                }
            }
        }
        catch (Exception error) when (error is not OutOfMemoryException)
        {
            page.Tell(error.Message);
        }
    }

    /// <summary>Whoever keeps the file may say no, on a phone in its own way.</summary>
    private static async Task Try(object? sender, Func<LanguagePage, Task> work)
    {
        if ((sender as Control)?.DataContext is not LanguagePage page)
        {
            return;
        }
        try
        {
            await work(page);
        }
        catch (Exception error) when (error is not OutOfMemoryException)
        {
            page.Tell(error.Message);
        }
    }

    private async void OnAddLanguage(object? sender, RoutedEventArgs what)
    {
        if (TopLevel.GetTopLevel(this)?.StorageProvider is not { CanOpen: true } storage)
        {
            return;
        }
        await Try(sender, async page =>
        {
            var picked = await storage.OpenFilePickerAsync(new FilePickerOpenOptions
            {
                Title = Words.Get("Settings.Language.Add"),
                FileTypeFilter = [Json],
            });
            foreach (var file in picked)
            {
                using (file)
                {
                    await using var stream = await file.OpenReadAsync();
                    using var read = new MemoryStream();
                    var piece = new byte[64 * 1024];
                    int length;
                    while (read.Length <= LanguageFolder.Longest && (length = await stream.ReadAsync(piece)) > 0)
                    {
                        read.Write(piece, 0, length);
                    }
                    read.Position = 0;
                    using var reader = new StreamReader(read);
                    // More than any language has means that it is something else.
                    page.Add(read.Length <= LanguageFolder.Longest ? await reader.ReadToEndAsync() : "");
                }
            }
        });
    }

    /// <summary>On a phone they fill the screen, and the pages are above.</summary>
    protected override void OnSizeChanged(SizeChangedEventArgs e)
    {
        base.OnSizeChanged(e);
        var narrow = e.NewSize.Width < Narrow;
        DockPanel.SetDock(Pages, narrow ? Dock.Top : Dock.Left);
        Pages.Width = narrow ? double.NaN : 180;
        Pages.Classes.Set("choices", narrow);
        Box.Margin = new Thickness(narrow ? 0 : 24);
        Box.CornerRadius = new CornerRadius(narrow ? 0 : 12);
        (Box.MaxWidth, Box.MaxHeight) = narrow ? (double.PositiveInfinity, double.PositiveInfinity) : (760, 600);
    }
}
