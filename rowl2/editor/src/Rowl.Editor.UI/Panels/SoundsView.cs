// SPDX-License-Identifier: FSL-1.1-MIT
using System.ComponentModel;
using System.Globalization;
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
using Rowl.Editor.Core;
using Rowl.Editor.Core.Sound;
using Rowl.Editor.Core.ViewModels;
using Rowl.Editor.UI.Theme;

namespace Rowl.Editor.UI.Panels;

/// <summary>The sounds of the project, the one that is chosen, and the mixer of the game.</summary>
public sealed class SoundsView : UserControl
{
    /// <summary>From here on the files have a column of their own.</summary>
    private const double Wide = 600;

    private const double Column = 210;

    /// <summary>A fader that is shorter cannot be set well.</summary>
    private const double LeastStrip = 210;

    private readonly SoundsViewModel model;
    private readonly ListBox files = new() { Name = "Files", Background = Brushes.Transparent };
    private readonly DockPanel left;
    private readonly DockPanel player;
    private readonly DockPanel mixer;
    private readonly StackPanel tabs;
    private readonly Button filesTab;
    private readonly Button mixerTab;
    private readonly Grid all;
    private readonly Control empty;
    private readonly WaveView wave = new();
    private readonly MeterView meter = new() { Name = "FileMeter" };
    private readonly HearButton hear;
    private readonly TextBlock name = new() { FontWeight = FontWeight.SemiBold, TextTrimming = TextTrimming.CharacterEllipsis };
    private readonly TextBlock about = new() { Classes = { "quiet" }, TextTrimming = TextTrimming.CharacterEllipsis };
    private readonly TextBlock time = new() { Classes = { "quiet" }, VerticalAlignment = VerticalAlignment.Center, FontFeatures = [FontFeature.Parse("tnum")] };
    private readonly TextBlock broken = new() { Classes = { "mistake" }, Text = Words.Get("Sound.Broken"), TextWrapping = TextWrapping.Wrap, Margin = new Thickness(10), VerticalAlignment = VerticalAlignment.Center };
    private readonly ToggleButton loop;
    private readonly Button filter;
    private readonly Button scene;
    private readonly Icon sceneIcon = new() { Kind = "Play", Size = 13 };
    private readonly TextBlock sceneText = new();
    private readonly TextBlock notice = new() { Classes = { "mistake" }, TextWrapping = TextWrapping.Wrap, Margin = new Thickness(12, 4) };
    private readonly TextBlock speakers = new() { Classes = { "quiet" }, TextTrimming = TextTrimming.CharacterEllipsis, VerticalAlignment = VerticalAlignment.Center };
    private readonly List<(Strip Strip, MeterView Meter, TextBlock Peak)> strips = [];

    /// <summary>The bars still fall when nobody plays anything any more.</summary>
    private readonly DispatcherTimer falling = new() { Interval = TimeSpan.FromMilliseconds(33) };
    private bool isWide;
    private bool showsMixer;
    private bool filling;

