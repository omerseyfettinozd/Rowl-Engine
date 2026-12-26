// SPDX-License-Identifier: FSL-1.1-MIT
using System.Collections.Specialized;
using System.ComponentModel;
using Avalonia;
using Avalonia.Automation;
using Avalonia.Controls;
using Avalonia.Controls.Presenters;
using Avalonia.Controls.Primitives;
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

/// <summary>A script as rows of blocks: put in, filled, moved and closed with a mouse, a finger or the keys.</summary>
public sealed class BlocksView : UserControl
{
    private const double Indent = 20;

    private readonly BlocksViewModel model;
    private readonly ListBox list = new() { Name = "Blocks", Classes = { "blocks" }, SelectionMode = SelectionMode.Single };
    private readonly RowDrag<BlockLine> drag;
    private readonly TextBlock notice = new() { Classes = { "warning" }, TextWrapping = TextWrapping.Wrap, Margin = new Thickness(12, 4) };
    private readonly TextBlock broken = new() { Classes = { "second" }, TextWrapping = TextWrapping.Wrap, TextAlignment = TextAlignment.Center, Margin = new Thickness(24), VerticalAlignment = VerticalAlignment.Center };
    private readonly Control simple;
    private bool hadFocus;

    public BlocksView(BlocksViewModel model)
    {
        (DataContext, this.model) = (model, model);
        list.ItemTemplate = new FuncDataTemplate<BlockLine>((line, _) => line is null ? new Panel() : new BlockRowView(line, model));
        list.ItemsSource = model.Lines;
        AutomationProperties.SetName(list, Words.Get("Block.List"));
        AutomationProperties.SetLiveSetting(notice, AutomationLiveSetting.Polite);
        AutomationProperties.SetLiveSetting(broken, AutomationLiveSetting.Polite);
        // What is too wide goes on in the next line.
        ScrollViewer.SetHorizontalScrollBarVisibility(list, ScrollBarVisibility.Disabled);
        list.SelectionChanged += (_, _) => model.Selected = list.SelectedItem as BlockLine;

        var above = new Canvas { ClipToBounds = true, IsHitTestVisible = false };
        drag = new RowDrag<BlockLine>(list, model.Lines, above)
        {
            CanDrag = line => line.Row is { IsAdd: false, IsBranch: false },
            CanDrop = BlocksViewModel.CanDrop,
            Drop = model.Drop,
            Below = model.Below,
            Climb = (line, x) => model.Climb(line, Math.Max(0, (int)(x / Indent))),
            Indent = line => line.Row.Depth * Indent,
            Select = line => model.Selected = line,
            Menu = at => Menu(at),
            IsOwn = IsPart,
        };
        list.AddHandler(KeyDownEvent, OnKey, RoutingStrategies.Tunnel);
        list.AddHandler(GotFocusEvent, (_, what) =>
        {
            hadFocus = true;
            // Whoever writes in a row works on it.
            if (RowDrag<BlockLine>.RowOf(what.Source) is { } line)
            {
                model.Selected = line;
            }
            model.IsWriting = what.Source is TextBox;
        }, RoutingStrategies.Bubble, handledEventsToo: true);
        list.LostFocus += (_, _) =>
        {
            model.IsWriting = false;
            Dispatcher.UIThread.Post(() => hadFocus = hadFocus && (IsNowhere || list.IsKeyboardFocusWithin));
        };
        list.DoubleTapped += (_, what) =>
        {
            if (!IsPart(what.Source) && RowDrag<BlockLine>.RowOf(what.Source) is { } line)
            {
                what.Handled = true;
                model.Toggle(line);
            }
        };
        ContextRequested += (_, what) =>
        {
            // A box has a menu of its own.
            if ((what.Source as Visual)?.FindAncestorOfType<TextBox>(includeSelf: true) is null)
            {
                what.Handled = true;
                if (RowDrag<BlockLine>.RowOf(what.Source) is { } line)
                {
                    model.Selected = line;
                }
                Menu(what.TryGetPosition(list, out var at) ? at : null);
            }
        };

        var make = new Button { Content = Words.Get("Block.MakeSimple"), VerticalAlignment = VerticalAlignment.Center };
        make.Click += (_, _) => _ = model.MakeSimpleAsync();
        DockPanel.SetDock(make, Dock.Right);
        simple = new DockPanel
        {
            HorizontalSpacing = 10,
            Margin = new Thickness(12, 6),
            Children = { make, new TextBlock { Classes = { "quiet" }, Text = Words.Get("Block.Simple"), TextWrapping = TextWrapping.Wrap, VerticalAlignment = VerticalAlignment.Center } },
        };
        DockPanel.SetDock(simple, Dock.Bottom);
        DockPanel.SetDock(notice, Dock.Bottom);
        Content = new DockPanel { Children = { notice, simple, new Panel { Children = { list, broken, above } } } };
    }

    protected override void OnAttachedToVisualTree(VisualTreeAttachmentEventArgs e)
    {
        base.OnAttachedToVisualTree(e);
        model.PropertyChanged += OnChanged;
        model.Lines.CollectionChanged += OnLines;
        model.Asked += OnAsked;
        model.Entered += Enter;
        Show();
    }

