// SPDX-License-Identifier: FSL-1.1-MIT
using System.ComponentModel;
using Avalonia;
using Avalonia.Automation;
using Avalonia.Controls;
using Avalonia.Input;
using Avalonia.Layout;
using Avalonia.Media;
using Avalonia.Media.Imaging;
using Avalonia.Platform;
using Avalonia.Threading;
using Rowl.Editor.Core;
using Rowl.Editor.Core.ViewModels.Lessons;
using Rowl.Editor.UI.Theme;

namespace Rowl.Editor.UI.Lessons;

/// <summary>A dialog in the middle, with everything behind it darker.</summary>
public abstract class MiddleDialog : Panel
{
    private readonly Border dialog;
    private readonly Action leave;

    protected MiddleDialog(double width, Action leave)
    {
        this.leave = leave;
        dialog = new Border
        {
            Classes = { "dialog" },
            ClipToBounds = true,
            MaxWidth = width,
            Margin = new Thickness(12),
            VerticalAlignment = VerticalAlignment.Center,
        };
        var behind = new Border { Background = new SolidColorBrush(Color.FromArgb(0x90, 0, 0, 0)) };
        behind.PointerPressed += (_, _) => leave();
        Children.AddRange([behind, dialog]);
        KeyboardNavigation.SetTabNavigation(this, KeyboardNavigationMode.Cycle);
    }

    protected Control Body
    {
        set => dialog.Child = value;
    }

    /// <summary>As high as there is room, whatever stands in it now.</summary>
    protected bool IsTall
    {
        set => dialog.VerticalAlignment = value ? VerticalAlignment.Stretch : VerticalAlignment.Center;
    }

    protected abstract Control First { get; }

    protected override void OnAttachedToVisualTree(VisualTreeAttachmentEventArgs e)
    {
        base.OnAttachedToVisualTree(e);
        Dispatcher.UIThread.Post(() => First.Focus());
    }

    protected override void OnKeyDown(KeyEventArgs e)
    {
        base.OnKeyDown(e);
        if (e is { Key: Key.Escape, Handled: false })
        {
            e.Handled = true;
            leave();
        }
    }

    protected static TextBlock Said(string text, string kind) => new() { Text = text, Classes = { kind }, TextWrapping = TextWrapping.Wrap };
}

/// <summary>What a lesson is about, or, at its end, what was learned.</summary>
public sealed class LessonDialog : MiddleDialog
{
    private readonly LessonRoom room;
    private readonly Button go = new() { Name = "LessonGo", Classes = { "primary" } };

    public LessonDialog(LessonRoom room)
        : base(480, room.Leave)
    {
        this.room = room;
        (Phase, Lesson) = (room.Phase, room.Now!);
        AutomationProperties.SetName(this, Words.Get("Lesson.Card", Lesson.Title));
        Body = new ScrollViewer { Content = Phase == LessonPhase.Welcome ? Welcome() : End() };
    }

    public LessonPhase Phase { get; }

    public Lesson Lesson { get; }

    protected override Control First => go;

    protected override void OnAttachedToVisualTree(VisualTreeAttachmentEventArgs e)
    {
        base.OnAttachedToVisualTree(e);
        room.PropertyChanged += OnRoom;
    }

    protected override void OnDetachedFromVisualTree(VisualTreeAttachmentEventArgs e)
    {
        room.PropertyChanged -= OnRoom;
        base.OnDetachedFromVisualTree(e);
    }

    private void OnRoom(object? sender, PropertyChangedEventArgs what)
    {
        if (what.PropertyName == nameof(room.IsBusy) && room.IsBusy)
        {
            go.Content = Words.Get("Lesson.Opening");
        }
        if (what.PropertyName == nameof(room.IsBusy))
        {
            IsEnabled = !room.IsBusy;
        }
    }

