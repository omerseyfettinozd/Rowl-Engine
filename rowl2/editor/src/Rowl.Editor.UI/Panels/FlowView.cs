// SPDX-License-Identifier: FSL-1.1-MIT
using System.ComponentModel;
using System.Globalization;
using Avalonia;
using Avalonia.Automation;
using Avalonia.Controls;
using Avalonia.Controls.Primitives;
using Avalonia.Controls.Primitives.PopupPositioning;
using Avalonia.Controls.Shapes;
using Avalonia.Input;
using Avalonia.Input.Platform;
using Avalonia.Layout;
using Avalonia.Media;
using Avalonia.VisualTree;
using Rowl.Editor.Core;
using Rowl.Editor.Core.Flow;
using Rowl.Editor.Core.Panels;
using Rowl.Editor.Core.ViewModels;
using Rowl.Editor.UI.Theme;

namespace Rowl.Editor.UI.Panels;

/// <summary>The canvas with the scenes, and what is needed around it.</summary>
public sealed class FlowView : UserControl
{
    /// <summary>In a smaller panel the scenes need the room.</summary>
    private const double Narrow = 520;

    private readonly FlowViewModel model;
    private readonly FlowCanvas canvas;
    private readonly FlowOverview overview;
    private readonly Canvas above = new();
    private readonly TextBlock counts = new() { Classes = { "quiet" }, VerticalAlignment = VerticalAlignment.Center, TextTrimming = TextTrimming.CharacterEllipsis };
    private readonly TextBlock empty = new()
    {
        Text = Words.Get("Flow.Empty"),
        Classes = { "second" },
        IsHitTestVisible = false,
        TextWrapping = TextWrapping.Wrap,
        HorizontalAlignment = HorizontalAlignment.Center,
        VerticalAlignment = VerticalAlignment.Center,
        Margin = new Thickness(24),
    };

    private readonly TextBlock notice = new() { Classes = { "mistake" }, TextWrapping = TextWrapping.Wrap, Margin = new Thickness(16, 6) };
    private readonly Button zoom = new() { Classes = { "ghost" }, MinWidth = 56, HorizontalContentAlignment = HorizontalAlignment.Center };
    private readonly TextBox search = new() { PlaceholderText = Words.Get("Flow.Search"), Width = 160, VerticalAlignment = VerticalAlignment.Center };
    private TextBox? writing;
    private Action? finish;
    private bool begun;

    public FlowView(FlowViewModel model)
    {
        this.model = model;
        DataContext = model;
        canvas = new FlowCanvas(model);
        overview = new FlowOverview(model, canvas) { HorizontalAlignment = HorizontalAlignment.Right, VerticalAlignment = VerticalAlignment.Bottom, Margin = new Thickness(12) };
        AutomationProperties.SetName(search, Words.Get("Flow.Search"));
        AutomationProperties.SetLiveSetting(notice, AutomationLiveSetting.Assertive);
        search.TextChanged += (_, _) => model.Query = search.Text ?? "";
        search.KeyDown += (_, what) =>
        {
            if (what.Key is Key.Enter or Key.Escape)
            {
                if (what.Key == Key.Enter)
                {
                    model.FindNext();
                }
                else
                {
                    search.Text = "";
                    canvas.Focus();
                }
                what.Handled = true;
            }
        };
        search.GotFocus += (_, _) => model.IsWriting = true;
        search.LostFocus += (_, _) => model.IsWriting = writing is not null;

        var add = new Button { Content = DeskView.Labelled("Plus", Words.Get("Flow.NewScene")) };
        add.Click += (_, _) => AddScene();
        var tools = new StackPanel
        {
            Orientation = Orientation.Horizontal,
            Spacing = 4,
            Children = { search, add, Tool("Nodes", "tidy", model.Tidy), Tool("Fit", "fit", canvas.Fit), Tool("More", "menu", canvas.OpenMenu) },
        };
        DockPanel.SetDock(tools, Dock.Right);
        var bar = new Border
        {
            Classes = { "bar" },
            Padding = new Thickness(12, 6),
            BorderThickness = new Thickness(0, 0, 0, 1),
            Child = new DockPanel { Children = { tools, counts } },
        };
        bar[!Border.BorderBrushProperty] = new Avalonia.Markup.Xaml.MarkupExtensions.DynamicResourceExtension("Rowl.LineThin");

        zoom.Click += (_, _) => canvas.ZoomBy(1 / canvas.Zoom);
        var pill = new Border
        {
            Classes = { "box" },
            HorizontalAlignment = HorizontalAlignment.Left,
            VerticalAlignment = VerticalAlignment.Bottom,
            Margin = new Thickness(12),
            Padding = new Thickness(4),
            Child = new StackPanel
            {
                Orientation = Orientation.Horizontal,
                Children = { Sign("−", "smaller", () => canvas.ZoomBy(1 / 1.25)), zoom, Sign("+", "larger", () => canvas.ZoomBy(1.25)) },
            },
        };
        DockPanel.SetDock(bar, Dock.Top);
        DockPanel.SetDock(notice, Dock.Top);
        Content = new DockPanel { Children = { bar, notice, new Panel { ClipToBounds = true, Children = { canvas, empty, overview, pill, above } } } };
        canvas.Looked += OnLooked;
        canvas.Writing += Write;
        canvas.Offered += Offer;
        canvas.SizeChanged += (_, _) => Begin();
        SizeChanged += (_, what) =>
        {
            search.IsVisible = what.NewSize.Width >= Narrow;
            Show();
        };
    }

