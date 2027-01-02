// SPDX-License-Identifier: FSL-1.1-MIT
using Rowl.Editor.Core.Panels;
using Panel = Rowl.Editor.Core.ViewModels.BuiltInPanels;

namespace Rowl.Editor.Core.ViewModels.Lessons;

/// <summary>
/// The panels while somebody takes a lesson: the workspaces that the editor comes with, in each only what
/// the lesson needs. However somebody arranged their own, what a lesson shows is always to be seen, large
/// enough and with nothing else around it.
/// </summary>
public static class LessonDesk
{
    /// <summary>The same workspaces as always, but with more room for what the player sees, and for what a lesson brings along.</summary>
    private static IReadOnlyList<Workspace> Whole { get; } =
    [
        One("write", Beside(0.2, Tabs(Panel.Scenes), Beside(0.56, Tabs(Panel.Script, Panel.Code, Panel.Endings, Panel.Achievements, Panel.Gallery, Panel.MusicRoom, Panel.Export, Panel.Share), Above(0.5,
            Tabs(Panel.Scene, Panel.Game), Tabs(Panel.Inspector, Panel.Variables, Panel.Issues, Panel.History, Panel.Log))))),
        One("flow", Beside(0.68, Tabs(Panel.Flow), Above(0.5, Tabs(Panel.Scene, Panel.Game), Tabs(Panel.Inspector)))),
        One("scene", Beside(0.22, Above(0.45, Tabs(Panel.Scenes), Tabs(Panel.Objects)), Beside(0.68,
            Above(0.6, Tabs(Panel.Scene, Panel.Game), Tabs(Panel.Assets, Panel.Items)), Tabs(Panel.Inspector)))),
        One("cast", Beside(0.66, Tabs(Panel.Characters, Panel.Game), Tabs(Panel.Inspector, Panel.Assets))),
        One("sound", Beside(0.62, Tabs(Panel.Sounds), Above(0.45, Tabs(Panel.Scene, Panel.Game), Tabs(Panel.Assets, Panel.Inspector)))),
        One("motion", Beside(0.22, Tabs(Panel.Objects), Beside(0.68, Tabs(Panel.Motion, Panel.Game), Tabs(Panel.Inspector)))),
        One("screens", Beside(0.66, Tabs(Panel.Screens, Panel.Styles, Panel.Game), Tabs(Panel.Inspector, Panel.Assets))),
        One("translate", Beside(0.62, Tabs(Panel.Translations), Above(0.5, Tabs(Panel.Scene), Tabs(Panel.Inspector)))),
    ];

    /// <summary>The desk of a lesson; null for one in which somebody arranges their own.</summary>
    public static Desk? Of(Lesson lesson)
    {
        ArgumentNullException.ThrowIfNull(lesson);
        if (lesson.Place == LessonPlace.Own)
        {
            return null;
        }
        if (lesson.Place == LessonPlace.Usual)
        {
            return BuiltInPanels.DefaultDesk;
        }
        var needed = lesson.Steps.Select(step => step.Panel).OfType<string>().Concat(lesson.Brings).ToHashSet();
        if (lesson.Steps.Any(step => step.At?.Split('|').Contains("Play") == true))
        {
            needed.Add(Panel.Game);
        }
        List<Workspace> places = [.. Whole.Select(one =>
        {
            // What a workspace is there for stays, or nobody would know where they are.
            var main = BuiltInPanels.MainOf(one);
            return Focused(one with { Tiles = one.Tiles!.Only(panel => panel == main || needed.Contains(panel)) });
        })];
        // It begins where most of it is done; the first of equals is the one in which stories are written.
        var first = lesson.Steps.FirstOrDefault(step => step.Panel is not null)?.Panel;
        var begin = places.FirstOrDefault(one => one.Id == lesson.In) ?? places.Where(one => first is null || one.Has(first)).MaxBy(one => lesson.Steps.Count(step => step.Panel is { } panel && one.Has(panel))) ?? places[0];
        return new Desk([.. places]) with { Current = begin.Id };
    }

    /// <summary>
    /// The workspace that is seen, as this step needs it: what the player sees is shown large, or nobody could
    /// read it; in every other step all is where it was. Who opened other panels meanwhile keeps them.
    /// </summary>
    /// <param name="step">Null for what all steps have in common.</param>
    public static Desk For(Desk now, Lesson lesson, LessonStep? step)
    {
        ArgumentNullException.ThrowIfNull(now);
        if (Of(lesson)?.Workspaces.FirstOrDefault(one => one.Id == now.Current)?.Tiles is not { } calm || now.Now.Tiles is not { } tiles || tiles.Panels.Except(calm.Panels).Any())
        {
            return now;
        }
        foreach (var (box, _) in tiles.Boxes(new Area(0, 0, 1, 1)))
        {
            calm = calm.Show(box.Front);
        }
        var wanted = step?.Panel is Panel.Scene or Panel.Game ? Widened(calm, step.Panel, false) : calm;
        return now with { Workspaces = [.. now.Workspaces.Select(one => one.Id == now.Current ? one with { Tiles = wanted } : one)] };
    }

    /// <summary>
    /// What is beside a panel leaves it most of the room, but stays large enough for the card to lie on; what is
    /// above or below it goes away for this step, if the card has another place.
    /// </summary>
    private static PanelLayout Widened(PanelLayout tiles, string panel, bool isBeside)
    {
        if (tiles is not SplitLayout split || !split.Panels.Contains(panel))
        {
            return tiles;
        }
        var isFirst = split.First.Panels.Contains(panel);
        var inner = Widened(isFirst ? split.First : split.Second, panel, isBeside || !split.Stacked);
        return split.Stacked && isBeside ? inner
            : isFirst ? split with { First = inner, Share = Math.Max(split.Share, 0.7) }
            : split with { Second = inner, Share = Math.Min(split.Share, 0.3) };
    }

    /// <summary>What somebody had before, with the workspaces that they made meanwhile.</summary>
    public static Desk Back(Desk own, Desk now)
    {
        ArgumentNullException.ThrowIfNull(own);
        ArgumentNullException.ThrowIfNull(now);
        var back = own;
        foreach (var made in now.Workspaces.Where(one => one.Name is not null))
        {
            var with = back.AddWorkspace(made.Name!);
            back = with with
            {
                Workspaces = [.. with.Workspaces.Select(one => one.Id == with.Current ? made with { Id = one.Id } : one)],
                Current = own.Current,
            };
        }
        return back;
    }

    private static Workspace One(string id, PanelLayout tiles) => Focused(new Workspace(id, tiles));

    private static Workspace Focused(Workspace one) => one with { Focus = BuiltInPanels.MainOf(one) ?? one.Tiles?.Panels.FirstOrDefault() };

    private static TabsLayout Tabs(params string[] panels) => new(panels);

    private static SplitLayout Beside(double share, PanelLayout first, PanelLayout second) => new(false, share, first, second);

    private static SplitLayout Above(double share, PanelLayout first, PanelLayout second) => new(true, share, first, second);
}