    protected override void OnDetachedFromVisualTree(VisualTreeAttachmentEventArgs e)
    {
        base.OnDetachedFromVisualTree(e);
        model.PropertyChanged -= OnChanged;
        model.Lines.CollectionChanged -= OnLines;
        model.Asked -= OnAsked;
        model.Entered -= Enter;
        model.IsWriting = false;
        drag.End();
    }

    private void OnChanged(object? sender, PropertyChangedEventArgs what) => Show();

    private void OnLines(object? sender, NotifyCollectionChangedEventArgs what)
    {
        if (what.Action is NotifyCollectionChangedAction.Remove && hadFocus)
        {
            Dispatcher.UIThread.Post(() =>
            {
                if (hadFocus && IsNowhere)
                {
                    FocusRow();
                }
            });
        }
    }

    private void Show()
    {
        if (!ReferenceEquals(list.SelectedItem, model.Selected))
        {
            list.SelectedItem = model.Selected;
        }
        (notice.Text, notice.IsVisible) = (model.Notice, model.Notice is not null);
        (broken.Text, broken.IsVisible) = (model.Broken is { } mistake ? Words.Get("Block.Broken", mistake.Line) : "", model.Broken is not null);
        simple.IsVisible = model.IsSimple;
    }

    /// <summary>What is on a row and does something of its own.</summary>
    private static bool IsPart(object? source) => (source as Visual)?.GetSelfAndVisualAncestors().TakeWhile(one => one is not ListBoxItem).Any(one => one is Button or TextBox) == true;

    private bool IsNowhere => TopLevel.GetTopLevel(this)?.FocusManager?.GetFocusedElement() is null or TopLevel;

    private BlockRowView? ViewOf(BlockLine line) => list.ContainerFromItem(line)?.FindDescendantOfType<BlockRowView>();

    private void FocusRow()
    {
        if (model.Selected is { } line)
        {
            list.ScrollIntoView(line);
            list.UpdateLayout();
            if (list.ContainerFromItem(line)?.Focus() == true)
            {
                return;
            }
        }
        list.Focus();
    }

    /// <summary>Somebody goes on in the row that is selected, once whatever was above the panel is gone.</summary>
    private void Enter() => Dispatcher.UIThread.Post(() =>
    {
        FocusRow();
        if (model.Selected is { } line)
        {
            ViewOf(line)?.Phrase.Enter();
        }
    }, DispatcherPriority.Input);

    private void Menu(Point? at)
    {
        if (model.Selected is not { } line)
        {
            return;
        }
        var place = at ?? (drag.AreaOf(line) is { } area ? area.BottomLeft : default);
        OfferMenu.Show(list, model.Offers(line), model.KeysOf, place);
    }

