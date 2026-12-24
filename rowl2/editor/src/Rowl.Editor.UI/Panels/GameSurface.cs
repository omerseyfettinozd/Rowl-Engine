// SPDX-License-Identifier: FSL-1.1-MIT
using System.Text.Json.Nodes;
using Avalonia;
using Avalonia.Automation;
using Avalonia.Automation.Peers;
using Avalonia.Controls;
using Avalonia.Input;
using Avalonia.Media;
using Avalonia.Media.Imaging;
using Rowl.Editor.Core;
using Rowl.Editor.Core.Playing;

namespace Rowl.Editor.UI.Panels;

/// <summary>
/// The game as the player sees it. Whatever the mouse, fingers and the keyboard do here is done in the
/// game; only the function keys stay with the editor.
/// </summary>
[System.Diagnostics.CodeAnalysis.SuppressMessage(
    "Design", "CA1001", Justification = "A control has no end; the last picture goes away with it.")]
internal sealed class GameSurface : Control
{
    private readonly GameRoom room;
    private readonly HashSet<string> held = [];
    private WriteableBitmap? picture;
    private byte[] pixels = [];
    private ulong number;
    private bool isWaiting;

    public GameSurface(GameRoom room)
    {
        this.room = room;
        (Focusable, ClipToBounds) = (true, true);
        // The game looks the same wherever the editor is read from.
        FlowDirection = FlowDirection.LeftToRight;
        AutomationProperties.SetName(this, Words.Get("Panel.Game"));
        AutomationProperties.SetControlTypeOverride(this, AutomationControlType.Image);
    }

    /// <summary>Whether there is something to be seen.</summary>
    public bool HasPicture => picture is not null;

    /// <summary>The game has begun or ended, or has another shape.</summary>
    public void Refresh()
    {
        if (!room.State.Running && !room.IsStarting)
        {
            picture?.Dispose();
            (picture, number) = (null, 0);
            held.Clear();
        }
        Measure();
        Wait();
        InvalidateVisual();
    }

    public override void Render(DrawingContext context)
    {
        // Without anything drawn the mouse would go through it.
        context.FillRectangle(Brushes.Transparent, new Rect(Bounds.Size));
        if (picture is not null)
        {
            context.DrawImage(picture, Place);
        }
    }

    /// <summary>The largest place in the middle that has the wanted shape.</summary>
    public Rect Place
    {
        get
        {
            var room = Bounds.Size;
            var width = Math.Min(room.Width, room.Height * this.room.Shape);
            return new Rect(room).CenterRect(new Rect(0, 0, width, width / this.room.Shape));
        }
    }

    protected override void OnAttachedToVisualTree(VisualTreeAttachmentEventArgs e)
    {
        base.OnAttachedToVisualTree(e);
        Refresh();
    }

    protected override void OnSizeChanged(SizeChangedEventArgs e)
    {
        base.OnSizeChanged(e);
        Measure();
    }

    private void Measure()
    {
        if (TopLevel.GetTopLevel(this) is { } window)
        {
            var place = Place.Size * window.RenderScaling;
            room.Resize((int)Math.Round(place.Width), (int)Math.Round(place.Height), window.RenderScaling);
        }
    }

    /// <summary>Looks for a new picture each time that the window is drawn, as long as the game runs.</summary>
    private void Wait()
    {
        if (!isWaiting && room.State.Running && TopLevel.GetTopLevel(this) is { } window)
        {
            isWaiting = true;
            window.RequestAnimationFrame(_ =>
            {
                isWaiting = false;
                if (room.Frame(ref number, ref pixels, out var width, out var height))
                {
                    Pixels.Copy(ref picture, width, height, pixels);
                    InvalidateVisual();
                }
                Wait();
            });
        }
    }

    private JsonArray At(PointerEventArgs what)
    {
        var place = Place;
        var scale = picture is null || place.Width <= 0 ? 1 : picture.PixelSize.Width / place.Width;
        var at = (what.GetPosition(this) - place.Position) * scale;
        return new JsonArray(Math.Round(at.X, 1), Math.Round(at.Y, 1));
    }

    private static JsonObject Hand(string input, PointerEventArgs what) => new()
    {
        ["input"] = input,
        ["id"] = what.Pointer.Type == PointerType.Mouse ? 0 : what.Pointer.Id,
        ["kind"] = what.Pointer.Type switch { PointerType.Touch => "touch", PointerType.Pen => "pen", _ => "mouse" },
    };

    private static string? Button(MouseButton button) => button switch
    {
        MouseButton.Left => "main",
        MouseButton.Right => "second",
        MouseButton.Middle => "middle",
        _ => null,
    };

