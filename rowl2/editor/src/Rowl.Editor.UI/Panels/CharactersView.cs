// SPDX-License-Identifier: FSL-1.1-MIT
using Avalonia;
using Avalonia.Automation;
using Avalonia.Controls;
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
using Rowl.Editor.Core.Cast;
using Rowl.Editor.Core.ViewModels;
using Rowl.Editor.UI.Theme;

namespace Rowl.Editor.UI.Panels;

/// <summary>The characters, how one of them looks right now, and its expressions and layers. The values are in the inspector.</summary>
public sealed class CharactersView : UserControl
{
    /// <summary>From here on the characters have a column of their own.</summary>
    private const double Wide = 620;

    /// <summary>From here on layers stand beside the expressions.</summary>
    private const double Beside = 460;

    private readonly CharactersViewModel model;
    private readonly ListBox characters;
    private readonly ListBox expressions;
    private readonly ListBox layers;
    private readonly CastView stage;
    private readonly Canvas above = new() { ClipToBounds = true };
    private readonly InlineName writing;
    private readonly TextBlock notice = new() { Classes = { "mistake" }, TextWrapping = TextWrapping.Wrap, Margin = new Thickness(12, 4) };
    private readonly StackPanel empty;
    private readonly StackPanel noLayers;
    private readonly TextBlock seen = new() { Classes = { "quiet" }, TextTrimming = TextTrimming.CharacterEllipsis, VerticalAlignment = VerticalAlignment.Center };
    private readonly Dictionary<CastMode, Button> modes = [];
    private readonly Button expressionsTab;
    private readonly Button layersTab;
    private readonly DockPanel cast;
    private readonly Grid right;
    private readonly Grid lower;
    private readonly Control expressionsBox;
    private readonly Control layersBox;
    private bool isWide;
    private bool showsLayers;
    private bool filling;

    /// <summary>The list with the focus. When the tile that has it changes, the focus is gone before anybody can ask.</summary>
    private ListBox? held;

