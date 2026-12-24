// SPDX-License-Identifier: FSL-1.1-MIT
using System.Collections.Specialized;
using System.Diagnostics.CodeAnalysis;
using Avalonia;
using Avalonia.Automation;
using Avalonia.Controls;
using Avalonia.Controls.Templates;
using Avalonia.Input;
using Avalonia.Interactivity;
using Avalonia.Layout;
using Avalonia.Markup.Xaml.MarkupExtensions;
using Avalonia.Media;
using Avalonia.Platform.Storage;
using Avalonia.Threading;
using Avalonia.VisualTree;
using Rowl.Editor.Core;
using Rowl.Editor.Core.ViewModels;
using Rowl.Editor.UI.Theme;

namespace Rowl.Editor.UI.Panels;

/// <summary>The files of the project with small pictures; dragged in from other programs and out to other panels.</summary>
public sealed class AssetsView : UserControl
{
    private const double Slack = 5;
    private static readonly Size Large = new(104, 96);
    private static readonly Size Flat = new(0, 40);

    /// <summary>For as long as the editor runs.</summary>
    private static bool asList;

    private readonly AssetsViewModel model;
    private readonly ListBox list = new() { Name = "Tiles", Classes = { "tiles" }, SelectionMode = SelectionMode.Multiple };
    private readonly Canvas above = new() { ClipToBounds = true };
    private readonly TextBox search = new() { PlaceholderText = Words.Get("Assets.Hint"), VerticalAlignment = VerticalAlignment.Center };
    private readonly WrapPanel path = new() { Margin = new Thickness(8, 0, 8, 4) };
    private readonly TextBlock about = new() { Classes = { "quiet" }, TextTrimming = TextTrimming.CharacterEllipsis, VerticalAlignment = VerticalAlignment.Center };
    private readonly TextBlock notice = new() { Classes = { "mistake" }, TextWrapping = TextWrapping.Wrap, Margin = new Thickness(12, 4) };
    private readonly TextBlock empty = new()
    {
        Classes = { "quiet" },
        TextWrapping = TextWrapping.Wrap,
        TextAlignment = TextAlignment.Center,
        Margin = new Thickness(16),
        VerticalAlignment = VerticalAlignment.Center,
        IsHitTestVisible = false,
    };

    private readonly Border drop = new() { Classes = { "drop" }, IsVisible = false, IsHitTestVisible = false };
    private readonly Button filter;
    private readonly Button shape;
    private TextBox? writing;
    private Action? finish;
    private (PointerPressedEventArgs What, Point At, AssetTile Tile, bool WasChosen)? press;
    private ListBoxItem? target;
    /// <summary>The folder that something is dragged over, as the project calls it.</summary>
    private string? goal;
    private bool showing;
    private bool hadFocus;

