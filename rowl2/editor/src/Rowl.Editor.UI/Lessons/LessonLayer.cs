// SPDX-License-Identifier: FSL-1.1-MIT
using System.ComponentModel;
using Avalonia;
using Avalonia.Automation;
using Avalonia.Controls;
using Avalonia.Controls.Primitives;
using Avalonia.Layout;
using Avalonia.Media;
using Avalonia.Threading;
using Avalonia.VisualTree;
using Rowl.Editor.Core;
using Rowl.Editor.Core.Panels;
using Rowl.Editor.Core.ViewModels;
using Rowl.Editor.Core.ViewModels.Lessons;
using Rowl.Editor.UI.Panels;
using Rowl.Editor.UI.Theme;

namespace Rowl.Editor.UI.Lessons;

/// <summary>
/// What a lesson shows over the editor: everything but the panel that it is about a little darker, a ring
/// around what is to be used, and a card with what to do. It takes no clicks but those on the card, and
/// the card never lies on what it points at. On a phone the card has a place of its own instead.
/// </summary>
public sealed class LessonLayer : Panel
{
    private const double Gap = 12;
    private const double Edge = 12;
    private readonly LessonRoom room;
    private readonly PanelHints hints;
    private readonly Control everything;
    private readonly Decorator front;
    private readonly Decorator above;
    private readonly Func<DeskView?> desk;
    private readonly Shade shade = new();
    private readonly LessonCard card;
    private readonly HintCard hint;

    /// <summary>Panels move, rows come and go; it follows them.</summary>
    private readonly DispatcherTimer looking = new() { Interval = TimeSpan.FromMilliseconds(100) };

    internal LessonLayer(LessonRoom room, PanelHints hints, Control everything, Decorator front, Decorator above, Func<DeskView?> desk)
    {
        (this.room, this.hints, this.everything, this.front, this.above, this.desk) = (room, hints, everything, front, above, desk);
        card = new LessonCard(room);
        hint = new HintCard(hints);
        Children.AddRange([shade, card, hint]);
        looking.Tick += (_, _) => Look();
    }

    /// <summary>There is no room beside what the lesson is about.</summary>
    public bool IsNarrow
    {
        get;
        set
        {
            if (field != value)
            {
                field = value;
                card.IsNarrow = value;
                Show();
            }
        }
    }

    /// <summary>The card has a row of its own. A mission is there for long, and may be about every panel, so it lies on none.</summary>
    private bool IsDocked
    {
        get;
        set
        {
            if (field != value)
            {
                field = value;
                Children.Remove(card);
                above.Child = null;
                if (value)
                {
                    above.Child = card;
                }
                else
                {
                    Children.Insert(1, card);
                }
                card.IsDocked = value;
            }
        }
    }

    /// <summary>Somebody writes on the screen, and needs the room.</summary>
    public bool IsShort
    {
        get;
        set
        {
            field = value;
            card.IsShort = IsShort || IsLow;
        }
    }

    /// <summary>A phone that lies.</summary>
    public bool IsLow
    {
        get;
        set
        {
            field = value;
            card.IsShort = IsShort || IsLow;
        }
    }

    /// <summary>What is pointed at; null for nothing.</summary>
    internal Rect? Ring => shade.Ring;

    protected override void OnAttachedToVisualTree(VisualTreeAttachmentEventArgs e)
    {
        base.OnAttachedToVisualTree(e);
        room.PropertyChanged += OnRoom;
        hints.PropertyChanged += OnRoom;
        Show();
    }

    protected override void OnDetachedFromVisualTree(VisualTreeAttachmentEventArgs e)
    {
        looking.Stop();
        room.PropertyChanged -= OnRoom;
        hints.PropertyChanged -= OnRoom;
        base.OnDetachedFromVisualTree(e);
    }

    protected override Size MeasureOverride(Size availableSize)
    {
        base.MeasureOverride(availableSize);
        return default;
    }

