// SPDX-License-Identifier: FSL-1.1-MIT
using System.ComponentModel;
using System.Globalization;
using Avalonia;
using Avalonia.Automation;
using Avalonia.Controls;
using Avalonia.Controls.Primitives;
using Avalonia.Input;
using Avalonia.Layout;
using Avalonia.Markup.Xaml.MarkupExtensions;
using Avalonia.Media;
using Avalonia.Threading;
using Rowl.Editor.Core;
using Rowl.Editor.Core.Services;
using Rowl.Editor.Core.ViewModels;
using Rowl.Editor.UI.Theme;

namespace Rowl.Editor.UI.Panels;

/// <summary>The game, what it is doing, and everything to hold it, to go on and to look into it.</summary>
public sealed class GameView : UserControl
{
    /// <summary>With less room what is watched is below the game.</summary>
    private const double Wide = 640;

    /// <summary>In a smaller panel the game needs the room, unless the author wants to watch. Nobody has to look at an empty list either.</summary>
    private const double High = 440;

    private readonly GameViewModel model;
    private readonly GameSurface surface;
    private bool wasStarting;
    private readonly Button start = new() { Name = "GameStart", Classes = { "primary" } };
    private readonly Button starts;
    private readonly Button pause;
    private readonly Icon pauseIcon = new() { Size = 14 };
    private readonly Button step;
    private readonly Button back;
    private readonly Button stop;
    private readonly Button speed = new() { Classes = { "tab" } };
    private readonly Button shape;
    private readonly Button mute;
    private readonly Icon muteIcon = new() { Size = 14 };
    private readonly Button language;
    private readonly ToggleButton watch = new() { Classes = { "tab" }, Content = new Icon { Kind = "Var", Size = 14 } };
    private readonly TextBlock notice = new() { Classes = { "mistake" }, TextWrapping = TextWrapping.Wrap, Margin = new Thickness(12, 4) };
    private readonly TextBlock stale = new() { Classes = { "warning" }, TextWrapping = TextWrapping.Wrap, Margin = new Thickness(12, 4) };
    private readonly TextBlock danger = new() { Classes = { "warning" }, TextWrapping = TextWrapping.Wrap, Margin = new Thickness(12, 4) };
    private readonly TextBlock empty = new()
    {
        Classes = { "second" },
        IsHitTestVisible = false,
        TextWrapping = TextWrapping.Wrap,
        TextAlignment = TextAlignment.Center,
        HorizontalAlignment = HorizontalAlignment.Center,
        VerticalAlignment = VerticalAlignment.Center,
        Margin = new Thickness(24),
        MaxWidth = 360,
    };
    private readonly TextBlock where = new() { Classes = { "heading" }, TextTrimming = TextTrimming.CharacterEllipsis, VerticalAlignment = VerticalAlignment.Center };
    private readonly TextBlock says = new() { Classes = { "quiet" }, TextTrimming = TextTrimming.CharacterEllipsis, VerticalAlignment = VerticalAlignment.Center };
    private readonly TextBlock still = new() { Classes = { "warning" }, VerticalAlignment = VerticalAlignment.Center };
    private readonly Border foot;
    private readonly Border side;
    private readonly StackPanel options = new() { Spacing = 4 };
    private readonly StackPanel optionPart;
    private readonly StackPanel variables = new() { Spacing = 2 };
    private readonly TextBlock noVariables = new() { Classes = { "quiet" }, Text = Words.Get("Game.NoVariables"), TextWrapping = TextWrapping.Wrap };
    private IReadOnlyList<ShownOption>? shownOptions;
    private bool? watches;