    private static Button Tool(string icon, string action, Action run)
    {
        var button = new Button { Content = new Icon(icon), Classes = { "icon" } };
        Named(button, action, run);
        return button;
    }

    private static Button Sign(string sign, string action, Action run)
    {
        var button = new Button { Content = sign, Classes = { "icon" } };
        Named(button, action, run);
        return button;
    }

    private static void Named(Button button, string action, Action run)
    {
        ToolTip.SetTip(button, Words.Get($"Action.{action}"));
        AutomationProperties.SetName(button, Words.Get($"Action.{action}"));
        button.Click += (_, _) => run();
    }

    protected override void OnAttachedToVisualTree(VisualTreeAttachmentEventArgs e)
    {
        base.OnAttachedToVisualTree(e);
        model.PropertyChanged += OnModel;
        model.Changed += Show;
        model.Revealed += canvas.Reveal;
        model.Asked += Do;
        Show();
    }

    protected override void OnDetachedFromVisualTree(VisualTreeAttachmentEventArgs e)
    {
        model.PropertyChanged -= OnModel;
        model.Changed -= Show;
        model.Revealed -= canvas.Reveal;
        model.Asked -= Do;
        finish?.Invoke();
        model.IsWriting = false;
        base.OnDetachedFromVisualTree(e);
    }

    private void OnModel(object? sender, PropertyChangedEventArgs what) => Show();

    private void Show()
    {
        static string Number(int number) => number.ToString("N0", CultureInfo.CurrentCulture);
        var map = model.Map;
        counts.Text = map is null ? "" : Words.Get("Flow.Counts", Number(map.Cards.Count), Number(map.Wires.Count))
            + (model.Selected.Count > 1 ? $" · {Words.Get("Flow.Selected", Number(model.Selected.Count))}" : "");
        empty.IsVisible = map is { Cards.Count: 0 };
        (notice.Text, notice.IsVisible) = (model.Notice, model.Notice is not null);
        canvas.Update();
        ShowOverview();
        Begin();
    }

    /// <summary>It would only be in the way while everything is seen.</summary>
    private void ShowOverview()
    {
        overview.IsVisible = Bounds.Width >= Narrow && model.Map?.Bounds is { } all
            && (all.X < Seen.X || all.Y < Seen.Y || all.Right > Seen.Right || all.Bottom > Seen.Bottom);
        overview.InvalidateVisual();
    }

    /// <summary>Where somebody looks first is only known once there is something to see, and a place to see it at.</summary>
    private void Begin()
    {
        if (!begun && canvas.Bounds is { Width: > 0, Height: > 0 } && model.Map is { Cards.Count: > 0 })
        {
            begun = true;
            canvas.Begin();
        }
    }

    private void OnLooked()
    {
        zoom.Content = canvas.Zoom.ToString("P0", CultureInfo.CurrentCulture);
        ShowOverview();
        // What is written stands on the canvas.
        if (writing?.Tag is Func<Rect> place)
        {
            Place(writing, place());
        }
    }

    private Area Seen => canvas.View;

    private (double X, double Y) MiddleOf(double width, double height) => (Seen.X + ((Seen.Width - width) / 2), Seen.Y + ((Seen.Height - height) / 2));

    private void AddScene()
    {
        // Beside where somebody is, if that can be seen.
        var (x, y) = model.Current is { } card && card.X >= Seen.X && card.X < Seen.Right && card.Y >= Seen.Y && card.Y < Seen.Bottom
            ? (card.X + FlowCard.Width + 90, card.Y)
            : MiddleOf(FlowCard.Width, FlowCard.Head);
        model.AddScene(x, y);
    }

