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
        }
        return size;
    }
}
