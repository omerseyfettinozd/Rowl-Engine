// SPDX-License-Identifier: FSL-1.1-MIT
using Avalonia.Input;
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
                    "Ctrl" => KeyModifiers.Control,
                    "Alt" => KeyModifiers.Alt,
                    "Shift" => KeyModifiers.Shift,
                    "Meta" => KeyModifiers.Meta,
                    _ => KeyModifiers.None,
                };
            }
            var name = parts[^1] is [>= '0' and <= '9'] digit ? $"D{digit}" : parts[^1];
            if (Enum.TryParse<Key>(name, out var key))
            {
                yield return new KeyGesture(key, held);
            }
        }
    }

    /// <summary>What these keys do now; null if nothing.</summary>
    public static EditorAction? Find(ActionRegistry actions, KeyEventArgs pressed)
    {
        // With Shift a digit is another sign, and which one depends on the keyboard; the key is the same.
        var key = pressed.PhysicalKey is >= PhysicalKey.Digit0 and <= PhysicalKey.Digit9
            ? Key.D0 + (pressed.PhysicalKey - PhysicalKey.Digit0)
            : pressed.Key;
        return actions.All.FirstOrDefault(action =>
            Read(action.Keys).Any(one => one.Key == key && one.KeyModifiers == pressed.KeyModifiers) && action.CanRun());
    }
}