    public CharactersView(CharactersViewModel model)
    {
        (DataContext, this.model) = (model, model);
        writing = new InlineName(above);
        stage = new CastView(model.FileOf, isLarge: true) { Name = "Stage" };
        AutomationProperties.SetLiveSetting(notice, AutomationLiveSetting.Polite);

        characters = List("Panel.Characters", CastList.Characters, () => new StackPanel());
        characters.ItemTemplate = new FuncDataTemplate<CastTile>((tile, _) => tile is null ? new Panel() : CharacterRow(tile));
        characters.ItemsSource = model.Characters;
        expressions = List("Character.Expressions", CastList.Expressions, () => new TilePanel { Tile = new Size(92, 112) });
        expressions.Classes.Add("tiles");
        expressions.ItemTemplate = new FuncDataTemplate<CastTile>((tile, _) => tile is null ? new Panel() : ExpressionTile(tile));
        expressions.ItemsSource = model.Expressions;
        layers = List("Character.Layers", CastList.Layers, () => new StackPanel());
        layers.ItemTemplate = new FuncDataTemplate<LayerTile>((tile, _) => tile is null ? new Panel() : LayerRow(tile));
        layers.ItemsSource = model.Layers;

        var add = Rows.Small("Plus", Words.Get("Character.New"), () => _ = model.AddCharacterAsync());
        DockPanel.SetDock(add, Dock.Right);
        add.Margin = new Thickness(4);
        add.VerticalAlignment = VerticalAlignment.Top;
        cast = new DockPanel { Children = { add, characters } };
        var castBox = Dropping(cast, CastList.Characters);

        var bar = new StackPanel { Orientation = Orientation.Horizontal, Spacing = 2 };
        foreach (var (mode, word) in new[] { (CastMode.Calm, "Character.Calm"), (CastMode.Speaking, "Character.Speaking"), (CastMode.Quiet, "Character.Quiet") })
        {
            var button = new Button { Classes = { "tab" }, Content = Words.Get(word) };
            button.Click += (_, _) => model.Mode = mode;
            modes[mode] = button;
            bar.Children.Add(button);
        }
        var modeBar = new ScrollViewer { Content = bar, HorizontalScrollBarVisibility = ScrollBarVisibility.Hidden, VerticalScrollBarVisibility = ScrollBarVisibility.Disabled };
        DockPanel.SetDock(modeBar, Dock.Right);
        var head = new DockPanel { Margin = new Thickness(12, 6, 8, 6), HorizontalSpacing = 8, Children = { modeBar, seen } };
        var noLayersTold = Hint("Character.NoLayers");
        noLayersTold.IsVisible = true;
        noLayers = new StackPanel
        {
            VerticalAlignment = VerticalAlignment.Center,
            IsVisible = false,
            Children = { noLayersTold, Carried.Picker("Assets.Pick", Carried.Images, paths => model.ImportAsync(paths, CastList.Layers)) },
        };
        var board = new Border { CornerRadius = new CornerRadius(8), ClipToBounds = true, Margin = new Thickness(8, 0), Background = Checkers(), Child = new Panel { Children = { stage, noLayers } } };
        AutomationProperties.SetName(board, Words.Get("Character.Preview"));

        expressionsTab = Tab("Character.Expressions", () => ShowLayers(false));
        layersTab = Tab("Character.Layers", () => ShowLayers(true));
        expressionsBox = Dropping(expressions, CastList.Expressions);
        layersBox = Dropping(layers, CastList.Layers);
        var addPart = Rows.Small("Plus", Words.Get("Character.NewExpression"), () => _ = model.AddExpressionAsync());
        var addLayer = Rows.Small("Plus", Words.Get("Character.NewLayer"), () => _ = model.AddLayerAsync());
        lower = new Grid
        {
            RowDefinitions = new RowDefinitions("Auto,*"),
            ColumnDefinitions = new ColumnDefinitions("*,220"),
            Children =
            {
                new StackPanel { Orientation = Orientation.Horizontal, Margin = new Thickness(8, 6, 8, 2), Children = { expressionsTab, addPart } },
                new StackPanel { Orientation = Orientation.Horizontal, Margin = new Thickness(8, 6, 8, 2), Children = { layersTab, addLayer } },
                expressionsBox,
                layersBox,
            },
        };
        Grid.SetRow(expressionsBox, 1);
        Grid.SetRow(layersBox, 1);

        right = new Grid { RowDefinitions = new RowDefinitions("Auto,3*,2*") };
        Grid.SetRow(head, 0);
        var boardBox = Dropping(board, CastList.Layers);
        Grid.SetRow(boardBox, 1);
        Grid.SetRow(lower, 2);
        right.Children.AddRange([head, boardBox, lower]);
        var first = new Button { Classes = { "primary" }, Content = Words.Get("Character.New"), HorizontalAlignment = HorizontalAlignment.Center };
        first.Click += (_, _) => _ = model.AddCharacterAsync();
        var told = Hint("Character.Empty");
        told.IsVisible = true;
        empty = new StackPanel { HorizontalAlignment = HorizontalAlignment.Center, VerticalAlignment = VerticalAlignment.Center, Spacing = 8, Children = { told, first, Carried.Picker("Assets.Pick", Carried.Images, paths => model.ImportAsync(paths, CastList.Characters)) } };
        DockPanel.SetDock(notice, Dock.Bottom);
        DockPanel.SetDock(castBox, Dock.Top);
        var all = new DockPanel { Background = Brushes.Transparent, Children = { notice, castBox, right } };
        // Where nobody is yet, an image can be dropped anywhere.
        Content = new Panel { Children = { Dropping(new Panel { Children = { all, empty } }, CastList.Characters), above } };

        SizeChanged += (_, size) =>
        {
            Arrange(size.NewSize.Width, castBox);
            writing.Finish();
        };
        ContextRequested += OnContext;
        Arrange(Wide, castBox);
    }

