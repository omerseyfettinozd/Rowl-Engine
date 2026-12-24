// SPDX-License-Identifier: FSL-1.1-MIT
using Avalonia;
using Avalonia.Controls;
using Avalonia.Media;
using Avalonia.Platform;
using Avalonia.Styling;
using Rowl.Editor.Core.Services;
using Rowl.Editor.Core.Theme;

namespace Rowl.Editor.UI.Theme;

/// <summary>
/// Gives every control the colors of <see cref="Palette"/>. Each color has one brush for each theme,
/// which stays the same for as long as the program runs; a new color is seen everywhere at once.
/// </summary>
public sealed class Look
{
    private readonly Dictionary<string, SolidColorBrush> dark = Brushes();
    private readonly Dictionary<string, SolidColorBrush> light = Brushes();
    private readonly Application app;
    private readonly SettingsService settings;

    public Look(Application app, SettingsService settings)
    {
        (this.app, this.settings) = (app, settings);
        app.Resources.ThemeDictionaries[ThemeVariant.Dark] = Resources(dark);
        app.Resources.ThemeDictionaries[ThemeVariant.Light] = Resources(light);
        if (app.PlatformSettings is { } platform)
        {
            platform.ColorValuesChanged += (_, _) => Apply();
        }
        settings.Changed += Apply;
        Apply();
    }

    /// <summary>What the device itself is set to.</summary>
    public (bool Light, bool HighContrast) Device
    {
        get
        {
            var colors = app.PlatformSettings?.GetColorValues();
            return (colors?.ThemeVariant == PlatformThemeVariant.Light, colors?.ContrastPreference == ColorContrastPreference.High);
        }
    }

    /// <summary>Something else than colors is another one now.</summary>
    public event Action? Changed;

    public double Scale => settings.Now.Scale;

    public bool LessMotion => settings.Now.LessMotion;

    private void Apply()
    {
        var (now, device) = (settings.Now, Device);
        var strong = now.HighContrast ?? device.HighContrast;
        Paint(dark, Palette.Make(false, now.DarkColors, strong));
        Paint(light, Palette.Make(true, now.LightColors, strong));
        app.RequestedThemeVariant = now.IsLight(device.Light) ? ThemeVariant.Light : ThemeVariant.Dark;
        Changed?.Invoke();
    }

    private static Dictionary<string, SolidColorBrush> Brushes() => Palette.Names.ToDictionary(name => name, _ => new SolidColorBrush());

    private static void Paint(Dictionary<string, SolidColorBrush> brushes, Dictionary<string, Rgba> colors)
    {
        foreach (var (name, brush) in brushes)
        {
            brush.Color = colors[name].ToColor();
        }
    }

    private static ResourceDictionary Resources(Dictionary<string, SolidColorBrush> brushes)
    {
        var all = new ResourceDictionary();
        foreach (var (name, brush) in brushes)
        {
            all[$"Rowl.{name}"] = brush;
        }
        foreach (var (name, keys) in Fluent)
        {
            var brush = name.Length == 0 ? Avalonia.Media.Brushes.Transparent : (IBrush)brushes[name];
            foreach (var key in keys.Split((char[]?)null, StringSplitOptions.RemoveEmptyEntries))
            {
                all[key] = brush;
            }
        }
        return all;
    }