    public SoundsView(SoundsViewModel model)
    {
        (DataContext, this.model) = (model, model);
        AutomationProperties.SetLiveSetting(notice, AutomationLiveSetting.Polite);

        // The files
        var query = new TextBox { PlaceholderText = Words.Get("Sound.Search") };
        AutomationProperties.SetName(query, Words.Get("Sound.Search"));
        query.TextChanged += (_, _) => model.Query = query.Text ?? "";
        var add = Carried.Picker("Assets.Import", Carried.Audio, model.ImportAsync);
        add.Classes.Add("icon");
        add.Content = new Icon { Kind = "Plus", Size = 14 };
        AutomationProperties.SetName(add, Words.Get("Assets.Import"));
        ToolTip.SetTip(add, Words.Get("Assets.Import"));
        DockPanel.SetDock(add, Dock.Right);
        var search = new DockPanel { HorizontalSpacing = 4, Margin = new Thickness(8, 8, 8, 4), Children = { add, query } };
        DockPanel.SetDock(search, Dock.Top);
        AutomationProperties.SetName(files, Words.Get("Sound.Files"));
        ScrollViewer.SetHorizontalScrollBarVisibility(files, ScrollBarVisibility.Disabled);
        files.ItemTemplate = new FuncDataTemplate<SoundTile>((tile, _) => tile is null ? new Panel() : Row(tile));
        files.ItemsSource = model.Files;
        files.SelectionChanged += (_, _) =>
        {
            if (!filling && files.SelectedItem is SoundTile tile)
            {
                model.Choose(tile.Asset);
            }
        };
        files.DoubleTapped += (_, _) => model.Toggle();
        files.AddHandler(KeyDownEvent, (_, pressed) =>
        {
            if (pressed is { Key: Key.Space or Key.Enter, KeyModifiers: KeyModifiers.None } && pressed.Source is not Button)
            {
                pressed.Handled = true;
                model.Toggle();
            }
        }, RoutingStrategies.Tunnel);
        left = new DockPanel { Children = { search, files } };

        // The one that is chosen
        hear = new HearButton(() => model.Current is { } file ? (model.Room, file.Asset) : null);
        loop = new ToggleButton { Classes = { "icon" }, Content = new Icon { Kind = "Loop", Size = 14 } };
        Call(loop, "Sound.Loop");
        loop.IsCheckedChanged += (_, _) => model.Room.Loops = loop.IsChecked == true;
        filter = new Button { Classes = { "ghost" } };
        filter.Click += (_, _) => OfferMenu.Show(filter, [.. SoundRoom.Filters.Select(one => new Offer(
            model.Room.Filter == one ? "Check" : "", Words.Get($"Sound.Filter.{one}"), "", () => model.Room.Filter = one))], _ => "");
        var tools = new StackPanel { Orientation = Orientation.Horizontal, Spacing = 4, Children = { time, loop, filter } };
        DockPanel.SetDock(tools, Dock.Right);
        DockPanel.SetDock(hear, Dock.Left);
        var head = new DockPanel
        {
            HorizontalSpacing = 8,
            Margin = new Thickness(0, 0, 0, 6),
            Children = { hear, tools, new StackPanel { VerticalAlignment = VerticalAlignment.Center, Children = { name, about } } },
        };
        DockPanel.SetDock(head, Dock.Top);
        DockPanel.SetDock(meter, Dock.Right);
        wave.Chosen += model.GoTo;
        player = new DockPanel { Margin = new Thickness(12, 8), HorizontalSpacing = 8, Children = { head, meter, new Panel { Children = { wave, broken } } } };

        // The mixer
        scene = new Button { Content = new StackPanel { Orientation = Orientation.Horizontal, Spacing = 6, Children = { sceneIcon, sceneText } } };
        scene.Click += (_, _) => model.ToggleScene();
        DockPanel.SetDock(scene, Dock.Left);
        var bar = new DockPanel { HorizontalSpacing = 10, Margin = new Thickness(12, 8, 12, 4), Children = { scene, speakers } };
        DockPanel.SetDock(bar, Dock.Top);
        var desk = new StackPanel { Orientation = Orientation.Horizontal, Margin = new Thickness(8, 0) };
        desk.Children.AddRange(model.Strips.Select(StripOf));
        var duck = new WrapPanel { ItemSpacing = 16, LineSpacing = 6 };
        duck.Children.AddRange(model.Duck.Select(DuckOf));
        var below = new StackPanel
        {
            Spacing = 6,
            Margin = new Thickness(12, 10),
            Children = { duck, new TextBlock { Classes = { "quiet" }, Text = Words.Get("Sound.Start"), TextWrapping = TextWrapping.Wrap } },
        };
        var sideways = new ScrollViewer { Content = desk, HorizontalScrollBarVisibility = ScrollBarVisibility.Auto, VerticalScrollBarVisibility = ScrollBarVisibility.Disabled };
        var down = new ScrollViewer { Content = new StackPanel { Children = { sideways, below } }, HorizontalScrollBarVisibility = ScrollBarVisibility.Disabled };
        void Stretch() => desk.Height = Math.Clamp(down.Bounds.Height - below.Bounds.Height - below.Margin.Top - below.Margin.Bottom, LeastStrip, 420);
        down.SizeChanged += (_, _) => Stretch();
        below.SizeChanged += (_, _) => Stretch();
        mixer = new DockPanel { Children = { bar, down } };

        filesTab = Tab("Sound.Files", () => ShowMixer(false));
        mixerTab = Tab("Sound.Mixer", () => ShowMixer(true));
        tabs = new StackPanel { Orientation = Orientation.Horizontal, Margin = new Thickness(8, 0), Children = { filesTab, mixerTab } };

        all = new Grid { RowDefinitions = new RowDefinitions("Auto,Auto,*"), Children = { player, tabs, left, mixer } };
        Grid.SetRow(tabs, 1);
        Grid.SetRow(mixer, 2);
        empty = new StackPanel
        {
            Margin = new Thickness(16),
            Spacing = 12,
            VerticalAlignment = VerticalAlignment.Center,
            Children =
            {
                new TextBlock { Text = Words.Get("Sound.Empty"), Classes = { "quiet" }, TextWrapping = TextWrapping.Wrap, TextAlignment = TextAlignment.Center },
                Carried.Picker("Assets.Pick", Carried.Audio, model.ImportAsync),
            },
        };
        left.Children.Insert(1, empty);
        DockPanel.SetDock(empty, Dock.Top);
        DockPanel.SetDock(notice, Dock.Bottom);
        var frame = new Border { Classes = { "drop" }, IsVisible = false, IsHitTestVisible = false };
        var ground = new Panel { Background = Brushes.Transparent, Children = { new DockPanel { Children = { notice, all } }, frame } };
        Carried.Accept(
            ground, _ => true, tiles => tiles is [{ Kind: "audio" }], (_, tiles) => model.Choose(tiles[0].Asset),
            _ => model.ImportAsync, isOver => frame.IsVisible = isOver);
        Content = ground;
        SizeChanged += (_, size) => Arrange(size.NewSize.Width);
        Arrange(Wide);
        meter.Cleared += Measure;
        falling.Tick += (_, _) => Measure();
    }