    private static TextBlock Hint(string word) => new()
    {
        Text = Words.Get(word),
        Classes = { "quiet" },
        TextWrapping = TextWrapping.Wrap,
        TextAlignment = TextAlignment.Center,
        Margin = new Thickness(24),
        MaxWidth = 320,
        HorizontalAlignment = HorizontalAlignment.Center,
        VerticalAlignment = VerticalAlignment.Center,
        IsVisible = false,
        IsHitTestVisible = false,
    };

    private static Button Tab(string word, Action run)
    {
        var tab = new Button { Classes = { "tab" }, Content = Words.Get(word) };
        tab.Click += (_, _) => run();
        return tab;
    }

    /// <summary>What a picture program shows where nothing is.</summary>
    private static DrawingBrush Checkers()
    {
        var dark = new SolidColorBrush(Avalonia.Media.Colors.Gray, 0.14);
        return new DrawingBrush
        {
            TileMode = TileMode.Tile,
            DestinationRect = new RelativeRect(0, 0, 20, 20, RelativeUnit.Absolute),
            SourceRect = new RelativeRect(0, 0, 20, 20, RelativeUnit.Absolute),
            Drawing = new GeometryDrawing { Brush = dark, Geometry = Geometry.Parse("M0,0H10V10H0Z M10,10H20V20H10Z") },
        };
    }

    // --- Its lists ---

    private ListBox List(string name, CastList which, Func<Panel> panel)
    {
        var list = new ListBox { Name = which.ToString(), ItemsPanel = new FuncTemplate<Panel?>(panel), Background = Brushes.Transparent };
        AutomationProperties.SetName(list, Words.Get(name));
        ScrollViewer.SetHorizontalScrollBarVisibility(list, ScrollBarVisibility.Disabled);
        list.SelectionChanged += (_, _) =>
        {
            if (!filling && list.SelectedItem is { } chosen)
            {
                model.List = which;
                Choose(chosen);
            }
        };
        // Whoever comes back to what was selected all the time wants to see its values again.
        list.AddHandler(PointerReleasedEvent, (_, what) => Enter(what.Source), RoutingStrategies.Bubble, handledEventsToo: true);
        list.GotFocus += (_, _) => (model.List, held) = (which, list);
        list.AddHandler(KeyDownEvent, (_, pressed) =>
        {
            if (pressed is { Key: Key.Delete, KeyModifiers: KeyModifiers.None } && pressed.Source is ListBoxItem or ListBox)
            {
                pressed.Handled = true;
                model.Do("remove");
            }
        }, RoutingStrategies.Tunnel);
        void Enter(object? source)
        {
            if ((source as Visual)?.FindAncestorOfType<ListBoxItem>(includeSelf: true)?.DataContext is { } item && Equals(item, list.SelectedItem))
            {
                model.List = which;
                Choose(item);
            }
        }
        return list;
    }

    private void Choose(object item)
    {
        switch (item)
        {
            case CastTile tile when model.List == CastList.Characters:
                model.ChooseCharacter(tile.Id);
                break;
            case CastTile tile:
                model.ChooseExpression(tile.Id);
                break;
            case LayerTile layer:
                model.ChooseLayer(layer.At);
                break;
        }
    }

