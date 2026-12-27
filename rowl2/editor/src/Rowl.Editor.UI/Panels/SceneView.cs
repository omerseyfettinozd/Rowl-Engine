// SPDX-License-Identifier: FSL-1.1-MIT
using System.Collections.ObjectModel;
using System.ComponentModel;
using Avalonia;
using Avalonia.Automation;
using Avalonia.Controls;
using Avalonia.Controls.Primitives;
using Avalonia.Controls.Templates;
using Avalonia.Layout;
using Avalonia.Markup.Xaml.MarkupExtensions;
using Avalonia.Media;
using Avalonia.Media.Imaging;
using Avalonia.Platform;
using Rowl.Editor.Core;
using Rowl.Editor.Core.Stage;
using Rowl.Editor.Core.ViewModels;
using Rowl.Editor.UI.Theme;

namespace Rowl.Editor.UI.Panels;

/// <summary>
/// Where a scene is seen. On Android the engine will draw into a surface of its own; everywhere else the
/// picture is copied (ADR 0008).
/// </summary>
public interface ISceneView
{
    Control Control { get; }

    /// <summary>Where the picture is on the control. When it was made larger, only a part of it is on it.</summary>
    Rect Picture { get; }

    /// <summary>What of the picture is seen.</summary>
    Lens Lens { get; }

    /// <summary>How much stays free around a picture that is seen as a whole.</summary>
    double Edge { get; set; }

    /// <summary>A new picture will be on the screen with the next frame.</summary>
    event Action? Shown;
}

/// <summary>Shows a copy of the picture of the engine, as large as there is room, in the shape of the game.</summary>
[System.Diagnostics.CodeAnalysis.SuppressMessage(
    "Design", "CA1001", Justification = "A control has no end; the last picture goes away with it.")]
public sealed class CopySceneView : Control, ISceneView
{
    /// <summary>
    /// A picture that is seen larger is also drawn larger, but not more than this: what games are made of has
    /// no more to show, and somebody who drags something would wait for it.
    /// </summary>
    private const double Largest = 2560;

    private readonly IPictures model;
    private WriteableBitmap? picture;

    public CopySceneView(IPictures model)
    {
        this.model = model;
        ClipToBounds = true;
        // The game looks the same wherever the editor is read from.
        FlowDirection = FlowDirection.LeftToRight;
        model.PictureReady += Take;
        Lens.Changed += () =>
        {
            Measure();
            InvalidateVisual();
        };
        model.PropertyChanged += (_, what) =>
        {
            if (what.PropertyName == nameof(IPictures.Shape))
            {
                Measure();
            }
        };
    }

    public event Action? Shown;

    public Control Control => this;

    public Lens Lens { get; } = new();

    public double Edge
    {
        get;
        set
        {
            if (field != value)
            {
                field = value;
                Measure();
                InvalidateVisual();
            }
        }
    }

    public Rect Picture
    {
        get
        {
            var place = Lens.Place(Bounds.Width, Bounds.Height, model.Shape, Edge);
            return new(place.Left, place.Top, place.Width, place.Height);
        }
    }

    public override void Render(DrawingContext context)
    {
        if (picture is not null)
        {
            context.DrawImage(picture, Picture);
        }
    }

    protected override void OnSizeChanged(SizeChangedEventArgs e)
    {
        base.OnSizeChanged(e);
        Measure();
    }

    protected override void OnAttachedToVisualTree(VisualTreeAttachmentEventArgs e)
    {
        base.OnAttachedToVisualTree(e);
        Measure();
    }

    private void Measure()
    {
        // Behind another panel nothing has to be drawn.
        if (TopLevel.GetTopLevel(this) is { } window)
        {
            var place = Picture.Size * window.RenderScaling;
            var longest = Math.Max(place.Width, place.Height);
            var whole = longest / Lens.Zoom;
            place *= longest > 0 ? Math.Min(1, Math.Max(whole, Largest) / longest) : 1;
            model.Resize((int)Math.Round(place.Width), (int)Math.Round(place.Height));
        }
    }

    private void Take(int width, int height, ReadOnlyMemory<byte> pixels)
    {
        if (width == 0 || height == 0)
        {
            picture?.Dispose();
            picture = null;
        }
        else
        {
            Pixels.Copy(ref picture, width, height, pixels);
        }
        InvalidateVisual();
        Shown?.Invoke();
    }
}

