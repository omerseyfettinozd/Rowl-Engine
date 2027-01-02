// SPDX-License-Identifier: FSL-1.1-MIT
using System.ComponentModel;
using Avalonia;
using Avalonia.Automation;
using Avalonia.Controls;
using Avalonia.Controls.Primitives;
using Avalonia.Controls.Shapes;
using Avalonia.Controls.Presenters;
using Avalonia.Controls.Templates;
using Avalonia.Input;
using Avalonia.Input.Platform;
using Avalonia.Input.TextInput;
using Avalonia.Interactivity;
using Avalonia.Layout;
using Avalonia.Media;
using Avalonia.Styling;
using Avalonia.Threading;
using Avalonia.VisualTree;
using Rowl.Editor.Core;
using Rowl.Editor.Core.Script;
using Rowl.Editor.Core.ViewModels;
using Rowl.Editor.UI.Theme;

namespace Rowl.Editor.UI.Panels;

/// <summary>A scene to write in from its beginning to its end. Only the rows that are seen are made.</summary>
public sealed class ScriptView : UserControl
{
    private readonly ScriptViewModel model;
    private readonly ItemsControl list;
    private readonly StackPanel nothing;
    private readonly RowBar bar;
    private readonly TextBlock notice = new() { Classes = { "mistake" }, TextWrapping = TextWrapping.Wrap, Margin = new Thickness(16, 6) };

    public ScriptView(ScriptViewModel model)
    {
        this.model = model;
        DataContext = model;
        list = new ItemsControl
        {
            ItemsSource = model.Rows,
            ItemsPanel = new FuncTemplate<Panel?>(() => new VirtualizingStackPanel()),
            ItemTemplate = new FuncDataTemplate<ScriptRow>((row, _) => row is null ? null : new ScriptRowView(row, model)),
            Margin = new Thickness(0, 24, 0, 160),
        };
        // The panel throws away rows that nobody sees. While a text grows, that can for a moment be the row it is
        // written in, unless the list says that this one is in use; a ListBox does so by itself.
        list.AddHandler(GotFocusEvent, (_, what) =>
        {
            if ((what.Source as Visual)?.GetSelfAndVisualAncestors().FirstOrDefault(one => one.GetVisualParent() == list.ItemsPanelRoot) is Control row)
            {
                KeyboardNavigation.SetTabOnceActiveElement(list, row);
            }
        }, handledEventsToo: true);
        var make = new Button { Content = Words.Get("Script.AddScene"), Classes = { "primary" }, HorizontalAlignment = HorizontalAlignment.Center };
        make.Click += (_, _) => model.AddScene(Words.Get("Script.NewScene"), null, leads: false, go: true);
        nothing = new StackPanel
        {
            Spacing = 12,
            VerticalAlignment = VerticalAlignment.Center,
            Margin = new Thickness(24),
            Children = { new TextBlock { Text = Words.Get("Script.Empty"), Classes = { "second" }, TextWrapping = TextWrapping.Wrap, TextAlignment = TextAlignment.Center }, make },
        };
        AutomationProperties.SetLiveSetting(notice, AutomationLiveSetting.Assertive);
        DockPanel.SetDock(notice, Dock.Top);
        bar = new RowBar(model);
        DockPanel.SetDock(bar, Dock.Bottom);
        Content = new DockPanel { Children = { notice, bar, new Panel { Children = { new ScrollViewer { Content = list }, nothing } } } };
    }

    protected override void OnAttachedToVisualTree(VisualTreeAttachmentEventArgs e)
    {
        base.OnAttachedToVisualTree(e);
        model.PropertyChanged += OnModel;
        model.Went += Go;
        model.Filled += bar.Show;
        OnModel(null, null);
    }

    protected override void OnDetachedFromVisualTree(VisualTreeAttachmentEventArgs e)
    {
        model.PropertyChanged -= OnModel;
        model.Went -= Go;
        model.Filled -= bar.Show;
        base.OnDetachedFromVisualTree(e);
    }

    /// <summary>On a phone the buttons of a row would lie on what is written; there they are below, for the row the author is in.</summary>
    protected override void OnSizeChanged(SizeChangedEventArgs e)
    {
        base.OnSizeChanged(e);
        const double Narrow = 520;
        bar.IsWanted = e.NewSize.Width < Narrow;
        Classes.Set("narrow", bar.IsWanted);
    }