    public AssetsView(AssetsViewModel model)
    {
        (DataContext, this.model) = (model, model);
        AutomationProperties.SetName(list, Words.Get("Panel.Assets"));
        AutomationProperties.SetLiveSetting(notice, AutomationLiveSetting.Polite);
        list.ItemTemplate = new FuncDataTemplate<AssetTile>((tile, _) => tile is null ? new Panel() : asList ? Row(tile) : Tile(tile));
        list.ItemsPanel = new FuncTemplate<Panel?>(() => new TilePanel { Tile = asList ? Flat : Large });
        ScrollViewer.SetHorizontalScrollBarVisibility(list, Avalonia.Controls.Primitives.ScrollBarVisibility.Disabled);
        list.ItemsSource = model.Tiles;
        list.SelectionChanged += (_, _) =>
        {
            if (!showing)
            {
                model.Choose(list.SelectedItems!.OfType<AssetTile>());
            }
        };

        search.TextChanged += (_, _) => model.Query = search.Text ?? "";
        search.GotFocus += (_, _) => model.IsWriting = true;
        search.LostFocus += (_, _) => model.IsWriting = writing is not null;
        search.KeyDown += (_, pressed) =>
        {
            if (pressed.Key is Key.Escape or Key.Down or Key.Enter)
            {
                pressed.Handled = true;
                search.Text = pressed.Key == Key.Escape ? "" : search.Text;
                FocusTile();
            }
        };
        Button? add = null;
        add = Rows.Small("Plus", Words.Get("Assets.Import"), () => OfferMenu.Show(add!, model.New(), model.KeysOf));
        filter = Rows.Small("Sliders", Words.Get("Assets.Filter"), () => OfferMenu.Show(filter!, Filters(), model.KeysOf));
        shape = Rows.Small("Grid", "", () =>
        {
            asList = !asList;
            Reshape();
        });
        var right = new StackPanel { Orientation = Orientation.Horizontal, Children = { filter, shape, add } };
        DockPanel.SetDock(right, Dock.Right);
        var head = new DockPanel { Margin = new Thickness(8, 6), HorizontalSpacing = 6, Children = { right, search } };
        var foot = new Border { Padding = new Thickness(12, 5), BorderThickness = new Thickness(0, 1, 0, 0), Child = about };
        foot[!Border.BorderBrushProperty] = new DynamicResourceExtension("Rowl.LineThin");
        DockPanel.SetDock(head, Dock.Top);
        DockPanel.SetDock(path, Dock.Top);
        DockPanel.SetDock(foot, Dock.Bottom);
        DockPanel.SetDock(notice, Dock.Bottom);
        Content = new DockPanel { Children = { head, path, foot, notice, new Panel { Background = Brushes.Transparent, Children = { list, empty, above, drop } } } };

        list.AddHandler(PointerPressedEvent, OnPressed, RoutingStrategies.Tunnel);
        list.AddHandler(PointerMovedEvent, OnMoved, RoutingStrategies.Tunnel);
        list.AddHandler(PointerReleasedEvent, OnReleased, RoutingStrategies.Tunnel);
        list.AddHandler(KeyDownEvent, OnKey, RoutingStrategies.Tunnel);
        list.AddHandler(ScrollViewer.ScrollChangedEvent, (_, _) => finish?.Invoke());
        list.GotFocus += (_, _) => hadFocus = true;
        list.LostFocus += (_, _) => Dispatcher.UIThread.Post(() => hadFocus = hadFocus && (IsNowhere || list.IsKeyboardFocusWithin));
        list.DoubleTapped += (_, what) =>
        {
            if (TileOf(what.Source) is { } tile)
            {
                what.Handled = true;
                Open(tile);
            }
        };
        ContextRequested += (_, what) =>
        {
            if (writing is null && what.Source is not TextBox)
            {
                what.Handled = true;
                if (TileOf(what.Source) is { } tile && !model.Chosen.Contains(tile))
                {
                    model.Choose([tile]);
                }
                OfferMenu.Show(list, model.Offers(), model.KeysOf, what.TryGetPosition(list, out var at) ? at : PlaceOfChosen());
            }
        };

        Carried.Accept(
            this,
            what =>
            {
                Aim(what.Source);
                return true;
            },
            tiles => goal is { } way && tiles.Any(tile => tile.Asset != way),
            (_, tiles) => model.Move(tiles, FolderOf(goal)),
            (_, paths) => model.ImportAsync(paths, goal is null ? model.Folder : FolderOf(goal)),
            isOver =>
            {
                drop.IsVisible = isOver && target is null;
                if (!isOver)
                {
                    Aim(null);
                }
            });
        Reshape();
    }

    protected override void OnAttachedToVisualTree(VisualTreeAttachmentEventArgs e)
    {
        base.OnAttachedToVisualTree(e);
        model.Asked += OnAsked;
        model.ChosenChanged += ShowChosen;
        model.PicturesChanged += OnPictures;
        model.PropertyChanged += OnModel;
        model.Tiles.CollectionChanged += OnTiles;
        Show();
        ShowChosen();
    }

    protected override void OnDetachedFromVisualTree(VisualTreeAttachmentEventArgs e)
    {
        base.OnDetachedFromVisualTree(e);
        model.Asked -= OnAsked;
        model.ChosenChanged -= ShowChosen;
        model.PicturesChanged -= OnPictures;
        model.PropertyChanged -= OnModel;
        model.Tiles.CollectionChanged -= OnTiles;
        finish?.Invoke();
        press = null;
    }

    // --- What is seen ---

    private void OnModel(object? sender, System.ComponentModel.PropertyChangedEventArgs what) => Show();

    private void OnTiles(object? sender, NotifyCollectionChangedEventArgs what)
    {
        Dispatcher.UIThread.Post(KeepFocus);
        empty.IsVisible = model.Tiles.Count == 0;
    }

    private void OnPictures()
    {
        foreach (var thumb in list.GetVisualDescendants().OfType<Thumb>())
        {
            thumb.Refresh();
        }
    }

