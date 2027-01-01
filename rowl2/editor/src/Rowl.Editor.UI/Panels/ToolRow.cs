// SPDX-License-Identifier: FSL-1.1-MIT
using Avalonia;
using Avalonia.Controls;

namespace Rowl.Editor.UI.Panels;

/// <summary>Buttons side by side, below each other where there is no room; some can be at the other end.</summary>
public sealed class ToolRow : WrapPanel
{
    /// <summary>This one and all behind it stand at the far end of their row; null for none.</summary>
    public Control? FarFrom
    {
        get;
        set
        {
            if (field != value)
            {
                field = value;
                InvalidateArrange();
            }
        }
    }

    /// <summary>This one stands in the middle of the row, where there is room for that; null for none.</summary>
    public Control? InMiddle { get; set; }

    protected override Size ArrangeOverride(Size finalSize)
    {
        var size = base.ArrangeOverride(finalSize);
        if (FarFrom is { IsVisible: true } first)
        {
            var far = Children.Skip(Children.IndexOf(first)).Where(one => one.IsVisible && one.Bounds.Y == first.Bounds.Y).ToList();
            var free = finalSize.Width - far.Max(one => one.Bounds.Right + one.Margin.Right);
            foreach (var one in far)
            {
                one.Arrange(one.Bounds.Inflate(one.Margin).Translate(new Vector(Math.Max(free, 0), 0)));
            }
            if (InMiddle is { IsVisible: true } middle && Math.Abs(middle.Bounds.Center.Y - first.Bounds.Center.Y) < 8)
            {
                // Between what is before it and what is at the far end.
                var (least, most) = (middle.Bounds.X, first.Bounds.X - ItemSpacing - middle.Bounds.Width);
                middle.Arrange(middle.Bounds.WithX(Math.Max(least, Math.Min((finalSize.Width - middle.Bounds.Width) / 2, most))));
            }
        }
        return size;
    }
}
