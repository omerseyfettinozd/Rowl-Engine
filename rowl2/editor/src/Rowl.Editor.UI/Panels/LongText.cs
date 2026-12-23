// SPDX-License-Identifier: FSL-1.1-MIT
using Avalonia.Controls;
using Avalonia.Media;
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
}