internal static class Pixels
{
    /// <summary>Shows other pixels; it is only a new picture when it has another size.</summary>
    public static unsafe void Copy(ref WriteableBitmap? picture, int width, int height, ReadOnlyMemory<byte> pixels)
    {
        var size = new PixelSize(width, height);
        if (picture?.PixelSize != size)
        {
            picture?.Dispose();
            picture = new WriteableBitmap(size, new Vector(96, 96), PixelFormat.Rgba8888, AlphaFormat.Opaque);
        }
        using var target = picture.Lock();
        var row = width * 4;
        for (var line = 0; line < height; line++)
        {
            var to = new Span<byte>((byte*)target.Address + ((long)line * target.RowBytes), row);
            pixels.Span.Slice(line * row, row).CopyTo(to);
        }
    }
}

/// <summary>The picture of the scene with all that is needed to change it.</summary>
internal sealed class ScenePanel : UserControl
{
    /// <summary>In a smaller panel the picture needs the room.</summary>
    private const double Low = 420;

    private readonly SceneViewModel model;
    private readonly ISceneView view;
    private readonly SceneStage stage;
    private readonly ObservableCollection<SceneMoment> moments = [];
    private readonly ListBox strip;
    private readonly TextBlock title = new() { Classes = { "heading" }, VerticalAlignment = VerticalAlignment.Center, TextTrimming = TextTrimming.CharacterEllipsis };
    private readonly TextBlock line = new() { Classes = { "quiet" }, VerticalAlignment = VerticalAlignment.Center };
    private readonly TextBlock hint = new() { Classes = { "quiet" }, Text = Words.Get("Scene.Hint"), VerticalAlignment = VerticalAlignment.Center, Margin = new Thickness(0, 0, 8, 0) };
    private readonly TextBlock notice = new() { Classes = { "mistake" }, TextWrapping = TextWrapping.Wrap, Margin = new Thickness(16, 6) };
    private readonly TextBlock empty = new()
    {
        Text = Words.Get("Scene.Empty"),
        Classes = { "second" },
        IsHitTestVisible = false,
        TextWrapping = TextWrapping.Wrap,
        HorizontalAlignment = HorizontalAlignment.Center,
        VerticalAlignment = VerticalAlignment.Center,
        Margin = new Thickness(24),
    };

    private readonly StackPanel turns;
    private readonly Button add;
    private readonly Border tools;
    private readonly Button[] sides;
    private readonly Button face = new() { Classes = { "tab" } };
    private readonly Button lines = new() { Classes = { "tab" } };
    private readonly Button zoom = new() { Classes = { "ghost" }, MinWidth = 56, HorizontalContentAlignment = HorizontalAlignment.Center };
    private readonly Border pill;
    private bool showing;

