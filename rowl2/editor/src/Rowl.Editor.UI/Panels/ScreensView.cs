// SPDX-License-Identifier: FSL-1.1-MIT
using System.ComponentModel;
using Avalonia;
using Avalonia.Automation;
using Avalonia.Automation.Peers;
using Avalonia.Controls;
using Avalonia.Controls.Primitives;
using Avalonia.Input;
using Avalonia.Layout;
using Avalonia.Markup.Xaml.MarkupExtensions;
using Avalonia.Media;
using Avalonia.Threading;
using Rowl.Editor.Core;
using Rowl.Editor.Core.Models;
using Rowl.Editor.Core.Stage;
using Rowl.Editor.Core.ViewModels;
using Rowl.Editor.UI.Theme;

namespace Rowl.Editor.UI.Panels;

/// <summary>A screen of the player as they see it, and the tree of its parts. The values are in the inspector.</summary>
public sealed class ScreensView : UserControl
{
    /// <summary>From here on the tree stands beside the picture.</summary>
    private const double Wide = 620;

    private readonly ScreensViewModel model;
    private readonly CopySceneView picture;
    private readonly ScreenStage stage;
    private readonly TreePanel tree;
    private readonly InlineName writing;
    private readonly Grid body;
    private readonly Panel board;
    private readonly Button which;
    private readonly TextBlock whichText = new() { FontWeight = FontWeight.SemiBold, TextTrimming = TextTrimming.CharacterEllipsis, VerticalAlignment = VerticalAlignment.Center };
    private readonly TextBlock hint = new() { TextWrapping = TextWrapping.Wrap, VerticalAlignment = VerticalAlignment.Center };
    private readonly Button take = new() { Classes = { "primary" }, VerticalAlignment = VerticalAlignment.Center };
    private readonly Border banner;
    private readonly Button states;
    private readonly ToggleButton touches;
    private readonly TextBlock told = new() { Classes = { "mistake" }, TextWrapping = TextWrapping.Wrap, Margin = new Thickness(12, 4) };
    private bool? isWide;

    public ScreensView(ScreensViewModel model)
    {
        (DataContext, this.model) = (model, model);
        var above = new Canvas { ClipToBounds = true };
        writing = new InlineName(above);
        AutomationProperties.SetLiveSetting(told, AutomationLiveSetting.Polite);

        which = new Button { Name = "WhichScreen", Classes = { "ghost" }, MaxWidth = 280, Content = new DockPanel { HorizontalSpacing = 6, Children = { Docked(new Icon { Kind = "Down", Size = 12 }, Dock.Right), whichText } } };
        which.Click += (_, _) => OfferMenu.Show(which, model.Screens(), model.KeysOf);
        states = new Button { Classes = { "tab" }, Content = Words.Get("Screens.States") };
        ToolTip.SetTip(states, Words.Get("Screens.StatesHint"));
        states.Click += (_, _) => OfferMenu.Show(states, model.States(), model.KeysOf);
        touches = new ToggleButton { Classes = { "tab" }, Content = Words.Get("Screens.Touched") };
        ToolTip.SetTip(touches, Words.Get("Screens.TouchedHint"));
        touches.IsCheckedChanged += (_, _) => model.Touches = touches.IsChecked == true;
        Button? more = null;
        more = Rows.Small("More", Words.Get("Screens.Menu"), () => OfferMenu.Show(more!, model.ScreenOffers(), model.KeysOf));
        var bar = new WrapPanel { Margin = new Thickness(8, 6), ItemSpacing = 6, LineSpacing = 4, Children = { which, states, touches, more } };

        take.Click += (_, _) => _ = model.TakeAsync();
        banner = new Border
        {
            Padding = new Thickness(12, 8),
            Child = new DockPanel { HorizontalSpacing = 12, Children = { Docked(take, Dock.Right), hint } },
        };
        banner[!Border.BackgroundProperty] = new DynamicResourceExtension("Rowl.AccentSoft");

        picture = new CopySceneView(model) { IsHitTestVisible = false, Margin = new Thickness(20) };
        stage = new ScreenStage(model, picture);
        stage.Offered += (offers, at) => OfferMenu.Show(stage, offers, model.KeysOf, at);
        var drop = new Border { Classes = { "drop" }, IsVisible = false, IsHitTestVisible = false };
        Carried.Accept(
            stage, _ => model.IsOwn, tiles => tiles.All(tile => tile.Kind is "image" or "video"),
            (at, tiles) => { _ = model.AddImagesAsync([.. tiles.Select(tile => tile.Asset)]); },
            _ => paths => model.ImportAsync(paths),
            isOver => drop.IsVisible = isOver);
        board = new Panel { ClipToBounds = true, MinHeight = 80, FlowDirection = FlowDirection.LeftToRight, Children = { picture, stage, drop } };
        tree = new TreePanel(model);
        body = new Grid { Children = { board, tree } };

        DockPanel.SetDock(bar, Dock.Top);
        DockPanel.SetDock(banner, Dock.Top);
        DockPanel.SetDock(told, Dock.Bottom);
        Content = new Panel { Children = { new DockPanel { Children = { bar, banner, told, body } }, above } };
        SizeChanged += (_, size) =>
        {
            Arrange(size.NewSize.Width >= Wide);
            writing.Finish();
        };
        Arrange(true);
    }