    private void Show()
    {
        if (search.Text != model.Query && !(string.IsNullOrEmpty(search.Text) && model.Query.Length == 0))
        {
            search.Text = model.Query;
        }
        (notice.Text, notice.IsVisible) = (model.IsBusy ? Words.Get("Assets.Busy") : model.Notice, model.IsBusy || model.Notice is not null);
        (empty.Text, empty.IsVisible) = (Words.Get(model.IsEmpty ? "Assets.Empty" : "Assets.Nothing"), model.IsSettled && model.Tiles.Count == 0);
        filter.Classes.Set("on", model.Kind is not null || model.OnlyUnused);
        var steps = model.Path;
        path.IsVisible = steps.Count > 0;
        if (path.Tag as string != model.Folder)
        {
            path.Tag = model.Folder;
            path.Children.Clear();
            foreach (var (name, way) in steps.Prepend((Words.Get("Assets.Top"), "")))
            {
                if (path.Children.Count > 0)
                {
                    path.Children.Add(new Icon { Kind = "Chev", Size = 10, Opacity = 0.6, VerticalAlignment = VerticalAlignment.Center });
                }
                var step = new Button { Classes = { "ghost" }, Padding = new Thickness(6, 2), FontSize = 12, Content = name, Tag = AssetsViewModel.Prefix + (way.Length > 0 ? way + "/" : "") };
                step.Click += (_, _) =>
                {
                    model.Go(way);
                    FocusTile();
                };
                path.Children.Add(step);
            }
        }
        ShowAbout();
    }

    private void ShowAbout()
    {
        var chosen = model.Chosen;
        about.Text = chosen switch
        {
            [] => Words.Get("Assets.Files", model.Tiles.Sum(tile => tile.IsFolder ? tile.Count : 1)),
            [{ IsFolder: true } one] => $"{one.Name} · {Words.Get("Assets.Files", one.Count)} · {AssetsViewModel.SizeInWords(one.Size)}",
            [var one] => $"{one.Name} · {AssetsViewModel.SizeInWords(one.Size)} · {UsesOf(one)}",
            _ => $"{Words.Get("Assets.Many", chosen.Count)} · {AssetsViewModel.SizeInWords(chosen.Sum(one => one.Size))}",
        };
    }

    private static string UsesOf(AssetTile tile) => tile.IsFolder ? Words.Get("Assets.Files", tile.Count)
        : tile.Count > 0 ? Words.Get("Assets.Used", tile.Count) : Words.Get("Assets.NotUsed");

    private void ShowChosen()
    {
        showing = true;
        var chosen = model.Chosen;
        if (!chosen.ToHashSet().SetEquals(list.SelectedItems!.OfType<AssetTile>()))
        {
            list.SelectedItems!.Clear();
            foreach (var tile in chosen)
            {
                list.SelectedItems.Add(tile);
            }
            if (chosen is [var one])
            {
                list.ScrollIntoView(one);
            }
        }
        showing = false;
        ShowAbout();
    }

    private void Reshape()
    {
        var icon = (Icon)shape.Content!;
        icon.Kind = asList ? "Grid" : "Choice";
        var name = Words.Get(asList ? "Assets.AsGrid" : "Assets.AsList");
        ToolTip.SetTip(shape, name);
        AutomationProperties.SetName(shape, name);
        finish?.Invoke();
        // Every tile is another one now.
        if (list.ItemsPanelRoot is TilePanel panel)
        {
            panel.Tile = asList ? Flat : Large;
            showing = true;
            (list.ItemsSource, list.ItemsSource) = (null, model.Tiles);
            showing = false;
            ShowChosen();
        }
    }

    private IReadOnlyList<Offer> Filters() =>
    [
        new Offer(model.Kind is null ? "Check" : "", Words.Get("Assets.All"), "", () => model.Kind = null),
        .. model.Kinds.Select(kind => new Offer(model.Kind == kind ? "Check" : "", Words.Get($"Assets.Kind.{kind}"), "", () => model.Kind = kind)),
        new Offer(model.OnlyUnused ? "Check" : "", Words.Get("Assets.Unused"), "", () => model.OnlyUnused = !model.OnlyUnused),
    ];

    private Thumb ThumbOf(AssetTile tile, double size) => new(tile.Kind == "image" ? model.FileOf(tile.Asset) : null, tile.Icon, size);

    private DockPanel Tile(AssetTile tile)
    {
        var name = new TextBlock { Text = tile.Name, FontSize = 12, TextTrimming = TextTrimming.CharacterEllipsis, HorizontalAlignment = HorizontalAlignment.Center, Margin = new Thickness(0, 4, 0, 0) };
        DockPanel.SetDock(name, Dock.Bottom);
        var one = new DockPanel { Background = Brushes.Transparent, Children = { name, ThumbOf(tile, 28) } };
        Tell(one, tile);
        return one;
    }