    private void OnModel(object? sender, PropertyChangedEventArgs? what)
    {
        bar.Show();
        nothing.IsVisible = model.Scene is null;
        (notice.Text, notice.IsVisible) = (model.Notice, model.Notice is not null);
    }

    /// <summary>
    /// The keyboard must be there at once: the next letter may already be on its way. So the row is made now
    /// and not when the window is drawn again.
    /// </summary>
    private void Go(ScriptRow row, int at)
    {
        if (model.Rows.IndexOf(row) is >= 0 and var index)
        {
            list.UpdateLayout();
            if (list.ContainerFromIndex(index) is null)
            {
                // With what comes after it, such as the place for another option.
                list.ScrollIntoView(Math.Min(index + 1, model.Rows.Count - 1));
                list.UpdateLayout();
                list.ScrollIntoView(index);
                list.UpdateLayout();
            }
            if (list.ContainerFromIndex(index)?.FindDescendantOfType<ScriptRowView>() is { } view)
            {
                // A game that stops here is still played with the keys; they would write into the story.
                if (TopLevel.GetTopLevel(this)?.FocusManager?.GetFocusedElement() is not GameSurface)
                {
                    view.Take(at);
                }
                view.BringIntoView();
            }
        }
    }
}

/// <summary>What can be done with the row that the author is in, where the thumb is.</summary>
internal sealed class RowBar : Border
{
    private readonly ScriptViewModel script;
    private readonly Button who;
    private readonly Button face;
    private readonly UniformGrid all = new() { Rows = 1 };
    private bool isWanted;

    public RowBar(ScriptViewModel script)
    {
        this.script = script;
        Classes.Add("rowbar");
        AutomationProperties.SetName(this, Words.Get("Script.More"));
        who = Add("Person", "Script.Speaker", script.OfferTellers);
        face = Add("UserEdit", "Script.Expression", script.OfferExpressions);
        Add("Plus", "Script.Insert", row => script.Offer(row));
        Add("Trash", "Script.RemoveShort", script.Remove).Classes.Add("danger");
        Child = all;
        IsVisible = false;
    }

    protected override Type StyleKeyOverride => typeof(Border);

    public bool IsWanted
    {
        get => isWanted;
        set
        {
            isWanted = value;
            Show();
        }
    }

    public void Show()
    {
        var row = script.Current is { Kind: PartKind.Line or PartKind.Prompt or PartKind.Option or PartKind.Exit } now ? now : null;
        IsVisible = isWanted && row is not null;
        who.IsVisible = row?.Kind == PartKind.Line;
        face.IsVisible = who.IsVisible && script.Characters.Any(one => one.Id == row!.Part.Who.Character && one.Expressions.Count > 0);
        all.Columns = all.Children.Count(one => one.IsVisible);
    }

    private Button Add(string icon, string word, Action<ScriptRow> run)
    {
        // The keyboard stays where the author writes.
        var button = new Button
        {
            Classes = { "place", "low" },
            Focusable = false,
            Content = new StackPanel
            {
                Spacing = 1,
                Children =
                {
                    new Icon { Kind = icon, Size = 16, HorizontalAlignment = HorizontalAlignment.Center },
                    new TextBlock { Text = Words.Get(word), TextAlignment = TextAlignment.Center, TextTrimming = TextTrimming.CharacterEllipsis },
                },
            },
        };
        AutomationProperties.SetName(button, Words.Get(word));
        button.Click += (_, _) =>
        {
            if (script.Current is { } row)
            {
                run(row);
            }
        };
        all.Children.Add(button);
        return button;
    }
}

/// <summary>One row: a line, an option, or where the story goes on.</summary>
internal sealed class ScriptRowView : UserControl
{
    private readonly ScriptRow row;
    private readonly ScriptViewModel script;
    private readonly TextBox? box;
    private readonly Control focus;
    private readonly Border frame = new() { Classes = { "row" } };
    private readonly Border mark;
    private Action refresh = () => { };
    private Action catchWhen = () => { };
    private ConditionBox? condition;
    private string shown = "";

