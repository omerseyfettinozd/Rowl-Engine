// SPDX-License-Identifier: FSL-1.1-MIT
using Avalonia;
using Avalonia.Controls;
using Avalonia.Controls.ApplicationLifetimes;
using Avalonia.Markup.Xaml;
using Avalonia.Styling;
using Avalonia.Threading;
using Rowl.Editor.Core;
using Rowl.Editor.Core.Panels;
using Rowl.Editor.Core.Exporting;
using Rowl.Editor.Core.Services;
using Rowl.Editor.Core.ViewModels;
using Rowl.Editor.UI.Panels;
using Rowl.Editor.UI.Plugins;
using Rowl.Editor.UI.Theme;

namespace Rowl.Editor.UI;

/// <summary>What only a platform can do.</summary>
public interface IPlatform
{
    ILongTextHost LongText { get; }

    ITextStore Layouts { get; }

    /// <summary>What a person chose for their editor.</summary>
    ITextStore Settings { get; }

    /// <summary>Where the languages are that somebody added.</summary>
    LanguageFolder Languages { get; }

    /// <summary>Whether people mostly use fingers here.</summary>
    bool IsTouch { get; }

    IProjectPicker Projects { get; }

    /// <summary>The folder for what the editor keeps for itself.</summary>
    string Own { get; }

    /// <summary>The folder with the players for finished games (<c>players.sh</c>).</summary>
    string Players { get; }

    /// <summary>Sees to it that they are there. Asked before a game is made for the first time.</summary>
    /// <exception cref="IOException">There is no room for them.</exception>
    Task PreparePlayersAsync() => Task.CompletedTask;

    /// <summary>The licenses of what the editor is made of (<c>cargo xtask notices</c>). Null if it was only built to work on it.</summary>
    Stream? Notices() => null;

    /// <summary>The versions of the editor itself.</summary>
    EditorUpdates Updates => new();

    /// <summary>
    /// What others made for the editor. Phones do not let an app bring code with it that did not come
    /// from their store, so there is nothing.
    /// </summary>
    PluginList? PluginsWith(SettingsService settings) => null;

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

    private EditorLanguage? language;
    private Action? changed;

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
        platform.Languages.Load();
        Settings = new SettingsService(platform.Settings);
        language = Words.Find(Settings.Now.Language);
        Words.Language = language.Code;
        Watch();
        AppDomain.CurrentDomain.UnhandledException += (_, what) =>
        {
            if (what.ExceptionObject is Exception error)
            {
                Activity.Note(error);
            }
        };
        var registry = new PanelRegistry();
        BuiltInPanels.AddTo(registry);
        var views = new PanelViewRegistry();
        BuiltInViews.AddTo(views, platform.LongText);
        var plugins = platform.PluginsWith(Settings) is { } list ? new PluginRoom(list, Path.Combine(platform.Own, "plugin-data")) : null;
        plugins?.Start(registry, views);
        var shelf = new ProjectShelf(platform.Projects.Home, platform.Own) { Draw = Pictures.Save };
        _ = Task.Run(shelf.CleanUp);
        // Where only the editor gets to, games wait until the author puts them somewhere.
        var waiting = Path.Combine(platform.Own, "games");
        string Games() => platform.Projects.IsOpen ? Settings.Now.Games ?? Path.Combine(platform.Projects.Home, Words.Get("Export.Games")) : waiting;
        ExportPlaces.Clear(platform.Projects.IsOpen ? null : waiting);
        var places = new ExportPlaces(
            platform.Players, Path.Combine(platform.Own, "keys", "author.key"), Games())
        {
            IsOpen = platform.Projects.IsOpen,
            Prepare = platform.PreparePlayersAsync,
        };
        places.Moved += folder => Settings.Change(now => now with { Games = folder });
        Shell = new ShellViewModel(registry, platform.Layouts) { Shelf = shelf, Places = places, Settings = Settings };
        Shell.Actions.Chosen = Settings.Now.Keys;
        Shell.Commands = plugins?.Commands ?? [];
        if (plugins is not null)
        {
            plugins.Told += Shell.Tell;
        }
        Look = new Look(this, Settings);
        Root Main() => new(this, () => new MainView(Shell, views, platform, Settings, Look, platform.Languages, plugins?.List));
        Settings.Changed += Speak;
        Settings.Changed += Watch;
        switch (ApplicationLifetime)
        {
            case IClassicDesktopStyleApplicationLifetime desktop:
                desktop.MainWindow = new MainWindow(Shell, Main());
                // Once it was drawn and everything that was waiting for that is done.
                desktop.MainWindow.Opened += (_, _) => Dispatcher.UIThread.Post(() =>
                {
                    platform.Updates.Works();
                    plugins?.List.Works();
                }, DispatcherPriority.ApplicationIdle);
                if (platform.Updates.Failed is not null && desktop.MainWindow.Content is Root { Content: MainView main })
                {
                    main.ShowUpdate();
                }
                desktop.Exit += (_, _) =>
                {
                    plugins?.List.Works();
                    Shell.Dispose();
                    Activity.End();
                };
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

    private bool? keeps;

    /// <summary>Keeps what is done where this person wants it.</summary>
    private void Watch()
    {
        if (keeps != Settings.Now.KeepsActivity)
        {
            keeps = Settings.Now.KeepsActivity;
            Activity.Begin(keeps == true ? Path.Combine(platform.Own, Activity.FolderName) : null);
        }
    }

    /// <summary>
    /// Uses the language that is chosen now. Words are written once, when something is made, so the
    /// window is made anew; the project stays open.
    /// </summary>
    private void Speak()
    {
        var next = Words.Find(Settings.Now.Language);
        if (ReferenceEquals(next, language))
        {
            return;
        }
        language = next;
        Words.Language = next.Code;
        // Whoever told this is in the old window, and must first be done there.
        Dispatcher.UIThread.Post(() =>
        {
            Shell.Speak();
            changed?.Invoke();
        });
    }

    /// <summary>Makes the content of a window, and makes it anew when it has to be.</summary>
    private sealed class Root : ContentControl
    {
        private readonly EditorApp app;
        private readonly Func<MainView> make;

        public Root(EditorApp app, Func<MainView> make)
        {
            (this.app, this.make) = (app, make);
            HorizontalContentAlignment = Avalonia.Layout.HorizontalAlignment.Stretch;
            VerticalContentAlignment = Avalonia.Layout.VerticalAlignment.Stretch;
            Content = make();
        }

        protected override Type StyleKeyOverride => typeof(ContentControl);

        protected override void OnAttachedToVisualTree(VisualTreeAttachmentEventArgs e)
        {
            base.OnAttachedToVisualTree(e);
            app.changed += Renew;
        }

        protected override void OnDetachedFromVisualTree(VisualTreeAttachmentEventArgs e)
        {
            app.changed -= Renew;
            base.OnDetachedFromVisualTree(e);
        }

        private void Renew()
        {
            var old = (MainView)Content!;
            var page = old.SettingsPage;
            var next = make();
            Content = next;
            next.ShowSettings(page);
        }
    }
}

public sealed class MainWindow : Window
{
    public MainWindow(ShellViewModel shell, Control main)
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