    private async void Do(string what)
    {
        switch (what)
        {
            case "fit":
                canvas.Fit();
                break;
            case "larger":
                canvas.ZoomBy(1.25);
                break;
            case "smaller":
                canvas.ZoomBy(1 / 1.25);
                break;
            case "menu":
                canvas.OpenMenu();
                break;
            case "scene-new":
                AddScene();
                break;
            case "note":
                var (noteX, noteY) = MiddleOf(200, 100);
                model.AddNote(noteX, noteY);
                break;
            case "group":
                var (groupX, groupY) = MiddleOf(400, 300);
                model.AddGroup(groupX, groupY);
                break;
            case "rename" when model.Current is { } card:
                canvas.Reveal(card);
                Write(new FlowHit.OnCard(card));
                break;
            case "copy" or "cut":
                // Somebody may select something else before the clipboard has it.
                var copied = model.Chosen.Select(card => card.Id).ToList();
                if (TopLevel.GetTopLevel(this)?.Clipboard is { } board && await model.CopyAsync() is { } text && await Try(() => board.SetTextAsync(text)) && what == "cut")
                {
                    model.Remove(copied);
                }
                break;
            case "paste":
                if (TopLevel.GetTopLevel(this)?.Clipboard is { } from)
                {
                    string? pasted = null;
                    if (await Try(async () => pasted = await from.TryGetTextAsync()))
                    {
                        var (x, y) = MiddleOf(FlowCard.Width, FlowCard.Head + FlowCard.Foot);
                        await model.PasteAsync(pasted, x, y);
                    }
                }
                break;
        }
    }

    /// <summary>Other programs may hold the clipboard, and every system tells that in another way.</summary>
    [System.Diagnostics.CodeAnalysis.SuppressMessage("Design", "CA1031", Justification = "Nothing that a clipboard does may end the editor.")]
    private async Task<bool> Try(Func<Task> what)
    {
        try
        {
            await what();
            return true;
        }
        catch (Exception error)
        {
            model.Tell(error);
            return false;
        }
    }

    /// <summary>Lets somebody write right where the text stands.</summary>
    private void Write(FlowHit what)
    {
        var (text, isLong, place, save) = what switch
        {
            FlowHit.OnCard { Card: var card } => (card.Title, false,
                () => On(card.X + 4, card.Y + 22, FlowCard.Width - 8, 30), said => model.Rename(card, said)),
            FlowHit.OnNote { Note: var note } => (note.Text, true,
                () => On(note.Area.X, note.Area.Y, note.Area.Width, note.Area.Height), said => model.Write(note, said)),
            FlowHit.OnGroup { Group: var group } => (group.Title, false,
                () => On(group.Area.X + 4, group.Area.Y + 2, Math.Min(group.Area.Width - 8, 300), 28), said => model.Write(group, said)),
            _ => ("", false, (Func<Rect>)(() => default), (Action<string>?)null),
        };
        if (save is null)
        {
            return;
        }
        finish?.Invoke();
        var box = new TextBox { Text = text, AcceptsReturn = isLong, TextWrapping = isLong ? TextWrapping.Wrap : TextWrapping.NoWrap, Tag = place };
        AutomationProperties.SetName(box, Words.Get("Action.rename"));
        writing = box;
        model.IsWriting = true;
        void End(bool keep)
        {
            if (writing != box)
            {
                return;
            }
            (writing, finish) = (null, null);
            model.IsWriting = search.IsKeyboardFocusWithin;
            var isHere = box.IsKeyboardFocusWithin;
            above.Children.Remove(box);
            if (keep && box.Text is { } said && said != text)
            {
                save(said);
            }
            if (isHere)
            {
                canvas.Focus();
            }
        }
        box.LostFocus += (_, _) => End(keep: true);
        box.KeyDown += (_, pressed) =>
        {
            if (pressed.Key == Key.Escape || (pressed.Key == Key.Enter && (!isLong || pressed.KeyModifiers != KeyModifiers.None)))
            {
                pressed.Handled = true;
                End(keep: pressed.Key != Key.Escape);
            }
        };
        finish = () => End(keep: true);
        above.Children.Add(box);
        Place(box, place());
        box.UpdateLayout();
        box.Focus();
        box.SelectAll();

        Rect On(double x, double y, double width, double height) => new(canvas.OnScreen(x, y), new Size(width * canvas.Zoom, height * canvas.Zoom));
    }

    private static void Place(TextBox box, Rect at)
    {
        Canvas.SetLeft(box, at.X);
        Canvas.SetTop(box, at.Y);
        // From far away there would be no room for a word.
        (box.Width, box.MinHeight) = (Math.Max(at.Width, 160), Math.Max(at.Height, 28));
    }