    private static Button Tab(string word, Action run)
    {
        var tab = new Button { Classes = { "tab" }, Content = Words.Get(word) };
        tab.Click += (_, _) => run();
        return tab;
    }

    private static void Call(Control control, string word, string of = "")
    {
        AutomationProperties.SetName(control, of.Length > 0 ? $"{of}: {Words.Get(word)}" : Words.Get(word));
        ToolTip.SetTip(control, Words.Get(word));
    }

    private static DockPanel Row(SoundTile tile)
    {
        var icon = new Icon { Kind = "Sound", Size = 14, Opacity = 0.7 };
        DockPanel.SetDock(icon, Dock.Left);
        var words = new StackPanel { VerticalAlignment = VerticalAlignment.Center, Children = { new TextBlock { Text = tile.Name, TextTrimming = TextTrimming.CharacterEllipsis } } };
        var row = new DockPanel { HorizontalSpacing = 8, Background = Brushes.Transparent, Children = { icon, words } };
        AutomationProperties.SetName(row, tile.Name);
        ToolTip.SetTip(row, tile.Asset["asset:".Length..]);
        return row;
    }

    // --- The mixer ---

    /// <summary>A slider that is heard while it moves and written once somebody lets it go.</summary>
    private static Slider SliderOf(GameNumber number, Orientation orientation)
    {
        var slider = new Slider { Orientation = orientation, Maximum = number.Most, SmallChange = number.Most / 100, LargeChange = number.Most / 10, Value = number.Value };
        AutomationProperties.SetName(slider, number.Name);
        var (showing, isHeld) = (false, false);
        slider.PropertyChanged += (_, what) =>
        {
            if (what.Property == RangeBase.ValueProperty && !showing)
            {
                number.Move(slider.Value);
                if (!isHeld)
                {
                    number.Leave();
                }
            }
        };
        void Leave()
        {
            isHeld = false;
            number.Leave();
        }
        slider.AddHandler(PointerPressedEvent, (_, _) => isHeld = true, RoutingStrategies.Tunnel);
        slider.AddHandler(PointerReleasedEvent, (_, _) => Leave(), RoutingStrategies.Bubble, handledEventsToo: true);
        slider.AddHandler(KeyDownEvent, (_, _) => isHeld = true, RoutingStrategies.Tunnel);
        slider.AddHandler(KeyUpEvent, (_, _) => Leave(), RoutingStrategies.Bubble, handledEventsToo: true);
        slider.LostFocus += (_, _) => Leave();
        slider.DetachedFromVisualTree += (_, _) => Leave();
        slider.DoubleTapped += (_, _) => number.Clear();
        slider.ContextRequested += (_, what) =>
        {
            what.Handled = true;
            OfferMenu.Show(slider, [new Offer("Rotate", Words.Get("Sound.Usual"), "", number.Clear)], _ => "");
        };
        number.PropertyChanged += (_, what) =>
        {
            if (what.PropertyName == nameof(number.Value) && slider.Value != number.Value)
            {
                showing = true;
                slider.Value = number.Value;
                showing = false;
            }
        };
        return slider;
    }

    private static TextBlock ValueOf(GameNumber number)
    {
        var text = new TextBlock { Classes = { "quiet" }, HorizontalAlignment = HorizontalAlignment.Center, FontFeatures = [FontFeature.Parse("tnum")] };
        void Show() => text.Text = number.Most > 1
            ? Words.Get("Sound.Seconds", number.Value.ToString("0.00", CultureInfo.CurrentCulture))
            : number.Value.ToString("P0", CultureInfo.CurrentCulture);
        number.PropertyChanged += (_, _) => Show();
        Show();
        return text;
    }

