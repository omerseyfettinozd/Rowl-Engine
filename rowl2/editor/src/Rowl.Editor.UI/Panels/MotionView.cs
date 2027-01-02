// SPDX-License-Identifier: FSL-1.1-MIT
using System.ComponentModel;
using Avalonia;
using Avalonia.Automation;
using Avalonia.Controls;
using Avalonia.Controls.Primitives;
using Avalonia.Input;
using Avalonia.Layout;
using Avalonia.Markup.Xaml.MarkupExtensions;
using Avalonia.Media;
using Rowl.Editor.Core;
using Rowl.Editor.Core.Motion;
using Rowl.Editor.Core.ViewModels;
using Rowl.Editor.UI.Theme;

namespace Rowl.Editor.UI.Panels;

/// <summary>The picture of a moment, the timeline of everything that moves, and the values of what is selected.</summary>
public sealed class MotionView : UserControl
{
    /// <summary>From here on the values have a column of their own.</summary>
    private const double Wide = 700;

    /// <summary>From here on there is room for the names of the rows.</summary>
    private const double Roomy = 460;

    private readonly MotionViewModel model;
    private readonly TimeScale scale = new();
    private readonly CopySceneView picture;
    private readonly PlayheadView playhead;
    private readonly StackPanel rows = new();
    private readonly Grid table;
    private readonly RulerView ruler;
    private readonly CurveView curve;
    private readonly Grid all;
    private readonly Control details;
    private readonly Control bar;
    private readonly Icon playIcon = new() { Kind = "Play", Size = 14 };
    private readonly Button play;
    private readonly Button addKey;
    private readonly Button before;
    private readonly ToggleButton loop;
    private readonly TextBlock beforeText = new() { TextTrimming = TextTrimming.CharacterEllipsis };
    private readonly TextBlock time = new() { Classes = { "quiet" }, VerticalAlignment = VerticalAlignment.Center, FontFeatures = [FontFeature.Parse("tnum")] };
    private readonly TextBlock title = new() { FontWeight = FontWeight.SemiBold, TextTrimming = TextTrimming.CharacterEllipsis, Margin = new Thickness(12, 10, 12, 4) };
    private readonly TextBlock hint = new() { Classes = { "quiet" }, Text = Words.Get("Motion.Hint"), TextWrapping = TextWrapping.Wrap, Margin = new Thickness(12, 10) };
    private readonly TextBlock notice = new() { Classes = { "quiet" }, TextWrapping = TextWrapping.Wrap, Margin = new Thickness(12, 6) };
    private readonly Dictionary<string, LaneView> lanes = [];
    private string shape = "";
    private bool? isWide;
    private bool isRoomy;