    /// <summary>The names that the controls of Avalonia have for the same things.</summary>
    private static readonly (string Color, string Keys)[] Fluent =
    [
        ("", """
            ButtonBorderBrushDisabled ToggleButtonBackground ToggleButtonBackgroundDisabled
            ToggleButtonBorderBrush ToggleButtonBorderBrushPointerOver ToggleButtonBorderBrushPressed
            ToggleButtonBorderBrushDisabled ToggleButtonBorderBrushChecked
            ComboBoxItemBackground MenuFlyoutItemBackground MenuFlyoutItemBackgroundDisabled
            SystemControlTransparentBrush
            """),
        ("Button", "ButtonBackground ButtonBackgroundDisabled RepeatButtonBackground"),
        ("Raised", "ButtonBackgroundPointerOver ButtonBackgroundPressed RepeatButtonBackgroundPointerOver RepeatButtonBackgroundPressed"),
        ("Line", """
            ButtonBorderBrush ButtonBorderBrushPointerOver ButtonBorderBrushPressed RepeatButtonBorderBrush
            TextControlBorderBrush TextControlBorderBrushDisabled ComboBoxBorderBrush ComboBoxBorderBrushDisabled
            ComboBoxDropDownBorderBrush MenuFlyoutPresenterBorderBrush FlyoutBorderThemeBrush ToolTipBorderBrush
            """),
        ("LineStrong", """
            TextControlBorderBrushPointerOver ComboBoxBorderBrushPointerOver ComboBoxBorderBrushPressed
            CheckBoxCheckBackgroundStrokeUnchecked CheckBoxCheckBackgroundStrokeUncheckedPointerOver
            CheckBoxCheckBackgroundStrokeUncheckedPressed
            ScrollBarThumbBackgroundColor ScrollBarPanningThumbBackground ScrollBarThumbFillPointerOver
            """),
        ("LineThin", """
            ToggleButtonBackgroundPointerOver ToggleButtonBackgroundPressed
            ComboBoxItemBackgroundPointerOver ComboBoxItemBackgroundPressed
            MenuFlyoutItemBackgroundPointerOver MenuFlyoutItemBackgroundPressed
            SystemControlHighlightListLowBrush SystemControlHighlightListMediumBrush
            """),
        ("Text", """
            ButtonForeground ButtonForegroundPointerOver ButtonForegroundPressed ButtonForegroundDisabled
            RepeatButtonForeground RepeatButtonForegroundPointerOver RepeatButtonForegroundPressed
            ToggleButtonForegroundPointerOver ToggleButtonForegroundPressed ToggleButtonForegroundChecked
            ToggleButtonForegroundCheckedPointerOver ToggleButtonForegroundCheckedPressed
            TextControlForeground TextControlForegroundPointerOver TextControlForegroundFocused TextControlForegroundDisabled
            ComboBoxForeground ComboBoxForegroundFocused ComboBoxForegroundFocusedPressed ComboBoxForegroundDisabled
            ComboBoxItemForeground ComboBoxItemForegroundPointerOver ComboBoxItemForegroundPressed ComboBoxItemForegroundSelected
            ComboBoxItemForegroundSelectedPointerOver ComboBoxItemForegroundSelectedPressed
            MenuFlyoutItemForeground MenuFlyoutItemForegroundPointerOver MenuFlyoutItemForegroundPressed
            CheckBoxForegroundUnchecked CheckBoxForegroundUncheckedPointerOver CheckBoxForegroundUncheckedPressed
            CheckBoxForegroundChecked CheckBoxForegroundCheckedPointerOver CheckBoxForegroundCheckedPressed
            SystemControlHighlightAltBaseHighBrush SystemControlForegroundBaseHighBrush
            """),
        ("TextSecond", """
            ToggleButtonForeground ToggleButtonForegroundDisabled ComboBoxDropDownGlyphForeground
            TextControlButtonForeground MenuFlyoutSubItemChevron MenuFlyoutSubItemChevronPointerOver
            """),
        ("TextQuiet", """
            TextControlPlaceholderForeground TextControlPlaceholderForegroundPointerOver TextControlPlaceholderForegroundFocused
            ComboBoxPlaceHolderForeground MenuFlyoutItemForegroundDisabled ComboBoxItemForegroundDisabled
            MenuFlyoutItemKeyboardAcceleratorTextForeground ScrollBarThumbFillPressed
            """),
        ("Window", """
            TextControlBackground TextControlBackgroundPointerOver TextControlBackgroundFocused TextControlBackgroundDisabled
            ComboBoxBackground ComboBoxBackgroundPointerOver ComboBoxBackgroundPressed ComboBoxBackgroundDisabled
            ComboBoxBackgroundUnfocused CheckBoxCheckBackgroundFillUnchecked CheckBoxCheckBackgroundFillUncheckedPointerOver
            SystemControlBackgroundAltHighBrush
            """),
        ("Overlay", "ComboBoxDropDownBackground MenuFlyoutPresenterBackground FlyoutPresenterBackground SystemControlTransientBackgroundBrush"),
        ("Accent", """
            TextControlBorderBrushFocused ComboBoxBackgroundBorderBrushFocused SystemControlHighlightAccentBrush
            CheckBoxCheckBackgroundFillChecked CheckBoxCheckBackgroundFillCheckedPointerOver CheckBoxCheckBackgroundFillCheckedPressed
            SliderTrackValueFill SliderTrackValueFillPointerOver SliderTrackValueFillPressed
            SliderThumbBackground SliderThumbBackgroundPointerOver SliderThumbBackgroundPressed
            SystemControlFocusVisualPrimaryBrush
            """),
        ("Button", "SliderTrackFill SliderTrackFillPointerOver SliderTrackFillPressed"),
        ("AccentInk", "CheckBoxCheckGlyphForegroundChecked CheckBoxCheckGlyphForegroundCheckedPointerOver CheckBoxCheckGlyphForegroundCheckedPressed"),
        ("AccentSoft", """
            ToggleButtonBackgroundChecked ToggleButtonBackgroundCheckedPointerOver ToggleButtonBackgroundCheckedPressed
            ComboBoxItemBackgroundSelected ComboBoxItemBackgroundSelectedPointerOver ComboBoxItemBackgroundSelectedPressed
            SystemControlHighlightListAccentLowBrush
            SystemControlHighlightListAccentMediumBrush SystemControlHighlightListAccentHighBrush
            """),
        ("Note", "ToolTipBackground"),
        ("NoteInk", "ToolTipForeground"),
        ("Error", "SystemControlErrorTextForegroundBrush"),
    ];
}

public static class Colors
{
    public static Color ToColor(this Rgba color) => new((byte)Math.Round(color.Solid * 255), color.Red, color.Green, color.Blue);
}
