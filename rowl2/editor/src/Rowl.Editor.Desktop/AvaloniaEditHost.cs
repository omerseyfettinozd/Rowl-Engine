// SPDX-License-Identifier: FSL-1.1-MIT
using System.ComponentModel;
using Avalonia.Automation;
using Avalonia.Controls;
using Avalonia.Input;
using Avalonia.Interactivity;
using Avalonia.Markup.Xaml.Styling;
using Avalonia.Styling;
using Avalonia.VisualTree;
using AvaloniaEdit;
using Rowl.Editor.Core.ViewModels;
using Rowl.Editor.UI.Panels;

namespace Rowl.Editor.Desktop;

/// <summary>Long texts on desktops: made for texts of any length (ADR 0006).</summary>
internal sealed class AvaloniaEditHost : ILongTextHost
{
    private static readonly Uri Look = new("avares://AvaloniaEdit/Themes/Fluent/AvaloniaEdit.xaml");

    /// <summary>Without these the control has no look and cannot be written in.</summary>
    public static IEnumerable<IStyle> Styles => [new StyleInclude(Look) { Source = Look }];

    public Control Create(FieldViewModel field)
    {
        var editor = new TextEditor
        {
            WordWrap = true,
            ShowLineNumbers = false,
            MinHeight = 48,
            MaxHeight = 320,
            Text = field.Text,
        };
        // It has the focus, and not the editor around it.
        AutomationProperties.SetName(editor.TextArea, field.Label);
        // It would hand the focus back to what is in it, on the way out as well.
        editor.Focusable = false;
        // Nobody writes a tab into a story, and whoever has no mouse would never come out again.
        editor.TextArea.AddHandler(InputElement.KeyDownEvent, (_, pressed) => pressed.Handled = pressed switch
        {
            { Key: Key.Tab, KeyModifiers: KeyModifiers.None } => Leave(editor, NavigationDirection.Next),
            { Key: Key.Tab, KeyModifiers: KeyModifiers.Shift } => Leave(editor, NavigationDirection.Previous),
            _ => pressed.Handled,
        }, RoutingStrategies.Tunnel);
        // The project has its own steps to take back.
        editor.Document.UndoStack.SizeLimit = 0;
        editor.TextChanged += (_, _) => field.Text = editor.Text;
        editor.TextArea.LostFocus += (_, _) => field.Leave();
        field.PropertyChanged += (object? _, PropertyChangedEventArgs what) =>
        {
            if (what.PropertyName == nameof(field.Text) && editor.Text != field.Text)
            {
                var caret = editor.CaretOffset;
                editor.Text = field.Text;
                editor.CaretOffset = Math.Min(caret, editor.Document.TextLength);
            }
        };
        KeepStill(editor);
        return editor;
    }

    public Control CreateCode(CodeText code) => new CodeEditor(code).Editor;

    /// <summary>Goes to what is before or behind a text.</summary>
    private static bool Leave(TextEditor editor, NavigationDirection way)
    {
        if (TopLevel.GetTopLevel(editor) is not { } top)
        {
            return false;
        }
        // On the way back Avalonia finds the text itself before the text.
        var next = way == NavigationDirection.Next
            ? top.FocusManager?.FindNextElement(way)
            : top.GetVisualDescendants().TakeWhile(one => one != editor).OfType<InputElement>()
                .LastOrDefault(one => one is { Focusable: true, IsTabStop: true, IsEffectivelyVisible: true, IsEffectivelyEnabled: true });
        next?.Focus(NavigationMethod.Tab);
        return true;
    }

    private static void KeepStill(TextEditor editor)
    {
        // A press may show the caret by scrolling the panel. The text would move below the pointer, which
        // selects it, and the next letter would replace it: so nothing scrolls until the button is up.
        var pressed = false;
        editor.AddHandler(InputElement.PointerPressedEvent, (_, _) => pressed = true, RoutingStrategies.Tunnel);
        editor.AddHandler(InputElement.PointerReleasedEvent, (_, _) => pressed = false, RoutingStrategies.Tunnel);
        editor.AddHandler(InputElement.PointerCaptureLostEvent, (_, _) => pressed = false, handledEventsToo: true);
        editor.AddHandler(Control.RequestBringIntoViewEvent, (_, what) => what.Handled |= pressed);
    }
}