    public MotionView(MotionViewModel model, ILongTextHost longText)
    {
        (DataContext, this.model) = (model, model);
        AutomationProperties.SetLiveSetting(notice, AutomationLiveSetting.Polite);
        picture = new CopySceneView(model);
        ruler = new RulerView(model, scale);
        playhead = new PlayheadView(model, scale);

        // Time
        play = new Button { Classes = { "icon" }, Content = playIcon };
        play.Click += (_, _) => model.Toggle();
        var back = Rows.Small("Back", Words.Get("Motion.Before"), () => model.Step(-1));
        var next = Rows.Small("Chev", Words.Get("Motion.Next"), () => model.Step(1));
        loop = new ToggleButton { Classes = { "icon" }, Content = new Icon { Kind = "Loop", Size = 14 } };
        AutomationProperties.SetName(loop, Words.Get("Motion.Loop"));
        ToolTip.SetTip(loop, Words.Get("Motion.Loop"));
        loop.IsCheckedChanged += (_, _) => model.Loops = loop.IsChecked == true;
        before = new Button { Classes = { "ghost" }, Content = beforeText, MaxWidth = 240 };
        before.Click += (_, _) => OfferMenu.Show(before,
        [
            .. model.Ways.Select(way => new Offer(way.Id == model.Before ? "Check" : "", way.Name, "", () => model.ComeFrom(way.Id))),
            new Offer(model.Before is null ? "Check" : "", Words.Get("Motion.FromNothing"), "", () => model.ComeFrom(null)),
        ], model.KeysOf);
        addKey = new Button { Content = DeskView.Labelled("Plus", Words.Get("Motion.AddKey")) };
        AutomationProperties.SetName(addKey, Words.Get("Motion.AddKey"));
        addKey.Click += (_, _) => model.AddKey();
        var closer = Rows.Small("Plus", Words.Get("Motion.In"), () => scale.Zoom(1.5, scale.X(model.Time)));
        var further = Rows.Small("Minus", Words.Get("Motion.Out"), () => scale.Zoom(1 / 1.5, scale.X(model.Time)));
        var fit = Rows.Small("Fit", Words.Get("Motion.Fit"), scale.Fit);
        bar = new WrapPanel
        {
            Margin = new Thickness(10, 6),
            ItemSpacing = 4,
            LineSpacing = 4,
            Children = { play, back, next, loop, time, before, new StackPanel { Orientation = Orientation.Horizontal, Spacing = 2, Children = { further, closer, fit } }, addKey },
        };
        foreach (var one in ((WrapPanel)bar).Children)
        {
            one.VerticalAlignment = VerticalAlignment.Center;
        }

        // The rows
        table = new Grid { RowDefinitions = new RowDefinitions("Auto,*"), ColumnDefinitions = new ColumnDefinitions("188,*") };
        var scroll = new ScrollViewer { Content = rows, HorizontalScrollBarVisibility = ScrollBarVisibility.Disabled };
        Grid.SetColumn(ruler, 1);
        Grid.SetRow(scroll, 1);
        Grid.SetColumnSpan(scroll, 2);
        Grid.SetColumn(playhead, 1);
        Grid.SetRowSpan(playhead, 2);
        table.Children.AddRange([scroll, ruler, playhead]);
        ruler.SizeChanged += (_, _) => scale.Set(model.Length, ruler.Bounds.Width);

        // The values
        curve = new CurveView(model) { Margin = new Thickness(12, 6) };
        var fields = new StackPanel { Margin = new Thickness(6, 0, 6, 8) };
        Rows.Follow(model.Fields, fields, field => new FieldView(field, model.KeysOf, longText));
        details = new ScrollViewer { Content = new StackPanel { Children = { title, fields, curve, hint } }, HorizontalScrollBarVisibility = ScrollBarVisibility.Disabled };

        all = new Grid { Children = { picture, notice, bar, table, details } };
        notice.VerticalAlignment = VerticalAlignment.Top;
        Content = all;
        SizeChanged += (_, size) => Arrange(size.NewSize.Width >= Wide, size.NewSize.Width >= Roomy);
        Arrange(true, true);
        KeyDown += (_, pressed) =>
        {
            if (pressed is { Key: Key.Space, KeyModifiers: KeyModifiers.None } && pressed.Source is not (TextBox or Button or ComboBox))
            {
                pressed.Handled = true;
                model.Toggle();
            }
        };
    }

    private void Arrange(bool wide, bool roomy)
    {
        if (wide == isWide && roomy == isRoomy)
        {
            return;
        }
        (isWide, isRoomy) = (wide, roomy);
        all.RowDefinitions = new RowDefinitions(wide ? "5*,Auto,4*" : "3*,Auto,3*,2*");
        all.ColumnDefinitions = new ColumnDefinitions(wide ? "*,300" : "*");
        table.ColumnDefinitions = new ColumnDefinitions(roomy ? "188,*" : "112,*");
        Grid.SetRow(bar, 1);
        Grid.SetRow(table, 2);
        Grid.SetColumnSpan(table, wide ? 2 : 1);
        Grid.SetRow(details, wide ? 0 : 3);
        Grid.SetRowSpan(details, wide ? 2 : 1);
        Grid.SetColumn(details, wide ? 1 : 0);
        // The rows stay: somebody may be dragging in one.
        foreach (var row in rows.Children)
        {
            if (row is Grid grid)
            {
                grid.ColumnDefinitions[0].Width = table.ColumnDefinitions[0].Width;
            }
            else if (row is Border { Child: { } head })
            {
                head.Width = table.ColumnDefinitions[0].Width.Value - 8;
            }
        }
    }

    protected override void OnAttachedToVisualTree(VisualTreeAttachmentEventArgs e)
    {
        base.OnAttachedToVisualTree(e);
        model.PropertyChanged += OnChanged;
        model.Changed += Show;
        scale.Changed += playhead.InvalidateVisual;
        Show();
    }

    protected override void OnDetachedFromVisualTree(VisualTreeAttachmentEventArgs e)
    {
        base.OnDetachedFromVisualTree(e);
        model.PropertyChanged -= OnChanged;
        model.Changed -= Show;
        scale.Changed -= playhead.InvalidateVisual;
        // Nobody sees it now.
        model.Pause();
        model.Resize(0, 0);
    }

    private void OnChanged(object? sender, PropertyChangedEventArgs what)
    {
        switch (what.PropertyName)
        {
            case nameof(model.Time):
                ShowTime();
                break;
            case nameof(model.Length):
                scale.Set(model.Length, ruler.Bounds.Width);
                ShowTime();
                break;
            case nameof(model.IsPlaying) or nameof(model.Loops) or nameof(model.Before) or nameof(model.Ways) or nameof(model.Notice) or nameof(model.Title):
                ShowBar();
                break;
        }
    }

    private void ShowTime()
    {
        if (model.IsPlaying)
        {
            scale.Follow(model.Time);
        }
        time.Text = Words.Get("Motion.Time", TimeControl.Seconds(model.Time), TimeControl.Seconds(model.Length));
        AutomationProperties.SetItemStatus(ruler, time.Text);
        playhead.InvalidateVisual();
    }

