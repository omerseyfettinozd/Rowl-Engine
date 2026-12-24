// SPDX-License-Identifier: FSL-1.1-MIT
using System.Diagnostics.CodeAnalysis;
using Avalonia;
using Avalonia.Controls;
using Avalonia.Controls.Primitives;
using Avalonia.Controls.Primitives.PopupPositioning;
using Avalonia.Controls.Shapes;
using Avalonia.Input.Platform;
using Avalonia.Media;
using Rowl.Editor.Core.ViewModels;
using Rowl.Editor.UI.Theme;

namespace Rowl.Editor.UI.Panels;

/// <summary>Shows what can be done as a menu.</summary>
internal static class OfferMenu
{
    /// <param name="at">Where on the control; without it the menu is below it.</param>
    public static void Show(Control on, IReadOnlyList<Offer> offers, Func<string, string> keysOf, Point? at = null, Func<string, IBrush?>? brushOf = null)
    {
        var menu = new MenuFlyout { Placement = PlacementMode.BottomEdgeAlignedLeft };
        if (at is { } place)
        {
            (menu.Placement, menu.PlacementAnchor, menu.PlacementGravity) = (PlacementMode.AnchorAndGravity, PopupAnchor.TopLeft, PopupGravity.BottomRight);
            (menu.HorizontalOffset, menu.VerticalOffset) = (place.X, place.Y);
        }
        foreach (var offer in offers)
        {
            if (offer.IsDanger && menu.Items.Count > 0)
            {
                menu.Items.Add(new Separator());
            }
            menu.Items.Add(Item(offer, keysOf, brushOf));
        }
        FlyoutBase.SetAttachedFlyout(on, menu);
        menu.ShowAt(on);
    }

    private static MenuItem Item(Offer offer, Func<string, string> keysOf, Func<string, IBrush?>? brushOf)
    {
        var item = new MenuItem { Header = offer.Name, InputGesture = Keyboard.Read(keysOf(offer.Action)).FirstOrDefault() };
        item.Icon = offer.Icon.Length > 0 ? new Icon(offer.Icon)
            : offer.Color is { } color ? new Ellipse { Width = 10, Height = 10, Fill = brushOf?.Invoke(color) } : null;
        item.Classes.Set("danger", offer.IsDanger);
        foreach (var one in offer.Inside ?? [])
        {
            item.Items.Add(Item(one, keysOf, brushOf));
        }
        if (offer.Run is { } run)
        {
            item.Click += (_, what) =>
            {
                what.Handled = true;
                run();
            };
        }
        return item;
    }
}

/// <summary>The clipboard. Other programs may hold it, and every system tells that in another way.</summary>
internal static class Board
{
    [SuppressMessage("Design", "CA1031", Justification = "Nothing that a clipboard does may end the editor.")]
    public static async Task<bool> WriteAsync(Visual from, string text, Action<Exception> tell)
    {
        try
        {
            if (TopLevel.GetTopLevel(from)?.Clipboard is { } board)
            {
                await board.SetTextAsync(text);
                return true;
            }
        }
        catch (Exception error)
        {
            tell(error);
        }
        return false;
    }

    /// <summary>Nothing if it could not be read.</summary>
    [SuppressMessage("Design", "CA1031", Justification = "Nothing that a clipboard does may end the editor.")]
    public static async Task<(bool Done, string? Text)> ReadAsync(Visual from, Action<Exception> tell)
    {
        try
        {
            if (TopLevel.GetTopLevel(from)?.Clipboard is { } board)
            {
                return (true, await board.TryGetTextAsync());
            }
        }
        catch (Exception error)
        {
            tell(error);
        }
        return (false, null);
    }
}
