// SPDX-License-Identifier: FSL-1.1-MIT
using System.Collections.Specialized;
using System.Globalization;
using Avalonia;
using Avalonia.Automation;
using Avalonia.Controls;
using Avalonia.Controls.Templates;
using Avalonia.Input;
using Avalonia.Interactivity;
using Avalonia.Layout;
using Avalonia.Markup.Xaml.MarkupExtensions;
using Avalonia.Media;
using Avalonia.Threading;
using Avalonia.VisualTree;
using Rowl.Editor.Core;
using Rowl.Editor.Core.ViewModels;
using Rowl.Editor.UI.Theme;

namespace Rowl.Editor.UI.Panels;

/// <summary>A tree of scenes or of objects: opened, renamed where it stands and dragged with a mouse or a finger.</summary>
public sealed class TreePanel : UserControl
{
    private const double Indent = 14;

    /// <summary>How far a mouse goes until it drags, and a finger until it scrolls.</summary>
    private const double Slack = 5;

    /// <summary>How near to the end of the list it scrolls while something is dragged.</summary>
    private const double Edge = 24;

    private static readonly TimeSpan Hold = TimeSpan.FromMilliseconds(450);

    private readonly TreeViewModel model;
    private readonly ListBox list = new() { Name = "Tree", SelectionMode = SelectionMode.Single };
    private readonly Canvas above = new() { ClipToBounds = true };
    private readonly Border mark = new() { IsVisible = false, IsHitTestVisible = false, CornerRadius = new CornerRadius(5) };
    private readonly DispatcherTimer hold;
    private readonly DispatcherTimer scroll;
    private TextBox? writing;
    private Action? finish;
    private Press? press;
    private bool hadFocus;

    /// <summary>What was selected when a mouse or a finger came down.</summary>
    private TreeRow? before;

    /// <summary>A row that a mouse or a finger is on.</summary>
    private sealed class Press(TreeRow row, Point from, IPointer pointer, bool isTouch)
    {
        public TreeRow Row { get; } = row;

        public Point From { get; } = from;

        public IPointer Pointer { get; } = pointer;

        public bool IsTouch { get; } = isTouch;

        public Point Now { get; set; } = from;

        /// <summary>A finger has rested on it, so it is not to scroll any more.</summary>
        public bool IsHeld { get; set; }

        public bool IsDragged { get; set; }

        public (TreeRow On, DropPlace Place)? Goal { get; set; }
    }