    protected override Size ArrangeOverride(Size finalSize)
    {
        shade.Arrange(new Rect(finalSize));
        if (!IsDocked)
        {
            var wanted = card.DesiredSize;
            card.Arrange(IsAlone
                ? new Rect(Math.Max((finalSize.Width - wanted.Width) / 2, 0), Math.Max((finalSize.Height - wanted.Height) / 2, 0), wanted.Width, wanted.Height)
                : Place(wanted, finalSize, shade.Ring ?? (used?.Step == room.Step ? used?.Ring : null), shade.Hole, Dialog(), IsPicture(room.Step?.Beside) ? shade.Also : null));
        }
        var box = shade.Hole ?? new Rect(finalSize);
        var size = hint.DesiredSize;
        // Who plays wants to see the game, so what is said about it stands beside it.
        hint.Arrange(hints.Panel == BuiltInPanels.Game ? Place(size, finalSize, null, shade.Hole, null) : new Rect(
            Math.Clamp(box.Right - size.Width - Gap, 0, Math.Max(finalSize.Width - size.Width, 0)),
            Math.Clamp(box.Bottom - size.Height - Gap, 0, Math.Max(finalSize.Height - size.Height, 0)), size.Width, size.Height));
        return finalSize;
    }

    /// <summary>A picture is to be seen whole. In the others there is room beside what matters, and the card stays near what is used.</summary>
    private static bool IsPicture(string? panel) => panel is BuiltInPanels.Scene or BuiltInPanels.Screens;

    /// <summary>Where the card covers nothing that is needed: beside the panel, else beside what is used in it.</summary>
    internal static Rect Place(Size card, Size room, Rect? ring, Rect? hole, Rect? dialog, Rect? also = null)
    {
        var (right, bottom) = (Math.Max(room.Width - card.Width - Edge, 0), Math.Max(room.Height - card.Height - Edge, 0));
        Rect At(double x, double y) => new(Math.Clamp(x, Math.Min(Edge, right), right), Math.Clamp(y, Math.Min(Edge, bottom), bottom), card.Width, card.Height);
        var places = new List<Rect>();
        if (hole is { } panel && ring is { } used)
        {
            // Beside the panel, as high as what is used: near it, and always on the same side.
            places.AddRange([At(panel.Right + Gap, used.Y), At(panel.X - Gap - card.Width, used.Y)]);
        }
        foreach (var one in new[] { ring, hole, dialog, also })
        {
            if (one is { } about)
            {
                places.AddRange([
                    At(about.Right + Gap, about.Y), At(about.X - Gap - card.Width, about.Y),
                    At(about.X, about.Bottom + Gap), At(about.X, about.Y - Gap - card.Height),
                ]);
            }
        }
        places.AddRange([At(right, bottom), At(0, bottom), At(right, 0), At(0, 0)]);
        double Covers(Rect place, Rect? what) => what is { } there && place.Intersect(there) is var both && both is { Width: > 0, Height: > 0 } ? both.Width * both.Height : 0;
        // What is used counts most, then a dialog, then the panel around it; the first of equals is the nearest.
        var best = places.MinBy(place => (Covers(place, ring) * 1000) + (Covers(place, dialog) * 100) + Covers(place, hole) + Covers(place, also));
        // A panel that fills the window is covered anywhere. What it is called and begins with is above and on the left.
        var corner = At(right, bottom);
        return Covers(best, hole) > card.Width * card.Height / 2 && Covers(corner, ring) == 0 && Covers(corner, dialog) <= Covers(best, dialog) ? corner : best;
    }

    private void OnRoom(object? sender, PropertyChangedEventArgs what) => Show();

    private void Show()
    {
        var isOn = room.Phase == LessonPhase.Steps;
        IsDocked = IsNarrow || (isOn && room.Step?.Goals.Count > 0);
        card.IsVisible = isOn;
        card.Show();
        hint.IsVisible = hints.Panel is not null;
        hint.Show();
        if (isOn || hint.IsVisible)
        {
            looking.Start();
        }
        else
        {
            looking.Stop();
        }
        Look();
    }