    private async void OnAsked(string what)
    {
        switch (what)
        {
            case "menu":
                Menu(null);
                break;
            case "copy" or "cut" when model.Selected is { } line:
                // Somebody may select something else before the clipboard has it.
                if (await model.CopyAsync(line) is { } text && await Board.WriteAsync(this, text, model.Tell) && what == "cut")
                {
                    model.Remove(line);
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

    private void OnKey(object? sender, KeyEventArgs e)
    {
        if (drag.IsDragging && e.Key == Key.Escape)
        {
            e.Handled = true;
            drag.End();
            return;
        }
        if (model.Selected is not { } line)
        {
            return;
        }
        if (IsPart(e.Source))
        {
            OnPartKey(line, e);
            return;
        }
        if (e.KeyModifiers != KeyModifiers.None)
        {
            return;
        }
        e.Handled = true;
        switch (e.Key)
        {
            case Key.Enter when line.Row.IsAdd:
            case Key.Insert:
                model.Add(line, isInside: line.Row.Inside == 0 && line.Row.Body.Length > 0);
                break;
            case Key.Enter or Key.F2:
                ViewOf(line)?.Phrase.Enter();
                break;
            case Key.Right when !line.IsOpen:
                model.Toggle(line, true);
                break;
            case Key.Left when line.IsOpen && line.Row.Body.Length > 0:
                model.Toggle(line, false);
                break;
            case Key.Left when model.Above(line) is { } outer:
                model.Selected = outer;
                FocusRow();
                break;
            case Key.Delete:
                model.Do("remove");
                break;
            default:
                e.Handled = false;
                break;
        }
    }

    /// <summary>In a row the keys go from part to part, and back to the row.</summary>
    private void OnPartKey(BlockLine line, KeyEventArgs e)
    {
        var box = (e.Source as Visual)?.FindAncestorOfType<TextBox>(includeSelf: true);
        var isPlain = e.KeyModifiers == KeyModifiers.None;
        var by = e.Key switch
        {
            Key.Tab when isPlain => 1,
            Key.Tab when e.KeyModifiers == KeyModifiers.Shift => -1,
            Key.Right when isPlain && box is null => 1,
            Key.Left when isPlain && box is null => -1,
            _ => 0,
        };
        if (by != 0)
        {
            // Behind the last part the way goes on, out of the list.
            e.Handled = ViewOf(line)?.Phrase.Step(by) == true || e.Key != Key.Tab;
            if (!e.Handled && by < 0)
            {
                e.Handled = true;
                FocusRow();
            }
        }
        else if (isPlain && (e.Key == Key.Escape || (e.Key == Key.Enter && box is { AcceptsReturn: false })))
        {
            e.Handled = true;
            FocusRow();
        }
        else if (isPlain && box is null && e.Key is Key.Up or Key.Down)
        {
            FocusRow();
        }
    }
}

/// <summary>A row: how far in it is, its picture and its sentence.</summary>
internal sealed class BlockRowView : UserControl
{
    private const double Indent = 20;

    private readonly BlockLine line;
    private readonly Icon mistake = new() { Kind = "Warn", Size = 14, VerticalAlignment = VerticalAlignment.Center };
    private readonly Button? open;

    public BlockRowView(BlockLine line, BlocksViewModel model)
    {
        this.line = line;
        var row = line.Row;
        Phrase = new PhraseView(model);
        Background = Brushes.Transparent;
        // A function begins something new.
        Margin = new Thickness(row.Depth * Indent, row.Kind == "on" || row.HasGap ? 8 : 0, 0, 0);
        if (row.IsAdd)
        {
            var add = new Button { Classes = { "ghost" }, Content = DeskView.Labelled("Plus", row.Text), HorizontalAlignment = HorizontalAlignment.Left, Focusable = false, Opacity = 0.75 };
            AutomationProperties.SetName(add, row.Text);
            add.Click += (_, _) =>
            {
                model.Selected = line;
                model.Add(line, isInside: false);
            };
            Content = add;
            return;
        }
        var bar = new DockPanel { HorizontalSpacing = 6 };
        void Put(Control one, Dock side)
        {
            one.VerticalAlignment = VerticalAlignment.Center;
            DockPanel.SetDock(one, side);
            bar.Children.Add(one);
        }
        if (row.Body.Length > 0)
        {
            open = Rows.Small("Down", Words.Get("Tree.Close"), () => model.Toggle(line));
            open.Classes.Add("also");
            open.Focusable = false;
            Put(open, Dock.Left);
        }
        else
        {
            Put(new Panel { Width = 20 }, Dock.Left);
        }
        var icon = new Icon { Kind = row.Icon, Size = 15 };
        icon[!TextBlock.ForegroundProperty] = new DynamicResourceExtension(row.Kind is "on" or "if" or "case" or "otherwise" or "repeat" or "each" ? "Rowl.Accent" : "Rowl.TextQuiet");
        Put(icon, Dock.Left);
        Button? more = null;
        more = Rows.Small("More", Words.Get("Action.menu"), () =>
        {
            model.Selected = line;
            OfferMenu.Show(more!, model.Offers(line), model.KeysOf);
        });
        more.Classes.AddRange(["mark", "also"]);
        more.Focusable = false;
        Put(more, Dock.Right);
        if (row.Body.Length > 0)
        {
            var add = Rows.Small("Plus", Words.Get("Block.AddInside"), () =>
            {
                model.Selected = line;
                model.Add(line, isInside: true);
            });
            add.Classes.AddRange(["mark", "also"]);
            add.Focusable = false;
            Put(add, Dock.Right);
        }
        mistake[!TextBlock.ForegroundProperty] = new DynamicResourceExtension("Rowl.Error");
        Put(mistake, Dock.Right);
        if (row.Kind == "on")
        {
            FontWeight = FontWeight.SemiBold;
        }
        bar.Children.Add(Phrase);
        Content = bar;
    }

    public PhraseView Phrase { get; }

    protected override void OnAttachedToVisualTree(VisualTreeAttachmentEventArgs e)
    {
        base.OnAttachedToVisualTree(e);
        line.Changed += Show;
        Show();
    }

    protected override void OnDetachedFromVisualTree(VisualTreeAttachmentEventArgs e)
    {
        base.OnDetachedFromVisualTree(e);
        line.Changed -= Show;
    }

    private void Show()
    {
        var row = line.Row;
        AutomationProperties.SetName(this, row.Text);
        if (Parent is ContentPresenter { TemplatedParent: ListBoxItem item })
        {
            AutomationProperties.SetName(item, line.Mistake is { } wrong ? $"{row.Text}. {wrong.InWords}" : row.Text);
            AutomationProperties.SetItemStatus(item, row.Body.Length > 0 ? Words.Get(line.IsOpen ? "Panel.Opened" : "Panel.Closed") : "");
        }
        if (row.IsAdd)
        {
            return;
        }
        Phrase.Take(row.Parts);
        (mistake.IsVisible, var words) = (line.Mistake is not null, line.Mistake?.InWords);
        ToolTip.SetTip(mistake, words);
        AutomationProperties.SetName(mistake, words ?? "");
        if (open is not null)
        {
            ((Icon)open.Content!).Kind = line.IsOpen ? "Down" : "Chev";
            var name = Words.Get(line.IsOpen ? "Tree.Close" : "Tree.Open");
            ToolTip.SetTip(open, name);
            AutomationProperties.SetName(open, name);
        }
    }
}