    public TreePanel(TreeViewModel model)
    {
        (DataContext, this.model) = (model, model);
        hold = new DispatcherTimer(Hold, DispatcherPriority.Input, (_, _) => Held());
        scroll = new DispatcherTimer(TimeSpan.FromMilliseconds(30), DispatcherPriority.Input, (_, _) => ScrollOn());
        hold.Stop();
        scroll.Stop();

        list.ItemTemplate = new FuncDataTemplate<TreeRow>((row, _) => row is null ? new Panel() : Row(row));
        list.ItemsSource = model.Rows;
        list.SelectedItem = model.Selected;
        list.SelectionChanged += (_, _) => model.Selected = list.SelectedItem as TreeRow;
        AutomationProperties.SetName(list, model.NewName);

        var search = new TextBox { PlaceholderText = Words.Get("Tree.Search"), VerticalAlignment = VerticalAlignment.Center };
        search.TextChanged += (_, _) => model.Query = search.Text ?? "";
        search.GotFocus += (_, _) => model.IsWriting = true;
        search.LostFocus += (_, _) => model.IsWriting = writing is not null;
        search.KeyDown += (_, pressed) =>
        {
            if (pressed.Key is Key.Escape or Key.Down or Key.Enter)
            {
                pressed.Handled = true;
                search.Text = pressed.Key == Key.Escape ? "" : search.Text;
                FocusRow();
            }
        };
        Button? add = null;
        add = Rows.Small("Plus", model.NewName, () => OfferMenu.Show(add!, model.New(), model.KeysOf));
        DockPanel.SetDock(add, Dock.Right);
        var head = new DockPanel { Margin = new Thickness(8, 6), HorizontalSpacing = 6, Children = { add, search } };
        var notice = new TextBlock { Classes = { "mistake" }, TextWrapping = TextWrapping.Wrap, Margin = new Thickness(12, 4) };
        var empty = new TextBlock
        {
            Classes = { "quiet" },
            TextWrapping = TextWrapping.Wrap,
            TextAlignment = TextAlignment.Center,
            Margin = new Thickness(16),
            VerticalAlignment = VerticalAlignment.Center,
            IsHitTestVisible = false,
        };
        DockPanel.SetDock(head, Dock.Top);
        DockPanel.SetDock(notice, Dock.Bottom);
        above.Children.Add(mark);
        mark[!Border.BorderBrushProperty] = new DynamicResourceExtension("Rowl.Accent");
        Content = new DockPanel { Children = { head, notice, new Panel { Children = { list, empty, above } } } };

        // Names need the room in a small panel; the menu has the same.
        SizeChanged += (_, size) => list.Classes.Set("narrow", size.NewSize.Width < 190);

        void Show()
        {
            (notice.Text, notice.IsVisible) = (model.Notice, model.Notice is not null);
            (empty.Text, empty.IsVisible) = (model.Query.Length > 0 ? Words.Get("Tree.Nothing") : model.Empty, model.Rows.Count == 0);
        }
        model.PropertyChanged += (_, what) =>
        {
            if (what.PropertyName == nameof(model.Selected))
            {
                list.SelectedItem = model.Selected;
            }
            Show();
        };
        model.Rows.CollectionChanged += (_, what) =>
        {
            Show();
            if (what.Action is NotifyCollectionChangedAction.Replace or NotifyCollectionChangedAction.Remove)
            {
                Dispatcher.UIThread.Post(KeepFocus);
            }
        };
        list.GotFocus += (_, _) => hadFocus = true;
        list.LostFocus += (_, _) => Dispatcher.UIThread.Post(() => hadFocus = hadFocus && (IsNowhere || list.IsKeyboardFocusWithin));
        Show();

        list.AddHandler(PointerPressedEvent, OnPressed, RoutingStrategies.Tunnel);
        list.AddHandler(PointerMovedEvent, OnMoved, RoutingStrategies.Tunnel);
        list.AddHandler(PointerReleasedEvent, OnReleased, RoutingStrategies.Tunnel);
        list.AddHandler(PointerCaptureLostEvent, OnLost, RoutingStrategies.Bubble | RoutingStrategies.Direct, handledEventsToo: true);
        list.AddHandler(KeyDownEvent, OnKey, RoutingStrategies.Tunnel);
        list.AddHandler(PointerReleasedEvent, (_, what) =>
        {
            if (!IsOnButton(what.Source) && RowOf(what.Source) is { } row && row == before && row == model.Selected)
            {
                model.Again(row);
            }
        }, RoutingStrategies.Bubble, handledEventsToo: true);
        list.AddHandler(ScrollViewer.ScrollChangedEvent, (_, _) => finish?.Invoke());
        list.DoubleTapped += (_, what) =>
        {
            if (!IsOnButton(what.Source) && RowOf(what.Source) is { } row)
            {
                what.Handled = true;
                if (row.Inside > 0)
                {
                    model.Toggle(row);
                }
                else
                {
                    Write(row);
                }
            }
        };
        ContextRequested += (_, what) =>
        {
            if (writing is null && what.Source is not TextBox)
            {
                what.Handled = true;
                if (RowOf(what.Source) is { } row)
                {
                    model.Selected = row;
                }
                Menu(what.TryGetPosition(list, out var at) ? at : null);
            }
        };
    }

    protected override void OnAttachedToVisualTree(VisualTreeAttachmentEventArgs e)
    {
        base.OnAttachedToVisualTree(e);
        model.Asked += OnAsked;
    }

    protected override void OnDetachedFromVisualTree(VisualTreeAttachmentEventArgs e)
    {
        base.OnDetachedFromVisualTree(e);
        model.Asked -= OnAsked;
        finish?.Invoke();
        End();
    }

    // --- Rows ---