    protected override void OnPointerPressed(PointerPressedEventArgs e)
    {
        base.OnPointerPressed(e);
        Focus(NavigationMethod.Pointer);
        var pressed = e.GetCurrentPoint(this).Properties.PointerUpdateKind.GetMouseButton();
        if (Button(pressed) is { } button)
        {
            var hand = Hand("down", e);
            (hand["at"], hand["button"]) = (At(e), button);
            room.Input(hand);
            e.Pointer.Capture(this);
            e.Handled = true;
        }
    }

    protected override void OnPointerMoved(PointerEventArgs e)
    {
        base.OnPointerMoved(e);
        var hand = Hand("move", e);
        hand["at"] = At(e);
        room.Input(hand);
    }

    protected override void OnPointerReleased(PointerReleasedEventArgs e)
    {
        base.OnPointerReleased(e);
        if (Button(e.InitialPressMouseButton) is { } button)
        {
            var hand = Hand("up", e);
            (hand["at"], hand["button"]) = (At(e), button);
            room.Input(hand);
            e.Handled = true;
        }
    }

    protected override void OnPointerCaptureLost(PointerCaptureLostEventArgs e)
    {
        base.OnPointerCaptureLost(e);
        // After a finger went up this is nothing new to the game.
        if (e.Pointer.Type != PointerType.Mouse)
        {
            room.Input(new JsonObject { ["input"] = "cancel", ["id"] = e.Pointer.Id, ["kind"] = e.Pointer.Type == PointerType.Pen ? "pen" : "touch" });
        }
    }

    protected override void OnPointerExited(PointerEventArgs e)
    {
        base.OnPointerExited(e);
        if (e.Pointer.Type == PointerType.Mouse)
        {
            room.Input(new JsonObject { ["input"] = "left" });
        }
    }

    protected override void OnPointerWheelChanged(PointerWheelEventArgs e)
    {
        base.OnPointerWheelChanged(e);
        if (room.State.Running)
        {
            room.Input(new JsonObject { ["input"] = "wheel", ["at"] = At(e), ["lines"] = new JsonArray(e.Delta.X, e.Delta.Y) });
            e.Handled = true;
        }
    }

    protected override void OnKeyDown(KeyEventArgs e)
    {
        base.OnKeyDown(e);
        if (!e.Handled && room.State.Running && CodeOf(e) is { } code)
        {
            Key(code, down: true, repeat: !held.Add(code), e.KeyModifiers is KeyModifiers.None or KeyModifiers.Shift ? e.KeySymbol : null);
            e.Handled = true;
        }
    }

    protected override void OnKeyUp(KeyEventArgs e)
    {
        base.OnKeyUp(e);
        if (CodeOf(e) is { } code && held.Remove(code))
        {
            Key(code, down: false, repeat: false, null);
            e.Handled = true;
        }
    }

    private void Key(string code, bool down, bool repeat, string? text) =>
        room.Input(new JsonObject { ["input"] = "key", ["code"] = code, ["down"] = down, ["repeat"] = repeat, ["text"] = text });

    protected override void OnGotFocus(FocusChangedEventArgs e)
    {
        base.OnGotFocus(e);
        room.Input(new JsonObject { ["input"] = "focus", ["on"] = true });
    }

    protected override void OnLostFocus(FocusChangedEventArgs e)
    {
        base.OnLostFocus(e);
        held.Clear();
        room.Input(new JsonObject { ["input"] = "focus", ["on"] = false });
    }

    /// <summary>What the web calls the place of a key; null for those that stay with the editor.</summary>
    internal static string? CodeOf(KeyEventArgs what)
    {
        if (what.Key is >= Avalonia.Input.Key.F1 and <= Avalonia.Input.Key.F24 or Avalonia.Input.Key.Tab)
        {
            return null;
        }
        // Keyboards on a screen do not tell places.
        var place = what.PhysicalKey != PhysicalKey.None ? $"{what.PhysicalKey}" : what.Key switch
        {
            Avalonia.Input.Key.Left => "ArrowLeft",
            Avalonia.Input.Key.Right => "ArrowRight",
            Avalonia.Input.Key.Up => "ArrowUp",
            Avalonia.Input.Key.Down => "ArrowDown",
            Avalonia.Input.Key.Back => "Backspace",
            Avalonia.Input.Key.BrowserBack => "BrowserBack",
            Avalonia.Input.Key.None => null,
            >= Avalonia.Input.Key.D0 and <= Avalonia.Input.Key.D9 => $"Digit{what.Key - Avalonia.Input.Key.D0}",
            var key => $"{key}",
        };
        return place switch
        {
            null => null,
            [>= 'A' and <= 'Z'] => $"Key{place}",
            _ when place.StartsWith("NumPad", StringComparison.Ordinal) => $"Numpad{place["NumPad".Length..]}",
            _ => place,
        };
    }
}