    /// <summary>Finds what the step is about.</summary>
    private void Look()
    {
        Rect? hole = null, ring = null;
        var panel = hints.Panel;
        if (room is { Phase: LessonPhase.Steps, Step: { } step } && this.IsAttachedToVisualTree())
        {
            panel = room.Place;
            var box = BoxOf(panel);
            Control scope = front.Child is not null ? front : box is not null ? box : everything;
            if (step.At is { } names && !room.IsDone && Find(scope, names.Split('|')) is { } found)
            {
                ring = AreaOf(found)?.Inflate(3);
                // Until it was seen for a moment, because what was selected for the step may still be on its way: afterwards somebody may want to see something else.
                // But when the card grows, the panel gets smaller, and nobody wanted that.
                // What is wanted next, such as what has just been opened, is brought again.
                var now = (step, scope.Bounds.Size, AutomationProperties.GetName(found));
                if (brought != now)
                {
                    (brought, tries) = (now, 8);
                }
                if (tries > 0 && room.HasShown)
                {
                    tries--;
                    if (ring is not { } whole || whole.Height < Math.Min(found.Bounds.Height, scope.Bounds.Height / 3))
                    {
                        // With a little of what comes below it, which is often what is needed next.
                        found.BringIntoView(new Rect(0, 0, found.Bounds.Width, found.Bounds.Height + Math.Min(scope.Bounds.Height / 3, 140)));
                        // What is around it must not stay where it was for a moment.
                        scope.UpdateLayout();
                        ring = AreaOf(found)?.Inflate(3);
                    }
                }
            }
        }
        var isElsewhere = front.Child is null && room.Phase == LessonPhase.Steps && room.IsElsewhere;
        missing = isElsewhere ? missing ?? Environment.TickCount64 : null;
        if (missing is { } since && Environment.TickCount64 - since < Patience && !IsDocked && shade is { Dims: true, Hole: not null })
        {
            // The panels are still being arranged for this step: everything stays as it was, instead of going away and coming back.
            shade.Ring = null;
            shade.InvalidateVisual();
            return;
        }
        card.IsElsewhere = isElsewhere;
        card.IsRepairing = panel is not null && panel != room.Step?.Panel;
        hole = front.Child is null && BoxOf(panel) is { } there && AreaOf(there) is { } area ? area : null;
        if (panel is null && front.Child is null)
        {
            // It is not about a panel, but about something above or beside them.
            hole = ring;
        }
        var dims = room.Phase == LessonPhase.Steps && !IsDocked && (hole is not null || IsAlone);
        if (ring is { } seen && room.Step is { } at)
        {
            used = (at, seen);
        }
        var also = hole is not null && room.Step?.Beside is { } beside && BoxOf(beside) is { } other ? AreaOf(other) : null;
        if (hole != shade.Hole || also != shade.Also || ring != shade.Ring || dims != shade.Dims)
        {
            (shade.Hole, shade.Also, shade.Ring, shade.Dims) = (hole, also, ring, dims);
            InvalidateArrange();
            shade.InvalidateVisual();
        }
    }

    /// <summary>There is only something to read, and nothing to look at meanwhile.</summary>
    private bool IsAlone => room is { Phase: LessonPhase.Steps, Step: { Panel: null, At: null, Done: null, Goals.Count: 0 } } && front.Child is null;

    /// <summary>The step whose control was brought to where it can be seen, how large its panel was, and which one it was.</summary>
    private (LessonStep, Size, string?)? brought;

    private int tries;

    /// <summary>How long a panel may need to come, in milliseconds, before the author is asked to bring it.</summary>
    private const int Patience = 700;

    /// <summary>Since when the panel of the step is not there.</summary>
    private long? missing;