    private void Offer(IReadOnlyList<FlowOffer> offers, Point at)
    {
        var menu = new MenuFlyout
        {
            Placement = PlacementMode.AnchorAndGravity,
            PlacementAnchor = PopupAnchor.TopLeft,
            PlacementGravity = PopupGravity.BottomRight,
            HorizontalOffset = at.X,
            VerticalOffset = at.Y,
        };
        foreach (var offer in offers)
        {
            if (offer.IsDanger && menu.Items.Count > 0)
            {
                menu.Items.Add(new Separator());
            }
            menu.Items.Add(Item(offer));
        }
        FlyoutBase.SetAttachedFlyout(canvas, menu);
        menu.ShowAt(canvas);
    }

    private MenuItem Item(FlowOffer offer)
    {
        var item = new MenuItem { Header = offer.Name, InputGesture = Keyboard.Read(model.KeysOf(offer.Action)).FirstOrDefault() };
        item.Icon = offer.Icon.Length > 0 ? new Icon(offer.Icon)
            : offer.Color is { } color ? new Ellipse { Width = 10, Height = 10, Fill = canvas.BrushOf(color) } : null;
        item.Classes.Set("danger", offer.IsDanger);
        foreach (var one in offer.Inside ?? [])
        {
            item.Items.Add(Item(one));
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

/// <summary>All of the story in a corner, with a frame around what is seen of it.</summary>
internal sealed class FlowOverview : Control
{
    private readonly FlowViewModel model;
    private readonly FlowCanvas canvas;

    public FlowOverview(FlowViewModel model, FlowCanvas canvas)
    {
        (this.model, this.canvas) = (model, canvas);
        (Width, Height, ClipToBounds, FlowDirection) = (168, 112, true, FlowDirection.LeftToRight);
        // Whoever cannot see it does not miss anything: it only shows the canvas again.
        AutomationProperties.SetAccessibilityView(this, AccessibilityView.Raw);
    }

    /// <summary>How much smaller everything is, and where its beginning is.</summary>
    private (double Scale, double X, double Y)? Place()
    {
        if (model.Map?.Bounds is not { } all)
        {
            return null;
        }
        const double Room = 8;
        var around = FlowMap.Around([all, canvas.View])!;
        // What is seen may be far away; the story must not become a dot because of that.
        var shown = around.Width > all.Width * 3 || around.Height > all.Height * 3 ? all : around;
        var scale = Math.Min((Width - (2 * Room)) / shown.Width, (Height - (2 * Room)) / shown.Height);
        return (scale, (Width - (shown.Width * scale)) / 2 - (shown.X * scale), (Height - (shown.Height * scale)) / 2 - (shown.Y * scale));
    }

    public override void Render(DrawingContext context)
    {
        IBrush Brush(string name) => this.TryFindResource($"Rowl.{name}", ActualThemeVariant, out var found) && found is IBrush brush ? brush : Brushes.Gray;
        context.DrawRectangle(Brush("Panel"), new Pen(Brush("Line")), new Rect(Bounds.Size).Deflate(0.5), 8, 8);
        if (Place() is not var (scale, x, y))
        {
            return;
        }
        var (quiet, accent) = (Brush("TextFaint"), Brush("Accent"));
        foreach (var card in model.Map!.Cards)
        {
            var place = new Rect((card.X * scale) + x, (card.Y * scale) + y, Math.Max(FlowCard.Width * scale, 1.5), Math.Max(card.Height * scale, 1.5));
            context.FillRectangle(model.Selected.Contains(card.Id) ? accent : canvas.BrushOf(card.Color) ?? quiet, place);
        }
        var seen = canvas.View;
        context.DrawRectangle(Brush("AccentSoft"), new Pen(accent), new Rect((seen.X * scale) + x, (seen.Y * scale) + y, seen.Width * scale, seen.Height * scale), 2, 2);
    }

    protected override void OnPointerPressed(PointerPressedEventArgs e)
    {
        base.OnPointerPressed(e);
        e.Pointer.Capture(this);
        e.Handled = true;
        Go(e.GetPosition(this));
    }

    protected override void OnPointerMoved(PointerEventArgs e)
    {
        base.OnPointerMoved(e);
        if (e.Pointer.Captured == this)
        {
            Go(e.GetPosition(this));
        }
    }

    protected override void OnPointerReleased(PointerReleasedEventArgs e)
    {
        base.OnPointerReleased(e);
        e.Pointer.Capture(null);
    }

    private void Go(Point at)
    {
        if (Place() is var (scale, x, y))
        {
            canvas.Middle((at.X - x) / scale, (at.Y - y) / scale);
        }
    }
}