    private Control CharacterRow(CastTile tile)
    {
        var face = new CastView(model.FileOf, isLarge: false) { Width = 36, Height = 36 };
        face.Show(tile.Looks, Manner.Plain, speaks: false);
        var round = new Border { Width = 36, Height = 36, CornerRadius = new CornerRadius(8), ClipToBounds = true, Child = tile.Looks.Count > 0 ? face : new Icon { Kind = "Person", Size = 16, Opacity = 0.6 } };
        round[!Border.BackgroundProperty] = new DynamicResourceExtension("Rowl.LineThin");
        var name = new TextBlock { Text = tile.Name, TextTrimming = TextTrimming.CharacterEllipsis, MaxWidth = isWide ? double.PositiveInfinity : 110 };
        if (Core.Theme.Rgba.Parse(tile.Color) is { } color)
        {
            // Their name has this color in the game.
            round.BorderThickness = new Thickness(0, 0, 0, 2);
            round.BorderBrush = new SolidColorBrush(Avalonia.Media.Color.Parse(color.ToString()));
        }
        var words = new StackPanel { VerticalAlignment = VerticalAlignment.Center, Children = { name } };
        if (isWide)
        {
            words.Children.Add(new TextBlock { Text = tile.Detail, Classes = { "quiet" }, TextTrimming = TextTrimming.CharacterEllipsis });
        }
        DockPanel.SetDock(round, Dock.Left);
        var row = new DockPanel { HorizontalSpacing = 9, Background = Brushes.Transparent, Children = { round, words } };
        AutomationProperties.SetName(row, $"{tile.Name}, {tile.Detail}");
        ToolTip.SetTip(row, $"{tile.Name}\n{tile.Detail}");
        return row;
    }

    private DockPanel ExpressionTile(CastTile tile)
    {
        var name = new TextBlock { Text = tile.Name, FontSize = 12, TextTrimming = TextTrimming.CharacterEllipsis, HorizontalAlignment = HorizontalAlignment.Center, Margin = new Thickness(0, 4, 0, 0) };
        name.Classes.Set("quiet", tile.Id.Length == 0);
        DockPanel.SetDock(name, Dock.Bottom);
        var face = new CastView(model.FileOf, isLarge: false);
        face.Show(tile.Looks, Manner.Plain, speaks: false);
        var one = new DockPanel { Background = Brushes.Transparent, Children = { name, face } };
        AutomationProperties.SetName(one, tile.Name);
        ToolTip.SetTip(one, tile.Name);
        return one;
    }

    private DockPanel LayerRow(LayerTile tile)
    {
        // A black mouth is seen as well as a white eye.
        var thumb = new Border
        {
            Width = 34,
            Height = 34,
            CornerRadius = new CornerRadius(6),
            ClipToBounds = true,
            Background = tile.Image.Length > 0 ? new SolidColorBrush(Avalonia.Media.Colors.Gray, 0.55) : null,
            Child = new Thumb(tile.Image.Length > 0 ? model.FileOf(tile.Image) : null, tile.State == LayerState.Hidden ? "EyeOff" : "Image"),
        };
        DockPanel.SetDock(thumb, Dock.Left);
        var words = new StackPanel { VerticalAlignment = VerticalAlignment.Center, Children = { new TextBlock { Text = tile.Name, TextTrimming = TextTrimming.CharacterEllipsis } } };
        if (tile.Detail.Length > 0)
        {
            words.Children.Add(new TextBlock { Text = tile.Detail, Classes = { "quiet" }, TextTrimming = TextTrimming.CharacterEllipsis });
        }
        Button? more = null;
        more = Rows.Small("More", $"{tile.Name}: {Words.Get("Action.menu")}", () =>
        {
            model.List = CastList.Layers;
            model.ChooseLayer(tile.At);
            OfferMenu.Show(more!, model.Offers(), model.KeysOf);
        });
        DockPanel.SetDock(more, Dock.Right);
        var row = new DockPanel { HorizontalSpacing = 8, Background = Brushes.Transparent, Children = { thumb, more, words } };
        AutomationProperties.SetName(row, tile.Detail.Length > 0 ? $"{tile.Name}, {tile.Detail}" : tile.Name);
        return row;
    }

    /// <summary>Lets images be dropped on a part of the panel.</summary>
    private Panel Dropping(Control inside, CastList where)
    {
        var frame = new Border { Classes = { "drop" }, IsVisible = false, IsHitTestVisible = false };
        var box = new Panel { Background = Brushes.Transparent, Children = { inside, frame } };
        Carried.Accept(
            box, _ => true, tiles => tiles.All(tile => tile.Kind is "image" or "video"),
            (at, tiles) => { _ = model.UseAsync([.. tiles.Select(tile => tile.Asset)], where); },
            _ => paths => model.ImportAsync(paths, where),
            isOver => frame.IsVisible = isOver);
        return box;
    }

