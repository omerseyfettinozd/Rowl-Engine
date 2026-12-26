// SPDX-License-Identifier: FSL-1.1-MIT
using CommunityToolkit.Mvvm.ComponentModel;
using CommunityToolkit.Mvvm.Input;
using Rowl.Editor.Core.Services;
using Rowl.Editor.Core.Theme;

namespace Rowl.Editor.Core.ViewModels;

/// <summary>A page of the settings.</summary>
public abstract class SettingsPage(string name, string icon) : ObservableObject
{
    public string Title { get; } = Words.Get($"Settings.{name}");

    public string Icon { get; } = icon;

    /// <summary>The settings are other ones now.</summary>
    public abstract void Refresh();
}

public sealed partial class SettingsViewModel : ObservableObject, IDisposable
{
    private readonly SettingsService service;

    /// <param name="service">Keeps what is chosen.</param>
    /// <param name="device">Whether the device itself has a light theme and strong contrast now.</param>
    /// <param name="actions">What can have keys.</param>
    /// <param name="languages">Keeps the languages that somebody adds.</param>
    /// <param name="updates">Gets new versions of the editor.</param>
    /// <param name="plugins">What others made for the editor; null where nothing can be added.</param>
    public SettingsViewModel(
        SettingsService service, Func<(bool Light, bool HighContrast)> device, ActionRegistry actions, LanguageFolder languages,
        EditorUpdates? updates = null, PluginList? plugins = null, Func<Stream?>? notices = null)
    {
        this.service = service;
        Pages = [new AppearancePage(service, device), new ColorsPage(service, device), new LanguagePage(service, languages), new KeysPage(service, actions), new ActivityPage(service), new UpdatePage(updates ?? new EditorUpdates()), .. plugins is null ? [] : new SettingsPage[] { new PluginsPage(plugins) }, new LicensesPage(notices ?? (() => null))];
        Page = Pages[0];
        service.Changed += Refresh;
    }

    public IReadOnlyList<SettingsPage> Pages { get; }

    [ObservableProperty]
    public partial SettingsPage Page { get; set; }

    public void Refresh()
    {
        foreach (var page in Pages)
        {
            page.Refresh();
        }
    }

    public void Dispose()
    {
        service.Changed -= Refresh;
        foreach (var page in Pages.OfType<IDisposable>())
        {
            page.Dispose();
        }
        service.Save();
    }
}

/// <summary>Something to choose, with its name.</summary>
public sealed record Choice<T>(string Name, T Value)
{
    public override string ToString() => Name;
}

public sealed class AppearancePage(SettingsService service, Func<(bool Light, bool HighContrast)> device)
    : SettingsPage("Appearance", "Eye")
{
    /// <summary>Panels tell what they are for when they are opened for the first time.</summary>
    public bool Hints
    {
        get => !service.Now.HidesHints;
        set
        {
            if (value != Hints)
            {
                // Whoever wants them again wants all of them.
                service.Change(now => now with { HidesHints = !value, SeenHints = [] });
            }
        }
    }

    public IReadOnlyList<Choice<ThemeChoice>> Themes { get; } =
        [.. Enum.GetValues<ThemeChoice>().Select(one => new Choice<ThemeChoice>(Words.Get($"Theme.{one}"), one))];

    public IReadOnlyList<Choice<double>> Scales { get; } =
        [.. new[] { 0.9, 1, 1.15, 1.3, 1.5 }.Select(one => new Choice<double>(Words.Get("Settings.Percent", Math.Round(one * 100)), one))];

    /// <summary>A list that is being filled chooses nothing for a moment; that is no wish of anybody.</summary>
    public Choice<ThemeChoice>? Theme
    {
        get => Themes.First(one => one.Value == service.Now.Theme);
        set
        {
            if (value is not null && value != Theme)
            {
                service.Change(now => now with { Theme = value.Value });
            }
        }
    }

    /// <summary>Nothing if somebody wrote another one into the file.</summary>
    public Choice<double>? Scale
    {
        get => Scales.FirstOrDefault(one => Math.Abs(one.Value - service.Now.Scale) < 0.001);
        set
        {
            if (value is not null && value != Scale)
            {
                service.Change(now => now with { Scale = value.Value });
            }
        }
    }

    public bool HighContrast
    {
        get => service.Now.HighContrast ?? device().HighContrast;
        set
        {
            if (value != HighContrast)
            {
                service.Change(now => now with { HighContrast = value });
            }
        }
    }

    public bool LessMotion
    {
        get => service.Now.LessMotion;
        set
        {
            if (value != LessMotion)
            {
                service.Change(now => now with { LessMotion = value });
            }
        }
    }

    public override void Refresh() => OnPropertyChanged(string.Empty);
}