    public ScriptRowView(ScriptRow row, ScriptViewModel script)
    {
        (this.row, this.script) = (row, script);
        mark = new Border { Classes = { "mark" }, Child = new Ellipse { Width = 9, Height = 9 }, IsVisible = row.Kind is PartKind.Title or PartKind.Line or PartKind.Prompt };
        mark.PointerPressed += (_, what) =>
        {
            what.Handled = true;
            script.ToggleStop(row);
        };
        ToolTip.SetTip(mark, Words.Get("Action.play-mark"));
        Content = new Panel { MaxWidth = 672, Children = { frame, mark } };
        switch (row.Kind)
        {
            case PartKind.Title:
                box = Box("Script.Title");
                box.Classes.Add("name");
                frame.Classes.Add("plain");
                frame.Child = new StackPanel { Spacing = 6, Margin = new Thickness(0, 0, 0, 16), Children = { box, Around() } };
                focus = box;
                break;
            case PartKind.Line:
                box = Box("Script.LineHint");
                frame.Child = Line(box);
                focus = box;
                break;
            case PartKind.Prompt:
                box = Box("Script.PromptHint");
                frame.Child = new StackPanel
                {
                    Spacing = 4,
                    Margin = new Thickness(0, 12, 0, 0),
                    Children = { Label("Choice", Words.Get("Script.PlayerChooses")), box },
                };
                focus = box;
                break;
            case PartKind.Option:
                box = Box("Script.OptionHint");
                frame.Classes.Add("option");
                var to = Target();
                box.VerticalAlignment = VerticalAlignment.Center;
                frame.Child = new StackPanel
                {
                    Children = { new DockPanel { Children = { Tools(Dock.Right), new Beside(box, to) } }, Condition() },
                };
                focus = box;
                break;
            case PartKind.Exit:
                var next = Target();
                frame.Child = new StackPanel
                {
                    Children =
                    {
                        new DockPanel
                        {
                            Children = { Tools(Dock.Right), new WrapPanel { ItemSpacing = 8, Children = { Label("Jump", Words.Get("Script.Then")), next } } },
                        },
                        Condition(),
                    },
                };
                focus = next;
                break;
            case PartKind.AddOption:
                focus = Plain("Script.AddOption", () => script.AddOption(null));
                frame.Classes.Add("plain");
                frame.Padding = new Thickness(8, 0);
                frame.Child = focus;
                break;
            default:
                focus = Plain("Script.End", () => script.Begin(null));
                // Whoever simply goes on writing has a new line.
                focus.AddHandler(TextInputEvent, (_, what) =>
                {
                    if (!string.IsNullOrWhiteSpace(what.Text) && script.Rows.Contains(row))
                    {
                        what.Handled = true;
                        script.Begin(null);
                        (TopLevel.GetTopLevel(this)?.FocusManager?.GetFocusedElement() as TextBox)?.RaiseEvent(new TextInputEventArgs { RoutedEvent = TextInputEvent, Text = what.Text });
                    }
                }, RoutingStrategies.Tunnel);
                frame.Classes.Add("plain");
                frame.Padding = new Thickness(4, 8);
                frame.Child = focus;
                break;
        }
        AddHandler(KeyDownEvent, OnKeys, RoutingStrategies.Tunnel);
        GotFocus += (_, _) => script.Current = row;
    }

    protected override void OnAttachedToVisualTree(VisualTreeAttachmentEventArgs e)
    {
        base.OnAttachedToVisualTree(e);
        row.PropertyChanged += OnRow;
        script.Filled += Refresh;
        script.Changing += Catch;
        Refresh();
    }

    protected override void OnDetachedFromVisualTree(VisualTreeAttachmentEventArgs e)
    {
        row.PropertyChanged -= OnRow;
        script.Filled -= Refresh;
        script.Changing -= Catch;
        base.OnDetachedFromVisualTree(e);
    }

    private void OnRow(object? sender, PropertyChangedEventArgs what) => Refresh();

    /// <summary>
    /// A box tells a little later what was written in it. Whatever comes before that, such as Enter, has to
    /// know it, or the last letters would be lost.
    /// </summary>
    private void Catch()
    {
        if (box is not null)
        {
            Changed(box);
        }
        catchWhen();
    }

    private void Refresh()
    {
        frame.Classes.Set("off", row.Part.IsOff);
        frame.Classes.Set("played", script.IsPlayed(row));
        mark.Classes.Set("on", script.Stops(row));
        if (box is not null && (box.Text ?? "") != row.Text)
        {
            // The letters before the place where somebody writes may have become something else.
            var behind = (box.Text ?? "").Length - box.CaretIndex;
            box.Text = shown = row.Text;
            box.CaretIndex = Math.Max(row.Text.Length - behind, 0);
        }
        refresh();
    }

