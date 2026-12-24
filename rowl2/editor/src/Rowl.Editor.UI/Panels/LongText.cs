// SPDX-License-Identifier: FSL-1.1-MIT
using Avalonia.Controls;
using Avalonia.Media;
using Rowl.Editor.Core.Script;
using Rowl.Editor.Core.ViewModels;

namespace Rowl.Editor.UI.Panels;

/// <summary>
/// Where authors write what players read. Every platform has its own control for that, with its own
/// keyboards, input methods and undo (ADR 0006).
/// </summary>
public interface ILongTextHost
{
    /// <summary>
    /// A control that shows <see cref="FieldViewModel.Text"/>, changes it with every letter, and calls
    /// <see cref="FieldViewModel.Leave"/> when the author goes somewhere else.
    /// </summary>
    Control Create(FieldViewModel field);

    /// <summary>
    /// The same for a script, as high as there is room: with its colors, with marks at the lines of
    /// <see cref="CodeText.Mistakes"/>, and with a caret that goes where <see cref="CodeText.Went"/> says.
    /// </summary>
    Control CreateCode(CodeText code);
}

/// <summary>A plain box, where a platform has nothing better.</summary>
public sealed class PlainTextHost : ILongTextHost
{
    public Control Create(FieldViewModel field)
    {
        var box = FieldView.Box(field);
        box.AcceptsReturn = true;
        box.TextWrapping = TextWrapping.Wrap;
        return box;
    }

    public Control CreateCode(CodeText code)
    {
        var box = new TextBox { AcceptsReturn = true, AcceptsTab = true, IsUndoEnabled = false, FontFamily = CodeLook.Font, Text = code.Text };
        box.TextChanged += (_, _) => code.Text = box.Text ?? "";
        box.LostFocus += (_, _) => code.Leave();
        code.PropertyChanged += (_, what) =>
        {
            if (what.PropertyName == nameof(code.Text) && box.Text != code.Text)
            {
                box.Text = code.Text;
            }
        };
        code.Inserted += text => box.SelectedText = text;
        code.Went += (line, write) =>
        {
            box.CaretIndex = CodeLook.StartOf(code.Text, line);
            if (write)
            {
                box.Focus();
            }
        };
        return box;
    }
}

/// <summary>What scripts look like on every platform.</summary>
public static class CodeLook
{
    public static FontFamily Font { get; } = FontFamily.Parse("JetBrains Mono, Cascadia Code, Consolas, Menlo, DejaVu Sans Mono, monospace");

    /// <summary>The name of the color in the theme.</summary>
    public static string ColorOf(LuauPart part) => part switch
    {
        LuauPart.Comment => "Rowl.TextQuiet",
        LuauPart.Text => "Rowl.Success",
        LuauPart.Number => "Rowl.Warning",
        LuauPart.Keyword => "Rowl.AccentText",
        LuauPart.Known => "Rowl.Note",
        _ => "Rowl.Rose",
    };

    public static IBrush BrushOf(Control control, string color) =>
        control.TryFindResource(color, control.ActualThemeVariant, out var found) && found is IBrush brush ? brush : Brushes.Gray;

    /// <param name="line">Counted from one; behind the last one it is the end.</param>
    public static int StartOf(string text, int line)
    {
        var at = 0;
        for (; line > 1; line--)
        {
            at = text.IndexOf('\n', at) + 1;
            if (at == 0)
            {
                return text.Length;
            }
        }
        return at;
    }
}