/// <summary>What the editor keeps of what is done in it.</summary>
public sealed class ActivityPage(SettingsService service) : SettingsPage("Activity", "Terminal")
{
    public bool Keeps
    {
        get => service.Now.KeepsActivity;
        set
        {
            if (value != Keeps)
            {
                service.Change(now => now with { KeepsActivity = value });
            }
        }
    }

    public override void Refresh() => OnPropertyChanged(string.Empty);
}

/// <summary>Which version of the editor this is, and how it gets a new one.</summary>
public sealed partial class UpdatePage(EditorUpdates updates) : SettingsPage("Update", "Refresh")
{
    public string Version { get; } = updates.Version is { } version ? Words.Get("Settings.Update.Version", version) : Words.Get("Settings.Update.Unpacked");

    public bool CanUpdate => updates.CanUpdate && !IsBusy;

    /// <summary>Why nothing can be chosen here.</summary>
    public bool IsElsewhere => !updates.CanUpdate;

    [ObservableProperty]
    [NotifyPropertyChangedFor(nameof(CanUpdate))]
    public partial bool IsBusy { get; private set; }

    [ObservableProperty]
    public partial string? Notice { get; private set; } = updates.Failed is { } failed ? Words.Get("Settings.Update.Failed", failed) : null;

    public async Task InstallAsync(string file)
    {
        if (!CanUpdate)
        {
            return;
        }
        (IsBusy, Notice) = (true, null);
        var answer = await updates.InstallAsync(file);
        IsBusy = false;
        Notice = answer switch
        {
            { Error: "write" } => Words.Get("Settings.Update.Error.write", answer.Detail ?? ""),
            { Error: { } error } when Words.Has($"Settings.Update.Error.{error}") => Words.Get($"Settings.Update.Error.{error}"),
            { Error: not null } => Words.Get("Settings.Update.Error.damaged"),
            { Version: { } version } => Words.Get("Settings.Update.Ready", version),
            _ => Words.Get("Settings.Update.Same"),
        };
    }

    /// <summary>No file could be chosen.</summary>
    public void Tell(string text) => Notice = Words.Get("Settings.Update.Error.write", text);

    public override void Refresh() => OnPropertyChanged(string.Empty);
}

/// <summary>What the editor is made of, and the terms of those who made that.</summary>
/// <param name="notices">Opens the text; null if there is none.</param>
public sealed partial class LicensesPage(Func<Stream?> notices) : SettingsPage("Licenses", "Book")
{
    private bool isAsked;

    /// <summary>The text line by line, as it is long.</summary>
    [ObservableProperty]
    public partial IReadOnlyList<string> Lines { get; private set; } = [];

    /// <summary>There is no text, since this editor was not made to be given to others.</summary>
    [ObservableProperty]
    public partial bool IsMissing { get; private set; }

    /// <summary>Reads it once, when somebody wants to see it.</summary>
    public async Task ReadAsync()
    {
        if (isAsked)
        {
            return;
        }
        isAsked = true;
        try
        {
            Lines = await Task.Run(() =>
            {
                using var stream = notices();
                if (stream is null)
                {
                    return [];
                }
                using var reader = new StreamReader(stream);
                return (IReadOnlyList<string>)reader.ReadToEnd().ReplaceLineEndings("\n").Split('\n');
            });
        }
        catch (Exception error) when (error is IOException or UnauthorizedAccessException)
        {
            Lines = [];
        }
        IsMissing = Lines.All(string.IsNullOrWhiteSpace);
    }

    public override void Refresh() => OnPropertyChanged(string.Empty);
}

/// <summary>All colors of the theme that is shown.</summary>
public sealed partial class ColorsPage : SettingsPage
{
    private readonly SettingsService service;
    private readonly Func<(bool Light, bool HighContrast)> device;
    private (bool Light, IReadOnlyDictionary<string, string> Colors) before;

    public ColorsPage(SettingsService service, Func<(bool Light, bool HighContrast)> device)
        : base("Colors", "Sliders")
    {
        (this.service, this.device) = (service, device);
        Groups = [.. Palette.Groups.Select(group => new ColorGroupViewModel(
            Words.Get($"Color.{group.Name}"), [.. group.Colors.Select(name => new ColorViewModel(name, Choose))]))];
        Refresh();
    }

    public IReadOnlyList<ColorGroupViewModel> Groups { get; }

    /// <summary>Which theme is changed here: always the one that can be seen.</summary>
    [ObservableProperty]
    public partial string Theme { get; private set; } = "";

    /// <summary>With high contrast some colors are fixed.</summary>
    [ObservableProperty]
    public partial bool IsStrong { get; private set; }