    /// <summary>The author goes on here.</summary>
    public void Take(int at)
    {
        focus.Focus();
        if (box is not null)
        {
            var length = (box.Text ?? "").Length;
            box.CaretIndex = at < 0 ? length : Math.Min(at, length);
            if (at == ScriptViewModel.All)
            {
                box.SelectAll();
            }
        }
        if (at == ScriptViewModel.InCondition)
        {
            condition?.Enter();
        }
    }

    private TextBox Box(string hint)
    {
        var text = new TextBox
        {
            Classes = { "story" },
            PlaceholderText = Words.Get(hint),
            Text = row.Text,
            AcceptsReturn = row.Kind != PartKind.Title,
            // The project has its own steps to take back.
            IsUndoEnabled = false,
        };
        shown = row.Text;
        TextInputOptions.SetMultiline(text, row.Kind != PartKind.Title);
        TextInputOptions.SetAutoCapitalization(text, true);
        AutomationProperties.SetName(text, Words.Get(row.Kind switch
        {
            PartKind.Title => "Script.Title",
            PartKind.Prompt => "Script.PromptHint",
            PartKind.Option => "Script.OptionHint",
            _ => "Script.Line",
        }));
        text.TextChanged += (_, _) => Changed(text);
        text.LostFocus += (_, _) =>
        {
            Catch();
            row.Leave();
        };
        text.AddHandler(TextInputEvent, OnInput, RoutingStrategies.Tunnel);
        text.AddHandler(TextBox.PastingFromClipboardEvent, OnPaste);
        return text;
    }

    private void Changed(TextBox text)
    {
        var now = text.Text ?? "";
        if (now == shown)
        {
            return;
        }
        var old = shown;
        shown = now;
        // Within a word it is a letter like any other, as in "and/or".
        if (row.Kind is PartKind.Line or PartKind.Option && now.Length == old.Length + 1 && now[..^1] == old && (now == "/" || (now.EndsWith(" /", StringComparison.Ordinal) && row.Kind == PartKind.Line)))
        {
            var typed = now == "/" ? "/" : " /";
            text.Text = shown = row.Text = now[..^typed.Length];
            script.Offer(row, typed);
            return;
        }
        row.Text = now;
        Refresh();
    }

    /// <summary>Keyboards on a screen send a new line as a letter.</summary>
    private void OnInput(object? sender, TextInputEventArgs what)
    {
        Catch();
        if (box is not null && what.Text is { } text && text.IndexOfAny(['\n', '\r']) >= 0)
        {
            what.Handled = true;
            // Somebody who speaks to the device gives several lines at once.
            var lines = text.ReplaceLineEndings("\n").Split('\n');
            box.SelectedText = lines[0];
            var here = this;
            foreach (var line in lines.Skip(1))
            {
                here.Enter();
                if (TopLevel.GetTopLevel(this)?.FocusManager?.GetFocusedElement() is not TextBox next
                    || next.FindAncestorOfType<ScriptRowView>() is not { } there || there == here || there.box != next)
                {
                    break;
                }
                next.SelectedText = line;
                here = there;
            }
        }
    }

    private void Enter()
    {
        if (box is not null)
        {
            script.Enter(row, Math.Min(box.SelectionStart, box.SelectionEnd), Math.Max(box.SelectionStart, box.SelectionEnd));
        }
    }

    private async void OnPaste(object? sender, RoutedEventArgs what)
    {
        if (row.Kind != PartKind.Line || box is null || TopLevel.GetTopLevel(this)?.Clipboard is not { } clipboard)
        {
            return;
        }
        what.Handled = true;
        try
        {
            if (await clipboard.TryGetTextAsync() is not { Length: > 0 } text)
            {
                return;
            }
            if (text.Trim().Contains('\n', StringComparison.Ordinal))
            {
                script.Paste(row, Math.Min(box.SelectionStart, box.SelectionEnd), Math.Max(box.SelectionStart, box.SelectionEnd), text);
            }
            else
            {
                box.SelectedText = text.ReplaceLineEndings("");
            }
        }
        catch (Exception error) when (error is not OutOfMemoryException)
        {
            // Another program holds the clipboard, and each system says so in its own way.
        }
    }