    /// <summary>What was pointed at last. The card stays there when it is done, and does not jump away under the pointer.</summary>
    private (LessonStep Step, Rect Ring)? used;

    private BoxView? BoxOf(string? panel) => panel is null ? null : desk()?.Boxes.FirstOrDefault(one => one.Front == panel && one.IsEffectivelyVisible);

    private Rect? Dialog() => front.Child?.GetVisualDescendants().OfType<Border>().FirstOrDefault(one => one.Classes.Contains("dialog")) is { } dialog ? AreaOf(dialog) : null;

    /// <summary>The part of it that is really seen.</summary>
    private Rect? AreaOf(Visual what)
    {
        if (what.TransformToVisual(this) is not { } to)
        {
            return null;
        }
        var area = new Rect(what.Bounds.Size).TransformToAABB(to);
        foreach (var around in what.GetVisualAncestors())
        {
            if (around.ClipToBounds && around.TransformToVisual(this) is { } there)
            {
                area = area.Intersect(new Rect(around.Bounds.Size).TransformToAABB(there));
            }
        }
        area = area.Intersect(new Rect(Bounds.Size));
        return area is { Width: >= 4, Height: >= 4 } ? area : null;
    }

    /// <summary>The first of these that can be used; if there is none, whatever comes closest.</summary>
    private Control? Find(Control scope, IReadOnlyList<string> names)
    {
        var all = names.Select(name => Find(scope, name)).Where(one => one.Found is not null).ToList();
        return (all.Any(one => one.Rank < Weak) ? all.First(one => one.Rank < Weak) : all.OrderBy(one => one.Rank).FirstOrDefault()).Found;
    }

    /// <summary>
    /// The control that has this name, or what this word stands on. One that is seen now is better than one that
    /// is not, and what is used is better than what only stands beside it, such as its label.
    /// </summary>
    private (Control? Found, int Rank) Find(Control scope, string name)
    {
        // Of several that are alike, the newest item of a list is below the others.
        var wantsLast = name.EndsWith('#');
        name = name.TrimEnd('#');
        var word = Words.Has(name) ? Words.Get(name) : null;
        (Control? Found, int Rank) best = (null, int.MaxValue);
        // Every panel has some controls that are alike: those of the one that is used come first.
        var near = scope == everything && BoxOf(desk()?.Focused) is { } inUse ? inUse.GetVisualDescendants() : [];
        foreach (var one in near.Concat(scope.GetVisualDescendants()).OfType<Control>())
        {
            if (RankOf(one, name, word) is not { } rank || one is not { IsEffectivelyVisible: true, Bounds: { Width: > 0, Height: > 0 } }
                // What is only seen under the pointer is not there for somebody who looks for it.
                || one.GetSelfAndVisualAncestors().TakeWhile(above => above != scope).Any(above => above.Opacity == 0))
            {
                continue;
            }
            // The last one is wanted whether it is seen or not.
            rank += AreaOf(one) is null && !wantsLast ? Hidden : 0;
            if (rank < best.Rank || (wantsLast && rank == best.Rank))
            {
                best = (one, rank);
            }
        }
        return best;
    }

    /// <summary>From here on it only stands beside what is meant, or was used already.</summary>
    private const int Weak = 3;

    /// <summary>It has to be brought to where it is seen.</summary>
    private const int Hidden = 10;

    /// <summary>How well it is what is meant, 0 for best; null if it is something else.</summary>
    private static int? RankOf(Control one, string name, string? word)
    {
        if (one.Name == name)
        {
            return 0;
        }
        if (word is null)
        {
            return null;
        }
        var said = AutomationProperties.GetName(one);
        if (said?.TrimStart([.. "0123456789"]) is { } rest && rest.Length < said.Length && rest.StartsWith(". ", StringComparison.Ordinal))
        {
            // What belongs to an item has its number before it.
            said = rest[2..];
        }
        return one switch
        {
            Button { Content: string text } when text == word => 0,
            TextBox { PlaceholderText: { } wanted } box when wanted == word => string.IsNullOrEmpty(box.Text) ? 0 : Weak,
            _ when said == word => 1,
            _ when said is not null && (said.StartsWith(word + ":", StringComparison.Ordinal) || said.EndsWith(": " + word, StringComparison.Ordinal)) => 2,
            ContentControl { Content: string label } when label == word => Weak,
            _ when ToolTip.GetTip(one) is string tip && tip == word => Weak,
            _ => null,
        };
    }

