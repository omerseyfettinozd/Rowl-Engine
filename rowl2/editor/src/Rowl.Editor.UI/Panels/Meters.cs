// SPDX-License-Identifier: FSL-1.1-MIT
using System.ComponentModel;
using System.Diagnostics;
using System.Globalization;
using Avalonia;
using Avalonia.Automation;
using Avalonia.Automation.Peers;
using Avalonia.Automation.Provider;
using Avalonia.Controls;
using Avalonia.Input;
using Avalonia.Layout;
using Avalonia.Media;
using Rowl.Editor.Core;
using Rowl.Editor.Core.Sound;
using Rowl.Editor.UI.Theme;

namespace Rowl.Editor.UI.Panels;

/// <summary>Plays the sound that something has, or ends it. It shows whether that one plays.</summary>
internal sealed class HearButton : Button
{
    private readonly Func<(SoundRoom Room, string Asset)?> sound;
    private readonly Icon icon = new() { Kind = "Play", Size = 14 };
    private SoundRoom? room;

    public HearButton(Func<(SoundRoom Room, string Asset)?> sound)
    {
        this.sound = sound;
        Classes.AddRange(["icon", "small"]);
        VerticalAlignment = VerticalAlignment.Center;
        Content = icon;
        Click += (_, _) =>
        {
            if (sound() is { } one)
            {
                one.Room.Toggle(one.Asset);
            }
        };
    }

    protected override Type StyleKeyOverride => typeof(Button);

    public void Refresh()
    {
        var one = sound();
        if (TopLevel.GetTopLevel(this) is not null && !ReferenceEquals(room, one?.Room))
        {
            Leave();
            room = one?.Room;
            if (room is not null)
            {
                room.PropertyChanged += OnRoom;
            }
        }
        var plays = one is { } now && now.Room.IsPlaying && now.Room.Asset == now.Asset;
        var name = Words.Get(plays ? "Sound.Pause" : "Sound.Play");
        (IsVisible, icon.Kind) = (one is not null, plays ? "Pause" : "Play");
        AutomationProperties.SetName(this, name);
        ToolTip.SetTip(this, name);
    }

    protected override void OnAttachedToVisualTree(VisualTreeAttachmentEventArgs e)
    {
        base.OnAttachedToVisualTree(e);
        Refresh();
    }

    protected override void OnDetachedFromVisualTree(VisualTreeAttachmentEventArgs e)
    {
        base.OnDetachedFromVisualTree(e);
        Leave();
    }

    private void Leave()
    {
        if (room is not null)
        {
            room.PropertyChanged -= OnRoom;
            room = null;
        }
    }

    private void OnRoom(object? sender, PropertyChangedEventArgs what)
    {
        if (what.PropertyName is nameof(SoundRoom.IsPlaying) or nameof(SoundRoom.Asset))
        {
            Refresh();
        }
    }
}

/// <summary>
/// How loud something is on both sides: the average as a full bar, the highest samples above it, and a line
/// where the highest one was lately. A lamp stays on once it was too loud, until somebody clicks it.
/// </summary>
internal sealed class MeterView : Control
{
    private static readonly TimeSpan Hold = TimeSpan.FromSeconds(1.5);

    /// <summary>Decibels that a bar falls in a second.</summary>
    private const double Fall = 40;

    private const double Lamp = 4;

    /// <summary>From where on it is nearly, or really, too loud; in decibels.</summary>
    private const double Near = -12, Last = -3;

    private readonly Stopwatch clock = Stopwatch.StartNew();
    private readonly double[] held = [Level.Quietest, Level.Quietest];
    private readonly TimeSpan[] since = new TimeSpan[2];
    private double[] peaks = [Level.Quietest, Level.Quietest];
    private double[] means = [Level.Quietest, Level.Quietest];
    private TimeSpan before;

    public MeterView()
    {
        (Width, MinHeight) = (15, 40);
        AutomationProperties.SetAccessibilityView(this, AccessibilityView.Raw);
        PointerPressed += (_, pressed) =>
        {
            Clear();
            pressed.Handled = true;
        };
    }

    /// <summary>Somebody has seen that it was too loud.</summary>
    public event Action? Cleared;

    public void Clear()
    {
        if (IsClipped)
        {
            IsClipped = false;
            InvalidateVisual();
            Cleared?.Invoke();
        }
    }