    public ScenePanel(SceneViewModel model, ISceneView view)
    {
        (this.model, this.view) = (model, view);
        DataContext = model;
        stage = new SceneStage(model, view);
        view.Control.IsHitTestVisible = false;
        AutomationProperties.SetLiveSetting(notice, AutomationLiveSetting.Assertive);

        Button Turn(string icon, string name, int by)
        {
            var button = new Button { Content = new Icon(icon), Classes = { "icon" } };
            ToolTip.SetTip(button, Words.Get(name));
            AutomationProperties.SetName(button, Words.Get(name));
            button.Click += (_, _) => model.GoTo(model.Moment + by);
            return button;
        }
        turns = new StackPanel { Orientation = Orientation.Horizontal, Children = { Turn("Up", "Scene.LineBefore", -1), Turn("Down", "Scene.LineNext", 1) } };
        add = new Button { VerticalAlignment = VerticalAlignment.Center };
        AutomationProperties.SetName(add, Words.Get("Scene.New"));
        add.Click += (_, _) => OfferMenu.Show(add, model.New(), model.KeysOf);
        var right = new StackPanel { Orientation = Orientation.Horizontal, Spacing = 4, Children = { hint, turns, add } };
        DockPanel.SetDock(right, Dock.Right);
        DockPanel.SetDock(line, Dock.Right);
        var bar = new Border
        {
            Classes = { "bar" },
            Padding = new Thickness(12, 6),
            BorderThickness = new Thickness(0, 0, 0, 1),
            Child = new DockPanel
            {
                Children = { right, new DockPanel { HorizontalAlignment = HorizontalAlignment.Left, HorizontalSpacing = 8, Children = { line, title } } },
            },
        };
        bar[!Border.BorderBrushProperty] = new DynamicResourceExtension("Rowl.LineThin");

        sides =
        [
            .. new[] { (-1, "Left"), (0, "Middle"), (1, "Right") }.Select(one =>
            {
                var button = new Button { Content = Words.Get($"Scene.{one.Item2}"), Classes = { "tab" }, Tag = one.Item1 };
                button.Click += (_, _) => model.Align(one.Item1);
                return button;
            }),
        ];
        face.Click += (_, _) => OfferMenu.Show(face, [.. model.Expressions.Select(one => new Offer(one == model.Expression ? "Check" : "", one, "", () => model.Express(one)))], model.KeysOf);
        lines.Click += (_, _) => OfferMenu.Show(lines, model.Lines, model.KeysOf);
        ToolTip.SetTip(lines, Words.Get("Flow.Line"));
        var more = new Button { Content = new Icon("More"), Classes = { "icon" } };
        ToolTip.SetTip(more, Words.Get("Action.menu"));
        AutomationProperties.SetName(more, Words.Get("Action.menu"));
        more.Click += (_, _) => OfferMenu.Show(more, model.Offers(null), model.KeysOf);
        tools = new Border
        {
            Classes = { "box" },
            Padding = new Thickness(4),
            Child = new StackPanel { Orientation = Orientation.Horizontal, Children = { sides[0], sides[1], sides[2], face, lines, more } },
        };
        AutomationProperties.SetName(tools, Words.Get("Scene.Place"));

        strip = new ListBox
        {
            Classes = { "strip" },
            ItemsSource = moments,
            ItemsPanel = new FuncTemplate<Panel?>(() => new VirtualizingStackPanel { Orientation = Orientation.Horizontal }),
            ItemTemplate = new FuncDataTemplate<SceneMoment>((_, _) => new MomentView(model, moments), supportsRecycling: true),
        };
        ScrollViewer.SetHorizontalScrollBarVisibility(strip, ScrollBarVisibility.Auto);
        ScrollViewer.SetVerticalScrollBarVisibility(strip, ScrollBarVisibility.Disabled);
        AutomationProperties.SetName(strip, Words.Get("Scene.Lines"));
        strip.SelectionChanged += (_, _) =>
        {
            if (!showing && strip.SelectedIndex >= 0)
            {
                model.GoTo(strip.SelectedIndex);
            }
        };
        var below = new Border { BorderThickness = new Thickness(0, 1, 0, 0), Child = strip };
        below[!Border.BorderBrushProperty] = new DynamicResourceExtension("Rowl.LineThin");
        below[!IsVisibleProperty] = strip[!IsVisibleProperty];

        DockPanel.SetDock(bar, Dock.Top);
        DockPanel.SetDock(notice, Dock.Top);
        DockPanel.SetDock(below, Dock.Bottom);
        Button Sign(object sign, string action)
        {
            var button = new Button { Content = sign, Classes = { "icon" } };
            ToolTip.SetTip(button, Words.Get($"Action.{action}"));
            AutomationProperties.SetName(button, Words.Get($"Action.{action}"));
            button.Click += (_, _) => Do(action);
            return button;
        }
        zoom.Click += (_, _) => Do("fit");
        ToolTip.SetTip(zoom, Words.Get("Action.fit"));
        pill = new Border
        {
            Classes = { "box" },
            HorizontalAlignment = HorizontalAlignment.Left,
            VerticalAlignment = VerticalAlignment.Bottom,
            Margin = new Thickness(12),
            Padding = new Thickness(4),
            Child = new StackPanel { Orientation = Orientation.Horizontal, Children = { Sign("−", "smaller"), zoom, Sign("+", "larger") } },
        };
        view.Lens.Changed += ShowZoom;
        // The game looks the same wherever the editor is read from, and so does what lies over it.
        var over = new Canvas { FlowDirection = FlowDirection.LeftToRight, Children = { tools } };
        Content = new DockPanel
        {
            Children =
            {
                bar, notice, below,
                new Panel { ClipToBounds = true, FlowDirection = FlowDirection.LeftToRight, Children = { view.Control, stage, empty, pill, over } },
            },
        };
        var drop = new Border { Classes = { "drop" }, IsVisible = false, IsHitTestVisible = false };
        over.Children.Add(drop);
        Carried.Accept(
            stage,
            _ => model.Title is not null,
            tiles => tiles is [{ Kind: "image" or "video" }],
            (at, tiles) => model.AddImage(new(tiles[0].Asset, tiles[0].Kind, tiles[0].Size, tiles[0].Count), stage.InGame(at)),
            at =>
            {
                var place = stage.InGame(at);
                return paths => model.DropAsync(paths, place);
            },
            isOver =>
            {
                drop.IsVisible = isOver;
                Canvas.SetLeft(drop, stage.Picture.X);
                Canvas.SetTop(drop, stage.Picture.Y);
                (drop.Width, drop.Height) = (stage.Picture.Width, stage.Picture.Height);
            });
        stage.Offered += (offers, at) => OfferMenu.Show(stage, offers, model.KeysOf, at);
        view.Control.SizeChanged += (_, _) => ShowZoom();
        tools.SizeChanged += (_, _) => Place();
        SizeChanged += (_, _) => Show();
    }