    // --- How it is arranged ---

    private void Arrange(double width, Control castBox)
    {
        var next = width >= Wide;
        if (next != isWide || double.IsNaN(castBox.Width) == next)
        {
            isWide = next;
            DockPanel.SetDock(castBox, isWide ? Dock.Left : Dock.Top);
            (castBox.Width, castBox.Height) = isWide ? (210d, double.NaN) : (double.NaN, 54d);
            characters.ItemsPanel = new FuncTemplate<Panel?>(() => new StackPanel { Orientation = isWide ? Orientation.Vertical : Orientation.Horizontal });
            ScrollViewer.SetHorizontalScrollBarVisibility(characters, isWide ? ScrollBarVisibility.Disabled : ScrollBarVisibility.Hidden);
            ScrollViewer.SetVerticalScrollBarVisibility(characters, isWide ? ScrollBarVisibility.Auto : ScrollBarVisibility.Disabled);
            filling = true;
            (characters.ItemsSource, characters.ItemsSource) = (null, model.Characters);
            filling = false;
            Show();
        }
        var beside = width - (isWide ? 210 : 0) >= Beside;
        lower.ColumnDefinitions = new ColumnDefinitions(beside ? "*,220" : "Auto,*");
        Grid.SetColumn(lower.Children[1], 1);
        foreach (var box in new[] { expressionsBox, layersBox })
        {
            Grid.SetColumn(box, beside && box == layersBox ? 1 : 0);
            Grid.SetColumnSpan(box, beside ? 1 : 2);
        }
        lower.Tag = beside;
        ShowLayers(showsLayers);
    }

    private void ShowLayers(bool isLayers)
    {
        showsLayers = isLayers;
        var beside = lower.Tag is true;
        (expressionsBox.IsVisible, layersBox.IsVisible) = (beside || !isLayers, beside || isLayers);
        // Beside each other they are only headings.
        expressionsTab.Classes.Set("front", !beside && !isLayers);
        layersTab.Classes.Set("front", !beside && isLayers);
        foreach (var tab in new[] { expressionsTab, layersTab })
        {
            (tab.Focusable, tab.IsHitTestVisible) = (!beside, !beside);
            AutomationProperties.SetItemStatus(tab, tab.Classes.Contains("front") ? Words.Get("Panel.Front") : null);
        }
    }

    protected override void OnAttachedToVisualTree(VisualTreeAttachmentEventArgs e)
    {
        base.OnAttachedToVisualTree(e);
        model.Changed += Show;
        model.PicturesChanged += OnPictures;
        model.PropertyChanged += OnModel;
        model.Asked += OnAsked;
        Show();
    }

    protected override void OnDetachedFromVisualTree(VisualTreeAttachmentEventArgs e)
    {
        base.OnDetachedFromVisualTree(e);
        model.Changed -= Show;
        model.PicturesChanged -= OnPictures;
        model.PropertyChanged -= OnModel;
        model.Asked -= OnAsked;
        writing.Finish();
    }

    private void OnModel(object? sender, System.ComponentModel.PropertyChangedEventArgs what)
    {
        if (what.PropertyName is nameof(model.Mode) or nameof(model.Notice) or nameof(model.IsBusy))
        {
            Show();
        }
    }

    private void OnPictures()
    {
        foreach (var one in this.GetVisualDescendants())
        {
            (one as CastView)?.Refresh();
            (one as Thumb)?.Refresh();
        }
    }