    /// <summary>Makes darker what the lesson is not about.</summary>
    private sealed class Shade : Control
    {
        public Shade()
        {
            IsHitTestVisible = false;
            ActualThemeVariantChanged += (_, _) => InvalidateVisual();
            ResourcesChanged += (_, _) => InvalidateVisual();
        }

        public Rect? Hole { get; set; }

        /// <summary>Where somebody sees what they do.</summary>
        public Rect? Also { get; set; }

        public Rect? Ring { get; set; }

        public bool Dims { get; set; }

        public override void Render(DrawingContext context)
        {
            if (Dims)
            {
                var all = new RectangleGeometry(new Rect(Bounds.Size));
                Geometry around = all;
                foreach (var one in new[] { Hole, Also })
                {
                    around = one is { } hole ? new CombinedGeometry(GeometryCombineMode.Exclude, around, new RectangleGeometry(hole, 10, 10)) : around;
                }
                context.DrawGeometry(new SolidColorBrush(Color.FromArgb(0x8c, 0, 0, 0)), null, around);
            }
            if (Ring is { } ring && this.TryFindResource("Rowl.Accent", ActualThemeVariant, out var found) && found is IBrush brush)
            {
                context.DrawRectangle(null, new Pen(brush, 2), ring.Deflate(1), 8, 8);
            }
        }
    }
}

/// <summary>What is to be done in this step.</summary>
internal sealed class LessonCard : Border
{
    /// <summary>It looks like any other border of its class.</summary>
    protected override Type StyleKeyOverride => typeof(Border);

    private readonly LessonRoom room;
    private readonly TextBlock step = new() { Classes = { "quiet" }, VerticalAlignment = VerticalAlignment.Center };
    private readonly TextBlock text = new() { Name = "LessonText", TextWrapping = TextWrapping.Wrap };
    private readonly TextBlock task = new() { Name = "LessonTask", TextWrapping = TextWrapping.Wrap, FontWeight = FontWeight.Medium };
    private readonly Icon mark = new() { Size = 16, Margin = new Thickness(0, 1, 8, 0), VerticalAlignment = VerticalAlignment.Top };
    private readonly Border todo = new() { Classes = { "row" }, Padding = new Thickness(10, 8) };
    private readonly SelectableTextBlock sample = new() { Name = "LessonSample", FontFeatures = [FontFeature.Parse("-calt")], TextWrapping = TextWrapping.Wrap, VerticalAlignment = VerticalAlignment.Center };
    private readonly Border written = new() { Classes = { "row" }, Padding = new Thickness(10, 4, 4, 4) };
    private readonly ProgressBar progress = new() { Height = 3, MinHeight = 3, MinWidth = 0 };
    private readonly Button back;
    private readonly Button skip;
    private readonly Button forward = new() { Name = "LessonForward" };
    private readonly DockPanel buttons;
    private readonly StackPanel answers = new() { Name = "LessonAnswers", Spacing = 6 };
    private readonly TextBlock why = new() { Name = "LessonWhy", TextWrapping = TextWrapping.Wrap };
    private readonly WrapPanel goals = new() { Name = "LessonGoals", ItemSpacing = 6, LineSpacing = 6 };
    private readonly TextBlock help = new() { Name = "LessonHint", TextWrapping = TextWrapping.Wrap };
    private readonly Button fold;