    private Border StripOf(Strip strip)
    {
        var isLast = strip.Channel == SoundRoom.Everything;
        var title = new TextBlock { Text = strip.Name, FontSize = 12, FontWeight = isLast ? FontWeight.SemiBold : FontWeight.Normal, TextTrimming = TextTrimming.CharacterEllipsis, HorizontalAlignment = HorizontalAlignment.Center };
        ToggleButton Switch(string icon, string word, Func<bool> get, Action<bool> set)
        {
            var button = new ToggleButton { Classes = { "icon" }, Content = new Icon { Kind = icon, Size = 14 }, IsChecked = get() };
            Call(button, word, strip.Name);
            button.IsCheckedChanged += (_, _) => set(button.IsChecked == true);
            return button;
        }
        var switches = new StackPanel
        {
            Orientation = Orientation.Horizontal,
            Spacing = 2,
            HorizontalAlignment = HorizontalAlignment.Center,
            Children = { Switch("Mute", "Sound.Mute", () => strip.IsMuted, on => strip.IsMuted = on) },
        };
        if (!isLast)
        {
            switches.Children.Add(Switch("Headphones", "Sound.Alone", () => strip.IsAlone, on => strip.IsAlone = on));
        }
        var loud = new MeterView();
        var peak = new TextBlock { Classes = { "quiet" }, FontSize = 11, HorizontalAlignment = HorizontalAlignment.Center, FontFeatures = [FontFeature.Parse("tnum")] };
        loud.Cleared += Measure;
        strips.Add((strip, loud, peak));
        var value = ValueOf(strip.Volume);
        DockPanel.SetDock(title, Dock.Top);
        DockPanel.SetDock(peak, Dock.Top);
        DockPanel.SetDock(switches, Dock.Bottom);
        DockPanel.SetDock(value, Dock.Bottom);
        var middle = new StackPanel
        {
            Orientation = Orientation.Horizontal,
            Spacing = 4,
            Margin = new Thickness(0, 4),
            HorizontalAlignment = HorizontalAlignment.Center,
            Children = { SliderOf(strip.Volume, Orientation.Vertical), loud },
        };
        var border = new Border
        {
            Width = 76,
            Padding = new Thickness(4, 6),
            BorderThickness = new Thickness(isLast ? 1 : 0, 0, 0, 0),
            Child = new DockPanel { Children = { title, peak, switches, value, middle } },
        };
        border[!Border.BorderBrushProperty] = new DynamicResourceExtension("Rowl.Line");
        return border;
    }

    private static StackPanel DuckOf(GameNumber number)
    {
        var value = ValueOf(number);
        DockPanel.SetDock(value, Dock.Right);
        return new StackPanel
        {
            Width = 170,
            Children = { new DockPanel { Children = { value, new TextBlock { Text = number.Name, FontSize = 12, TextTrimming = TextTrimming.CharacterEllipsis } } }, SliderOf(number, Orientation.Horizontal) },
        };
    }

    // --- How it is arranged ---

    private void Arrange(double width)
    {
        isWide = width >= Wide;
        all.ColumnDefinitions = new ColumnDefinitions(isWide ? FormattableString.Invariant($"{Column},*") : "*");
        foreach (var part in new Control[] { player, tabs, mixer })
        {
            Grid.SetColumn(part, isWide ? 1 : 0);
        }
        Grid.SetRow(left, isWide ? 0 : 2);
        Grid.SetRowSpan(left, isWide ? 3 : 1);
        ShowMixer(showsMixer);
    }

    private void ShowMixer(bool isMixer)
    {
        showsMixer = isMixer;
        (tabs.IsVisible, left.IsVisible, mixer.IsVisible) = (!isWide, isWide || !isMixer, isWide || isMixer);
        foreach (var (tab, isFront) in new[] { (filesTab, !isMixer), (mixerTab, isMixer) })
        {
            tab.Classes.Set("front", isFront);
            AutomationProperties.SetItemStatus(tab, isFront ? Words.Get("Panel.Front") : null);
        }
    }

    protected override void OnAttachedToVisualTree(VisualTreeAttachmentEventArgs e)
    {
        base.OnAttachedToVisualTree(e);
        model.PropertyChanged += OnChanged;
        model.Room.PropertyChanged += OnChanged;
        model.Room.Heard += OnHeard;
        model.Files.CollectionChanged += OnFiles;
        Show();
        OnHeard();
    }

    protected override void OnDetachedFromVisualTree(VisualTreeAttachmentEventArgs e)
    {
        base.OnDetachedFromVisualTree(e);
        model.PropertyChanged -= OnChanged;
        model.Room.PropertyChanged -= OnChanged;
        model.Room.Heard -= OnHeard;
        model.Files.CollectionChanged -= OnFiles;
        falling.Stop();
    }