    public GameView(GameViewModel model)
    {
        (DataContext, this.model) = (model, model);
        surface = new GameSurface(model.Room);
        start.Content = DeskView.Labelled("Play", Words.Get("Game.FromHere"));
        start.Click += (_, _) =>
        {
            _ = model.StartHereAsync();
        };
        starts = Rows.Small("Down", Words.Get("Game.Starts"), () => OfferMenu.Show(starts!, model.Starts(), model.KeysOf));
        pause = Rows.Small("Pause", Words.Get("Game.Pause"), model.Room.TogglePause);
        pause.Content = pauseIcon;
        back = Rows.Small("Up", Words.Get("Action.play-back"), model.Room.Back);
        step = Rows.Small("Down", Words.Get("Action.play-step"), model.Room.Step);
        stop = Rows.Small("Stop", Words.Get("Action.play-stop"), () =>
        {
            model.Room.Stop();
            start.Focus();
        });
        speed.Click += (_, _) => OfferMenu.Show(speed, [.. GameViewModel.Speeds.Select(times =>
            new Offer(times == model.Room.Speed ? "Check" : "", Times(times), "", () => model.Room.SetSpeed(times)))], model.KeysOf);
        shape = Rows.Small("Phone", Words.Get("Game.Shape"), () => OfferMenu.Show(shape!, [.. GameViewModel.Shapes.Select(one =>
            new Offer(one.Key == model.ShapeKey ? "Check" : "", Words.Get($"Game.Shape.{one.Key}"), "", () => model.SetShape(one.Key)))], model.KeysOf));
        mute = Rows.Small("Sound", Words.Get("Game.Mute"), () => model.Room.IsMuted = !model.Room.IsMuted);
        mute.Content = muteIcon;
        language = Rows.Small("Translate", Words.Get("Game.Language"), () => OfferMenu.Show(language!,
        [
            new Offer(model.Room.Language is null ? "Check" : "", Words.Get("Game.OwnLanguage"), "", () => model.Room.SetLanguage(null)),
            .. model.Languages.Where(one => !one.IsFirst).Select(one => new Offer(one.Language == model.Room.Language ? "Check" : "", one.Name, "", () => model.Room.SetLanguage(one.Language))),
        ], model.KeysOf));
        ToolTip.SetTip(watch, Words.Get("Game.Watch"));
        AutomationProperties.SetName(watch, Words.Get("Game.Watch"));
        watch.Click += (_, _) =>
        {
            watches = watch.IsChecked;
            Show();
        };

        var bar = new WrapPanel { ItemSpacing = 4, LineSpacing = 4, Margin = new Thickness(8, 6), Children = { start, starts, pause, back, step, stop, speed, shape, mute, language, watch } };
        foreach (var one in bar.Children)
        {
            one.VerticalAlignment = VerticalAlignment.Center;
        }
        AutomationProperties.SetLiveSetting(notice, AutomationLiveSetting.Assertive);
        AutomationProperties.SetLiveSetting(danger, AutomationLiveSetting.Polite);
        AutomationProperties.SetLiveSetting(still, AutomationLiveSetting.Polite);

        var go = Rows.Small("Book", Words.Get("Game.Go"), () => _ = model.GoAsync());
        DockPanel.SetDock(go, Dock.Right);
        DockPanel.SetDock(still, Dock.Right);
        DockPanel.SetDock(where, Dock.Left);
        foot = Edge(new Thickness(0, 1, 0, 0), new DockPanel { HorizontalSpacing = 10, Children = { go, still, where, says } });
        foot.Padding = new Thickness(12, 4);

        optionPart = new StackPanel { Spacing = 6, Children = { Head("Game.Options"), options } };
        side = Edge(default, new ScrollViewer
        {
            Content = new StackPanel { Spacing = 14, Margin = new Thickness(12, 10), Children = { optionPart, new StackPanel { Spacing = 6, Children = { Head("Game.Variables"), noVariables, variables } } } },
        });
        Rows.Follow(model.Variables, variables, one => new VariableRow(model, one));

        DockPanel.SetDock(bar, Dock.Top);
        DockPanel.SetDock(notice, Dock.Top);
        DockPanel.SetDock(stale, Dock.Top);
        DockPanel.SetDock(danger, Dock.Top);
        DockPanel.SetDock(foot, Dock.Bottom);
        Content = new DockPanel { Children = { bar, notice, stale, danger, foot, side, new Panel { Margin = new Thickness(8), Children = { empty, surface } } } };
        SizeChanged += (_, _) => Show();
    }

    private static Border Edge(Thickness lines, Control child)
    {
        var edge = new Border { BorderThickness = lines, Child = child };
        edge[!Border.BorderBrushProperty] = new DynamicResourceExtension("Rowl.LineThin");
        return edge;
    }

    private static TextBlock Head(string key) => new() { Classes = { "quiet" }, Text = Words.Get(key) };