    /// <summary>The part of the mission that somebody wants to know more about.</summary>
    private LessonGoal? asked;

    /// <summary>What of a mission there is to do is not shown, so that there is room for the work.</summary>
    private bool isFolded;
    private LessonStep? shown;
    private readonly Button show = new() { Name = "LessonShow", Content = Words.Get("Lesson.Show"), IsVisible = false, HorizontalAlignment = HorizontalAlignment.Left };

    public LessonCard(LessonRoom room)
    {
        this.room = room;
        Name = "LessonCard";
        Classes.Add("dialog");
        Padding = new Thickness(14, 10, 14, 12);
        var leave = Rows.Small("Close", Words.Get("Lesson.Leave"), room.Leave);
        DockPanel.SetDock(leave, Dock.Right);
        skip = Rows.Small("Chev", Words.Get("Lesson.Skip"), room.Forward);
        DockPanel.SetDock(skip, Dock.Right);
        back = new Button { Name = "LessonBack", Content = Words.Get("Lesson.Back"), Classes = { "ghost" } };
        back.Click += (_, _) => room.Back();
        forward.Click += (_, _) =>
        {
            if (room is { Step.Goals.Count: > 0, IsDone: false })
            {
                // What is there stays; the rest waits for another time.
                room.Leave();
                return;
            }
            room.Forward();
        };
        DockPanel.SetDock(mark, Dock.Left);
        DockPanel.SetDock(back, Dock.Left);
        forward.HorizontalAlignment = HorizontalAlignment.Right;
        todo.Child = new DockPanel { Children = { mark, task } };
        var copy = new Button { Name = "LessonCopy", Content = Words.Get("Log.Copy"), Margin = new Thickness(8, 0, 0, 0), VerticalAlignment = VerticalAlignment.Center };
        copy.Click += (_, _) => _ = Board.WriteAsync(this, sample.Text ?? "", _ => { });
        DockPanel.SetDock(copy, Dock.Right);
        written.Child = new DockPanel { Children = { copy, sample } };
        show.Click += (_, _) => room.ShowPanel();
        buttons = new DockPanel { Children = { back, forward } };
        fold = Rows.Small("Up", Words.Get("Lesson.Fold"), () =>
        {
            isFolded = !isFolded;
            Show();
        });
        DockPanel.SetDock(fold, Dock.Right);
        AutomationProperties.SetLiveSetting(why, AutomationLiveSetting.Polite);
        AutomationProperties.SetLiveSetting(help, AutomationLiveSetting.Polite);
        // It is told to whoever does not see it; the keyboard stays with what they do.
        AutomationProperties.SetLiveSetting(text, AutomationLiveSetting.Polite);
        AutomationProperties.SetLiveSetting(task, AutomationLiveSetting.Polite);
        Child = new StackPanel { Spacing = 8, Children = { new DockPanel { Children = { leave, skip, fold, step } }, progress, text, answers, why, goals, help, todo, written, show, buttons } };
        Fit();
    }

    /// <summary>It has a row of its own over everything, instead of lying on it.</summary>
    public bool IsDocked
    {
        get;
        set
        {
            field = value;
            Fit();
        }
    }

    public bool IsNarrow { get; set; }

    /// <summary>Whoever went to a mistake finds the way back to the list.</summary>
    public bool IsRepairing
    {
        set => show.Content = Words.Get(value ? "Lesson.ShowIssues" : "Lesson.Show");
    }

    /// <summary>What it is about cannot be seen now.</summary>
    public bool IsElsewhere
    {
        set => show.IsVisible = value;
    }

    public bool IsShort
    {
        get;
        set
        {
            field = value;
            Show();
        }
    }

