// SPDX-License-Identifier: FSL-1.1-MIT
using Avalonia;
using Avalonia.Automation;
using Avalonia.Controls;
using Avalonia.Controls.Templates;
using Avalonia.Data;
using Avalonia.Input;
using Avalonia.Interactivity;
using Avalonia.Layout;
using Avalonia.Media;
using Avalonia.Threading;
using Avalonia.VisualTree;
using Rowl.Editor.Core;
using Rowl.Editor.Core.ViewModels;
using Rowl.Editor.UI.Panels;
using Rowl.Editor.UI.Theme;

namespace Rowl.Editor.UI;

/// <summary>The box to search for everything, with what was found below it.</summary>
public sealed class PaletteView : Panel
{
    private const double Narrow = 600;
    private readonly PickList model;
    private readonly Action close;
    private readonly TextBox box;
    private readonly ListBox list;
    private readonly Border dialog;
    private Point pressed;

    public PaletteView(PickList model, Action close)
    {
        (this.model, this.close) = (model, close);
        DataContext = model;
        box = new TextBox
        {
            PlaceholderText = model.Hint,
            [!TextBox.TextProperty] = new Binding(nameof(model.Query)) { Mode = BindingMode.TwoWay },
            Classes = { "plain" },
        };
        AutomationProperties.SetName(box, model.Hint);
        list = new ListBox
        {
            [!ItemsControl.ItemsSourceProperty] = new Binding(nameof(model.Items)),
            [!Avalonia.Controls.Primitives.SelectingItemsControl.SelectedItemProperty] = new Binding(nameof(model.Selected)) { Mode = BindingMode.TwoWay },
            ItemTemplate = new FuncDataTemplate<PaletteItem>((item, _) => item is null ? null : Row(item)),
            // The keyboard stays in the box.
            Focusable = false,
        };
        var nothing = new TextBlock { Text = Words.Get("Palette.Nothing"), Classes = { "second" }, Margin = new Thickness(16) };
        void Tell() => nothing.IsVisible = model.Items.Count == 0;
        model.PropertyChanged += (_, _) => Tell();
        // The keyboard is in the box all the time, so this tells whoever listens what is chosen.
        var said = new TextBlock { Height = 1, Opacity = 0, IsHitTestVisible = false, VerticalAlignment = VerticalAlignment.Bottom };
        AutomationProperties.SetLiveSetting(said, AutomationLiveSetting.Polite);
        void Say() => said.Text = model.Selected is { } item ? $"{item.Name}, {item.Detail}" : Words.Get("Palette.Nothing");
        model.PropertyChanged += (_, _) => Say();
        Say();
        Tell();
        var head = new Border { Padding = new Thickness(8), BorderThickness = new Thickness(0, 0, 0, 1), Child = box };
        head.Bind(Border.BorderBrushProperty, head.GetResourceObservable("Rowl.LineThin"));
        DockPanel.SetDock(head, Dock.Top);
        dialog = new Border
        {
            Classes = { "dialog" },
            ClipToBounds = true,
            VerticalAlignment = VerticalAlignment.Top,
            Child = new DockPanel { Children = { head, new Panel { Children = { nothing, list, said } } } },
        };
        var behind = new Border { Background = new SolidColorBrush(Color.FromArgb(0x60, 0, 0, 0)) };
        behind.PointerPressed += (_, _) => Quit();
        Children.AddRange([behind, dialog]);
        AddHandler(KeyDownEvent, OnKeys, RoutingStrategies.Tunnel);
        list.AddHandler(PointerPressedEvent, (_, what) => pressed = what.GetPosition(this), RoutingStrategies.Tunnel, handledEventsToo: true);
        list.AddHandler(PointerReleasedEvent, OnReleased, RoutingStrategies.Bubble, handledEventsToo: true);
    }

    protected override void OnAttachedToVisualTree(VisualTreeAttachmentEventArgs e)
    {
        base.OnAttachedToVisualTree(e);
        Dispatcher.UIThread.Post(() => box.Focus());
    }

    /// <summary>On a phone it fills the screen.</summary>
    protected override Size MeasureOverride(Size availableSize)
    {
        var narrow = availableSize.Width < Narrow;
        dialog.Margin = narrow ? default : new Thickness(24, 64, 24, 24);
        dialog.MaxWidth = narrow ? double.PositiveInfinity : 600;
        dialog.MaxHeight = narrow ? double.PositiveInfinity : 460;
        dialog.CornerRadius = new CornerRadius(narrow ? 0 : 12);
        return base.MeasureOverride(availableSize);
    }

    private void OnKeys(object? sender, KeyEventArgs what)
    {
        var by = what.Key switch { Key.Down => 1, Key.Up => -1, Key.PageDown => 8, Key.PageUp => -8, _ => 0 };
        if (by != 0)
        {
            model.Step(by);
            list.ScrollIntoView(model.Selected!);
        }
        else if (what.Key == Key.Enter)
        {
            Run();
        }
        else if (what.Key == Key.Escape || (what.Key == Key.Back && model is ChoiceList && string.IsNullOrEmpty(box.Text)))
        {
            Quit();
        }
        else
        {
            return;
        }
        what.Handled = true;
    }

    private void OnReleased(object? sender, PointerReleasedEventArgs what)
    {
        const double Still = 10;
        // A finger that moved the list chose nothing.
        if (Point.Distance(pressed, what.GetPosition(this)) < Still && what.InitialPressMouseButton == MouseButton.Left && (what.Source as Visual)?.FindAncestorOfType<ListBoxItem>(includeSelf: true) is { DataContext: PaletteItem item } row
            && new Rect(row.Bounds.Size).Contains(what.GetPosition(row)))
        {
            model.Selected = item;
            Run();
        }
    }

    internal void Quit()
    {
        close();
        model.Leave();
    }

    /// <summary>The list goes first: what is done may need the keyboard, or open something else.</summary>
    private void Run()
    {
        if (model.Selected is { } item)
        {
            close();
            item.Run();
        }
    }

    private static DockPanel Row(PaletteItem item)
    {
        Control icon = item.Picture is null ? new Icon { Kind = item.Icon } : new Thumb(item.Picture, item.Icon) { Width = 34, Height = 26 };
        icon.Margin = new Thickness(0, 0, 10, 0);
        var keys = new TextBlock { Text = Keyboard.InWords(item.Keys), Classes = { "quiet" }, VerticalAlignment = VerticalAlignment.Center };
        var detail = new TextBlock { Text = item.Detail, Classes = { "quiet" }, Margin = new Thickness(12, 0, 0, 0), TextTrimming = TextTrimming.CharacterEllipsis, HorizontalAlignment = HorizontalAlignment.Right, VerticalAlignment = VerticalAlignment.Center };
        DockPanel.SetDock(icon, Dock.Left);
        DockPanel.SetDock(keys, Dock.Right);
        var name = new TextBlock { Text = item.Name, TextTrimming = TextTrimming.CharacterEllipsis, VerticalAlignment = VerticalAlignment.Center };
        if (item.Keys.Length > 0)
        {
            return new DockPanel { Children = { icon, keys, name } };
        }
        // Where there is no room for both, the name is what somebody looks for.
        DockPanel.SetDock(name, Dock.Left);
        return new DockPanel { Children = { icon, name, detail } };
    }
}
