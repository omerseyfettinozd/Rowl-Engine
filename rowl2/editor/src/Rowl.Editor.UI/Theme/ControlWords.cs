// SPDX-License-Identifier: FSL-1.1-MIT
using Avalonia;
using Rowl.Editor.Core;

namespace Rowl.Editor.UI.Theme;

/// <summary>The words that the controls bring along, such as those in the menu of every text box.</summary>
internal static class ControlWords
{
    private static readonly string[] Bar =
    [
        "ScrollHere", "Top", "Bottom", "LeftEdge", "RightEdge", "PageUp", "PageDown", "PageLeft", "PageRight",
        "ScrollUp", "ScrollDown", "ScrollLeft", "ScrollRight",
    ];

    /// <summary>Says them in the language of the editor.</summary>
    public static void Speak(Application app)
    {
        app.Resources["StringTextFlyoutCutText"] = Words.Get("Action.cut");
        app.Resources["StringTextFlyoutCopyText"] = Words.Get("Action.copy");
        app.Resources["StringTextFlyoutPasteText"] = Words.Get("Action.paste");
        foreach (var name in Bar)
        {
            app.Resources["StringScrollBar" + name] = Words.Get("ScrollBar." + name);
        }
    }
}
