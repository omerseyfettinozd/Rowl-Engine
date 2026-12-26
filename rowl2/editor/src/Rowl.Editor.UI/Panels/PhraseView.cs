// SPDX-License-Identifier: FSL-1.1-MIT
using System.Globalization;
using Avalonia;
using Avalonia.Automation;
using Avalonia.Controls;
using Avalonia.Input;
using Avalonia.Interactivity;
using Avalonia.Layout;
using Avalonia.Media;
using Avalonia.Threading;
using Avalonia.VisualTree;
using Rowl.Editor.Core;
using Rowl.Editor.Core.Blocks;
using Rowl.Editor.Core.ViewModels;
using Rowl.Editor.UI.Theme;

namespace Rowl.Editor.UI.Panels;

/// <summary>
/// A sentence whose parts are written in and chosen. As long as the parts are the same ones, only what
/// is in them changes, so that nobody loses the place they write at.
/// </summary>
internal sealed class PhraseView : UserControl
{
    private readonly PhraseHost host;
    private readonly List<Action<BlockPart>> takers = [];
    private IReadOnlyList<BlockPart> parts = [];

    /// <summary>Where somebody chose something, to come back to it.</summary>
    private string? wanted;

    public PhraseView(PhraseHost host)
    {
        this.host = host;
        VerticalAlignment = VerticalAlignment.Center;
        // Whoever chose nothing and went to another part stays there.
        AddHandler(GotFocusEvent, (_, what) => wanted = (what.Source as Control)?.Tag is string at && at != wanted ? null : wanted, RoutingStrategies.Bubble, handledEventsToo: true);
    }

    public void Take(IReadOnlyList<BlockPart> next)
    {
        if (parts.Count > 0 && BlockText.IsAlike(parts, next))
        {
            parts = next;
            foreach (var (taker, part) in takers.Zip(Flat(next)))
            {
                taker(part);
            }
        }
        else
        {
            var isHere = IsKeyboardFocusWithin;
            parts = next;
            takers.Clear();
            Content = Line(next);
            if (isHere)
            {
                wanted ??= "";
            }
        }
        if (wanted is not null)
        {
            // Not before the list from which it was chosen has gone.
            Dispatcher.UIThread.Post(Return, DispatcherPriority.Input);
        }
    }

    /// <summary>Everything somebody can come to with the keys, in its order.</summary>
    public IReadOnlyList<Control> Stops => [.. this.GetVisualDescendants().OfType<Control>().Where(one => one is TextBox or Button && one is { IsEffectivelyVisible: true, IsEffectivelyEnabled: true, Focusable: true })];

    /// <summary>Goes to what is still empty, or to the first part.</summary>
    /// <returns>Whether there is one.</returns>
    public bool Enter()
    {
        var stops = Stops;
        var first = stops.FirstOrDefault(one => one.Classes.Contains("empty") || one is TextBox { Text: null or "" }) ?? (stops is [var one, ..] ? one : null);
        return first?.Focus(NavigationMethod.Tab) == true;
    }

    /// <summary>Goes to the part beside the one where somebody is.</summary>
    public bool Step(int by)
    {
        var stops = Stops;
        var at = stops.ToList().FindIndex(one => one.IsKeyboardFocusWithin);
        return at >= 0 && at + by >= 0 && at + by < stops.Count && stops[at + by].Focus(NavigationMethod.Tab);
    }

    private void Return()
    {
        if (wanted is not { } at || !this.IsAttachedToVisualTree())
        {
            return;
        }
        wanted = null;
        if (TopLevel.GetTopLevel(this)?.FocusManager?.GetFocusedElement() is Control and not TopLevel and var here && !this.IsVisualAncestorOf(here) && !here.IsVisualAncestorOf(this))
        {
            // Somebody is somewhere else already.
            return;
        }
        var stops = Stops;
        var isNew = at.EndsWith("/-", StringComparison.Ordinal);
        var way = isNew ? at[..^1] : at;
        bool IsThere(Control one) => one.Tag is string own && (own == way || own.StartsWith(isNew ? way : way + "/", StringComparison.Ordinal));
        var goal = at.Length == 0 ? null : isNew ? stops.LastOrDefault(one => IsThere(one) && !one.Classes.Contains("mark"))
            : stops.FirstOrDefault(one => IsThere(one) && one.Classes.Contains("empty")) ?? stops.FirstOrDefault(IsThere);
        (goal ?? (stops is [var first, ..] ? first : null))?.Focus(NavigationMethod.Tab);
    }

    private void Pick(BlockPart part)
    {
        wanted = part.At;
        _ = host.PickAsync(part.At, part.Label);
    }

    // --- Parts ---

    /// <summary>Everything in the order in which the controls are made.</summary>
    private static IEnumerable<BlockPart> Flat(IEnumerable<BlockPart> parts) =>
        parts.SelectMany(part => part is BlockGroup group ? Flat(group.Parts).Prepend(group) : [part]);

    private WrapPanel Line(IReadOnlyList<BlockPart> all)
    {
        var line = new WrapPanel { ItemSpacing = 5, LineSpacing = 3, VerticalAlignment = VerticalAlignment.Center };
        foreach (var part in all)
        {
            line.Children.Add(part switch
            {
                BlockWord word => Word(word),
                BlockBox box => Box(box),
                BlockPick pick => Choose(pick),
                BlockMore more => More(more),
                BlockGroup group => Group(group),
                _ => new Panel(),
            });
        }
        return line;
    }

