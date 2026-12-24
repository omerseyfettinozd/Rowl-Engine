// SPDX-License-Identifier: FSL-1.1-MIT
using Avalonia.Input;
using Rowl.Editor.Core;
using Rowl.Editor.Core.ViewModels;

namespace Rowl.Editor.UI;

/// <summary>Finds what a key does.</summary>
public static class Keyboard
{
    /// <summary>The keys of an action, such as <c>Ctrl+Y|Ctrl+Shift+Z</c>. What cannot be read is left out.</summary>
    public static IEnumerable<KeyGesture> Read(string keys)
    {
        foreach (var one in keys.Split('|', StringSplitOptions.RemoveEmptyEntries))
        {
            var parts = one.Split('+');
            var held = KeyModifiers.None;
            foreach (var part in parts[..^1])
            {
                held |= part switch
                {
                    "Ctrl" => Command,
                    "Alt" => KeyModifiers.Alt,
                    "Shift" => KeyModifiers.Shift,
                    "Meta" => Command == KeyModifiers.Meta ? KeyModifiers.Control : KeyModifiers.Meta,
                    _ => KeyModifiers.None,
                };
            }
            var name = parts[^1] is [>= '0' and <= '9'] digit ? $"D{digit}" : parts[^1];
            if (!char.IsDigit(name.FirstOrDefault()) && Enum.TryParse<Key>(name, out var key))
            {
                yield return new KeyGesture(key, held);
            }
        }
    }

    /// <summary>The keys as an action has them; null as long as only keys are held that need others.</summary>
    public static string? Write(KeyEventArgs pressed)
    {
        var key = KeyOf(pressed);
        if (key is Key.None or Key.LeftCtrl or Key.RightCtrl or Key.LeftAlt or Key.RightAlt or Key.LeftShift or Key.RightShift
            or Key.LWin or Key.RWin or Key.System or Key.DeadCharProcessed or Key.ImeProcessed or Key.Enter)
        {
            return null;
        }
        var held = pressed.KeyModifiers;
        var parts = new List<string>();
        void Add(KeyModifiers one, string name)
        {
            if (held.HasFlag(one))
            {
                parts.Add(name);
            }
        }
        Add(Command, "Ctrl");
        Add(KeyModifiers.Alt, "Alt");
        Add(KeyModifiers.Shift, "Shift");
        Add(Command == KeyModifiers.Meta ? KeyModifiers.Control : KeyModifiers.Meta, "Meta");
        parts.Add(key is >= Key.D0 and <= Key.D9 ? $"{key - Key.D0}" : $"{key}");
        return string.Join('+', parts);
    }

    /// <summary>The keys as they are written on the keyboard.</summary>
    public static string InWords(string keys) => string.Join(", ", keys.Split('|', StringSplitOptions.RemoveEmptyEntries).Select(one =>
        string.Join('+', one.Split('+').Select(part => part switch
        {
            "Ctrl" when Command == KeyModifiers.Meta => "⌘",
            "Alt" when Command == KeyModifiers.Meta => "⌥",
            "Meta" => Command == KeyModifiers.Meta ? "⌃" : "Win",
            "Space" or "Left" or "Right" or "Up" or "Down" => Words.Get($"Key.{part}"),
            "OemComma" => ",",
            "OemPeriod" => ".",
            "OemPlus" => "+",
            "OemMinus" => "-",
            _ => part.StartsWith("Oem", StringComparison.Ordinal) ? part[3..] : part,
        }))));

    /// <summary>On a Mac another key is held for what is held with Ctrl elsewhere.</summary>
    internal static KeyModifiers Command => OperatingSystem.IsMacOS() ? KeyModifiers.Meta : KeyModifiers.Control;

    /// <summary>With Shift a digit is another sign, and which one depends on the keyboard; the key is the same.</summary>
    private static Key KeyOf(KeyEventArgs pressed) => pressed.PhysicalKey is >= PhysicalKey.Digit0 and <= PhysicalKey.Digit9
        ? Key.D0 + (pressed.PhysicalKey - PhysicalKey.Digit0)
        : pressed.Key;

    /// <summary>What these keys do now; null if nothing.</summary>
    public static EditorAction? Find(ActionRegistry actions, KeyEventArgs pressed)
    {
        var key = KeyOf(pressed);
        return actions.All.FirstOrDefault(action =>
            Read(actions.KeysOf(action)).Any(one => one.Key == key && one.KeyModifiers == pressed.KeyModifiers) && action.CanRun());
    }
}
