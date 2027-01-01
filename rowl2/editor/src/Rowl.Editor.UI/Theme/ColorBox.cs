// SPDX-License-Identifier: FSL-1.1-MIT
using Avalonia;
using Avalonia.Automation;
using Avalonia.Automation.Peers;
using Avalonia.Automation.Provider;
using Avalonia.Controls;
using Avalonia.Data;
using Avalonia.Input;
using Avalonia.Interactivity;
using Avalonia.Layout;
using Avalonia.Media;
using Rowl.Editor.Core;
using Rowl.Editor.Core.Theme;

namespace Rowl.Editor.UI.Theme;

/// <summary>A color to press, which opens a plane and lines to choose another one from, and its code to write.</summary>
public sealed class ColorBox : UserControl
{
    public static readonly StyledProperty<Rgba> ColorProperty =
        AvaloniaProperty.Register<ColorBox, Rgba>(nameof(Color), defaultBindingMode: BindingMode.TwoWay);

    /// <summary>What it is a color of, for people who do not see the screen.</summary>
    public static readonly StyledProperty<string> LabelProperty = AvaloniaProperty.Register<ColorBox, string>(nameof(Label), "");

    private readonly Button swatch;
    private readonly Border sample = new() { CornerRadius = new CornerRadius(5) };
    private readonly TextBox code = new() { Width = 96, MaxLength = 9, FontFamily = FontFamily.Parse("monospace") };
    private readonly ColorPlane plane = new() { Width = 220, Height = 150 };
    private readonly ColorLine hue = new(ColorLineKind.Hue) { Width = 220 };
    private readonly ColorLine solid = new(ColorLineKind.Solid) { Width = 220 };
    private bool showing;

    public ColorBox()
    {
        swatch = new Button
        {
            Width = 28,
            Padding = new Thickness(3),
            HorizontalContentAlignment = HorizontalAlignment.Stretch,
            VerticalContentAlignment = VerticalAlignment.Stretch,
            Content = new Panel { Children = { new Chequers(), sample } },
            Flyout = new Flyout
            {
                Placement = PlacementMode.BottomEdgeAlignedLeft,
                Content = new StackPanel { Spacing = 10, Children = { plane, hue, solid } },
            },
        };
        AutomationProperties.SetName(plane, Words.Get("Color.Shade"));
        AutomationProperties.SetName(hue, Words.Get("Color.Hue"));
        AutomationProperties.SetName(solid, Words.Get("Color.Solid"));
        Content = new StackPanel { Orientation = Orientation.Horizontal, Spacing = 6, Children = { swatch, code } };
        plane.Chosen += () => Choose(Rgba.FromHsv(hue.Share * 360, plane.At.X, 1 - plane.At.Y, Solid));
        hue.Chosen += () =>
        {
            plane.Hue = hue.Share * 360;
            Choose(Rgba.FromHsv(plane.Hue, plane.At.X, 1 - plane.At.Y, Solid));
        };
        solid.Chosen += () => Choose(Color.With(Math.Round(solid.Share, 2)));
        code.TextChanged += (_, _) =>
        {
            // Half a code is no color yet; short codes count when somebody is done.
            if (code.Text != Color.ToString() && (code.Text ?? "").TrimStart('#').Length is 6 or 8 && Rgba.Parse(code.Text) is { } written)
            {
                Color = Kept(written);
            }
        };
        swatch.Flyout.Opened += (_, _) => Stay();
        swatch.Flyout.Closed += (_, _) => Go();
        code.LostFocus += (_, _) => Finish();
        code.KeyDown += (_, key) =>
        {
            if (key.Key == Key.Enter)
            {
                Finish();
            }
        };
        Show();
    }

    /// <summary>Where the plane was opened: it belongs to the color beside it, and does not stay when that goes elsewhere.</summary>
    private (TopLevel Window, Point? At)? opened;

    private void Stay()
    {
        if (TopLevel.GetTopLevel(this) is { } window)
        {
            opened = (window, this.TranslatePoint(default, window));
            window.AddHandler(KeyDownEvent, OnWindowKey, RoutingStrategies.Tunnel);
            window.LayoutUpdated += OnLayout;
        }
    }

    private void Go()
    {
        if (opened is { } there)
        {
            there.Window.RemoveHandler(KeyDownEvent, OnWindowKey);
            there.Window.LayoutUpdated -= OnLayout;
            opened = null;
        }
    }

    // The keys of the window do not reach the plane, which is a window of its own on some systems.
    private void OnWindowKey(object? sender, KeyEventArgs key)
    {
        if (key.Key == Key.Escape)
        {
            key.Handled = true;
            swatch.Flyout!.Hide();
        }
    }