    private TextBlock Word(BlockWord word)
    {
        takers.Add(_ => { });
        return new TextBlock { Text = word.Text, TextWrapping = TextWrapping.Wrap, VerticalAlignment = VerticalAlignment.Center };
    }

    private Button Choose(BlockPick pick)
    {
        var now = pick;
        var icon = new Icon { Size = 12, VerticalAlignment = VerticalAlignment.Center };
        var text = new TextBlock { TextTrimming = TextTrimming.CharacterEllipsis, MaxWidth = 260, VerticalAlignment = VerticalAlignment.Center };
        var button = new Button { Classes = { "chip", "part" }, Content = new StackPanel { Orientation = Orientation.Horizontal, Spacing = 5, Children = { icon, text } }, VerticalAlignment = VerticalAlignment.Center };
        button.Click += (_, _) => Pick(now);
        void Show(BlockPart part)
        {
            now = (BlockPick)part;
            (icon.Kind, icon.IsVisible, text.Text, button.Tag) = (now.Icon, now.Icon.Length > 0, now.Text, now.At);
            button.Classes.Set("empty", now.IsEmpty);
            AutomationProperties.SetName(button, $"{now.Label}: {now.Text}");
            ToolTip.SetTip(button, now.Label);
        }
        Show(pick);
        takers.Add(Show);
        return button;
    }

    private Button More(BlockMore more)
    {
        BlockPart now = more;
        var button = Rows.Small("Plus", more.Label, () => Pick(now));
        button.Classes.AddRange(["mark", "also"]);
        button.Tag = more.At;
        takers.Add(part => (now, button.Tag) = (part, part.At));
        return button;
    }

    /// <summary>Lets something else stand there.</summary>
    private Button Other(Func<BlockPart> now)
    {
        var button = Rows.Small("Down", Words.Get("Block.Change", now().Label), () => Pick(now()));
        button.Classes.AddRange(["mark", "also"]);
        return button;
    }

    private Border Group(BlockGroup group)
    {
        BlockPart now = group;
        Button? other = null;
        takers.Add(part =>
        {
            now = part;
            other!.Tag = part.At;
            AutomationProperties.SetName(other, Words.Get("Block.Change", BlockText.Say(((BlockGroup)part).Parts)));
        });
        var own = takers[^1];
        var line = Line(group.Parts);
        other = Other(() => now);
        own(group);
        // Beside all of it, however many lines that takes.
        DockPanel.SetDock(other, Dock.Right);
        return new Border { Classes = { "group" }, Child = new DockPanel { Children = { other, line } }, VerticalAlignment = VerticalAlignment.Center };
    }

    private TextBox Box(BlockBox part)
    {
        var now = part;
        // The project has its own steps to take back.
        var box = new TextBox { Classes = { "part" }, IsUndoEnabled = false, Text = part.Text, Tag = part.At, VerticalAlignment = VerticalAlignment.Center };
        var known = part.Text;
        (box.MinWidth, box.MaxWidth) = part.Kind switch
        {
            BoxKind.Number => (44, 160),
            BoxKind.Code or BoxKind.Note => (180, 640),
            _ => (72, 320),
        };
        if (part.Kind is BoxKind.Code)
        {
            (box.AcceptsReturn, box.FontFamily) = (true, FontFamily.Parse("monospace"));
        }
        if (part.Kind is BoxKind.Text or BoxKind.Code or BoxKind.Note)
        {
            box.TextWrapping = TextWrapping.Wrap;
        }
        void Catch()
        {
            if ((box.Text ?? "") is var text && text != known)
            {
                known = text;
                box.Classes.Set("mistaken", !host.Write(now.At, text));
            }
        }
        void Show(BlockPart next)
        {
            var isOld = next is BlockBox { Text: var text } && text == now.Text && box.Classes.Contains("mistaken");
            now = (BlockBox)next;
            box.Tag = now.At;
            AutomationProperties.SetName(box, now.Label);
            // What is being written may say the same in another way, such as 1,5.
            if (now.Text != known && !(box.IsKeyboardFocusWithin && (isOld || IsSame(now, known))))
            {
                box.Text = known = now.Text;
                box.Classes.Set("mistaken", false);
            }
        }
        box.TextChanged += (_, _) => Catch();
        box.LostFocus += (_, _) =>
        {
            Catch();
            if (box.Classes.Contains("mistaken") || known != now.Text)
            {
                // What cannot stand there is not kept.
                box.Text = known = now.Text;
                box.Classes.Set("mistaken", false);
            }
            host.Leave();
        };
        Show(part);
        takers.Add(Show);
        if (part.HasList)
        {
            box.InnerRightContent = Other(() => now);
        }
        return box;
    }

    /// <summary>Whether what is written in a box is what the block has.</summary>
    private static bool IsSame(BlockBox part, string text) => part.Kind switch
    {
        BoxKind.Number => double.TryParse(text.Trim().Replace(',', '.').Replace('−', '-'), CultureInfo.InvariantCulture, out var one) && double.TryParse(part.Text, CultureInfo.InvariantCulture, out var other) && one == other,
        BoxKind.Name => text.Trim() == part.Text,
        BoxKind.Names => string.Join(", ", text.Split(',', StringSplitOptions.TrimEntries | StringSplitOptions.RemoveEmptyEntries)) == part.Text,
        _ => false,
    };
}