    protected override void OnAttachedToVisualTree(VisualTreeAttachmentEventArgs e)
    {
        base.OnAttachedToVisualTree(e);
        model.PropertyChanged += OnModel;
        model.Changed += Show;
        model.Asked += Do;
        Show();
    }

    protected override void OnDetachedFromVisualTree(VisualTreeAttachmentEventArgs e)
    {
        model.PropertyChanged -= OnModel;
        model.Changed -= Show;
        model.Asked -= Do;
        base.OnDetachedFromVisualTree(e);
    }

    private void OnModel(object? sender, PropertyChangedEventArgs what) => Show();

    private void Show()
    {
        var (wide, high) = (Bounds.Width, Bounds.Height);
        var isOpen = model.Title is not null;
        empty.IsVisible = !isOpen;
        (notice.Text, notice.IsVisible) = (model.Notice, isOpen && model.Notice is not null);
        title.Text = model.Title;
        title.IsVisible = wide >= 360;
        line.Text = model.Moment is >= 0 and var at ? Words.Get("Scene.Line", at + 1, model.Moments.Count) : "";
        hint.IsVisible = wide >= 900 && isOpen;
        add.Content = wide >= 480 ? DeskView.Labelled("Plus", Words.Get("Scene.New")) : new Icon("Plus");
        add.IsEnabled = isOpen;
        view.Edge = wide >= 480 ? 28 : 12;
        var several = model.Chosen.Count > 1;
        lines.IsVisible = several;
        lines.Content = DeskView.Labelled("Layers", Words.Get("Scene.Many", model.Chosen.Count));

        var isStrip = high >= Low && model.Moments.Count > 1;
        strip.IsVisible = isStrip;
        turns.IsVisible = !isStrip && model.Moments.Count > 1;
        showing = true;
        for (var one = 0; one < model.Moments.Count; one++)
        {
            if (one == moments.Count)
            {
                moments.Add(model.Moments[one]);
            }
            else if (moments[one] != model.Moments[one])
            {
                moments[one] = model.Moments[one];
            }
        }
        while (moments.Count > model.Moments.Count)
        {
            moments.RemoveAt(moments.Count - 1);
        }
        if (strip.SelectedIndex != model.Moment)
        {
            strip.SelectedIndex = model.Moment;
            if (isStrip && model.Moment >= 0)
            {
                strip.ScrollIntoView(model.Moment);
            }
        }
        showing = false;

        foreach (var side in sides)
        {
            side.Classes.Set("front", Equals(side.Tag, model.Side));
        }
        face.IsVisible = model.Expressions.Count > 0;
        face.Content = DeskView.Labelled("Person", model.Expression.Length > 0 ? model.Expression : Words.Get("Scene.Expression"));
        stage.Update();
        ShowZoom();
    }

    /// <summary>In a small panel the picture needs the room, but whoever sees only a part of it has to come back.</summary>
    private void ShowZoom()
    {
        pill.IsVisible = model.Title is not null && (Bounds.Width >= 480 || !view.Lens.IsWhole);
        zoom.Content = Words.Get("Scene.Zoom", Math.Round(stage.Percent));
        AutomationProperties.SetName(zoom, $"{Words.Get("Action.fit")}: {zoom.Content}");
        stage.InvalidateVisual();
        Place();
    }