    private void OnKeys(object? sender, KeyEventArgs what)
    {
        Catch();
        var held = what.KeyModifiers;
        if (box is null || !box.IsFocused)
        {
            if (held == KeyModifiers.None && what.Key is Key.Up or Key.Down && focus.IsFocused)
            {
                what.Handled = Beside(what.Key == Key.Up ? -1 : 1);
            }
            else if (held == KeyModifiers.None && what.Key is Key.Back or Key.Delete && focus.IsFocused && row.Kind == PartKind.Exit)
            {
                what.Handled = true;
                script.Remove(row);
            }
            return;
        }
        var (text, caret) = (box.Text ?? "", box.CaretIndex);
        var nothing = box.SelectionStart == box.SelectionEnd;
        switch (what.Key)
        {
            case Key.Enter when held == KeyModifiers.None:
                what.Handled = true;
                Enter();
                break;
            case Key.Enter when held == KeyModifiers.Shift && row.Kind != PartKind.Title:
                what.Handled = true;
                box.SelectedText = "\n";
                break;
            case Key.Back or Key.Delete when held == KeyModifiers.None && text.Length == 0:
                what.Handled = true;
                script.Remove(row);
                break;
            case Key.Tab when text.Length == 0 && row.Kind == PartKind.Line && held is KeyModifiers.None or KeyModifiers.Shift:
                what.Handled = true;
                script.TellNext(row, held == KeyModifiers.Shift ? -1 : 1);
                break;
            case Key.Up when held == KeyModifiers.None && nothing && LineOf(caret) is (0, _):
                what.Handled = Beside(-1);
                break;
            case Key.Down when held == KeyModifiers.None && nothing && LineOf(caret) is var (line, last) && line == last:
                what.Handled = Beside(1);
                break;
            case Key.B when held == Command:
                what.Handled = true;
                Wrap("b");
                break;
            case Key.I when held == Command:
                what.Handled = true;
                Wrap("i");
                break;
        }
    }

    private static KeyModifiers Command => OperatingSystem.IsMacOS() ? KeyModifiers.Meta : KeyModifiers.Control;

    private bool Beside(int by)
    {
        if (script.Beside(row, by) is not { } other)
        {
            return false;
        }
        script.Go(other, by > 0 ? 0 : -1);
        return true;
    }

    /// <summary>The line on the screen in which a letter is, and the last one.</summary>
    private (int Line, int Last) LineOf(int caret)
    {
        if (box?.FindDescendantOfType<TextPresenter>()?.TextLayout is not { } layout)
        {
            return (0, 0);
        }
        return (layout.GetLineIndexFromCharacterIndex(caret, false), layout.TextLines.Count - 1);
    }

    /// <summary>Puts a tag around what is selected, or takes it away again.</summary>
    private void Wrap(string tag)
    {
        var (start, end) = (Math.Min(box!.SelectionStart, box.SelectionEnd), Math.Max(box.SelectionStart, box.SelectionEnd));
        var (text, open, close) = (box.Text ?? "", $"<{tag}>", $"</{tag}>");
        if (text[..start].EndsWith(open, StringComparison.Ordinal) && text[end..].StartsWith(close, StringComparison.Ordinal))
        {
            box.Text = text[..(start - open.Length)] + text[start..end] + text[(end + close.Length)..];
            (start, end) = (start - open.Length, end - open.Length);
        }
        else
        {
            box.Text = text[..start] + open + text[start..end] + close + text[end..];
            (start, end) = (start + open.Length, end + open.Length);
        }
        (box.SelectionStart, box.SelectionEnd) = (start, end);
    }

    private static StackPanel Label(string icon, string text) => new()
    {
        Orientation = Orientation.Horizontal,
        Spacing = 6,
        Children = { new Icon { Kind = icon, Width = 13, Height = 13 }, new TextBlock { Text = text, Classes = { "quiet" }, VerticalAlignment = VerticalAlignment.Center } },
    };