    private StackPanel Welcome()
    {
        var left = room.Left;
        go.Content = Words.Get(left > 0 ? "Lesson.GoOn" : "Lesson.Begin");
        go.Click += (_, _) => _ = room.BeginAsync(left);
        var row = Row(go);
        if (left > 0)
        {
            row.Children.Add(Other("Lesson.Again", () => _ = room.BeginAsync()));
        }
        else if (!room.IsLearned(Lesson))
        {
            row.Children.Add(Other("Lesson.Know", room.Know));
        }
        row.Children.Add(Other("Lesson.Later", room.Leave));
        var about = new List<Control>
        {
            Said(LessonList.TitleOf(Lesson), "title"), Said(Lesson.About, "second"),
            Said($"{Words.Get("Lesson.Minutes", Lesson.Minutes)} · {Words.Get("Lesson.Way." + Lesson.Way)}", "quiet"),
        };
        var before = Lesson.After.Select(LessonBook.Find).OfType<Lesson>().Where(one => !room.IsLearned(one)).Select(one => one.Title).ToList();
        if (before.Count > 0)
        {
            about.Add(Said(Words.Get("Lesson.Before", string.Join(", ", before)), "quiet"));
        }
        return All("ayaz-selam", [.. about, row]);
    }

    private StackPanel End()
    {
        var learned = new StackPanel { Spacing = 6, Children = { Said(Words.Get("Lesson.Learned"), "second") } };
        foreach (var one in Lesson.Learned)
        {
            var icon = new Icon { Kind = "Check", Size = 16, Margin = new Thickness(0, 1, 8, 0), VerticalAlignment = VerticalAlignment.Top };
            DockPanel.SetDock(icon, Dock.Left);
            learned.Children.Add(new DockPanel { Children = { icon, new TextBlock { Text = one, TextWrapping = TextWrapping.Wrap } } });
        }
        var alone = new Border
        {
            Classes = { "panel" },
            Padding = new Thickness(12, 10),
            Child = new StackPanel { Spacing = 4, Children = { Said(Words.Get("Lesson.TryIt"), "quiet"), new TextBlock { Text = Lesson.Try, TextWrapping = TextWrapping.Wrap } } },
        };
        var row = Row(go);
        if (room.Next is { } next)
        {
            go.Content = $"{Words.Get("Lesson.NextOne")}: {next.Title}";
            go.Click += (_, _) => room.Choose(next);
            row.Children.Add(Other("Lesson.Close", room.Leave));
        }
        else
        {
            go.Content = Words.Get("Lesson.Close");
            go.Click += (_, _) => room.Leave();
        }
        return All("duman-sevin", Said($"{Lesson.Title}: {Words.Get(Lesson.Kind == LessonKind.Mission ? "Lesson.MissionDone" : "Lesson.Done")}", "title"), learned, alone, row);
    }

    private static Button Other(string word, Action run)
    {
        var button = new Button { Content = Words.Get(word), Classes = { "ghost" } };
        button.Click += (_, _) => run();
        return button;
    }

    private static WrapPanel Row(Button first) => new() { ItemSpacing = 8, LineSpacing = 8, Margin = new Thickness(0, 6, 0, 0), Children = { first } };

    private static StackPanel All(string who, params Control[] rest)
    {
        // The raven is dark, and so is the editor most of the time.
        var behind = new Border
        {
            Width = 112,
            Height = 112,
            CornerRadius = new CornerRadius(56),
            HorizontalAlignment = HorizontalAlignment.Left,
            Child = new Image { Source = Picture(who), Width = 88, Height = 88 },
        };
        behind.Bind(Border.BackgroundProperty, behind.GetResourceObservable(who.StartsWith("duman", StringComparison.Ordinal) ? "Rowl.Accent" : "Rowl.AccentSoft"));
        AutomationProperties.SetAccessibilityView(behind, AccessibilityView.Raw);
        var all = new StackPanel { Spacing = 12, Margin = new Thickness(24), Children = { behind } };
        all.Children.AddRange(rest);
        return all;
    }

    private static Bitmap Picture(string who)
    {
        using var file = AssetLoader.Open(new Uri($"avares://Rowl.Editor.UI/Lessons/{who}.png"));
        return new Bitmap(file);
    }
}
