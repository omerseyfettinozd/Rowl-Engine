using System;
using System.Collections.Generic;
using System.Globalization;
using Avalonia.Data.Converters;
using RowlEngine.Editor.Services.Strings;

namespace RowlEngine.Editor.Views;

/// <summary>
/// İçeride anahtar olarak kullanılan sabit değerleri (tür etiketi, süzgeç, arama türü,
/// tema adı) yalnız EKRANDA etkin dile çevirir. Değerin kendisi değişmez: kayıtlı
/// ayarlar, karşılaştırmalar ve testler aynı kalır. Bilinmeyen değer olduğu gibi döner
/// (ör. konuşmacı adları).
/// </summary>
public sealed class CanonicalLabelConverter : IValueConverter, IMultiValueConverter
{
    public static CanonicalLabelConverter Instance { get; } = new();

    private static readonly Dictionary<string, string> Keys = new(StringComparer.Ordinal)
    {
        ["Tümü"] = "Canon.All",
        ["Görsel"] = "Canon.Image",
        ["Ses"] = "Canon.Audio",
        ["Betik"] = "Canon.Script",
        ["Paket"] = "Canon.Package",
        ["Klasör"] = "Canon.Folder",
        ["Dosya"] = "Canon.File",
        ["Seçim"] = "Canon.Choice",
        ["Kamera"] = "Canon.Camera",
        ["Geçiş"] = "Canon.Transition",
        ["Koşul"] = "Canon.Condition",
        ["Değişken"] = "Canon.Variable",
        ["Diyalog"] = "Canon.Dialogue",
        ["Karakter"] = "Canon.Character",
        ["Paket "] = "Canon.Package",
        ["dialogue"] = "Canon.Dialogue",
        ["choice"] = "Canon.Choice",
        ["condition"] = "Canon.Condition",
        ["variable"] = "Canon.Variable",
        ["script"] = "Canon.Script",
        ["transition"] = "Canon.Transition",
        ["camera"] = "Canon.Camera",
        ["audio"] = "Canon.Audio",
        ["jump"] = "Canon.Jump",
        ["Kemik Beyazı (Karanlık)"] = "Canon.Theme.BoneDark",
        ["Saf Siyah (OLED)"] = "Canon.Theme.OledBlack",
    };

    public object? Convert(object? value, Type targetType, object? parameter, CultureInfo culture)
    {
        if (value is not string s) return value;
        return Keys.TryGetValue(s, out string? key) ? EditorStrings.T(key) : s;
    }

    /// <summary>Çoklu bağlama: [0] = değer, [1] = etkin dil (dil değişince yeniden hesaplanır).</summary>
    public object? Convert(IList<object?> values, Type targetType, object? parameter, CultureInfo culture) =>
        values.Count > 0 ? Convert(values[0], targetType, parameter, culture) : null;

    public object? ConvertBack(object? value, Type targetType, object? parameter, CultureInfo culture) =>
        throw new NotSupportedException();
}