    private static Button Plain(string key, Action run)
    {
        var button = new Button
        {
            Classes = { "ghost" },
            HorizontalAlignment = HorizontalAlignment.Left,
            Content = new StackPanel
            {
                Orientation = Orientation.Horizontal,
                Spacing = 8,
                Children = { new Icon { Kind = "Plus" }, new TextBlock { Text = Words.Get(key), Classes = { "second" }, VerticalAlignment = VerticalAlignment.Center } },
            },
        };
        AutomationProperties.SetName(button, Words.Get(key));
        button.Click += (_, _) => run();
        return button;
    }

    private Panel Line(TextBox text)
    {
        var who = new Button { Classes = { "ghost", "who" } };
        who.Click += (_, _) => script.OfferTellers(row);
        ToolTip.SetTip(who, Words.Get("Script.Speaker"));
        var face = new Button { Classes = { "ghost", "who", "face" } };
        face.Click += (_, _) => script.OfferExpressions(row);
        // Going there would end a line that is still empty; the menu of the line has both too.
        (who.Focusable, face.Focusable) = (false, false);
        ToolTip.SetTip(face, Words.Get("Script.Expression"));
        var voice = new Icon { Kind = "Mic", Width = 13, Height = 13, VerticalAlignment = VerticalAlignment.Center };
        ToolTip.SetTip(voice, Words.Get("Script.HasVoice"));
        AutomationProperties.SetName(voice, Words.Get("Script.HasVoice"));
        var chat = new Icon { Kind = "Chat", Width = 13, Height = 13, Opacity = 0.6, VerticalAlignment = VerticalAlignment.Center };
        var head = new StackPanel { Orientation = Orientation.Horizontal, Spacing = 8, Children = { who, face, voice, chat } };
        refresh = () =>
        {
            var part = row.Part;
            var name = script.NameOf(part.Who);
            var said = !part.Who.IsNobody;
            var writes = part.Chat is null ? "" : Words.Get("Script.Chat", script.ChatOf(part));
            head.IsVisible = said || writes.Length > 0;
            (who.IsVisible, chat.IsVisible) = (said, writes.Length > 0);
            ToolTip.SetTip(chat, writes);
            AutomationProperties.SetName(chat, writes);
            text.Classes.Set("told", !said);
            who.Content = new TextBlock { Text = name, Foreground = InkOf(script.ColorOf(part.Who)) };
            AutomationProperties.SetName(who, Words.Get("Script.LineOf", name));
            face.IsVisible = part.Expression.Length > 0 || script.Characters.Any(one => one.Id == part.Who.Character && one.Expressions.Count > 0);
            face.Content = new TextBlock { Text = part.Expression.Length > 0 ? part.Expression : Words.Get("Script.Expression"), Classes = { "quiet" }, Opacity = part.Expression.Length > 0 ? 1 : 0.6 };
            face.IsVisible &= said;
            voice.IsVisible = part.HasVoice;
            AutomationProperties.SetHelpText(text, said ? Words.Get("Script.LineOf", name) : Words.Get("Script.Narration"));
        };
        var tools = Tools(null);
        tools.Margin = new Thickness(0, -4, -8, 0);
        return new Panel { Children = { new StackPanel { Spacing = 2, Children = { head, text } }, tools } };
    }

    /// <summary>The color of a character, as long as it can be read here; it was chosen for the game.</summary>
    private IBrush? InkOf(string? color)
    {
        Color Now(string key, Color otherwise) => this.TryFindResource(key, ActualThemeVariant, out var found) && found is ISolidColorBrush brush ? brush.Color : otherwise;
        var (ground, text) = (Now("Rowl.Panel", Avalonia.Media.Colors.Black), Now("Rowl.Text", Avalonia.Media.Colors.White));
        if (color is null || !Color.TryParse(color, out var ink))
        {
            return new SolidColorBrush(Now("Rowl.Accent", text));
        }
        const int Steps = 8;
        const double Readable = 4.5;
        for (var step = 0; step < Steps && Contrast(ink, ground) < Readable; step++)
        {
            ink = new Color(255, (byte)((ink.R * 3 + text.R) / 4), (byte)((ink.G * 3 + text.G) / 4), (byte)((ink.B * 3 + text.B) / 4));
        }
        return new SolidColorBrush(ink);

        static double Contrast(Color one, Color other)
        {
            var (a, b) = (Light(one), Light(other));
            return (Math.Max(a, b) + 0.05) / (Math.Min(a, b) + 0.05);
        }

        static double Light(Color color)
        {
            static double Part(byte value) => value / 255.0 is var part && part <= 0.04045 ? part / 12.92 : Math.Pow((part + 0.055) / 1.055, 2.4);
            return (0.2126 * Part(color.R)) + (0.7152 * Part(color.G)) + (0.0722 * Part(color.B));
        }
    }

