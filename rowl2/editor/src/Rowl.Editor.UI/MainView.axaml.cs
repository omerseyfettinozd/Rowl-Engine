// SPDX-License-Identifier: FSL-1.1-MIT
using Avalonia.Controls;
using Avalonia.Interactivity;
using Avalonia.Platform.Storage;
using Rowl.Editor.Core;
using Rowl.Editor.Core.Panels;
using Rowl.Editor.Core.ViewModels;
using Rowl.Editor.UI.Panels;

namespace Rowl.Editor.UI;

/// <summary>The commands above and the panels below.</summary>
public sealed partial class MainView : UserControl
{
    private readonly ShellViewModel shell;
    private readonly PanelViewRegistry views;
    private LayoutView? layout;

    public MainView(ShellViewModel shell, PanelViewRegistry views)
    {
        this.shell = shell;
        this.views = views;
        DataContext = shell;
        InitializeComponent();
        shell.PropertyChanged += (_, what) =>
        {
            switch (what.PropertyName)
            {
                case nameof(shell.Panels):
                    ShowPanels();
                    break;
                case nameof(shell.Layout) when layout is not null:
                    layout.Show(shell.Layout);
                    break;
            }
        };
        ShowPanels();
    }

    private void ShowPanels()
    {
        layout = shell.Panels is { } panels
            ? new LayoutView(new PanelViews(views, panels), shell.Registry, next => shell.Layout = next)
            : null;
        layout?.Show(shell.Layout);
        Place.Child = layout;
    }

    private async void OnOpen(object? sender, RoutedEventArgs what)
    {
        if (TopLevel.GetTopLevel(this)?.StorageProvider is not { CanPickFolder: true } storage)
        {
            return;
        }
        var options = new FolderPickerOpenOptions { Title = Words.Get("App.Open") };
        var picked = await storage.OpenFolderPickerAsync(options);
        if (picked is [var folder] && folder.TryGetLocalPath() is { } path)
        {
            await shell.OpenAsync(path);
        }
    }
}
