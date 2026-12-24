// SPDX-License-Identifier: FSL-1.1-MIT
using System.Globalization;
using Rowl.Editor.Core.Panels;

namespace Rowl.Editor.Core.ViewModels;

/// <summary>Something that can be done with a key or from a list.</summary>
/// <param name="Id">Stays the same for ever: keys that somebody chose are saved with it.</param>
/// <param name="Keys">Such as <c>Alt+F</c>, several with <c>|</c> between them, or nothing.</param>
public sealed record EditorAction(string Id, string Name, string Keys, Action Run, Func<bool> CanRun)
{
    /// <summary>Tells whether there was something to do.</summary>
    public bool TryRun()
    {
        if (!CanRun())
        {
            return false;
        }
        Run();
        return true;
    }
}

/// <summary>The one list of everything that can be done.</summary>
public sealed class ActionRegistry
{
    private readonly List<EditorAction> all = [];

    public IReadOnlyList<EditorAction> All => all;

    public EditorAction Find(string id) => all.Find(action => action.Id == id) ?? throw new KeyNotFoundException($"There is no action {id}.");

    public void Add(string id, string keys, Action run, Func<bool>? can = null) =>
        Add(new EditorAction(id, Words.Get($"Action.{id}"), keys, run, can ?? (() => true)));

    public void Add(EditorAction action)
    {
        if (all.Exists(other => other.Id == action.Id))
        {
            throw new ArgumentException($"There is an action {action.Id} already.", nameof(action));
        }
        all.Add(action);
    }
}

/// <summary>Moves panels with the keyboard.</summary>
public static class DeskActions
{
    /// <summary>How far an edge goes with one key.</summary>
    private const double Step = 32;

    internal static void AddTo(ActionRegistry actions, ShellViewModel shell)
    {
        for (var number = 1; number <= 9; number++)
        {
            var (at, text) = (number - 1, number.ToString(CultureInfo.InvariantCulture));
            string? There() => shell.Desk.Workspaces.ElementAtOrDefault(at)?.Id;
            actions.Add(new EditorAction(
                $"workspace-{text}", Words.Get("Action.workspace", text), $"Alt+{text}",
                () => shell.Arrange(desk => desk.GoTo(There()!)), () => There() is not null));
            actions.Add(new EditorAction(
                $"send-{text}", Words.Get("Action.send", text), $"Alt+Shift+{text}",
                () => shell.Arrange(desk => desk.Send(desk.Now.Focus!, There()!, shell.Room)),
                () => There() is not null && shell.Desk.Now.Focus is not null));
        }
        foreach (var (name, key, side) in new[]
        {
            ("left", "Left", PanelSide.Left), ("right", "Right", PanelSide.Right),
            ("up", "Up", PanelSide.Above), ("down", "Down", PanelSide.Below),
        })
        {
            string? Beside() => shell.Desk.Now is { Focus: { } focus, Full: null } ? shell.Desk.Neighbour(focus, side, shell.Room) : null;
            actions.Add($"focus-{name}", $"Alt+{key}", () => shell.Arrange(desk => desk.FocusOn(Beside()!)), () => Beside() is not null);
            actions.Add($"swap-{name}", $"Alt+Shift+{key}", () => shell.Arrange(desk => desk.Swap(desk.Now.Focus!, Beside()!)), () => Beside() is not null);
            var by = side is PanelSide.Left or PanelSide.Above ? -Step : Step;
            Panel($"edge-{name}", $"Ctrl+Alt+{key}", (desk, panel) => desk.MoveEdge(panel, side is PanelSide.Above or PanelSide.Below, by, shell.Room));
        }
        Panel("full", "Alt+F", (desk, panel) => desk.ToggleFull(panel));
        Panel("loose", "Alt+Space", (desk, panel) => desk.Now.Loose.Any(loose => loose.Panel == panel)
            ? desk.Fasten(panel, shell.Room)
            : desk.Loosen(panel, Middle(shell.Room)));
        Panel("close-panel", "Alt+Q", (desk, panel) => desk.Close(panel));
        Panel("turn", "Alt+J", (desk, panel) => desk.Turn(panel));

        void Panel(string id, string keys, Func<Desk, string, Desk> change) => actions.Add(
            id, keys, () => shell.Arrange(desk => change(desk, desk.Now.Focus!)), () => shell.Desk.Now.Focus is not null);
    }

    /// <summary>Half as large as everything, and in the middle.</summary>
    public static Area Middle(Area room) => new(room.Width / 4, room.Height / 4, room.Width / 2, room.Height / 2);
}