    public void Show()
    {
        if (room is not { Step: { } now, Now: { } lesson })
        {
            return;
        }
        AutomationProperties.SetName(this, Words.Get("Lesson.Card", lesson.Title));
        if (shown != now)
        {
            (shown, asked, isFolded) = (now, null, IsNarrow);
        }
        step.Text = $"{lesson.Title} · {Words.Get("Lesson.StepOf", room.At + 1, lesson.Steps.Count)}";
        (progress.Maximum, progress.Value) = (lesson.Steps.Count, room.At + (room.IsDone || now.Done is null ? 1 : 0));
        text.Text = lesson.TextOf(now);
        var wanted = lesson.TaskOf(now);
        task.Text = wanted is not null && room.IsDone ? Words.Get("Lesson.WellDone") : wanted;
        mark.Kind = room.IsDone ? "Check" : "Chev";
        todo.IsVisible = wanted is not null;
        sample.Text = lesson.SampleOf(now);
        written.IsVisible = sample.Text is not null && !room.IsDone;
        back.IsVisible = room.At > 0;
        var isReady = wanted is null || room.IsDone;
        forward.Content = Words.Get(!isReady ? "Lesson.Skip" : room.At + 1 == lesson.Steps.Count ? "Lesson.Finish" : "Lesson.Forward");
        forward.Classes.Set("primary", isReady);
        forward.Classes.Set("ghost", !isReady);
        // Where there is little room, only what is to be done.
        text.IsVisible = !IsShort || wanted is null;
        progress.IsVisible = !IsShort;
        buttons.IsVisible = !IsShort || isReady;
        skip.IsVisible = !buttons.IsVisible;
        ShowGuess(lesson, now);
        ShowGoals(lesson, now);
    }

    private void ShowGuess(Lesson lesson, LessonStep now)
    {
        answers.Children.Clear();
        answers.IsVisible = now.Guess is not null;
        why.IsVisible = now.Guess is not null && room.Answer is not null;
        if (now.Guess is not { } guess)
        {
            return;
        }
        var all = lesson.AnswersOf(now);
        for (var i = 0; i < all.Count; i++)
        {
            var at = i;
            var isRight = room.Answer is not null && i == guess.Right;
            var label = new TextBlock { Text = all[i], TextWrapping = TextWrapping.Wrap };
            var icon = new Icon { Kind = isRight ? "Check" : "Circle", Size = 14, Margin = new Thickness(0, 2, 8, 0), VerticalAlignment = VerticalAlignment.Top };
            DockPanel.SetDock(icon, Dock.Left);
            var button = new Button
            {
                Name = $"Answer{i}",
                Content = new DockPanel { Children = { icon, label } },
                HorizontalAlignment = HorizontalAlignment.Stretch,
                HorizontalContentAlignment = HorizontalAlignment.Left,
                // What was thought stays to be seen, beside what is right.
                IsEnabled = room.Answer is null || i == room.Answer || isRight,
                IsHitTestVisible = room.Answer is null,
            };
            AutomationProperties.SetName(button, all[i]);
            button.Click += (_, _) => room.Think(at);
            answers.Children.Add(button);
        }
        why.Text = room.Answer is null ? null : lesson.WhyOf(now);
        // Who has not said anything yet may still go on.
        forward.Content = Words.Get(room.Answer is null ? "Lesson.Skip" : "Lesson.Forward");
        forward.Classes.Set("primary", room.Answer is not null);
        forward.Classes.Set("ghost", room.Answer is null);
    }

    private LessonStep? goalsOf;
    private IReadOnlyList<string> drawn = [];