    private DockPanel Row(AssetTile tile)
    {
        var thumb = ThumbOf(tile, 16);
        (thumb.Width, thumb.Height) = (40, 30);
        DockPanel.SetDock(thumb, Dock.Left);
        var uses = new TextBlock { Text = $"{UsesOf(tile)} · {AssetsViewModel.SizeInWords(tile.Size)}", Classes = { "quiet" }, VerticalAlignment = VerticalAlignment.Center };
        DockPanel.SetDock(uses, Dock.Right);
        var name = new TextBlock { Text = tile.Name, TextTrimming = TextTrimming.CharacterEllipsis, VerticalAlignment = VerticalAlignment.Center };
        var one = new DockPanel { HorizontalSpacing = 8, Background = Brushes.Transparent, Children = { thumb, uses, name } };
        // Names need the room in a small panel.
        one.SizeChanged += (_, size) => uses.IsVisible = size.NewSize.Width >= 300;
        Tell(one, tile);
        return one;
    }

    private static void Tell(Control one, AssetTile tile)
    {
        AutomationProperties.SetName(one, $"{tile.Name}, {UsesOf(tile)}");
        ToolTip.SetTip(one, tile.IsFolder ? tile.Name : $"{tile.Asset[AssetsViewModel.Prefix.Length..]}\n{AssetsViewModel.SizeInWords(tile.Size)} · {UsesOf(tile)}");
    }

    // --- Keys ---

    private static AssetTile? TileOf(object? source) =>
        (source as Visual)?.FindAncestorOfType<ListBoxItem>(includeSelf: true)?.DataContext as AssetTile;

    private Rect? AreaOf(AssetTile tile) =>
        list.ContainerFromItem(tile) is { } item && item.TranslatePoint(default, above) is { } corner ? new Rect(corner, item.Bounds.Size) : null;

    private Point PlaceOfChosen() => model.Chosen is [var tile, ..] && AreaOf(tile) is { } area ? area.Center : new Point(12, 12);

    private bool IsNowhere => TopLevel.GetTopLevel(this)?.FocusManager?.GetFocusedElement() is null or TopLevel;

    /// <summary>A tile that changed is another control now, and the keys would go nowhere.</summary>
    private void KeepFocus()
    {
        if (hadFocus && writing is null && IsNowhere && TopLevel.GetTopLevel(this) is not null)
        {
            FocusTile();
        }
    }

    private void FocusTile()
    {
        list.UpdateLayout();
        var tile = model.Chosen is [var first, ..] ? first : model.Tiles.Count > 0 ? model.Tiles[0] : null;
        if (tile is not null)
        {
            list.ScrollIntoView(tile);
        }
        if (tile is null || list.ContainerFromItem(tile)?.Focus() != true)
        {
            list.Focus();
        }
    }

    private void OnKey(object? sender, KeyEventArgs e)
    {
        if (e.KeyModifiers != KeyModifiers.None)
        {
            return;
        }
        switch (e.Key)
        {
            case Key.Enter when model.Current is { } tile:
                e.Handled = true;
                Open(tile);
                break;
            case Key.Back when model.Folder.Length > 0:
                e.Handled = true;
                model.Up();
                FocusTile();
                break;
            case Key.Delete:
                e.Handled = true;
                model.Do("remove");
                break;
        }
    }

    private void Open(AssetTile tile)
    {
        if (model.Open(tile))
        {
            FocusTile();
        }
        else
        {
            model.Choose([tile]);
            model.ShowUses();
        }
    }

    // --- What the panel is asked for ---