    private static T Docked<T>(T one, Dock dock)
        where T : Control
    {
        DockPanel.SetDock(one, dock);
        return one;
    }

    private void Arrange(bool wide)
    {
        if (wide == isWide)
        {
            return;
        }
        isWide = wide;
        body.ColumnDefinitions = new ColumnDefinitions(wide ? "240,*" : "*");
        body.RowDefinitions = new RowDefinitions(wide ? "*" : "3*,4*");
        Grid.SetColumn(board, wide ? 1 : 0);
        Grid.SetRow(tree, wide ? 0 : 1);
        picture.Margin = new Thickness(wide ? 20 : 8);
    }

    protected override void OnAttachedToVisualTree(VisualTreeAttachmentEventArgs e)
    {
        base.OnAttachedToVisualTree(e);
        model.PropertyChanged += OnChanged;
        model.Changed += Show;
        model.Asked += OnAsked;
        Show();
    }

    protected override void OnDetachedFromVisualTree(VisualTreeAttachmentEventArgs e)
    {
        base.OnDetachedFromVisualTree(e);
        model.PropertyChanged -= OnChanged;
        model.Changed -= Show;
        model.Asked -= OnAsked;
        writing.Finish();
        // Nobody sees it now.
        model.Resize(0, 0);
    }

    private void OnChanged(object? sender, PropertyChangedEventArgs what) => Show();

    private void Show()
    {
        whichText.Text = model.Title;
        AutomationProperties.SetName(which, Words.Get("Screens.Which", model.Title));
        (hint.Text, banner.IsVisible) = (model.Hint, model.Hint is not null);
        take.IsVisible = model.Entry is { Id: null, Gone: false };
        take.Content = Words.Get(model.Entry?.Name == "talk" ? "Screens.TakeTalk" : "Screens.Take");
        (told.Text, told.IsVisible) = (model.Told, model.Told is not null);
        touches.IsChecked = model.Touches;
        tree.IsEnabled = model.Entry is not null;
        stage.Update();
    }

    private void OnAsked(string what)
    {
        if (what != "rename-screen" || model.Entry is not { } entry)
        {
            return;
        }
        UpdateLayout();
        model.IsWriting = true;
        var area = which.TranslatePoint(default, this) is { } corner ? new Rect(corner, which.Bounds.Size) : default;
        writing.Open(area, Math.Max(area.Width, 180), entry.Name, name => _ = model.RenameScreenAsync(name), _ => model.IsWriting = false);
    }
}

/// <summary>Lies over the picture of a screen: a frame around the selected part, and where it is taken hold of.</summary>
public sealed class ScreenStage : Control
{
    private readonly ScreensViewModel model;
    private readonly ISceneView view;
    private readonly DispatcherTimer hold = new() { Interval = TimeSpan.FromMilliseconds(500) };
    private (IPointer Pointer, Point From, Grip? Grip, bool IsMoving)? press;
    private PlacedPart? hovered;

    /// <summary>What is selected if nothing is moved.</summary>
    private PlacedPart? instead;

    public ScreenStage(ScreensViewModel model, ISceneView view)
    {
        (this.model, this.view) = (model, view);
        (Focusable, ClipToBounds, FlowDirection) = (true, true, FlowDirection.LeftToRight);
        AutomationProperties.SetControlTypeOverride(this, AutomationControlType.Custom);
        hold.Tick += (_, _) =>
        {
            hold.Stop();
            if (press is { IsMoving: false } waiting)
            {
                press = null;
                OpenMenu(waiting.From);
            }
        };
        view.Control.SizeChanged += (_, _) => InvalidateVisual();
        ActualThemeVariantChanged += (_, _) => InvalidateVisual();
        ResourcesChanged += (_, _) => InvalidateVisual();
        GotFocus += (_, _) => InvalidateVisual();
        LostFocus += (_, _) => InvalidateVisual();
    }

    public event Action<IReadOnlyList<Offer>, Point>? Offered;

    private Rect Picture => view.Picture.Translate(view.Control.Bounds.Position - Bounds.Position);

    private double Scale => Picture.Width / model.Game.Width;