    private void ShowGoals(Lesson lesson, LessonStep now)
    {
        var isMission = now.Goals.Count > 0;
        goals.IsVisible = isMission && !isFolded;
        help.IsVisible = isMission && !isFolded;
        fold.IsVisible = isMission;
        if (!isMission)
        {
            (goalsOf, drawn) = (null, []);
            goals.Children.Clear();
            return;
        }
        ((Icon)fold.Content!).Kind = isFolded ? "Down" : "Up";
        var name = Words.Get(isFolded ? "Lesson.Unfold" : "Lesson.Fold");
        AutomationProperties.SetName(fold, name);
        ToolTip.SetTip(fold, name);
        var count = Words.Get("Lesson.GoalCount", now.Goals.Count(one => room.Reached.Contains(one.Id)), now.Goals.Count);
        step.Text = $"{Words.Get("Lesson.Mission")}: {lesson.Title} · {count}";
        (progress.Maximum, progress.Value) = (now.Goals.Count, room.Reached.Count);
        // The same buttons stay, or a click would be lost when something changes meanwhile.
        var isNew = goalsOf != now || !drawn.SequenceEqual(room.Reached);
        if (isNew)
        {
            (goalsOf, drawn) = (now, [.. room.Reached]);
            goals.Children.Clear();
        }
        foreach (var goal in isNew ? now.Goals : [])
        {
            var (isDone, said) = (room.Reached.Contains(goal.Id), lesson.TextOf(goal));
            var chip = new Button
            {
                Name = $"Goal-{goal.Id}",
                Content = new StackPanel
                {
                    Orientation = Orientation.Horizontal,
                    Spacing = 6,
                    Children = { new Icon { Kind = isDone ? "Check" : "Circle", Size = 14 }, new TextBlock { Text = said, Opacity = isDone ? 0.7 : 1 } },
                },
            };
            AutomationProperties.SetName(chip, Words.Get(isDone ? "Lesson.GoalDone" : "Lesson.GoalOpen", said));
            chip.Click += (_, _) =>
            {
                if (goal.Done is null)
                {
                    room.Tick(goal);
                }
                else if (!isDone)
                {
                    room.Help();
                }
                asked = goal;
                Show();
            };
            goals.Children.Add(chip);
        }
        if (asked is { Done: not null } reached && room.Reached.Contains(reached.Id))
        {
            // Nobody needs to know any more how that is done.
            asked = null;
        }
        help.Text = asked is { } wanted ? $"{lesson.TextOf(wanted)}: {lesson.HintOf(wanted)}" : Words.Get("Lesson.AskHint");
        help.Classes.Set("quiet", asked is null);
        help.IsVisible = !isFolded && !room.IsDone;
        text.IsVisible = !isFolded;
        buttons.IsVisible = !isFolded || room.IsDone;
        forward.Content = Words.Get(room.IsDone ? "Lesson.Finish" : "Lesson.Later");
        forward.Classes.Set("primary", room.IsDone);
        forward.Classes.Set("ghost", !room.IsDone);
    }

    private void Fit()
    {
        Width = IsDocked ? double.NaN : 320;
        Margin = IsDocked ? new Thickness(8, 8, 8, 0) : default;
        HorizontalAlignment = HorizontalAlignment.Stretch;
    }
}

/// <summary>What a panel is for, once.</summary>
internal sealed class HintCard : Border
{
    /// <summary>It looks like any other border of its class.</summary>
    protected override Type StyleKeyOverride => typeof(Border);

    private readonly PanelHints hints;
    private readonly TextBlock text = new() { TextWrapping = TextWrapping.Wrap };

    public HintCard(PanelHints hints)
    {
        this.hints = hints;
        Name = "HintCard";
        Classes.Add("dialog");
        Padding = new Thickness(14, 12);
        Width = 300;
        AutomationProperties.SetLiveSetting(text, AutomationLiveSetting.Polite);
        var close = new Button { Name = "HintClose", Content = Words.Get("Hint.Close"), Classes = { "primary" } };
        close.Click += (_, _) => hints.Close();
        var none = new Button { Name = "HintNone", Content = Words.Get("Hint.None"), Classes = { "ghost" } };
        none.Click += (_, _) => hints.TurnOff();
        Child = new StackPanel { Spacing = 10, Children = { text, new WrapPanel { ItemSpacing = 8, LineSpacing = 8, Children = { close, none } } } };
    }

    public void Show() => text.Text = hints.Panel is { } panel ? PanelHints.TextOf(panel) : null;
}