    /// <summary>What can be done with a row, seen while somebody is there.</summary>
    private StackPanel Tools(Dock? dock)
    {
        var more = new Button { Classes = { "icon", "small" }, Content = new Icon { Kind = "More" } };
        more.Click += (_, _) => script.Offer(row);
        var remove = new Button { Classes = { "close", "small" }, Content = new Icon { Kind = "Trash" } };
        remove.Click += (_, _) => script.Remove(row);
        foreach (var (button, key) in new[] { (more, "Script.More"), (remove, "Script.Remove") })
        {
            // Writing goes on with one key after another; these are in the menu of the line too.
            button.IsTabStop = false;
            button.Focusable = false;
            ToolTip.SetTip(button, Words.Get(key));
            AutomationProperties.SetName(button, Words.Get(key));
        }
        var tools = new StackPanel
        {
            Classes = { "tools" },
            Orientation = Orientation.Horizontal,
            Spacing = 2,
            HorizontalAlignment = HorizontalAlignment.Right,
            VerticalAlignment = VerticalAlignment.Top,
            Children = { more, remove },
        };
        if (dock is { } side)
        {
            DockPanel.SetDock(tools, side);
        }
        return tools;
    }

    /// <summary>Where it leads to.</summary>
    private Button Target()
    {
        var to = new Button { Classes = { "chip" }, MaxWidth = 220, Margin = new Thickness(8, 0), VerticalAlignment = VerticalAlignment.Center };
        to.Click += (_, _) => script.Lead(row);
        var before = refresh;
        refresh = () =>
        {
            before();
            var name = script.TitleOf(row.Part.To);
            // It led to a scene that somebody has removed.
            var isGone = name is null && !string.IsNullOrEmpty(row.Part.To);
            var text = name ?? Words.Get(isGone ? "Script.SceneGone" : row.Kind == PartKind.Option ? "Script.GoesOn" : "Script.NoTarget");
            var label = new TextBlock { Text = text, TextTrimming = TextTrimming.CharacterEllipsis, Opacity = name is null && !isGone ? 0.7 : 1 };
            label.Classes.Set("mistake", isGone);
            to.Content = label;
            AutomationProperties.SetName(to, $"{Words.Get("Script.Leads")}: {text}");
        };
        return to;
    }

    private DockPanel Condition()
    {
        var when = new TextBox { PlaceholderText = Words.Get("Script.WhenHint"), IsUndoEnabled = false, Text = row.When };
        var known = row.When;
        catchWhen = () =>
        {
            if ((when.Text ?? "") is var now && now != known)
            {
                row.When = known = now;
            }
        };
        when.TextChanged += (_, _) => catchWhen();
        when.LostFocus += (_, _) =>
        {
            catchWhen();
            row.Leave();
        };
        var label = Label("Cond", Words.Get("Script.When"));
        label.Margin = new Thickness(0, 0, 8, 0);
        DockPanel.SetDock(label, Dock.Left);
        condition = new ConditionBox(row.AsCondition(), Words.Get("Script.When"), when);
        var line = new DockPanel { Margin = new Thickness(0, 6, 0, 2), Children = { label, condition } };
        var before = refresh;
        refresh = () =>
        {
            before();
            line.IsVisible = row.Part.When is not null;
            if ((when.Text ?? "") != row.When)
            {
                when.Text = known = row.When;
            }
        };
        return line;
    }

    /// <summary>The pictures and sounds of the scene; the inspector shows the one that is chosen.</summary>
    private WrapPanel Around()
    {
        var all = new WrapPanel { ItemSpacing = 6, LineSpacing = 6 };
        IReadOnlyList<ScenePart>? now = null;
        refresh = () =>
        {
            if (now == script.Around)
            {
                return;
            }
            now = script.Around;
            all.Children.Clear();
            foreach (var part in now)
            {
                var chip = new Button { Classes = { "chip" }, Content = Label(part.Icon, part.Name) };
                AutomationProperties.SetName(chip, part.Name);
                chip.Click += (_, _) => script.Select(part);
                all.Children.Add(chip);
            }
        };
        return all;
    }
}