    private void OnLayout(object? sender, EventArgs what)
    {
        if (opened is { } there && (!IsEffectivelyVisible || this.TranslatePoint(default, there.Window) is not { } at
            || there.At is not { } before || Math.Abs(at.X - before.X) + Math.Abs(at.Y - before.Y) > 2))
        {
            swatch.Flyout!.Hide();
        }
    }

    protected override void OnDetachedFromVisualTree(VisualTreeAttachmentEventArgs e)
    {
        swatch.Flyout!.Hide();
        Go();
        base.OnDetachedFromVisualTree(e);
    }

    public Rgba Color
    {
        get => GetValue(ColorProperty);
        set => SetValue(ColorProperty, value);
    }

    public string Label
    {
        get => GetValue(LabelProperty);
        set => SetValue(LabelProperty, value);
    }

    protected override void OnPropertyChanged(AvaloniaPropertyChangedEventArgs change)
    {
        base.OnPropertyChanged(change);
        if (change.Property == ColorProperty)
        {
            Show();
        }
        else if (change.Property == LabelProperty)
        {
            AutomationProperties.SetName(swatch, Label);
            AutomationProperties.SetName(code, Words.Get("Color.Code", Label));
        }
    }

    /// <summary>Whoever chooses a shade wants to see it, also where there was no color before.</summary>
    private double Solid => Color.Solid > 0 ? Color.Solid : 1;

    /// <summary>A code without the last two digits does not say how solid the color is.</summary>
    private Rgba Kept(Rgba written) => (code.Text ?? "").Trim().TrimStart('#').Length is 3 or 6 ? written.With(Solid) : written;

    private void Finish()
    {
        if (Rgba.Parse(code.Text) is { } written)
        {
            Color = Kept(written);
        }
        Write();
    }

    private void Choose(Rgba color)
    {
        showing = true;
        Color = color;
        showing = false;
        Show();
    }

    private void Show()
    {
        var color = Color;
        sample.Background = new SolidColorBrush(color.ToColor());
        solid.Ground = color;
        solid.Share = color.Solid;
        if (!showing)
        {
            var (tone, strength, value) = color.Hsv;
            // Grey has no hue and black no strength; what was chosen last stays.
            if (Rgba.FromHsv(hue.Share * 360, plane.At.X, 1 - plane.At.Y, color.Solid) != color)
            {
                hue.Share = strength > 0 ? tone / 360 : hue.Share;
                plane.Hue = hue.Share * 360;
                plane.At = new Point(value > 0 ? strength : plane.At.X, 1 - value);
            }
        }
        if (!code.IsFocused)
        {
            Write();
        }
    }

    private void Write() => code.Text = Color.ToString();
}

/// <summary>Shows that something can be seen through.</summary>
internal sealed class Chequers : Control
{
    public override void Render(DrawingContext context)
    {
        const double Tile = 5;
        using var clip = context.PushClip(new RoundedRect(new Rect(Bounds.Size), 5));
        context.FillRectangle(Brushes.White, new Rect(Bounds.Size));
        for (var y = 0; y * Tile < Bounds.Height; y++)
        {
            for (var x = y % 2; x * Tile < Bounds.Width; x += 2)
            {
                context.FillRectangle(Brushes.LightGray, new Rect(x * Tile, y * Tile, Tile, Tile));
            }
        }
    }
}

/// <summary>Something with a place on it that follows the pointer and the arrow keys.</summary>
public abstract class ColorField : Control
{
    private Point at;

    protected ColorField()
    {
        Focusable = true;
        Cursor = new Cursor(StandardCursorType.Cross);
        // Whoever reads from the right finds the colors where they are everywhere.
        FlowDirection = FlowDirection.LeftToRight;
    }

    /// <summary>Somebody went to another place.</summary>
    public event Action? Chosen;

    /// <summary>From 0 to 1 in both directions.</summary>
    public Point At
    {
        get => at;
        set
        {
            at = new Point(Math.Clamp(value.X, 0, 1), Math.Clamp(value.Y, 0, 1));
            InvalidateVisual();
        }
    }

    protected override void OnPointerPressed(PointerPressedEventArgs e)
    {
        base.OnPointerPressed(e);
        Focus();
        e.Pointer.Capture(this);
        e.PreventGestureRecognition();
        Go(e);
    }

    protected override void OnPointerMoved(PointerEventArgs e)
    {
        base.OnPointerMoved(e);
        if (ReferenceEquals(e.Pointer.Captured, this))
        {
            Go(e);
        }
    }

    protected override void OnPointerReleased(PointerReleasedEventArgs e)
    {
        base.OnPointerReleased(e);
        e.Pointer.Capture(null);
    }