    private void OnChanged(object? sender, PropertyChangedEventArgs what)
    {
        if (what.PropertyName == nameof(SoundRoom.Scene) && model.Room.Scene is not null)
        {
            // What was too loud the last time may be right now. The keyboard gets rid of it this way too.
            strips.ForEach(one => one.Meter.Clear());
        }
        else if (what.PropertyName == nameof(SoundRoom.IsPlaying) && model.Room.IsPlaying)
        {
            meter.Clear();
        }
        Show();
    }

    private void OnFiles(object? sender, System.Collections.Specialized.NotifyCollectionChangedEventArgs what) => ShowChosen();

    private void ShowChosen()
    {
        filling = true;
        files.SelectedItem = model.Files.FirstOrDefault(one => one.Asset == model.Current?.Asset);
        filling = false;
    }

    private void Show()
    {
        var room = model.Room;
        ShowChosen();
        player.IsVisible = model.Current is not null;
        name.Text = model.Current?.Name;
        about.Text = model.Wave is { } sound
            ? $"{Words.Get("Sound.Peak", SoundWords.Decibels(Level.Decibels(sound.Peak)))} · {Words.Get("Sound.Mean", SoundWords.Decibels(Level.Decibels(sound.Mean)))} · {Words.Get("Sound.Uses", model.Current?.Uses ?? 0)}"
            : "";
        wave.Wave = model.Wave;
        broken.IsVisible = model.IsBroken;
        hear.Refresh();
        loop.IsChecked = room.Loops;
        filter.Content = room.Filter == "none" ? Words.Get("Sound.Filter") : Words.Get($"Sound.Filter.{room.Filter}");
        AutomationProperties.SetName(filter, $"{Words.Get("Sound.Filter")}: {Words.Get($"Sound.Filter.{room.Filter}")}");
        var isHeard = room.Scene is not null;
        (sceneIcon.Kind, sceneText.Text) = (isHeard ? "Stop" : "Play", Words.Get(isHeard ? "Sound.StopScene" : "Sound.PlayScene"));
        AutomationProperties.SetName(scene, sceneText.Text);
        scene.IsEnabled = isHeard || model.CanHearScene;
        speakers.Text = room.IsLate ? Words.Get("Sound.Late") : room.Speakers;
        ToolTip.SetTip(speakers, speakers.Text is { Length: > 0 } tip ? tip : null);
        var told = model.IsBusy ? Words.Get("Assets.Busy") : model.Notice ?? room.Notice ?? (room.IsSilent ? Words.Get("Sound.NoSpeakers") : null);
        (notice.Text, notice.IsVisible) = (told, told is not null);
        empty.IsVisible = model.IsEmpty && model.IsSettled;
        ShowTime();
    }

    private void ShowTime()
    {
        var (room, seconds) = (model.Room, model.Wave?.Seconds ?? 0);
        var at = room.Asset == model.Current?.Asset ? room.Seconds : 0;
        wave.At = seconds > 0 ? Math.Clamp(at / seconds, 0, 1) : 0;
        time.Text = seconds > 0 ? $"{SoundWords.Time(at)} / {SoundWords.Time(seconds)}" : "";
    }

    private void OnHeard()
    {
        ShowTime();
        Measure();
        falling.Stop();
        falling.IsEnabled = !meter.IsStill || strips.Any(one => !one.Meter.IsStill);
    }

    private void Measure()
    {
        meter.Push(model.Room.File);
        ToolTip.SetTip(meter, TipOf(meter));
        foreach (var (strip, loud, peak) in strips)
        {
            loud.Push(model.Room.Of(strip.Channel));
            peak.Text = loud.IsStill ? "–" : SoundWords.Decibels(loud.Highest);
            peak.Classes.Set("mistake", loud.IsClipped);
            peak.Classes.Set("quiet", !loud.IsClipped);
            var tip = TipOf(loud);
            ToolTip.SetTip(loud, tip);
            AutomationProperties.SetHelpText(peak, loud.IsClipped ? tip : null);
        }
        falling.IsEnabled = falling.IsEnabled && (!meter.IsStill || strips.Any(one => !one.Meter.IsStill));
    }

    private static string TipOf(MeterView meter) =>
        $"{Words.Get("Sound.Peak", SoundWords.Decibels(meter.Highest))}\n{Words.Get("Sound.Mean", SoundWords.Decibels(meter.Mean))}"
        + (meter.IsClipped ? $"\n{Words.Get("Sound.TooLoud")}" : "");
}
