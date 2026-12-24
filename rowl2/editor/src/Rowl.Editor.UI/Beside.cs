// SPDX-License-Identifier: FSL-1.1-MIT
using Avalonia;
using Avalonia.Controls;

namespace Rowl.Editor.UI;

/// <summary>Something that belongs to a text: right of it, or under it where the text would get too narrow.</summary>
internal sealed class Beside : Panel
{
    private const double Room = 200;
    private readonly Control main;
    private readonly Control side;
    private bool under;

    public Beside(Control main, Control side)
    {
        (this.main, this.side) = (main, side);
        Children.AddRange([main, side]);
    }

    protected override Size MeasureOverride(Size availableSize)
    {
        side.Measure(availableSize.WithHeight(double.PositiveInfinity));
        under = availableSize.Width - side.DesiredSize.Width < Room;
        main.Measure(under ? availableSize : availableSize.WithWidth(availableSize.Width - side.DesiredSize.Width));
        var (text, other) = (main.DesiredSize, side.DesiredSize);
        return under
            ? new Size(Math.Max(text.Width, other.Width), text.Height + other.Height)
            : new Size(text.Width + other.Width, Math.Max(text.Height, other.Height));
    }

    protected override Size ArrangeOverride(Size finalSize)
    {
        var other = side.DesiredSize.Constrain(finalSize);
        if (under)
        {
            main.Arrange(new Rect(0, 0, finalSize.Width, finalSize.Height - other.Height));
            side.Arrange(new Rect(0, finalSize.Height - other.Height, other.Width, other.Height));
        }
        else
        {
            main.Arrange(new Rect(0, 0, finalSize.Width - other.Width, finalSize.Height));
            side.Arrange(new Rect(finalSize.Width - other.Width, 0, other.Width, finalSize.Height));
        }
        return finalSize;
    }
}
