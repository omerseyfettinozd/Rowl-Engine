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
    public SettingsViewModel(SettingsService service, Func<(bool Light, bool HighContrast)> device)
    {
        this.service = service;
        Pages = [new AppearancePage(service, device), new ColorsPage(service, device)];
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