    private static string Times(double times) => $"{times.ToString("0.##", CultureInfo.CurrentCulture)}×";

    protected override void OnAttachedToVisualTree(VisualTreeAttachmentEventArgs e)
    {
        base.OnAttachedToVisualTree(e);
        model.PropertyChanged += OnModel;
        model.Stopping += Keep;
        model.Stopped += GiveBack;
        Show();
        Take();
    }

    /// <summary>The player had the keys when the game came to a mark.</summary>
    private bool hadKeys;

    private void Keep() => hadKeys = surface.IsFocused;

    /// <summary>Whoever plays presses a key once too often, and in the story it would write.</summary>
    private void GiveBack()
    {
        if (hadKeys)
        {
            Dispatcher.UIThread.Post(() =>
            {
                if (surface.IsEffectivelyVisible)
                {
                    surface.Focus();
                }
            }, DispatcherPriority.Input);
        }
    }

    /// <summary>Whoever starts the game wants to play it, so the keys go there, whichever button or key it was.</summary>
    private void Take()
    {
        var starts = model.Room.IsStarting;
        if (starts && !wasStarting)
        {
            Dispatcher.UIThread.Post(() =>
            {
                if (surface.IsEffectivelyVisible && model.Room.IsOn)
                {
                    surface.Focus();
                }
            }, DispatcherPriority.Background);
        }
        wasStarting = starts;
    }

    protected override void OnDetachedFromVisualTree(VisualTreeAttachmentEventArgs e)
    {
        model.PropertyChanged -= OnModel;
        model.Stopping -= Keep;
        model.Stopped -= GiveBack;
        base.OnDetachedFromVisualTree(e);
    }

    private void OnModel(object? sender, PropertyChangedEventArgs what)
    {
        if (what.PropertyName is nameof(GameViewModel.State) or nameof(GameViewModel.Room) or nameof(GameViewModel.ShapeKey))
        {
            surface.Refresh();
        }
        Show();
        Take();
    }

    private void Show()
    {
        var (room, state) = (model.Room, model.State);
        var isOn = state.Running;
        (start.IsVisible, starts.IsVisible) = (!isOn, !isOn);
        start.IsEnabled = !room.IsStarting;
        (pause.IsVisible, back.IsVisible, step.IsVisible, stop.IsVisible) = (isOn, isOn, isOn, room.IsOn);
        pauseIcon.Kind = state.IsStill ? "Play" : "Pause";
        Call(pause, state.IsStill ? "Game.GoOn" : "Game.Pause");
        speed.Content = Times(room.Speed);
        ToolTip.SetTip(speed, Words.Get("Game.Speed"));
        AutomationProperties.SetName(speed, $"{Words.Get("Game.Speed")}: {Times(room.Speed)}");
        muteIcon.Kind = room.IsMuted ? "Mute" : "Sound";
        Call(mute, room.IsMuted ? "Game.Unmute" : "Game.Mute");
        language.IsVisible = model.Languages.Count > 1;
        (notice.Text, notice.IsVisible) = (model.Notice, model.Notice is not null);
        var problem = state.Stale is { } old ? Words.Get("Game.Stale", Words.Has($"Game.Stale.{old}") ? Words.Get($"Game.Stale.{old}") : old)
            : state.Problems is [var first, ..] ? Words.Get("Game.Problems", state.Problems.Count, Problems.Known(first) ?? first)
            : state.Silent ? Words.Get("Sound.NoSpeakers") : null;
        (stale.Text, stale.IsVisible) = (problem, problem is not null);
        (danger.Text, danger.IsVisible) = (model.Danger, model.Danger is not null);
        empty.Text = Words.Get(room.IsStarting ? "Game.Starting" : "Game.Empty");
        empty.IsVisible = !isOn;
        foot.IsVisible = isOn && Bounds.Height >= 260;
        (where.Text, says.Text) = (model.Where, model.Says);
        still.Text = state.Stopped is not null ? Words.Get("Game.Stopped") : state.Paused ? Words.Get("Game.Paused") : "";
        still.IsVisible = state.IsStill;
        noVariables.IsVisible = model.Variables.Count == 0;
        watch.IsChecked = watches ?? ((model.Variables.Count > 0 || model.Options.Count > 0) && (Bounds.Width >= Wide || Bounds.Height >= High));
        ShowSide(isOn && watch.IsChecked == true);
        ShowOptions();
    }