    private void ShowBar()
    {
        var word = Words.Get(model.IsPlaying ? "Motion.Pause" : "Motion.Play");
        playIcon.Kind = model.IsPlaying ? "Pause" : "Play";
        AutomationProperties.SetName(play, word);
        ToolTip.SetTip(play, word);
        loop.IsChecked = model.Loops;
        beforeText.Text = Words.Get("Motion.From", model.Ways.Where(way => way.Id == model.Before).Select(way => way.Name).FirstOrDefault(Words.Get("Motion.FromNothing")));
        AutomationProperties.SetName(before, beforeText.Text);
        (notice.Text, notice.IsVisible) = (model.Notice, model.Notice is not null);
        (title.Text, title.IsVisible) = (model.Title, model.Title.Length > 0);
        hint.IsVisible = model.Title.Length == 0;
        bar.IsEnabled = model.HasScene;
    }

    private void Show()
    {
        // The same rows stay, so that nobody loses the key they are dragging.
        var now = string.Join('\n', model.Groups.Select(group => $"{group.Object} {group.Name} {string.Join(' ', group.Lanes.Select(lane => lane.Id + lane.Kind + lane.Channel))}"));
        if (now != shape && !lanes.Values.Any(one => one.IsPressed))
        {
            shape = now;
            var focused = lanes.FirstOrDefault(one => one.Value.IsFocused).Key;
            rows.Children.Clear();
            lanes.Clear();
            foreach (var group in model.Groups)
            {
                rows.Children.Add(Head(group));
                rows.Children.AddRange(group.Lanes.Select(lane => Row(group, lane)));
            }
            if (focused is not null && lanes.TryGetValue(focused, out var again))
            {
                again.Focus();
            }
        }
        foreach (var group in model.Groups)
        {
            foreach (var lane in group.Lanes)
            {
                lanes.GetValueOrDefault(lane.Id)?.Show(group, lane);
            }
        }
        curve.Show(model.Easing);
        addKey.IsEnabled = model.Find(model.Lane)?.IsTrack == true;
        ShowBar();
        ShowTime();
    }

    private Border Head(MotionGroup group)
    {
        var name = MotionViewModel.NameOf(group);
        var select = new Button
        {
            Classes = { "row" },
            Content = new DockPanel
            {
                HorizontalSpacing = 7,
                Children = { new Icon { Kind = group.Object is null ? "Stage" : "Layers", Size = 13 }, new TextBlock { Text = name, FontWeight = FontWeight.SemiBold, TextTrimming = TextTrimming.CharacterEllipsis } },
            },
        };
        AutomationProperties.SetName(select, name);
        select.Click += (_, _) => model.SelectGroup(group);
        Button? add = null;
        // What is there may be another one by the time somebody clicks.
        add = Rows.Small("Plus", $"{name}: {Words.Get("Motion.Add")}", () => OfferMenu.Show(add!, model.Offers(model.Groups.FirstOrDefault(one => one.Object == group.Object) ?? group), model.KeysOf));
        DockPanel.SetDock(add, Dock.Right);
        var head = new Border { Padding = new Thickness(4, 1), BorderThickness = new Thickness(0, 0, 0, 1) };
        head[!Border.BorderBrushProperty] = new DynamicResourceExtension("Rowl.LineThin");
        head[!Border.BackgroundProperty] = new DynamicResourceExtension("Rowl.Panel");
        // The add button stands beside the name and not at the other end of a wide panel.
        head.Child = new DockPanel { Width = table.ColumnDefinitions[0].Width.Value - 8, HorizontalAlignment = HorizontalAlignment.Left, Children = { add, select } };
        return head;
    }

    private Grid Row(MotionGroup group, Lane lane)
    {
        var name = MotionViewModel.NameOf(lane);
        var view = new LaneView(model, scale, group, lane);
        lanes[lane.Id] = view;
        // Other rows may have been left out while somebody dragged a key.
        view.Released += Show;
        var label = new Button { Classes = { "row" }, Content = new TextBlock { Text = name, TextTrimming = TextTrimming.CharacterEllipsis }, Margin = new Thickness(18, 0, 2, 0), VerticalAlignment = VerticalAlignment.Center };
        AutomationProperties.SetName(label, $"{MotionViewModel.NameOf(group)}: {name}");
        ToolTip.SetTip(label, name);
        label.Click += (_, _) =>
        {
            model.Select(lane.Id);
            view.Focus();
        };
        Grid.SetColumn(view, 1);
        return new Grid { ColumnDefinitions = new ColumnDefinitions(FormattableString.Invariant($"{table.ColumnDefinitions[0].Width.Value},*")), Children = { label, view } };
    }
}