    private Spot InGame(Point at) => Picture.Width > 0 ? new((at.X - Picture.X) / Scale, (at.Y - Picture.Y) / Scale) : default;

    private Rect On(PlacedPart part) => part.Area is [var x, var y, var width, var height]
        ? new Rect((x * Scale) + Picture.X, (y * Scale) + Picture.Y, width * Scale, height * Scale) : default;

    /// <summary>The frame around the selected part.</summary>
    internal Rect? Frame() => model.SelectedArea is { } area && Picture.Width > 0 ? On(area) : null;

    internal void Update()
    {
        AutomationProperties.SetName(this, model.Selected is { } row ? $"{model.Title}, {Words.Get("Scene.Selected", row.Name)}" : model.Title);
        InvalidateVisual();
    }

    private static Point PlaceOf(Rect frame, Grip grip) => new(grip.X > 0 ? frame.Right : frame.Center.X, grip.Y > 0 ? frame.Bottom : frame.Center.Y);

    public override void Render(DrawingContext context)
    {
        IBrush Brush(string name) => this.TryFindResource($"Rowl.{name}", ActualThemeVariant, out var found) && found is IBrush brush ? brush : Brushes.Gray;
        // Everything here can be pressed.
        context.FillRectangle(Brushes.Transparent, new Rect(Bounds.Size));
        if (Picture.Width <= 0)
        {
            return;
        }
        var accent = Brush("Accent");
        if (IsKeyboardFocusWithin && model.Selected is null)
        {
            context.DrawRectangle(new Pen(accent), Picture.Inflate(2));
        }
        if (press is null && hovered is { } under && under.Part != model.Selected?.Id)
        {
            context.DrawRectangle(new Pen(accent), On(under));
        }
        if (model.Selected is not { } row)
        {
            return;
        }
        // One part can be there for each entry of a list.
        foreach (var other in model.Areas.Where(area => area.Part == row.Id && area != model.SelectedArea))
        {
            context.DrawRectangle(new Pen(accent, 1, DashStyle.Dash), On(other));
        }
        if (Frame() is not { } frame)
        {
            return;
        }
        context.DrawRectangle(new Pen(accent, 1.5), frame);
        if (model.IsHeld)
        {
            return;
        }
        foreach (var grip in model.Grips)
        {
            var (at, half) = (PlaceOf(frame, grip), grip.IsCorner ? 5 : 3.5);
            context.DrawRectangle(Brush("Canvas"), new Pen(accent, 1.5), new Rect(at.X - half, at.Y - half, half * 2, half * 2), 2, 2);
        }
    }

    // --- Hands ---

    private Grip? GripAt(Point at, PointerType type)
    {
        if (Frame() is not { } frame)
        {
            return null;
        }
        var reach = Math.Min(type == PointerType.Touch ? 22 : 9, Math.Max(7, Math.Min(frame.Width, frame.Height) / 3));
        var near = model.Grips.Select(grip => (Grip: grip, Far: Point.Distance(PlaceOf(frame, grip), at))).Where(one => one.Far <= reach)
            .OrderBy(one => one.Far + (one.Grip.IsCorner ? 0 : 3)).ToList();
        return near.Count > 0 ? near[0].Grip : null;
    }

    protected override void OnPointerPressed(PointerPressedEventArgs e)
    {
        base.OnPointerPressed(e);
        Focus(e.Pointer.Type == PointerType.Mouse ? NavigationMethod.Pointer : NavigationMethod.Unspecified);
        var (at, button) = (e.GetPosition(this), e.GetCurrentPoint(this).Properties);
        e.Handled = true;
        if (press is not null || !(button.IsLeftButtonPressed || button.IsRightButtonPressed))
        {
            return;
        }
        e.Pointer.Capture(this);
        if (button.IsRightButtonPressed)
        {
            press = (e.Pointer, at, null, false);
            return;
        }
        instead = null;
        var grip = GripAt(at, e.Pointer.Type);
        if (grip is null)
        {
            var under = model.At(InGame(at));
            if (e.KeyModifiers.HasFlag(KeyModifiers.Alt) && model.Selected is not null && Frame()?.Contains(at) == true)
            {
                model.SelectParent();
            }
            else if (model.CanMove && e.ClickCount == 1 && Frame()?.Contains(at) == true)
            {
                // Maybe it is moved, and only if not, what is in front of it or in it is selected.
                instead = under;
            }
            else
            {
                model.Select(under);
            }
            if (e.ClickCount == 2)
            {
                model.Do("rename");
                return;
            }
            grip = model.CanMove ? Grip.Move : null;
        }
        press = (e.Pointer, at, grip, false);
        if (e.Pointer.Type == PointerType.Touch)
        {
            hold.Start();
        }
        InvalidateVisual();
    }

