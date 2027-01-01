// SPDX-License-Identifier: FSL-1.1-MIT
using System.ComponentModel;
using Avalonia;
using Avalonia.Automation;
using Avalonia.Controls;
using Avalonia.Layout;
using Avalonia.Media;
using Rowl.Editor.Core;
using Rowl.Editor.Core.ViewModels.Lessons;
using Rowl.Editor.UI.Panels;
using Rowl.Editor.UI.Theme;

namespace Rowl.Editor.UI.Lessons;

/// <summary>All lessons, to begin with any of them.</summary>
public sealed class LessonList : MiddleDialog
{
    private Button? first;

    public LessonList(LessonRoom room, Action close)
        : base(640, close)
    {
        AutomationProperties.SetName(this, Words.Get("Lesson.List"));
        var shut = Rows.Small("Close", Words.Get("App.Close"), close);
        shut.VerticalAlignment = VerticalAlignment.Top;
        DockPanel.SetDock(shut, Dock.Right);
        var head = new DockPanel
        {
            Margin = new Thickness(20, 16, 12, 8),
            Children =
            {
                shut,
                new StackPanel { Spacing = 4, Children = { Said(Words.Get("Lesson.List"), "title"), Said(Words.Get("Lesson.ListAbout"), "second") } },
            },
        };
        DockPanel.SetDock(head, Dock.Top);
        var all = new StackPanel { Spacing = 4, Margin = new Thickness(12, 0, 12, 16) };
        foreach (var way in LessonBook.Ways)
        {
            var heading = Said(Words.Get($"Lesson.Way.{way}"), "heading");
            heading.Margin = new Thickness(8, 12, 8, 4);
            AutomationProperties.SetHeadingLevel(heading, 2);
            all.Children.Add(heading);
            var about = Said(Words.Get($"Lesson.Way.{way}.About"), "quiet");
            about.Margin = new Thickness(8, 0, 8, 4);
            all.Children.Add(about);
            foreach (var one in LessonBook.All.Where(one => one.Way == way))
            {
                var row = RowOf(one, room);
                row.Click += (_, _) =>
                {
                    close();
                    room.Choose(one);
                };
                first = one == room.Next ? row : first ?? row;
                all.Children.Add(row);
            }
        }
        Body = new DockPanel { Children = { head, new ScrollViewer { Content = all } } };
    }

    protected override Control First => first!;

    /// <summary>What it is stands before it, if it is no lesson like most.</summary>
    internal static string TitleOf(Lesson one) => one.Kind == LessonKind.Steps ? one.Title : $"{Words.Get($"Lesson.{one.Kind}")}: {one.Title}";

    private static Button RowOf(Lesson one, LessonRoom room)
    {
        var isDone = room.IsLearned(one);
        var state = isDone ? Words.Get("Lesson.Done") : room.Progress.GetValueOrDefault(one.Id) > 0 ? Words.Get("Lesson.Halfway") : Words.Get("Lesson.Minutes", one.Minutes);
        var icon = new Icon { Kind = isDone ? "Check" : one.Kind switch { LessonKind.Mission => "Flag", LessonKind.Repair => "Warn", _ => "Book" }, Size = 18, Margin = new Thickness(0, 2, 12, 0), VerticalAlignment = VerticalAlignment.Top };
        var said = new TextBlock { Text = state, Classes = { "quiet" }, Margin = new Thickness(12, 1, 0, 0) };
        DockPanel.SetDock(icon, Dock.Left);
        DockPanel.SetDock(said, Dock.Right);
        var row = new Button
        {
            Classes = { "tile" },
            Padding = new Thickness(12, 10),
            HorizontalAlignment = HorizontalAlignment.Stretch,
            HorizontalContentAlignment = HorizontalAlignment.Stretch,
            Content = new DockPanel
            {
                Children =
                {
                    icon, said,
                    new StackPanel
                    {
                        Spacing = 2,
                        Children =
                        {
                            new TextBlock { Text = TitleOf(one), FontWeight = FontWeight.Medium, TextWrapping = TextWrapping.Wrap },
                            new TextBlock { Text = one.About, Classes = { "quiet" }, TextWrapping = TextWrapping.Wrap },
                        },
                    },
                },
            },
        };
        AutomationProperties.SetName(row, $"{TitleOf(one)}, {state}");
        AutomationProperties.SetHelpText(row, one.About);
        return row;
    }
}

/// <summary>Tells of the lessons where the projects are, until somebody does not want that any more.</summary>
public sealed class LessonOffer : Border
{
    /// <summary>It looks like any other border of its class.</summary>
    protected override Type StyleKeyOverride => typeof(Border);

    private readonly LessonRoom room;
    private readonly TextBlock about = new() { Classes = { "second" }, TextWrapping = TextWrapping.Wrap };
    private readonly Button straight = new() { Name = "FirstMission", Content = Words.Get("Lesson.Straight") };
    private readonly Button next = new() { Name = "NextLesson" };

    public LessonOffer(LessonRoom room, Action all)
    {
        this.room = room;
        Classes.Add("panel");
        Padding = new Thickness(16, 14);
        next.Click += (_, _) =>
        {
            if (room.Next is { } one)
            {
                room.Choose(one);
            }
        };
        straight.Click += (_, _) => room.Choose(LessonBook.Find("third")!);
        var list = new Button { Name = "AllLessons", Content = Words.Get("Lesson.AllOfThem") };
        list.Click += (_, _) => all();
        var hide = Rows.Small("Close", Words.Get("Lesson.Hide"), () => room.IsOffered = false);
        hide.VerticalAlignment = VerticalAlignment.Top;
        DockPanel.SetDock(hide, Dock.Right);
        Child = new DockPanel
        {
            Children =
            {
                hide,
                new WrapPanel
                {
                    ItemSpacing = 24,
                    LineSpacing = 10,
                    Children =
                    {
                        new StackPanel { Spacing = 2, VerticalAlignment = VerticalAlignment.Center, Children = { new TextBlock { Text = Words.Get("Lesson.Offer"), FontWeight = FontWeight.SemiBold, TextWrapping = TextWrapping.Wrap }, about } },
                        new WrapPanel { ItemSpacing = 8, LineSpacing = 8, VerticalAlignment = VerticalAlignment.Center, Children = { next, straight, list } },
                    },
                },
            },
        };
        Show();
    }

    protected override void OnAttachedToVisualTree(VisualTreeAttachmentEventArgs e)
    {
        base.OnAttachedToVisualTree(e);
        room.PropertyChanged += OnRoom;
        Show();
    }

    protected override void OnDetachedFromVisualTree(VisualTreeAttachmentEventArgs e)
    {
        room.PropertyChanged -= OnRoom;
        base.OnDetachedFromVisualTree(e);
    }

    private void OnRoom(object? sender, PropertyChangedEventArgs what) => Show();

    private void Show()
    {
        IsVisible = room.IsOffered;
        var isNew = room.Progress.Count == 0;
        about.Text = isNew ? Words.Get("Lesson.OfferNew") : Words.Get("Lesson.OfferAbout", LessonBook.All.Count, room.DoneCount);
        straight.IsVisible = isNew;
        next.Content = isNew ? Words.Get("Lesson.FirstGame") : $"{Words.Get("Lesson.NextOne")}: {LessonBook.After(room.Progress)?.Title}";
        next.IsVisible = LessonBook.After(room.Progress) is not null;
    }
}