    /// <summary>It was too loud since somebody looked at it.</summary>
    public bool IsClipped { get; private set; }

    /// <summary>The highest sample of late, in decibels.</summary>
    public double Highest => held.Max();

    public double Mean => means.Max();

    public bool IsStill => Highest <= Level.Quietest && Mean <= Level.Quietest;

    public void Push(Level level)
    {
        var now = clock.Elapsed;
        var fall = (now - before).TotalSeconds * Fall;
        before = now;
        double[] Next(double[] old, double left, double right) =>
            [Math.Max(Level.Decibels(left), old[0] - fall), Math.Max(Level.Decibels(right), old[1] - fall)];
        (peaks, means) = (Next(peaks, level.Left, level.Right), Next(means, level.MeanLeft, level.MeanRight));
        for (var side = 0; side < 2; side++)
        {
            if (peaks[side] >= held[side])
            {
                (held[side], since[side]) = (peaks[side], now);
            }
            else if (now - since[side] > Hold)
            {
                held[side] = Math.Max(peaks[side], held[side] - fall);
            }
        }
        IsClipped |= level.IsTooLoud;
        InvalidateVisual();
    }

    public override void Render(DrawingContext context)
    {
        IBrush Brush(string name) => this.TryFindResource($"Rowl.{name}", ActualThemeVariant, out var found) && found is IBrush brush ? brush : Brushes.Gray;
        context.FillRectangle(Brushes.Transparent, new Rect(Bounds.Size));
        context.DrawRectangle(Brush(IsClipped ? "Danger" : "Line"), null, new Rect(0, 0, Bounds.Width, Lamp), 2, 2);
        var (top, height, width) = (Lamp + 2, Bounds.Height - Lamp - 2, (Bounds.Width - 1) / 2);
        if (height <= 0)
        {
            return;
        }
        double Y(double decibels) => top + (height * (decibels / Level.Quietest));
        var zones = new[] { (Level.Quietest, Near, Brush("Success")), (Near, Last, Brush("Warning")), (Last, 0.0, Brush("Danger")) };
        for (var side = 0; side < 2; side++)
        {
            var x = side * (width + 1);
            context.FillRectangle(Brush("Line"), new Rect(x, top, width, height));
            foreach (var (from, to, brush) in zones)
            {
                void Bar(double until)
                {
                    if (Math.Min(until, to) is var end && end > from)
                    {
                        context.FillRectangle(brush, new Rect(x, Y(end), width, Y(from) - Y(end)));
                    }
                }
                using (context.PushOpacity(0.45))
                {
                    Bar(peaks[side]);
                }
                Bar(means[side]);
            }
            if (held[side] > Level.Quietest)
            {
                context.FillRectangle(Brush("Text"), new Rect(x, Math.Min(Y(Math.Min(held[side], 0)), top + height - 2), width, 2));
            }
        }
    }
}

/// <summary>What a sound file looks like, and where it is now. A click goes there.</summary>
internal sealed class WaveView : Control
{
    private Wave? wave;
    private double at;
    private double? wanted;

    public WaveView()
    {
        (Focusable, Height, ClipToBounds) = (true, 76, true);
        Cursor = new Cursor(StandardCursorType.Hand);
        AutomationProperties.SetName(this, Words.Get("Sound.Position"));
    }

    /// <summary>Somebody wants to hear it from here on, from 0 to 1.</summary>
    public event Action<double>? Chosen;

    /// <summary>Where it is, from 0 to 1.</summary>
    public double At
    {
        get => at;
        set
        {
            if (at != value)
            {
                at = value;
                InvalidateVisual();
            }
        }
    }

    public Wave? Wave
    {
        get => wave;
        set
        {
            wave = value;
            InvalidateVisual();
        }
    }

