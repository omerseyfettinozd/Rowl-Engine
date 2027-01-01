// SPDX-License-Identifier: FSL-1.1-MIT
using Avalonia;
using Avalonia.Automation;
using Avalonia.Controls;
using Avalonia.Controls.Documents;
using Avalonia.Media;

namespace Rowl.Editor.UI.Theme;

/// <summary>A picture made of lines in the color of the text around it.</summary>
public sealed class Icon : Control
{
    public static readonly StyledProperty<string> KindProperty = AvaloniaProperty.Register<Icon, string>(nameof(Kind), "");

    public static readonly StyledProperty<double> SizeProperty = AvaloniaProperty.Register<Icon, double>(nameof(Size), 16);

    /// <summary>All are drawn on a square of this size.</summary>
    private const double Grid = 16;

    static Icon()
    {
        AffectsRender<Icon>(KindProperty, SizeProperty, TextElement.ForegroundProperty);
        AffectsMeasure<Icon>(SizeProperty);
        AutomationProperties.AccessibilityViewProperty.OverrideDefaultValue<Icon>(AccessibilityView.Raw);
    }

    public Icon()
    {
    }

    public Icon(string kind) => Kind = kind;

    /// <summary>One of <see cref="Kinds"/>.</summary>
    public string Kind
    {
        get => GetValue(KindProperty);
        set => SetValue(KindProperty, value);
    }

    public double Size
    {
        get => GetValue(SizeProperty);
        set => SetValue(SizeProperty, value);
    }

    public static IReadOnlyCollection<string> Kinds => All.Keys;

    internal static bool Has(string kind) => All.ContainsKey(kind);

    protected override Size MeasureOverride(Size availableSize) => new(Size, Size);

    public override void Render(DrawingContext context)
    {
        if (TextElement.GetForeground(this) is { } color)
        {
            Draw(context, Kind, color, new Point((Bounds.Width - Size) / 2, (Bounds.Height - Size) / 2), Size);
        }
    }

    /// <summary>For controls that draw everything by themselves.</summary>
    internal static void Draw(DrawingContext context, string kind, IBrush color, Point at, double size)
    {
        if (!All.TryGetValue(kind, out var drawing))
        {
            return;
        }
        var scale = size / Grid;
        var place = Matrix.CreateScale(scale, scale) * Matrix.CreateTranslation(at.X, at.Y);
        using (context.PushTransform(place))
        {
            context.DrawGeometry(null, new Pen(color, 1.5, null, PenLineCap.Round, PenLineJoin.Round), drawing.Lines.Value);
            if (drawing.Dots is { } dots)
            {
                context.DrawGeometry(null, new Pen(color, 2.4, null, PenLineCap.Round), dots.Value);
            }
        }
    }

    private sealed class Drawing(string lines, string? dots = null)
    {
        public Lazy<Geometry> Lines { get; } = new(() => Geometry.Parse(lines));

        public Lazy<Geometry>? Dots { get; } = dots is null ? null : new(() => Geometry.Parse(dots));
    }