    /// <summary>The tools stand over the selected object, but never outside of the panel.</summary>
    private void Place()
    {
        var frame = model.IsHeld ? null : stage.Frame();
        // While something is moved they would only be in the way, and so they would be over what is not seen.
        frame = frame is { } seen && new Rect(stage.Bounds.Size).Intersects(seen.Inflate(1)) ? frame : null;
        tools.IsVisible = frame is not null;
        if (frame is not { } around)
        {
            return;
        }
        var room = stage.Bounds.Size;
        var (width, height) = (tools.Bounds.Width, tools.Bounds.Height);
        const double Gap = 40;
        var top = around.Top - height - Gap;
        if (top < 4)
        {
            top = around.Bottom + 14 + height < room.Height ? around.Bottom + 14 : Math.Max(4, around.Top + 34);
        }
        Canvas.SetLeft(tools, Math.Clamp(around.Center.X - (width / 2), 4, Math.Max(4, room.Width - width - 4)));
        Canvas.SetTop(tools, Math.Clamp(top, 4, Math.Max(4, room.Height - height - 4)));
    }

    private async void Do(string what)
    {
        switch (what)
        {
            case "menu":
                stage.OpenMenu();
                break;
            case "fit":
                view.Lens.Fit();
                break;
            case "larger":
                stage.ZoomBy(1.25);
                break;
            case "smaller":
                stage.ZoomBy(1 / 1.25);
                break;
            case "copy" or "cut":
                var copied = model.Selection;
                if (await model.CopyAsync() is { } text && await Board.WriteAsync(this, text, model.Tell) && what == "cut")
                {
                    model.Remove(copied);
                }
                break;
            case "paste":
                if (await Board.ReadAsync(this, model.Tell) is (true, var pasted))
                {
                    await model.PasteAsync(pasted);
                }
                break;
        }
    }
}

/// <summary>A line of the scene as a small picture.</summary>
[System.Diagnostics.CodeAnalysis.SuppressMessage(
    "Design", "CA1001", Justification = "A control has no end; the last picture goes away with it.")]
internal sealed class MomentView : UserControl
{
    private const double Wide = 148;

    private readonly SceneViewModel model;
    private readonly IList<SceneMoment> all;
    private readonly Image image = new() { Stretch = Stretch.Fill };
    private readonly TextBlock text = new() { Classes = { "quiet" }, TextTrimming = TextTrimming.CharacterEllipsis, MaxWidth = Wide };
    private readonly Border frame;
    private WriteableBitmap? picture;
    private string? asked;

    public MomentView(SceneViewModel model, IList<SceneMoment> all)
    {
        (this.model, this.all) = (model, all);
        frame = new Border { Width = Wide, CornerRadius = new CornerRadius(4), ClipToBounds = true, Child = image, FlowDirection = FlowDirection.LeftToRight };
        frame[!Border.BackgroundProperty] = new DynamicResourceExtension("Rowl.Raised");
        Content = new StackPanel { Spacing = 4, Children = { frame, text } };
        DataContextChanged += (_, _) => Ask();
    }

    protected override void OnAttachedToVisualTree(VisualTreeAttachmentEventArgs e)
    {
        base.OnAttachedToVisualTree(e);
        model.SmallsOld += Ask;
        Ask();
    }

    protected override void OnDetachedFromVisualTree(VisualTreeAttachmentEventArgs e)
    {
        model.SmallsOld -= Ask;
        Forget();
        image.Source = null;
        picture?.Dispose();
        picture = null;
        base.OnDetachedFromVisualTree(e);
    }

    private void Forget()
    {
        if (asked is not null)
        {
            model.ForgetSmall(asked);
            asked = null;
        }
    }

    private void Ask()
    {
        Forget();
        if (DataContext is not SceneMoment moment || TopLevel.GetTopLevel(this) is not { } window)
        {
            return;
        }
        frame.Height = Math.Round(Wide / model.Shape);
        text.Text = $"{all.IndexOf(moment) + 1} {model.InWords(moment)}";
        AutomationProperties.SetName(this, text.Text);
        ToolTip.SetTip(this, model.InWords(moment));
        asked = moment.Key;
        var (width, height) = ((int)Math.Ceiling(Wide * window.RenderScaling), (int)Math.Ceiling(frame.Height * window.RenderScaling));
        model.WantSmall(moment.Key, width, height, pixels =>
        {
            if (asked == moment.Key && TopLevel.GetTopLevel(this) is not null)
            {
                asked = null;
                Pixels.Copy(ref picture, width, height, pixels);
                image.Source = picture;
                image.InvalidateVisual();
            }
        });
    }
}