    protected override void OnPointerMoved(PointerEventArgs e)
    {
        base.OnPointerMoved(e);
        var at = e.GetPosition(this);
        if (press is not { } now)
        {
            Hover(at, e.Pointer.Type);
            return;
        }
        if (now.Pointer == e.Pointer && Point.Distance(now.From, at) >= 8)
        {
            // A finger that moves does not ask for a menu.
            hold.Stop();
        }
        if (now.Pointer != e.Pointer || now.Grip is not { } grip || Picture.Width <= 0)
        {
            return;
        }
        if (!now.IsMoving)
        {
            if (Point.Distance(now.From, at) < (e.Pointer.Type == PointerType.Touch ? 8 : 4) || !model.Begin(grip, InGame(now.From)))
            {
                return;
            }
            hold.Stop();
            press = now with { IsMoving = true };
        }
        model.Drag(InGame(at));
    }

    protected override void OnPointerReleased(PointerReleasedEventArgs e)
    {
        base.OnPointerReleased(e);
        hold.Stop();
        if (press is not { } done || done.Pointer != e.Pointer)
        {
            return;
        }
        press = null;
        if (done.IsMoving)
        {
            model.End();
        }
        else if (e.InitialPressMouseButton == MouseButton.Right)
        {
            OpenMenu(done.From);
        }
        else if (instead is not null)
        {
            model.Select(instead);
        }
        InvalidateVisual();
    }

    protected override void OnPointerCaptureLost(PointerCaptureLostEventArgs e)
    {
        base.OnPointerCaptureLost(e);
        if (press?.Pointer == e.Pointer)
        {
            Leave();
        }
    }

    protected override void OnPointerExited(PointerEventArgs e)
    {
        base.OnPointerExited(e);
        hovered = null;
        InvalidateVisual();
    }

    protected override void OnDetachedFromVisualTree(VisualTreeAttachmentEventArgs e)
    {
        Leave();
        base.OnDetachedFromVisualTree(e);
    }

    /// <summary>What was begun is not done.</summary>
    private void Leave()
    {
        hold.Stop();
        press = null;
        model.Cancel();
        InvalidateVisual();
    }

    private void Hover(Point at, PointerType type)
    {
        if (type == PointerType.Touch)
        {
            return;
        }
        var grip = GripAt(at, type);
        var next = grip is null ? model.At(InGame(at)) : null;
        Cursor = grip switch
        {
            { IsCorner: true } => Cursors.Of(StandardCursorType.BottomRightCorner),
            { X: > 0 } => Cursors.Of(StandardCursorType.SizeWestEast),
            { } => Cursors.Of(StandardCursorType.SizeNorthSouth),
            null => model.CanMove && Frame()?.Contains(at) == true ? Cursors.Of(StandardCursorType.SizeAll) : null,
        };
        if (next != hovered)
        {
            hovered = next;
            InvalidateVisual();
        }
    }

    private void OpenMenu(Point? at)
    {
        if (at is { } place && Frame()?.Contains(place) != true)
        {
            model.Select(model.At(InGame(place)));
        }
        Offered?.Invoke(model.Offers(), at ?? (Frame() is { } frame ? new Rect(Bounds.Size).Deflate(8).Intersect(frame).Center : Bounds.Center - Bounds.Position));
    }

    protected override void OnKeyDown(KeyEventArgs e)
    {
        base.OnKeyDown(e);
        if (!e.Handled && !model.IsHeld && (e.Key == Key.Apps || (e.Key == Key.F10 && e.KeyModifiers == KeyModifiers.Shift)))
        {
            OpenMenu(null);
            e.Handled = true;
        }
        if (e.Handled || (model.IsHeld && e.Key != Key.Escape) || e.KeyModifiers is not (KeyModifiers.None or KeyModifiers.Shift))
        {
            return;
        }
        var far = e.KeyModifiers == KeyModifiers.Shift ? 10 : 1;
        e.Handled = true;
        switch (e.Key)
        {
            case Key.Escape when model.IsHeld:
                Leave();
                break;
            case Key.Escape when model.Selected is not null:
                // One after the other to the outside, and then nothing.
                if (model.Selected.Parent.Length > 0)
                {
                    model.SelectParent();
                }
                else
                {
                    model.Select(null);
                }
                break;
            case Key.Left when model.CanMove:
                model.Nudge(-far, 0);
                break;
            case Key.Right when model.CanMove:
                model.Nudge(far, 0);
                break;
            case Key.Up when model.CanMove:
                model.Nudge(0, -far);
                break;
            case Key.Down when model.CanMove:
                model.Nudge(0, far);
                break;
            case Key.Delete:
                model.Do("remove");
                break;
            case Key.Enter:
                model.Do("rename");
                break;
            default:
                e.Handled = false;
                break;
        }
    }
}
