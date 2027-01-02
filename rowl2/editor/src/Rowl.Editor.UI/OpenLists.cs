// SPDX-License-Identifier: FSL-1.1-MIT
using Avalonia;
using Avalonia.Controls;
using Avalonia.Controls.Primitives;
using Avalonia.Input;
using Avalonia.Interactivity;
using Avalonia.VisualTree;

namespace Rowl.Editor.UI;

/// <summary>Menus and lists that lie over the editor now. The button of a phone that leads back closes them first.</summary>
internal static class OpenLists
{
    private static readonly List<Popup> Open = [];

    static OpenLists()
    {
        Popup.IsOpenProperty.Changed.Subscribe(new Watcher());
        // What happens in a menu may end at its popup and never reach the window.
        Listen<TopLevel>();
        Listen<Popup>();
        // A hint lies over what comes next. Whoever goes there wants that, and not the hint, which would catch the click.
        InputElement.PointerEnteredEvent.AddClassHandler<ToolTip>((hint, _) =>
        {
            if (Hints.LastOrDefault(one => one.Child == hint)?.PlacementTarget is { } about)
            {
                ToolTip.SetIsOpen(about, false);
            }
        }, RoutingStrategies.Direct, handledEventsToo: true);
    }

    private static IEnumerable<Popup> Hints => Open.Where(one => one.Child is ToolTip);

    private static void Listen<T>()
        where T : Interactive
    {
        InputElement.KeyDownEvent.AddClassHandler<T>((at, what) => Pressed?.Invoke(WindowOf(at), what), RoutingStrategies.Tunnel, handledEventsToo: true);
        InputElement.PointerPressedEvent.AddClassHandler<T>((at, what) => Pressed?.Invoke(WindowOf(at), what), RoutingStrategies.Tunnel, handledEventsToo: true);
    }

    /// <summary>A key or a finger goes down in a window, and nobody has done anything with it yet.</summary>
    public static event Action<TopLevel?, RoutedEventArgs>? Pressed;

    /// <summary>Has to run before the first of them opens.</summary>
    public static void Watch()
    {
    }

    /// <summary>How many there are in this window.</summary>
    public static int Count(TopLevel? window) => Open.Count(one => IsIn(one, window));

    // A hint is no place that somebody went to.
    private static bool IsIn(Popup one, TopLevel? window) =>
        one.Child is not ToolTip && WindowOf(one) == window;

    private static TopLevel? WindowOf(Interactive at) =>
        TopLevel.GetTopLevel(at is Popup one ? one.PlacementTarget ?? one.GetVisualParent() ?? one : at);

    /// <summary>Closes the one that was opened last in this window; whether there was one.</summary>
    public static bool Close(TopLevel? window)
    {
        var last = Open.FindLast(one => IsIn(one, window));
        last?.Close();
        return last is not null;
    }

    private sealed class Watcher : IObserver<AvaloniaPropertyChangedEventArgs<bool>>
    {
        public void OnNext(AvaloniaPropertyChangedEventArgs<bool> what)
        {
            if (what.Sender is Popup popup)
            {
                Open.Remove(popup);
                if (popup.IsOpen)
                {
                    Open.Add(popup);
                }
            }
        }

        public void OnError(Exception error)
        {
        }

        public void OnCompleted()
        {
        }
    }
}