    private static readonly Dictionary<string, Drawing> All = new()
    {
        ["Back"] = new("M10 3.5L5.5 8l4.5 4.5"),
        ["Bag"] = new("M3.5 5.5h9l.8 8h-10.6zM6 5.5V4.5a2 2 0 0 1 4 0v1"),
        ["Chat"] = new("M3.5 3h9a1.5 1.5 0 0 1 1.5 1.5v5a1.5 1.5 0 0 1 -1.5 1.5H7.5L4.5 13.7V11h-1A1.5 1.5 0 0 1 2 9.5v-5A1.5 1.5 0 0 1 3.5 3zM5 6h6M5 8.3h4"),
        ["Key"] = new("M5.5 13.5a3 3 0 1 0 0 -6a3 3 0 0 0 0 6zM7.7 8.3l5.8 -5.8M10.6 5.4l2.2 2.2"),
        ["Hotspot"] = new("M2 5V3a1 1 0 011-1h2M9 2h2a1 1 0 011 1v2M2 9v2a1 1 0 001 1h2M7 7l7 2.6-3 1.2L9.8 14z"),
        ["Bolt"] = new("M9 1.8L3.8 9h3.7L7 14.2 12.2 7H8.5z"),
        ["Book"] = new("M2.5 3h4a1.5 1.5 0 0 1 1.5 1.5V13a1 1 0 0 0 -1 -1h-4.5zM13.5 3h-4A1.5 1.5 0 0 0 8 4.5V13a1 1 0 0 1 1 -1h4.5z"),
        ["Branch"] = new("M2.5 3.5a1.5 1.5 0 1 0 3 0a1.5 1.5 0 1 0 -3 0zM2.5 12.5a1.5 1.5 0 1 0 3 0a1.5 1.5 0 1 0 -3 0zM10.5 6a1.5 1.5 0 1 0 3 0a1.5 1.5 0 1 0 -3 0zM4 5v6M12 7.5c0 2-2 3-6.5 4"),
        ["Chart"] = new("M2.5 13.5h11M4.5 13V8M8 13V4M11.5 13V6.5"),
        ["Circle"] = new("M8 2.5a5.5 5.5 0 1 0 0 11a5.5 5.5 0 1 0 0-11z"),
        ["Check"] = new("M3.5 8.5l3 3 6-7"),
        ["Chev"] = new("M6 3.5L10.5 8 6 12.5"),
        ["Choice"] = new("M3 4h10M3 8h6M3 12h8"),
        ["Close"] = new("M4 4l8 8M12 4l-8 8"),
        ["Code"] = new("M5.5 4.5L2 8l3.5 3.5M10.5 4.5L14 8l-3.5 3.5M9 3.5L7 12.5"),
        ["Copy"] = new("M6 5.5h7.5v8H6zM10 5.5v-3H2.5v8H6"),
        ["Commit"] = new("M5.5 8a2.5 2.5 0 1 0 5 0a2.5 2.5 0 1 0 -5 0zM1.5 8h4M10.5 8h4"),
        ["Cond"] = new("M8 2l6 6-6 6-6-6z"),
        ["Desktop"] = new("M2.5 2.5h11a1 1 0 0 1 1 1v6.5a1 1 0 0 1 -1 1h-11a1 1 0 0 1 -1 -1v-6.5a1 1 0 0 1 1 -1zM6 14h4M8 11v3"),
        ["Dice"] = new("M5 2.5h6a2.5 2.5 0 0 1 2.5 2.5v6a2.5 2.5 0 0 1 -2.5 2.5h-6a2.5 2.5 0 0 1 -2.5 -2.5v-6a2.5 2.5 0 0 1 2.5 -2.5z", "M5.5 5.5h.01M10.5 10.5h.01M8 8h.01"),
        ["Down"] = new("M4 6l4 4 4-4"),
        ["Edit"] = new("M10.5 2.5l3 3-8 8H2.5v-3z"),
        ["EyeOff"] = new("M1.5 8S4 3.5 8 3.5 14.5 8 14.5 8 12 12.5 8 12.5 1.5 8 1.5 8zM3 13L13 3"),
        ["Eye"] = new("M1.5 8S4 3.5 8 3.5 14.5 8 14.5 8 12 12.5 8 12.5 1.5 8 1.5 8zM6 8a2 2 0 1 0 4 0a2 2 0 1 0 -4 0z"),
        ["Fit"] = new("M2.5 6V3.5a1 1 0 0 1 1 -1H6M10 2.5h2.5a1 1 0 0 1 1 1V6M13.5 10v2.5a1 1 0 0 1 -1 1H10M6 13.5H3.5a1 1 0 0 1 -1 -1V10"),
        ["Flag"] = new("M3.5 14V2.5M3.5 3h8l-1.5 3 1.5 3h-8"),
        ["Float"] = new("M3.5 5h6a1.5 1.5 0 0 1 1.5 1.5v5.5a1.5 1.5 0 0 1 -1.5 1.5h-6a1.5 1.5 0 0 1 -1.5 -1.5v-5.5a1.5 1.5 0 0 1 1.5 -1.5zM5 5V3.5a1 1 0 0 1 1 -1h7a1 1 0 0 1 1 1v7a1 1 0 0 1 -1 1h-2"),
        ["Folder"] = new("M2 4.5a1 1 0 0 1 1 -1h3l1.5 1.5H13a1 1 0 0 1 1 1V12a1 1 0 0 1 -1 1H3a1 1 0 0 1 -1 -1z"),
        ["Globe"] = new("M2 8a6 6 0 1 0 12 0a6 6 0 1 0 -12 0zM2 8h12M8 2c2 1.8 2 10.2 0 12M8 2c-2 1.8-2 10.2 0 12"),
        ["Grid"] = new("M3.5 2.5h2.5a1 1 0 0 1 1 1v2.5a1 1 0 0 1 -1 1h-2.5a1 1 0 0 1 -1 -1v-2.5a1 1 0 0 1 1 -1zM10 2.5h2.5a1 1 0 0 1 1 1v2.5a1 1 0 0 1 -1 1h-2.5a1 1 0 0 1 -1 -1v-2.5a1 1 0 0 1 1 -1zM3.5 9h2.5a1 1 0 0 1 1 1v2.5a1 1 0 0 1 -1 1h-2.5a1 1 0 0 1 -1 -1v-2.5a1 1 0 0 1 1 -1zM10 9h2.5a1 1 0 0 1 1 1v2.5a1 1 0 0 1 -1 1h-2.5a1 1 0 0 1 -1 -1v-2.5a1 1 0 0 1 1 -1z"),
        ["Headphones"] = new("M2.5 11V8.5a5.5 5.5 0 0 1 11 0V11M2.5 9.5h2v4h-1a1 1 0 0 1 -1 -1zM13.5 9.5h-2v4h1a1 1 0 0 0 1 -1z"),
        ["History"] = new("M3.2 5.5A5.5 5.5 0 1 1 8 13.5a5.4 5.4 0 0 1 -4.8 -2.9M3 2.5v3.2h3.2M8 5v3.2l2.2 1.3"),
        ["Image"] = new("M4 3h8a2 2 0 0 1 2 2v6a2 2 0 0 1 -2 2h-8a2 2 0 0 1 -2 -2v-6a2 2 0 0 1 2 -2zM2 10.5l3.5-3 3 2.5 2-1.5 3.5 3"),
        ["Film"] = new("M3 3h10a1 1 0 0 1 1 1v8a1 1 0 0 1 -1 1h-10a1 1 0 0 1 -1 -1v-8a1 1 0 0 1 1 -1zM5 3v10M11 3v10M2 6.3h3M2 9.7h3M11 6.3h3M11 9.7h3"),
        ["Snow"] = new("M8 2v12M2.8 5l10.4 6M13.2 5L2.8 11M6.3 3.2L8 4.8l1.7-1.6M6.3 12.8L8 11.2l1.7 1.6"),
        ["Jump"] = new("M3 12c0-5 3-8 8-8M8.5 1.5L11 4 8.5 6.5"),
        ["Layers"] = new("M8 2.5L2 5.6 8 8.7l6-3.1zM2 8.4L8 11.5l6-3.1M2 11.2L8 14.3l6-3.1"),
        ["Layout"] = new("M3.5 2.5h9a1.5 1.5 0 0 1 1.5 1.5v8a1.5 1.5 0 0 1 -1.5 1.5h-9a1.5 1.5 0 0 1 -1.5 -1.5v-8a1.5 1.5 0 0 1 1.5 -1.5zM6 2.5v11M10.5 2.5v11"),
        ["Cup"] = new("M4.5 2.5h7v4a3.5 3.5 0 0 1 -7 0zM4.5 3.5h-2.5c0 2.5 1 4 3 4.2M11.5 3.5h2.5c0 2.5 -1 4 -3 4.2M8 10v2.5M5 13.5h6"),
        ["Lock"] = new("M5 7h6a1.5 1.5 0 0 1 1.5 1.5v3.5a1.5 1.5 0 0 1 -1.5 1.5h-6a1.5 1.5 0 0 1 -1.5 -1.5v-3.5a1.5 1.5 0 0 1 1.5 -1.5zM5.5 7V5a2.5 2.5 0 0 1 5 0v2"),
        ["Maximize"] = new("M3 6.5V3h3.5M13 9.5V13H9.5M13 6.5V3H9.5M3 9.5V13h3.5"),
        ["Mic"] = new("M8 2h0a2 2 0 0 1 2 2v3a2 2 0 0 1 -2 2h-0a2 2 0 0 1 -2 -2v-3a2 2 0 0 1 2 -2zM3.8 8a4.2 4.2 0 0 0 8.4 0M8 12.2V14.5"),
        ["More"] = new("", "M3.5 8h.01M8 8h.01M12.5 8h.01"),
        ["Move"] = new("M8 2v12M2 8h12M6 4l2-2 2 2M6 12l2 2 2-2M4 6L2 8l2 2M12 6l2 2-2 2"),
        ["Music"] = new("M6 12V4l7-1.5v8M2.7 12a1.8 1.8 0 1 0 3.6 0a1.8 1.8 0 1 0 -3.6 0zM9.7 10.5a1.8 1.8 0 1 0 3.6 0a1.8 1.8 0 1 0 -3.6 0z"),
        ["Nodes"] = new("M2.3 8a1.7 1.7 0 1 0 3.4 0a1.7 1.7 0 1 0 -3.4 0zM10.3 4a1.7 1.7 0 1 0 3.4 0a1.7 1.7 0 1 0 -3.4 0zM10.3 12a1.7 1.7 0 1 0 3.4 0a1.7 1.7 0 1 0 -3.4 0zM5.6 7.2l4.8-2.4M5.6 8.8l4.8 2.4"),
        ["Loop"] = new("M4.5 5H11a2.5 2.5 0 0 1 2.5 2.5M11.5 11H5a2.5 2.5 0 0 1 -2.5 -2.5M6.5 3L4.5 5l2 2M9.5 9l2 2-2 2"),
        ["Mute"] = new("M2.5 6h2.5l3.5-3v10l-3.5-3H2.5zM11 6l3 4M14 6l-3 4"),
        ["Pause"] = new("M5.5 3.5v9M10.5 3.5v9"),
        ["Play"] = new("M5 3l8 5-8 5z"),
        ["Stop"] = new("M4 4h8v8H4z"),
        ["PanelBottom"] = new("M3.5 2.5h9a1.5 1.5 0 0 1 1.5 1.5v8a1.5 1.5 0 0 1 -1.5 1.5h-9a1.5 1.5 0 0 1 -1.5 -1.5v-8a1.5 1.5 0 0 1 1.5 -1.5zM2 10h12"),
        ["PanelLeft"] = new("M3.5 2.5h9a1.5 1.5 0 0 1 1.5 1.5v8a1.5 1.5 0 0 1 -1.5 1.5h-9a1.5 1.5 0 0 1 -1.5 -1.5v-8a1.5 1.5 0 0 1 1.5 -1.5zM6 2.5v11"),
        ["PanelRight"] = new("M3.5 2.5h9a1.5 1.5 0 0 1 1.5 1.5v8a1.5 1.5 0 0 1 -1.5 1.5h-9a1.5 1.5 0 0 1 -1.5 -1.5v-8a1.5 1.5 0 0 1 1.5 -1.5zM10 2.5v11"),
        ["People"] = new("M3.5 5.5a2.5 2.5 0 1 0 5 0a2.5 2.5 0 1 0 -5 0zM1.5 13.5c.4-2.8 2.2-4.2 4.5-4.2s4.1 1.4 4.5 4.2M10 3.2a2.4 2.4 0 0 1 0 4.6M12 9.6c1.4.6 2.3 1.9 2.5 3.9"),
        ["Person"] = new("M5.5 5.5a2.5 2.5 0 1 0 5 0a2.5 2.5 0 1 0 -5 0zM3 14c.6-3 2.6-4.5 5-4.5s4.4 1.5 5 4.5"),
        ["Phone"] = new("M6 1.5h4a1.5 1.5 0 0 1 1.5 1.5v10a1.5 1.5 0 0 1 -1.5 1.5h-4a1.5 1.5 0 0 1 -1.5 -1.5v-10a1.5 1.5 0 0 1 1.5 -1.5zM7 12.5h2"),
        ["Pin"] = new("M6 2.5h4l-.7 4.2 2.2 1.8v1H4.5v-1l2.2-1.8zM8 9.5v4.5"),
        ["Plus"] = new("M8 3v10M3 8h10"),
        ["Minus"] = new("M3 8h10"),
        ["Popout"] = new("M9 2.5h4.5V7M13.5 2.5L7.5 8.5M11.5 9.5v3a1 1 0 0 1 -1 1h-7a1 1 0 0 1 -1 -1v-7a1 1 0 0 1 1 -1h3"),
        ["Puzzle"] = new("M3 5.5h2.5a1.5 1.5 0 1 1 3 0H11V8a1.5 1.5 0 1 1 0 3v2.5H3z"),
        ["Redo"] = new("M10.5 4L13.5 7l-3 3M13.5 7h-7a3.5 3.5 0 0 0 0 7H8"),
        ["Restore"] = new("M6 2.5V6H2.5M10 13.5V10h3.5M10 2.5V6h3.5M6 13.5V10H2.5"),
        ["Rewind"] = new("M7.5 4L3 8l4.5 4zM13 4L8.5 8l4.5 4z"),
        ["Rotate"] = new("M12.6 5.5A5 5 0 1 0 13 9M10.2 5.5h2.6V2.9"),
        ["Save"] = new("M3 2.5h8l2.5 2.5v8.5H3zM5.5 2.5v3h5v-3M5 13.5v-4h6v4"),
        ["Search"] = new("M2.5 7a4.5 4.5 0 1 0 9 0a4.5 4.5 0 1 0 -9 0zM10.5 10.5L14 14"),
        ["Settings"] = new("M6 8a2 2 0 1 0 4 0a2 2 0 1 0 -4 0zM8 1.5v2M8 12.5v2M1.5 8h2M12.5 8h2M3.4 3.4l1.4 1.4M11.2 11.2l1.4 1.4M3.4 12.6l1.4-1.4M11.2 4.8l1.4-1.4"),
        ["Sliders"] = new("M2.5 4.5h3M9 4.5h4.5M2.5 8h6M12 8h1.5M2.5 11.5h2M8 11.5h5.5M5.8 4.5a1.4 1.4 0 1 0 2.8 0a1.4 1.4 0 1 0 -2.8 0zM8.8 8a1.4 1.4 0 1 0 2.8 0a1.4 1.4 0 1 0 -2.8 0zM4.8 11.5a1.4 1.4 0 1 0 2.8 0a1.4 1.4 0 1 0 -2.8 0z"),
        ["Sound"] = new("M2.5 6h2.5l3.5-3v10l-3.5-3H2.5zM11 5.5c1 1.4 1 3.6 0 5M13 3.5c2 2.6 2 6.4 0 9"),
        ["Sparkle"] = new("M8 2l1.4 4.6L14 8l-4.6 1.4L8 14l-1.4-4.6L2 8l4.6-1.4z"),
        ["Speed"] = new("M2.5 11a5.5 5.5 0 1 1 11 0M8 11l2.5-3"),
        ["SplitDown"] = new("M3.5 2.5h9a1.5 1.5 0 0 1 1.5 1.5v8a1.5 1.5 0 0 1 -1.5 1.5h-9a1.5 1.5 0 0 1 -1.5 -1.5v-8a1.5 1.5 0 0 1 1.5 -1.5zM2 8h12"),
        ["SplitRight"] = new("M3.5 2.5h9a1.5 1.5 0 0 1 1.5 1.5v8a1.5 1.5 0 0 1 -1.5 1.5h-9a1.5 1.5 0 0 1 -1.5 -1.5v-8a1.5 1.5 0 0 1 1.5 -1.5zM8 2.5v11"),
        ["Stage"] = new("M3.5 3h9a1.5 1.5 0 0 1 1.5 1.5v5a1.5 1.5 0 0 1 -1.5 1.5h-9a1.5 1.5 0 0 1 -1.5 -1.5v-5a1.5 1.5 0 0 1 1.5 -1.5zM5.5 13.5h5M8 11v2.5"),
        ["Store"] = new("M2.5 6.5h11l-1-3.5h-9zM3.5 6.5v6.5h9V6.5M6.5 13V9.5h3V13"),
        ["Tag"] = new("M2.5 8.5V3a.5 .5 0 0 1 .5 -.5h5.5l5 5-5.5 5.5zM4.7 5.5a0.8 0.8 0 1 0 1.6 0a0.8 0.8 0 1 0 -1.6 0z"),
        ["Talk"] = new("M3 3.5h10v7H7l-3 2.5v-2.5H3z"),
        ["Terminal"] = new("M3.5 3h9a1.5 1.5 0 0 1 1.5 1.5v7a1.5 1.5 0 0 1 -1.5 1.5h-9a1.5 1.5 0 0 1 -1.5 -1.5v-7a1.5 1.5 0 0 1 1.5 -1.5zM4.8 6.5L7 8.5l-2.2 2M8.5 10.5h3"),
        ["Thumbs"] = new("M3 2h3a1 1 0 0 1 1 1v3a1 1 0 0 1 -1 1h-3a1 1 0 0 1 -1 -1v-3a1 1 0 0 1 1 -1zM10 2h3a1 1 0 0 1 1 1v3a1 1 0 0 1 -1 1h-3a1 1 0 0 1 -1 -1v-3a1 1 0 0 1 1 -1zM3 9h3a1 1 0 0 1 1 1v3a1 1 0 0 1 -1 1h-3a1 1 0 0 1 -1 -1v-3a1 1 0 0 1 1 -1z"),
        ["Translate"] = new("M2.5 4.5h7M6 3v1.5M4 4.5c.4 2.5 2 4.2 4 5M8 4.5c-.4 2.5-2.2 4.4-5 5.3M9.5 13.5l2.3-6 2.2 6M10.2 11.7h3.2"),
        ["Trash"] = new("M3 4.5h10M6 4.5V3h4v1.5M4.5 4.5l.6 8.5h5.8l.6-8.5"),
        ["UiPanel"] = new("M3.5 2.5h9a1.5 1.5 0 0 1 1.5 1.5v8a1.5 1.5 0 0 1 -1.5 1.5h-9a1.5 1.5 0 0 1 -1.5 -1.5v-8a1.5 1.5 0 0 1 1.5 -1.5zM2 6h12M5 9h6M5 11.5h3"),
        ["Refresh"] = new("M13 8a5 5 0 1 1-1.6-3.7L13 5.8M13 2.8v3h-3"),
        ["Undo"] = new("M5.5 4L2.5 7l3 3M2.5 7h7a3.5 3.5 0 0 1 0 7H8"),
        ["Up"] = new("M4 10l4-4 4 4"),
        ["UserEdit"] = new("M4 5.5a2.5 2.5 0 1 0 5 0a2.5 2.5 0 1 0 -5 0zM2 14c.5-2.8 2.3-4.2 4.5-4.2M9.5 13.5l.5-2 3.2-3.2 1.5 1.5-3.2 3.2z"),
        ["Var"] = new("M5 3c-2 0-2 1.5-2 2.5S2 8 1.5 8C2 8 3 8.5 3 10.5S3 13 5 13M11 3c2 0 2 1.5 2 2.5S14 8 14.5 8c-.5 0-1.5.5-1.5 2.5S13 13 11 13"),
        ["Wait"] = new("M2 8a6 6 0 1 0 12 0a6 6 0 1 0 -12 0zM8 4.5V8l2.5 1.5"),
        ["Warn"] = new("M8 2.5l6 10.5H2zM8 6.5v3M8 11.2h.01"),
    };
}