    private static void Call(Button button, string key)
    {
        ToolTip.SetTip(button, Words.Get(key));
        AutomationProperties.SetName(button, Words.Get(key));
    }

    private void ShowSide(bool isShown)
    {
        side.IsVisible = isShown;
        var isWide = Bounds.Width >= Wide;
        DockPanel.SetDock(side, isWide ? Dock.Right : Dock.Bottom);
        side.BorderThickness = isWide ? new Thickness(1, 0, 0, 0) : new Thickness(0, 1, 0, 0);
        side.Width = isWide ? 260 : double.NaN;
        side.MaxHeight = isWide ? double.PositiveInfinity : Math.Max(72, Bounds.Height * 0.35);
    }

    private void ShowOptions()
    {
        optionPart.IsVisible = model.Options.Count > 0;
        if (shownOptions?.SequenceEqual(model.Options) == true)
        {
            return;
        }
        shownOptions = model.Options;
        options.Children.Clear();
        foreach (var one in shownOptions)
        {
            var text = one.Option.Open ? one.Text : Words.Get("Game.OptionClosed", one.Text);
            var button = new Button
            {
                Classes = { "tab" },
                HorizontalAlignment = HorizontalAlignment.Stretch,
                HorizontalContentAlignment = HorizontalAlignment.Left,
                IsEnabled = one.Option.Open,
                Content = new TextBlock { Text = text, TextTrimming = TextTrimming.CharacterEllipsis },
            };
            ToolTip.SetTip(button, text);
            AutomationProperties.SetName(button, text);
            button.Click += (_, _) =>
            {
                // This button goes away, and the keyboard would be nowhere.
                surface.Focus();
                model.Room.Choose(one.Option);
            };
            options.Children.Add(button);
        }
    }

    /// <summary>A variable, and a box to give it another value.</summary>
    private sealed class VariableRow : DockPanel
    {
        private readonly GameViewModel model;
        private readonly WatchedVariable variable;
        private readonly TextBlock name = new() { VerticalAlignment = VerticalAlignment.Center, TextTrimming = TextTrimming.CharacterEllipsis, Width = 104 };
        private readonly TextBox box = new() { MinHeight = 26, Padding = new Thickness(6, 3) };

        private string shown = "";

        public VariableRow(GameViewModel model, WatchedVariable variable)
        {
            (this.model, this.variable) = (model, variable);
            (name.Text, HorizontalSpacing) = (variable.Name, 8);
            ToolTip.SetTip(name, variable.Name);
            AutomationProperties.SetName(box, variable.Name);
            box.Name = $"GameValue-{variable.Name}";
            SetDock(name, Dock.Left);
            Children.AddRange([name, box]);
            box.KeyDown += (_, what) =>
            {
                if (what.Key == Key.Enter)
                {
                    what.Handled = true;
                    Write();
                }
                else if (what.Key == Key.Escape)
                {
                    what.Handled = true;
                    box.Text = shown = variable.Text;
                }
            };
            box.LostFocus += (_, _) =>
            {
                Write();
                Fill();
            };
            Fill();
        }

        protected override void OnAttachedToVisualTree(VisualTreeAttachmentEventArgs e)
        {
            base.OnAttachedToVisualTree(e);
            variable.PropertyChanged += OnVariable;
            Fill();
        }

        protected override void OnDetachedFromVisualTree(VisualTreeAttachmentEventArgs e)
        {
            variable.PropertyChanged -= OnVariable;
            base.OnDetachedFromVisualTree(e);
        }

        private void OnVariable(object? sender, PropertyChangedEventArgs what) => Fill();

        /// <summary>Only what somebody wrote; the game may have changed it since they came here.</summary>
        private void Write()
        {
            if (box.Text is { } text && text != shown && model.Write(variable, text))
            {
                shown = text;
            }
        }

        private void Fill()
        {
            // Nobody takes away what somebody is writing.
            if (!box.IsFocused)
            {
                box.Text = shown = variable.Text;
            }
            name.Classes.Set("warning", variable.IsNew);
        }
    }
}