    [ObservableProperty]
    [NotifyCanExecuteChangedFor(nameof(ResetCommand))]
    private partial bool AnyChosen { get; set; }

    [ObservableProperty]
    [NotifyCanExecuteChangedFor(nameof(RestoreCommand))]
    public partial bool CanRestore { get; private set; }

    private bool Light => service.Now.IsLight(device().Light);

    public override void Refresh()
    {
        var (light, now) = (Light, service.Now);
        var chosen = now.Colors(light);
        var colors = Palette.Make(light, chosen);
        CanRestore &= before.Light == light;
        IsStrong = now.HighContrast ?? device().HighContrast;
        Theme = Words.Get("Settings.Colors.Theme", Words.Get(light ? "Theme.Light" : "Theme.Dark"));
        AnyChosen = chosen.Count > 0;
        foreach (var color in Groups.SelectMany(group => group.Colors))
        {
            color.Show(colors, chosen.ContainsKey(color.Key));
        }
    }

    private void Choose(string name, Rgba? color)
    {
        CanRestore = false;
        service.Change(now => now.WithColor(Light, name, color));
    }

    [RelayCommand(CanExecute = nameof(AnyChosen))]
    private void Reset()
    {
        var light = Light;
        before = (light, service.Now.Colors(light));
        service.Change(now => now.WithColors(light, new Dictionary<string, string>()));
        CanRestore = true;
    }

    /// <summary>For somebody who did not mean to lose all their colors.</summary>
    [RelayCommand(CanExecute = nameof(CanRestore))]
    private void Restore()
    {
        CanRestore = false;
        service.Change(now => now.WithColors(before.Light, before.Colors));
    }
}

public sealed record ColorGroupViewModel(string Name, IReadOnlyList<ColorViewModel> Colors);

public sealed partial class ColorViewModel(string key, Action<string, Rgba?> choose) : ObservableObject
{
    private Rgba color;

    public string Key { get; } = key;

    public string Name { get; } = Words.Get($"Color.{key}");

    public string ResetName => Words.Get("Settings.ResetColor", Name);

    /// <summary>The color as it is, or another one to have instead.</summary>
    public Rgba Color
    {
        get => color;
        set
        {
            if (value != color)
            {
                choose(Key, value);
            }
        }
    }

    [ObservableProperty]
    [NotifyCanExecuteChangedFor(nameof(ResetCommand))]
    public partial bool IsChosen { get; private set; }

    /// <summary>Why it can hardly be read, only for what somebody chose.</summary>
    [ObservableProperty]
    public partial string? Warning { get; private set; }

    internal void Show(IReadOnlyDictionary<string, Rgba> colors, bool chosen)
    {
        SetProperty(ref color, colors[Key], nameof(Color));
        IsChosen = chosen;
        Warning = chosen && Palette.Unreadable(Key, colors) is var (other, ink, contrast)
            ? Words.Get(ink ? "Settings.HardOn" : "Settings.HardUnder", Words.Get($"Color.{other}"), contrast.ToString("0.0", System.Globalization.CultureInfo.CurrentCulture))
            : null;
    }

    [RelayCommand(CanExecute = nameof(IsChosen))]
    private void Reset() => choose(Key, null);
}

/// <summary>The languages of the editor. Anybody can add one, without waiting for us.</summary>
public sealed partial class LanguagePage : SettingsPage
{
    private readonly SettingsService service;
    private readonly LanguageFolder folder;

    public LanguagePage(SettingsService service, LanguageFolder folder)
        : base("Language", "Globe")
    {
        (this.service, this.folder) = (service, folder);
        Refresh();
    }

    /// <summary>The first one follows the device.</summary>
    [ObservableProperty]
    public partial IReadOnlyList<LanguageRow> Languages { get; private set; } = [];

    public LanguageRow? Language
    {
        get => Languages.FirstOrDefault(one => one.Code == service.Now.Language) ?? Languages[0];
        set
        {
            if (value is not null && value.Code != service.Now.Language)
            {
                service.Change(now => now with { Language = value.Code });
            }
        }
    }

    [ObservableProperty]
    public partial string? Notice { get; private set; }

    /// <summary>A file could not be read or written.</summary>
    public void Tell(string notice) => Notice = notice;

    /// <summary>What people get to translate: the language that is chosen now.</summary>
    public static (string Name, string Text) Template => ($"rowl-{Words.Language}.json", Words.Write(Words.Language));

    /// <summary>Adds the language of a file.</summary>
    public void Add(string text)
    {
        try
        {
            var added = folder.Add(text);
            Notice = Words.Get("Settings.Language.Added", added.Name);
            if (Words.Language == added.Code)
            {
                // It is used already, but these are other words.
                service.Change(now => now with { });
            }
            Refresh();
        }
        catch (FormatException)
        {
            Notice = Words.Get("Settings.Language.Unreadable");
        }
        catch (Exception error) when (error is IOException or UnauthorizedAccessException)
        {
            Notice = error.Message;
        }
    }