    private DockPanel Row(TreeRow row)
    {
        var line = new DockPanel { HorizontalSpacing = 6, Background = Brushes.Transparent, Margin = new Thickness(row.Depth * Indent, 0, 0, 0) };
        AutomationProperties.SetName(line, row.Name);
        Control Before(Control one)
        {
            DockPanel.SetDock(one, Dock.Left);
            line.Children.Add(one);
            return one;
        }
        void Behind(Control one)
        {
            DockPanel.SetDock(one, Dock.Right);
            line.Children.Add(one);
        }
        if (row.Inside > 0)
        {
            var open = Rows.Small(row.IsOpen ? "Down" : "Chev", $"{row.Name}: {Words.Get(row.IsOpen ? "Tree.Close" : "Tree.Open")}", () => model.Toggle(row));
            (open.Width, open.Height) = (18, 22);
            Before(open);
        }
        else
        {
            Before(new Panel { Width = 18 });
        }
        Before(new Icon { Kind = row.Icon, Size = 14, VerticalAlignment = VerticalAlignment.Center, Opacity = row.IsOn ? 0.85 : 0.4 });
        if (model is ObjectsViewModel objects)
        {
            Behind(Mark(row.IsOn ? "Eye" : "EyeOff", $"{row.Name}: {Words.Get(row.IsOn ? "Objects.Hide" : "Objects.Show")}", !row.IsOn, () => objects.Show(row, !row.IsOn)));
            Behind(Mark("Lock", $"{row.Name}: {Words.Get(row.IsLocked ? "Objects.Unlock" : "Objects.Lock")}", row.IsLocked, () => objects.Lock(row, !row.IsLocked)));
        }
        else if (row.Inside > 0)
        {
            Behind(new TextBlock { Text = row.Inside.ToString(CultureInfo.CurrentCulture), Classes = { "quiet" }, VerticalAlignment = VerticalAlignment.Center });
        }
        if (row.Detail.Length > 0)
        {
            Behind(new TextBlock { Text = row.Detail, Classes = { "quiet" }, VerticalAlignment = VerticalAlignment.Center });
        }
        if (row.IsStart)
        {
            var flag = new Icon { Kind = "Flag", Size = 13, VerticalAlignment = VerticalAlignment.Center };
            flag[!Avalonia.Controls.Documents.TextElement.ForegroundProperty] = new DynamicResourceExtension("Rowl.Accent");
            ToolTip.SetTip(flag, Words.Get("Scenes.IsStart"));
            AutomationProperties.SetName(flag, Words.Get("Scenes.IsStart"));
            Behind(flag);
        }
        line.Children.Add(new TextBlock
        {
            Text = row.Name,
            TextTrimming = TextTrimming.CharacterEllipsis,
            VerticalAlignment = VerticalAlignment.Center,
            Opacity = row.IsOn ? 1 : 0.55,
            FontWeight = row.Icon == "Folder" ? FontWeight.SemiBold : FontWeight.Normal,
        });
        return line;
    }

    /// <summary>A small switch in a row; one that says something special is always seen.</summary>
    private static Button Mark(string icon, string name, bool isSpecial, Action run)
    {
        var button = Rows.Small(icon, name, run);
        (button.Width, button.Height) = (22, 22);
        button.Classes.Add("mark");
        button.Classes.Set("special", isSpecial);
        return button;
    }

    private static bool IsOnButton(object? source) => (source as Visual)?.FindAncestorOfType<Button>(includeSelf: true) is not null;

    private static TreeRow? RowOf(object? source) =>
        (source as Visual)?.FindAncestorOfType<ListBoxItem>(includeSelf: true)?.DataContext as TreeRow;

    private Rect? AreaOf(TreeRow row)
    {
        var at = model.Rows.IndexOf(row);
        return at >= 0 && list.ContainerFromIndex(at) is { } item && item.TranslatePoint(default, above) is { } corner ? new Rect(corner, item.Bounds.Size) : null;
    }

    private bool IsNowhere => TopLevel.GetTopLevel(this)?.FocusManager?.GetFocusedElement() is null or TopLevel;

    /// <summary>A row that changed is another control now, and the keys would go nowhere.</summary>
    private void KeepFocus()
    {
        if (hadFocus && writing is null && IsNowhere)
        {
            FocusRow();
        }
    }