    [SuppressMessage("Design", "CA1031", Justification = "Nothing that a system does when it is asked for files may end the editor.")]
    private async void OnAsked(string what)
    {
        try
        {
            var (window, tile) = (TopLevel.GetTopLevel(this), model.Current);
            switch (what)
            {
                case "menu":
                    OfferMenu.Show(list, model.Offers(), model.KeysOf, PlaceOfChosen());
                    break;
                case "rename" when tile is not null:
                    list.ScrollIntoView(tile);
                    list.UpdateLayout();
                    Write(tile);
                    break;
                case "import" when window?.StorageProvider is { CanOpen: true } storage:
                    var files = await storage.OpenFilePickerAsync(new FilePickerOpenOptions { Title = Words.Get("Assets.Import"), AllowMultiple = true });
                    await Carried.WithPathsAsync(files, model.ImportAsync);
                    break;
                case "import-folder" when window is not null && await FolderPicker.AskAsync(window, "Assets.ImportFolder") is { } folder:
                    await Carried.WithPathsAsync([folder], model.ImportAsync);
                    break;
                case "replace" when tile is not null && window?.StorageProvider is { CanOpen: true } storage:
                    var others = await storage.OpenFilePickerAsync(new FilePickerOpenOptions { Title = Words.Get("Assets.Replace") });
                    await Carried.WithPathsAsync(others, paths => model.ReplaceAsync(tile, paths[0]));
                    break;
                case "open" when tile is not null && window is not null:
                    await window.Launcher.LaunchFileInfoAsync(new FileInfo(model.FileOf(tile.Asset)));
                    break;
            }
        }
        catch (Exception error)
        {
            model.Tell(error);
        }
    }

    /// <summary>Lets somebody write the name right where it stands.</summary>
    private void Write(AssetTile tile)
    {
        finish?.Invoke();
        if (AreaOf(tile) is not { } area)
        {
            return;
        }
        var box = new TextBox { Text = AssetsViewModel.NameToWrite(tile), Name = "Rename" };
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
                model.Rename(tile, box.Text ?? "");
            }
            if (isHere)
            {
                FocusTile();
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
        // A name is often longer than a tile is wide.
        var width = asList ? Math.Max(area.Width - 60, 80) : Math.Min(Math.Max(area.Width, 180), Math.Max(above.Bounds.Width - 8, 80));
        above.Children.Add(box);
        (box.Width, box.MinHeight) = (width, 28);
        box.UpdateLayout();
        Canvas.SetLeft(box, asList ? area.X + 52 : Math.Clamp(area.Center.X - (width / 2), 0, Math.Max(0, above.Bounds.Width - width)));
        Canvas.SetTop(box, asList ? area.Y + ((area.Height - box.Bounds.Height) / 2) : Math.Max(0, Math.Min(area.Bottom, above.Bounds.Height) - box.Bounds.Height));
        box.Focus();
        box.SelectAll();
        finish = () => End(keep: true);
    }

    // --- Dragging ---

    private void OnPressed(object? sender, PointerPressedEventArgs e)
    {
        press = null;
        if (e.Pointer.Type == PointerType.Touch || !e.GetCurrentPoint(list).Properties.IsLeftButtonPressed || TileOf(e.Source) is not { } tile)
        {
            return;
        }
        var isOneOfMany = e.KeyModifiers == KeyModifiers.None && e.ClickCount == 1 && model.Chosen.Count > 1 && model.Chosen.Contains(tile);
        press = (e, e.GetPosition(list), tile, isOneOfMany);
        // All of them may be dragged now; if they are not, only this one is selected when the button goes up.
        e.Handled = isOneOfMany;
    }

    private async void OnMoved(object? sender, PointerEventArgs e)
    {
        if (press is not { } now)
        {
            return;
        }
        if (!e.GetCurrentPoint(list).Properties.IsLeftButtonPressed)
        {
            press = null;
            return;
        }
        var way = e.GetPosition(list) - now.At;
        if (Math.Abs(way.X) > Slack || Math.Abs(way.Y) > Slack)
        {
            press = null;
            var tiles = model.Chosen.Contains(now.Tile) ? model.Chosen : [now.Tile];
            await DragDrop.DoDragDropAsync(now.What, Carried.Of(tiles), DragDropEffects.Copy);
        }
    }

    private void OnReleased(object? sender, PointerReleasedEventArgs e)
    {
        if (press is { WasChosen: true } now)
        {
            model.Choose([now.Tile]);
        }
        press = null;
    }

    private static string FolderOf(string? asset) => asset?[AssetsViewModel.Prefix.Length..].TrimEnd('/') ?? "";

    private void Aim(object? source)
    {
        var item = (source as Visual)?.FindAncestorOfType<ListBoxItem>(includeSelf: true);
        item = item?.DataContext is AssetTile { IsFolder: true } ? item : null;
        var step = (source as Visual)?.FindAncestorOfType<Button>(includeSelf: true);
        goal = (item?.DataContext as AssetTile)?.Asset ?? (step?.Parent == path ? step.Tag as string : null);
        if (item != target)
        {
            target?.Classes.Remove("target");
            target = item;
            target?.Classes.Add("target");
        }
    }
}