    [RelayCommand]
    private void Remove(string code)
    {
        try
        {
            folder.Remove(code);
        }
        catch (Exception error) when (error is IOException or UnauthorizedAccessException)
        {
            Notice = error.Message;
        }
        // Otherwise it would be chosen again as soon as somebody adds it.
        var gone = Words.Languages.All(one => one.Code != code);
        service.Change(now => gone && now.Language == code ? now with { Language = null } : now with { });
        Refresh();
    }

    public override void Refresh()
    {
        IReadOnlyList<LanguageRow> now =
        [
            new(null, Words.Get("Settings.Language.Device", Words.Find(null).Name), "", false),
            .. Words.Languages.Select(one => new LanguageRow(
                one.Code,
                one.Name,
                one.Done < 1 ? Words.Get("Settings.Language.Done", Math.Floor(one.Done * 100)) : "",
                one.IsOwn)),
        ];
        if (!now.SequenceEqual(Languages))
        {
            Languages = now;
        }
        OnPropertyChanged(nameof(Language));
    }
}

/// <param name="Code">Null for the language of the device.</param>
/// <param name="Detail">How much of it there is, if it is not everything.</param>
public sealed record LanguageRow(string? Code, string Name, string Detail, bool CanRemove);

/// <summary>Which keys do what.</summary>
public sealed partial class KeysPage : SettingsPage
{
    private readonly SettingsService service;
    private readonly ActionRegistry actions;
    private readonly IReadOnlyList<KeyRow> all;

    public KeysPage(SettingsService service, ActionRegistry actions)
        : base("Keys", "Terminal")
    {
        (this.service, this.actions) = (service, actions);
        all = [.. actions.All.Select(action => new KeyRow(action, Choose, Forget))];
        Rows = all;
        Refresh();
    }

    [ObservableProperty]
    public partial string Query { get; set; } = "";

    [ObservableProperty]
    public partial IReadOnlyList<KeyRow> Rows { get; private set; }

    [ObservableProperty]
    [NotifyCanExecuteChangedFor(nameof(ResetCommand))]
    private partial bool AnyChosen { get; set; }

    /// <summary>What happened to another action.</summary>
    [ObservableProperty]
    public partial string? Notice { get; private set; }

    public override void Refresh()
    {
        AnyChosen = service.Now.Keys.Count > 0;
        foreach (var row in all)
        {
            row.Show(actions.KeysOf(row.Action), service.Now.Keys.ContainsKey(row.Action.Id));
        }
    }

    partial void OnQueryChanged(string value)
    {
        var words = Words.Fold(value).Split(' ', StringSplitOptions.RemoveEmptyEntries);
        Rows = [.. all.Where(row => words.All(Words.Fold($"{row.Name} {row.Keys}").Contains))];
    }

    private void Choose(EditorAction action, string keys)
    {
        var loser = keys.Length == 0 ? null : all.FirstOrDefault(row => row.Action != action && row.Keys.Split('|').Contains(keys));
        Keep(actions.Choose(action, keys));
        Notice = loser is null ? null : Words.Get("Settings.Keys.Taken", loser.Name);
    }

    private void Forget(EditorAction action)
    {
        Keep(actions.Forget(action));
        Notice = null;
    }

    [RelayCommand(CanExecute = nameof(AnyChosen))]
    private void Reset()
    {
        Keep(new Dictionary<string, string>());
        Notice = null;
    }

    private void Keep(IReadOnlyDictionary<string, string> keys)
    {
        actions.Chosen = keys;
        service.Change(now => now with { Keys = keys });
    }
}

public sealed partial class KeyRow(EditorAction action, Action<EditorAction, string> choose, Action<EditorAction> forget) : ObservableObject
{
    public EditorAction Action { get; } = action;

    public string Name => Action.Name;

    public string ResetName => Words.Get("Settings.Keys.ResetOne", Name);

    /// <summary>What it listens to now, or something else to choose; nothing for no key.</summary>
    [ObservableProperty]
    public partial string Keys { get; private set; } = "";

    [ObservableProperty]
    [NotifyCanExecuteChangedFor(nameof(ResetCommand))]
    public partial bool IsChosen { get; private set; }

    public void Choose(string keys) => choose(Action, keys);

    internal void Show(string keys, bool chosen) => (Keys, IsChosen) = (keys, chosen);

    [RelayCommand(CanExecute = nameof(IsChosen))]
    private void Reset() => forget(Action);
}
