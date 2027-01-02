// SPDX-License-Identifier: FSL-1.1-MIT
using Avalonia;
using Avalonia.Automation;
using Avalonia.Controls;
using Avalonia.Input;
using Rowl.Editor.Core;

namespace Rowl.Editor.UI.Panels;

/// <summary>Lets somebody write a name right where it stands.</summary>
/// <param name="above">Lies above what has the names.</param>
internal sealed class InlineName(Canvas above)
{
    private const double Least = 28;
    private TextBox? box;
    private Action? finish;

    public bool IsOpen => box is not null;

    /// <summary>What is written until now is the name.</summary>
    public void Finish() => finish?.Invoke();

    /// <param name="area">Where the name stands, on the canvas.</param>
    /// <param name="width">A name is often longer than the place that it has.</param>
    /// <param name="take">Gets the name.</param>
    /// <param name="end">Told when it is over, and whether somebody was still in it.</param>
    public void Open(Rect area, double width, string name, Action<string> take, Action<bool> end)
    {
        Finish();
        var own = new TextBox { Text = name, Name = "Rename" };
        AutomationProperties.SetName(own, Words.Get("Action.rename"));
        box = own;
        void End(bool keep, bool goesOn = false)
        {
            if (box != own)
            {
                return;
            }
            (box, finish) = (null, null);
            // Who goes on to something else is not brought back.
            var isHere = !goesOn && own.IsKeyboardFocusWithin;
            above.Children.Remove(own);
            // What nobody has changed may have another name by now.
            if (keep && own.Text != name)
            {
                take(own.Text ?? "");
            }
            end(isHere);
        }
        own.LostFocus += (_, _) => End(keep: true);
        own.KeyDown += (_, pressed) =>
        {
            if (pressed.Key is Key.Escape or Key.Enter)
            {
                pressed.Handled = true;
                End(keep: pressed.Key != Key.Escape);
            }
        };
        finish = () => End(keep: true, goesOn: true);
        above.Children.Add(own);
        (own.Width, own.MinHeight) = (Math.Min(width, Math.Max(above.Bounds.Width - 8, 80)), Least);
        own.UpdateLayout();
        Canvas.SetLeft(own, Math.Clamp(area.X, 0, Math.Max(0, above.Bounds.Width - own.Width)));
        Canvas.SetTop(own, Math.Clamp(area.Center.Y - (own.Bounds.Height / 2), 0, Math.Max(0, above.Bounds.Height - own.Bounds.Height)));
        own.Focus();
        own.SelectAll();
    }
}