    private void Show()
    {
        filling = true;
        characters.SelectedItem = model.Characters.FirstOrDefault(tile => tile.Id == model.Current?.Id);
        expressions.SelectedItem = model.Expressions.FirstOrDefault(tile => tile.Id == model.Expression);
        layers.SelectedItem = model.Layers.FirstOrDefault(tile => tile.At == model.Layer);
        filling = false;
        if (held is { } list)
        {
            // A tile that changed is another control now, and the keys would go nowhere.
            Dispatcher.UIThread.Post(() => KeepFocus(list));
        }
        stage.Show(model.Seen, model.Manner, model.Mode == CastMode.Speaking);
        foreach (var (mode, button) in modes)
        {
            button.Classes.Set("front", mode == model.Mode);
        }
        (notice.Text, notice.IsVisible) = (model.IsBusy ? Words.Get("Assets.Busy") : model.Notice, model.IsBusy || model.Notice is not null);
        seen.Text = model.Current is not { } sheet ? "" : model.Expression.Length > 0 ? $"{sheet.Name} · {model.Expression}" : sheet.Name;
        empty.IsVisible = model.IsEmpty && model.IsSettled;
        cast.IsVisible = right.IsVisible = !model.IsEmpty;
        noLayers.IsVisible = model.Current is { LayerNames.Count: 0 };
    }

    private void KeepFocus(ListBox list)
    {
        if (writing.IsOpen || TopLevel.GetTopLevel(this)?.FocusManager is not { } manager)
        {
            return;
        }
        if (manager.GetFocusedElement() is null or TopLevel)
        {
            FocusChosen(list);
        }
        else if (!list.IsKeyboardFocusWithin && held == list)
        {
            // Somebody went on to something else.
            held = null;
        }
    }

    private static void FocusChosen(ListBox list)
    {
        list.UpdateLayout();
        if (list.SelectedItem is not { } item || list.ContainerFromItem(item)?.Focus() != true)
        {
            list.Focus();
        }
    }

    // --- What the panel is asked for ---

    private ListBox Here => model.List switch { CastList.Characters => characters, CastList.Expressions => expressions, _ => layers };

    private Rect? PlaceOfChosen()
    {
        var list = Here;
        if (list.SelectedItem is not { } item)
        {
            return null;
        }
        list.ScrollIntoView(item);
        list.UpdateLayout();
        return list.ContainerFromItem(item) is { } box && box.TranslatePoint(default, above) is { } corner ? new Rect(corner, box.Bounds.Size) : null;
    }

    private void OnContext(object? sender, ContextRequestedEventArgs what)
    {
        if (writing.IsOpen || what.Source is TextBox || model.IsEmpty)
        {
            return;
        }
        what.Handled = true;
        if ((what.Source as Visual)?.FindAncestorOfType<ListBoxItem>(includeSelf: true) is { DataContext: { } item } box && box.FindAncestorOfType<ListBox>() is { } list)
        {
            model.List = Enum.Parse<CastList>(list.Name!);
            Choose(item);
        }
        OfferMenu.Show(this, model.Offers(), model.KeysOf, what.TryGetPosition(this, out var at) ? at : PlaceOfChosen()?.Center ?? new Point(12, 12));
    }

    private void OnAsked(string what)
    {
        if (what == "menu")
        {
            OfferMenu.Show(this, model.Offers(), model.KeysOf, PlaceOfChosen()?.Center ?? new Point(12, 12));
            return;
        }
        // Whatever was being written is done, so that this is what is written now.
        writing.Finish();
        if (what != "rename" || model.NameToWrite is not { } name || model.Renaming() is not { } rename)
        {
            return;
        }
        if (model.List != CastList.Characters)
        {
            ShowLayers(model.List == CastList.Layers);
        }
        UpdateLayout();
        if (PlaceOfChosen() is not { } area)
        {
            return;
        }
        var list = Here;
        model.IsWriting = true;
        var isTile = model.List == CastList.Expressions;
        var width = isTile ? Math.Max(area.Width, 150) : Math.Max(area.Width - 52, 130);
        var place = isTile ? new Rect(area.Center.X - (width / 2), area.Bottom - 30, width, 28) : new Rect(area.X + 48, area.Y, width, area.Height);
        writing.Open(place, width, name, next => _ = rename(next), isHere =>
        {
            model.IsWriting = false;
            if (isHere)
            {
                FocusChosen(list);
            }
        });
    }
}