    public override void Render(DrawingContext context)
    {
        IBrush Brush(string name) => this.TryFindResource($"Rowl.{name}", ActualThemeVariant, out var found) && found is IBrush brush ? brush : Brushes.Gray;
        var (width, height) = (Bounds.Width, Bounds.Height);
        context.DrawRectangle(Brush("Canvas"), IsFocused ? new Pen(Brush("Accent")) : null, new Rect(0.5, 0.5, Math.Max(width - 1, 0), Math.Max(height - 1, 0)), 6, 6);
        if (wave is not { Parts.Count: > 0 } sound || width < 8)
        {
            return;
        }
        // One bar and a gap for every three points, as high as the highest sample in there.
        var bars = Math.Max((int)(width / 3), 1);
        var here = wanted ?? at;
        var (played, rest, loud) = (Brush("Accent"), Brush("TextFaint"), Brush("Danger"));
        for (var bar = 0; bar < bars; bar++)
        {
            var (from, to) = (bar * sound.Parts.Count / bars, Math.Max((bar + 1) * sound.Parts.Count / bars, (bar * sound.Parts.Count / bars) + 1));
            var peak = 0.0;
            for (var part = from; part < Math.Min(to, sound.Parts.Count); part++)
            {
                peak = Math.Max(peak, sound.Parts[part]);
            }
            var tall = Math.Max(Math.Min(peak, 1) * (height - 10), 1);
            var brush = peak > 1 ? loud : (bar + 0.5) / bars <= here ? played : rest;
            context.FillRectangle(brush, new Rect(bar * 3, (height - tall) / 2, 2, tall));
        }
        if (here > 0)
        {
            context.FillRectangle(Brush("Text"), new Rect(Math.Min(here * width, width - 2), 0, 2, height));
        }
    }

    protected override void OnPointerPressed(PointerPressedEventArgs e)
    {
        base.OnPointerPressed(e);
        if (wave is not null && e.Properties.IsLeftButtonPressed)
        {
            Focus();
            e.Pointer.Capture(this);
            Want(e);
        }
    }

    protected override void OnPointerMoved(PointerEventArgs e)
    {
        base.OnPointerMoved(e);
        if (wanted is not null)
        {
            Want(e);
        }
    }

    protected override void OnPointerReleased(PointerReleasedEventArgs e)
    {
        base.OnPointerReleased(e);
        if (wanted is { } there)
        {
            wanted = null;
            GoTo(there);
        }
    }

    protected override void OnPointerCaptureLost(PointerCaptureLostEventArgs e)
    {
        base.OnPointerCaptureLost(e);
        wanted = null;
        InvalidateVisual();
    }

    protected override void OnKeyDown(KeyEventArgs e)
    {
        base.OnKeyDown(e);
        double? there = e.KeyModifiers != KeyModifiers.None ? null : e.Key switch
        {
            Key.Left => at - 0.05,
            Key.Right => at + 0.05,
            Key.Home => 0,
            _ => null,
        };
        if (there is { } known && wave is not null)
        {
            e.Handled = true;
            GoTo(known);
        }
    }

    protected override void OnGotFocus(FocusChangedEventArgs e)
    {
        base.OnGotFocus(e);
        InvalidateVisual();
    }

    protected override void OnLostFocus(FocusChangedEventArgs e)
    {
        base.OnLostFocus(e);
        InvalidateVisual();
    }

    protected override AutomationPeer OnCreateAutomationPeer() => new Peer(this);

    private void Want(PointerEventArgs e)
    {
        wanted = Math.Clamp(e.GetPosition(this).X / Math.Max(Bounds.Width, 1), 0, 1);
        InvalidateVisual();
    }

    private void GoTo(double there)
    {
        At = Math.Clamp(there, 0, 1);
        Chosen?.Invoke(At);
    }

    private sealed class Peer(WaveView owner) : ControlAutomationPeer(owner), IRangeValueProvider
    {
        public bool IsReadOnly => false;

        public double Minimum => 0;

        public double Maximum => 100;

        public double Value => Math.Round(owner.At * 100);

        public double SmallChange => 5;

        public double LargeChange => 10;

        public void SetValue(double value)
        {
            if (double.IsFinite(value) && owner.Wave is not null)
            {
                owner.GoTo(value / 100);
            }
        }

        protected override AutomationControlType GetAutomationControlTypeCore() => AutomationControlType.Slider;
    }
}

/// <summary>Sound in words.</summary>
internal static class SoundWords
{
    public static string Time(double seconds) =>
        string.Create(CultureInfo.CurrentCulture, $"{(int)(seconds / 60)}:{Math.Floor(seconds % 60 * 10) / 10:00.0}");

    public static string Decibels(double decibels) =>
        decibels <= Level.Quietest ? Words.Get("Sound.Silent") : decibels.ToString("0.0", CultureInfo.CurrentCulture).Replace('-', '−');
}
