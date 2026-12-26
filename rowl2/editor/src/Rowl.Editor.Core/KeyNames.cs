// SPDX-License-Identifier: FSL-1.1-MIT
namespace Rowl.Editor.Core;

/// <summary>Says keys as they are written on the keyboard.</summary>
public static class KeyNames
{
    /// <summary>Each of <c>Ctrl+Y|Ctrl+Shift+Z</c>.</summary>
    public static IEnumerable<string> Each(string keys)
    {
        ArgumentNullException.ThrowIfNull(keys);
        var isMac = OperatingSystem.IsMacOS();
        return keys.Split('|', StringSplitOptions.RemoveEmptyEntries).Select(one =>
            string.Join('+', one.Split('+').Select(part => part switch
            {
                "Ctrl" when isMac => "⌘",
                "Alt" when isMac => "⌥",
                "Meta" => isMac ? "⌃" : "Win",
                "Space" or "Left" or "Right" or "Up" or "Down" => Words.Get($"Key.{part}"),
                "OemComma" => ",",
                "OemPeriod" => ".",
                "OemPlus" => "+",
                "OemMinus" => "-",
                _ => part.StartsWith("Oem", StringComparison.Ordinal) ? part[3..] : part,
            })));
    }

    public static string Of(string keys) => string.Join(", ", Each(keys));
}

/// <summary>Something that can be done: how it is called in the language of the editor, and its keys as they are now.</summary>
public sealed record NamedKeys(string Id, string Name, string Keys);