    private void FocusRow()
    {
        var at = model.Selected is { } row ? model.Rows.IndexOf(row) : -1;
        // A row that is new has to be there first.
        list.UpdateLayout();
        if (at < 0 || list.ContainerFromIndex(at)?.Focus() != true)
        {
            list.Focus();
        }
    }

    private void Menu(Point? at)
    {
        var place = at ?? (model.Selected is { } row && AreaOf(row) is { } area ? area.BottomLeft : default);
        OfferMenu.Show(list, model.Offers(), model.KeysOf, place);
    }

    // --- What the panel is asked for ---

    private async void OnAsked(string what)
    {
        switch (what)
        {
            case "menu":
                Menu(null);
                break;
            case "rename" when model.Selected is { } row:
                list.ScrollIntoView(row);
                list.UpdateLayout();
                Write(row);
                break;
            case "copy" or "cut" when model.Selected is { } row:
                // Somebody may select something else before the clipboard has it.
                if (await model.CopyAsync() is { } text && await Board.WriteAsync(this, text, model.Tell) && what == "cut")
                {
                    model.Remove(row.Id);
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

    /// <summary>Lets somebody write the name right where it stands.</summary>
    private void Write(TreeRow row)
    {
        finish?.Invoke();
        if (AreaOf(row) is not { } area || model.NameToWrite(row) is not { } name)
        {
            return;
        }
        var box = new TextBox { Text = name, Name = "Rename" };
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
            model.IsWriting = false;
            var isHere = box.IsKeyboardFocusWithin;
            above.Children.Remove(box);
            if (keep)
            {
                model.Rename(row, box.Text ?? "");
            }
            if (isHere)
            {
                FocusRow();
            }
        }
        box.LostFocus += (_, _) => End(keep: true);
        box.KeyDown += (_, pressed) =>
        {
            if (pressed.Key is Key.Escape or Key.Enter)
            {
                pressed.Handled = true;
                End(keep: pressed.Key != Key.Escape);
            }
        };
        var left = Math.Min(area.X + (row.Depth * Indent) + 44, area.Right - 80);
        Canvas.SetLeft(box, left);
        Canvas.SetTop(box, area.Y);
        (box.Width, box.MinHeight) = (Math.Max(area.Right - left - 4, 80), area.Height);
        above.Children.Add(box);
        box.UpdateLayout();
        box.Focus();
        box.SelectAll();
        finish = () => End(keep: true);
    }

    private void OnKey(object? sender, KeyEventArgs e)
    {
        if (press is { IsDragged: true } && e.Key == Key.Escape)
        {
            e.Handled = true;
            End();
            return;
        }
        if (e.KeyModifiers != KeyModifiers.None || IsOnButton(e.Source) || model.Selected is not { } row)
        {
            return;
        }
        e.Handled = true;
        switch (e.Key)
        {
            case Key.Right when row is { Inside: > 0, IsOpen: false }:
                model.Open(row, true);
                break;
            case Key.Left when row is { Inside: > 0, IsOpen: true }:
                model.Open(row, false);
                break;
            case Key.Left when model.Rows.FirstOrDefault(one => one.Id == row.Parent) is { } parent:
                model.Selected = parent;
                FocusRow();
                break;
            case Key.Enter:
                Write(row);
                break;
            case Key.Delete:
                model.Do("remove");
                break;
            default:
                e.Handled = false;
                break;
        }
    }

    // --- Dragging ---

    private void OnPressed(object? sender, PointerPressedEventArgs e)
    {
        End();
        before = model.Selected;
        var isTouch = e.Pointer.Type == PointerType.Touch;
        if ((!isTouch && !e.GetCurrentPoint(list).Properties.IsLeftButtonPressed) || IsOnButton(e.Source)
            || RowOf(e.Source) is not { } row)
        {
            return;
        }
        press = new Press(row, e.GetPosition(above), e.Pointer, isTouch);
        if (isTouch)
        {
            hold.Start();
        }
    }

    /// <summary>A finger rests on a row: it can be dragged now, or the menu comes when the finger goes.</summary>
    private void Held()
    {
        hold.Stop();
        if (press is { } now)
        {
            now.IsHeld = true;
            model.Selected = now.Row;
        }
    }

    private void OnMoved(object? sender, PointerEventArgs e)
    {
        if (press is not { } now || now.Pointer != e.Pointer)
        {
            return;
        }
        if (!now.IsTouch && !e.GetCurrentPoint(list).Properties.IsLeftButtonPressed)
        {
            // It was let go of where nobody could tell.
            End();
            return;
        }
        now.Now = e.GetPosition(above);
        var far = Math.Abs(now.Now.X - now.From.X) > Slack || Math.Abs(now.Now.Y - now.From.Y) > Slack;
        if (now is { IsTouch: true, IsHeld: false })
        {
            if (far)
            {
                // This scrolls.
                End();
            }
            return;
        }
        if (now.IsHeld)
        {
            e.PreventGestureRecognition();
        }
        if (far && !now.IsDragged)
        {
            now.IsDragged = true;
            e.Pointer.Capture(list);
            list.Cursor = Cursors.Of(StandardCursorType.DragMove);
            scroll.Start();
        }
        if (now.IsDragged)
        {
            e.Handled = true;
            Aim(now);
        }
    }

    private void OnReleased(object? sender, PointerReleasedEventArgs e)
    {
        if (press is not { } now || now.Pointer != e.Pointer)
        {
            return;
        }
        End();
        if (now.IsDragged)
        {
            e.Handled = true;
            if (now.Goal is var (on, place))
            {
                model.Drop(now.Row, on, place);
            }
        }
        else if (now.IsHeld)
        {
            e.Handled = true;
            Menu(now.Now);
        }
    }

    private void OnLost(object? sender, PointerCaptureLostEventArgs e)
    {
        if (press is { } now && now.Pointer == e.Pointer && e.Pointer.Captured != list)
        {
            End();
        }
    }

    private void End()
    {
        hold.Stop();
        scroll.Stop();
        var before = press;
        press = null;
        mark.IsVisible = false;
        list.Cursor = null;
        if (before is { IsDragged: true })
        {
            before.Pointer.Capture(null);
        }
    }

    private void ScrollOn()
    {
        if (press is not { IsDragged: true } now || list.FindDescendantOfType<ScrollViewer>() is not { } view)
        {
            return;
        }
        var by = now.Now.Y < Edge ? -10 : now.Now.Y > above.Bounds.Height - Edge ? 10 : 0;
        if (by != 0)
        {
            view.Offset = view.Offset.WithY(Math.Clamp(view.Offset.Y + by, 0, Math.Max(0, view.Extent.Height - view.Viewport.Height)));
            Aim(now);
        }
    }

    /// <summary>Shows where the row would come to.</summary>
    private void Aim(Press now)
    {
        now.Goal = null;
        mark.IsVisible = false;
        foreach (var row in model.Rows)
        {
            if (AreaOf(row) is not { } area || now.Now.Y < area.Y || now.Now.Y >= area.Bottom)
            {
                continue;
            }
            var part = (now.Now.Y - area.Y) / area.Height;
            // Below an open row its first one follows, so there is no place behind it.
            var below = row is { Inside: > 0, IsOpen: true } ? DropPlace.Inside : DropPlace.After;
            var wanted = part < 0.28 ? new[] { DropPlace.Before } : part > 0.72 ? [below] : [DropPlace.Inside, part < 0.5 ? DropPlace.Before : below];
            foreach (var place in wanted.Where(place => model.CanDrop(now.Row, row, place)).Take(1))
            {
                now.Goal = (row, place);
                var left = area.X + 6 + (row.Depth * Indent);
                var inside = place == DropPlace.Inside;
                Canvas.SetLeft(mark, inside ? area.X : left);
                Canvas.SetTop(mark, inside ? area.Y : (place == DropPlace.Before ? area.Y : area.Bottom) - 1);
                (mark.Width, mark.Height) = (inside ? area.Width : Math.Max(area.Right - left, 0), inside ? area.Height : 2);
                mark.BorderThickness = new Thickness(inside ? 1.5 : 1);
                mark.IsVisible = true;
            }
            return;
        }
    }
}
