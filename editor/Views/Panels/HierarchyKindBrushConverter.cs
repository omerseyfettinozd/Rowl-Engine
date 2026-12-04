using System;
using System.Globalization;
using Avalonia;
using Avalonia.Controls;
using Avalonia.Data.Converters;
using Avalonia.Media;

namespace RowlEngine.Editor.Views.Panels;

/// <summary>Nesne türü anahtarını temadaki HierarchyKind.* fırçasına çevirir.</summary>
public sealed class HierarchyKindBrushConverter : IValueConverter
{
    public static HierarchyKindBrushConverter Instance { get; } = new();

    public object? Convert(object? value, Type targetType, object? parameter, CultureInfo culture)
    {
        var app = Application.Current;
        if (app is null) return null;
        string key = "HierarchyKind." + (value as string ?? "empty");
        if (app.TryGetResource(key, app.ActualThemeVariant, out object? brush) && brush is IBrush b)
            return b;
        return app.TryGetResource("HierarchyKind.other", app.ActualThemeVariant, out object? other) ? other as IBrush : null;
    }

    public object? ConvertBack(object? value, Type targetType, object? parameter, CultureInfo culture) =>
        throw new NotSupportedException();
}