    protected override void OnKeyDown(KeyEventArgs e)
    {
        base.OnKeyDown(e);
        var step = e.KeyModifiers.HasFlag(KeyModifiers.Shift) ? 0.1 : 0.01;
        Vector? way = e.Key switch
        {
            Key.Left => new Vector(-step, 0),
            Key.Right => new Vector(step, 0),
            Key.Up => new Vector(0, -step),
            Key.Down => new Vector(0, step),
            _ => null,
        };
        if (way is { } known)
        {
            At += known;
            e.Handled = true;
            Chosen?.Invoke();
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

    /// <summary>From left to right, for people who do not see the screen.</summary>
    private void GoTo(double share)
    {
        At = new Point(share, At.Y);
        Chosen?.Invoke();
    }

    private sealed class Peer(ColorField owner) : ControlAutomationPeer(owner), IRangeValueProvider
    {
        public bool IsReadOnly => false;

        public double Minimum => 0;

        public double Maximum => 100;

        public double Value => Math.Round(owner.At.X * 100);

        public double SmallChange => 1;

        public double LargeChange => 10;

        public void SetValue(double value)
        {
            if (double.IsFinite(value))
            {
                var before = Value;
                owner.GoTo(value / 100);
                RaisePropertyChangedEvent(RangeValuePatternIdentifiers.ValueProperty, before, Value);
            }
        }

        protected override AutomationControlType GetAutomationControlTypeCore() => AutomationControlType.Slider;
    }

    /// <summary>A ring that is seen on every color.</summary>
    protected void Ring(DrawingContext context, Point middle)
    {
        var size = IsFocused ? 8 : 6;
        context.DrawEllipse(null, new Pen(Brushes.Black, 4), middle, size, size);
        context.DrawEllipse(null, new Pen(Brushes.White, 2), middle, size, size);
    }

    private void Go(PointerEventArgs e)
    {
        var place = e.GetPosition(this);
        At = new Point(place.X / Math.Max(Bounds.Width, 1), place.Y / Math.Max(Bounds.Height, 1));
        Chosen?.Invoke();
    }
}

/// <summary>To the right a color is stronger, and above it is brighter.</summary>
public sealed class ColorPlane : ColorField
{
    private double hue;

    public double Hue
    {
        get => hue;
        set
        {
            hue = value;
            InvalidateVisual();
        }
    }

    public override void Render(DrawingContext context)
    {
        var all = new Rect(Bounds.Size);
        using (context.PushClip(new RoundedRect(all, 6)))
        {
            context.FillRectangle(new SolidColorBrush(Rgba.FromHsv(hue, 1, 1).ToColor()), all);
            context.FillRectangle(Fade(Avalonia.Media.Colors.White, Color.FromArgb(0, 255, 255, 255), across: true), all);
            context.FillRectangle(Fade(Color.FromArgb(0, 0, 0, 0), Avalonia.Media.Colors.Black, across: false), all);
        }
        Ring(context, new Point(At.X * all.Width, At.Y * all.Height));
    }

    internal static LinearGradientBrush Fade(Color from, Color to, bool across) => new()
    {
        StartPoint = RelativePoint.TopLeft,
        EndPoint = new RelativePoint(across ? 1 : 0, across ? 0 : 1, RelativeUnit.Relative),
        GradientStops = { new GradientStop(from, 0), new GradientStop(to, 1) },
    };
}

public enum ColorLineKind
{
    Hue,
    Solid,
}

public sealed class ColorLine : ColorField
{
    private readonly ColorLineKind kind;
    private Rgba ground;

    public ColorLine(ColorLineKind kind)
    {
        this.kind = kind;
        Height = 16;
    }

    public double Share
    {
        get => At.X;
        set => At = new Point(value, 0.5);
    }

    /// <summary>The color that is more or less solid here.</summary>
    public Rgba Ground
    {
        get => ground;
        set
        {
            ground = value;
            InvalidateVisual();
        }
    }

    public override void Render(DrawingContext context)
    {
        var all = new Rect(Bounds.Size);
        using (context.PushClip(new RoundedRect(all, all.Height / 2)))
        {
            context.FillRectangle(Brushes.White, all);
            context.FillRectangle(Line(), all);
        }
        Ring(context, new Point(Math.Clamp(At.X * all.Width, 8, Math.Max(all.Width - 8, 8)), all.Height / 2));
    }

    private LinearGradientBrush Line()
    {
        if (kind == ColorLineKind.Solid)
        {
            return ColorPlane.Fade(ground.With(0).ToColor(), ground.With(1).ToColor(), across: true);
        }
        var line = new LinearGradientBrush { StartPoint = RelativePoint.TopLeft, EndPoint = new RelativePoint(1, 0, RelativeUnit.Relative) };
        for (var step = 0; step <= 6; step++)
        {
            line.GradientStops.Add(new GradientStop(Rgba.FromHsv(step * 60 % 360, 1, 1).ToColor(), step / 6.0));
        }
        return line;
    }
}
