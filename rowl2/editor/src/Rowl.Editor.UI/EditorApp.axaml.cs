// SPDX-License-Identifier: FSL-1.1-MIT
using Avalonia;
using Avalonia.Controls;
using Avalonia.Controls.ApplicationLifetimes;
using Avalonia.Markup.Xaml;
using Avalonia.Styling;
using Rowl.Editor.Core.Panels;
using Rowl.Editor.Core.Services;
using Rowl.Editor.Core.ViewModels;
using Rowl.Editor.UI.Panels;
using Rowl.Editor.UI.Theme;

namespace Rowl.Editor.UI;

/// <summary>What only a platform can do.</summary>
public interface IPlatform
{
    ILongTextHost LongText { get; }

    ITextStore Layouts { get; }

    /// <summary>What a person chose for their editor.</summary>
    ITextStore Settings { get; }

    /// <summary>Whether people mostly use fingers here.</summary>
    bool IsTouch { get; }

    IProjectPicker Projects { get; }

    /// <summary>How the controls look that only this platform has.</summary>
    IEnumerable<IStyle> Styles { get; }
}

/// <summary>The editor on every platform. The entry points give it what is different there.</summary>
public sealed partial class EditorApp(IPlatform platform) : Application
{
    /// <summary>For the designer, which never runs anything.</summary>
    public EditorApp()
        : this(null!)
    {
    }

    public ShellViewModel Shell { get; private set; } = null!;

    public SettingsService Settings { get; private set; } = null!;

    public Look Look { get; private set; } = null!;

    public override void Initialize()
    {
        AvaloniaXamlLoader.Load(this);
        Styles.AddRange(platform?.Styles ?? []);
    }

    public override void OnFrameworkInitializationCompleted()
    {
        var registry = new PanelRegistry();
        BuiltInPanels.AddTo(registry);
        var views = new PanelViewRegistry();
        BuiltInViews.AddTo(views, platform.LongText);
        Shell = new ShellViewModel(registry, platform.Layouts);
        Settings = new SettingsService(platform.Settings);
        Look = new Look(this, Settings);
        MainView Main() => new(Shell, views, platform, Settings, Look);
        switch (ApplicationLifetime)
        {
            case IClassicDesktopStyleApplicationLifetime desktop:
                desktop.MainWindow = new MainWindow(Shell, Main());
                desktop.Exit += (_, _) => Shell.Dispose();
                break;
            // Phones may take a window away and want a new one, while the project stays open.
            case IActivityApplicationLifetime activities:
                activities.MainViewFactory = Main;
                break;
            case ISingleViewApplicationLifetime single:
                single.MainView = Main();
                break;
        }
        base.OnFrameworkInitializationCompleted();
    }
}

public sealed class MainWindow : Window
{
    public MainWindow(ShellViewModel shell, MainView main)
    {
        (Width, Height, MinWidth, MinHeight) = (1280, 800, 480, 320);
        DataContext = shell;
        Content = main;
        Title = shell.Title;
        shell.PropertyChanged += (_, what) =>
        {
            if (what.PropertyName == nameof(shell.Title))
            {
                Title = shell.Title;
            }
        };
        Activated += async (_, _) => await shell.ReturnAsync();
    }
}
