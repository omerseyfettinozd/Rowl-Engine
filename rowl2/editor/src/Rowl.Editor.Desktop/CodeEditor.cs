// SPDX-License-Identifier: FSL-1.1-MIT
using System.ComponentModel;
using Avalonia;
using Avalonia.Controls;
using Avalonia.Controls.Documents;
using Avalonia.Controls.Primitives;
using Avalonia.Input;
using Avalonia.Interactivity;
using Avalonia.Media;
using AvaloniaEdit;
using AvaloniaEdit.Document;
using AvaloniaEdit.Indentation;
using AvaloniaEdit.Rendering;
using Rowl.Editor.Core;
using Rowl.Editor.Core.Script;
using Rowl.Editor.Core.ViewModels;
using Rowl.Editor.UI.Panels;

namespace Rowl.Editor.Desktop;

/// <summary>Where scripts are written on desktops: colors, numbers of lines, marks at mistakes, and words to choose from.</summary>
internal sealed class CodeEditor
{
    private const int MostWords = 200;
    private readonly CodeText code;
    private readonly ListBox words = new() { Focusable = false, MaxHeight = 220, MinWidth = 220, MaxWidth = 460 };
    private readonly Popup popup;
    private int start;

    public CodeEditor(CodeText code)
    {
        this.code = code;
        Editor = new TextEditor
        {
            ShowLineNumbers = true,
            FontFamily = CodeLook.Font,
            FontSize = 13,
            Padding = new Thickness(4, 6),
            HorizontalScrollBarVisibility = ScrollBarVisibility.Auto,
            Text = code.Text,
        };
        Editor.Options.IndentationSize = 4;
        Editor.Options.ConvertTabsToSpaces = true;
        Editor.Options.EnableHyperlinks = false;
        Editor.Options.EnableEmailHyperlinks = false;
        // The project has its own steps to take back.
        Editor.Document.UndoStack.SizeLimit = 0;
        var area = Editor.TextArea;
        Avalonia.Automation.AutomationProperties.SetName(area, Words.Get("Code.Editor"));
        area.IndentationStrategy = new Indents();
        var view = area.TextView;
        view.Margin = new Thickness(6, 0, 0, 0);
        view.LineTransformers.Add(new Colors(Editor));
        view.BackgroundRenderers.Add(new Marks(Editor, code));

        words.ItemTemplate = new Avalonia.Controls.Templates.FuncDataTemplate<CodeWord>((word, _) => word is null ? new Panel() : RowOf(word));
        words.Tapped += (_, _) => Choose();
        var frame = new Border { BorderThickness = new Thickness(1), CornerRadius = new CornerRadius(6), Child = words };
        frame[!Border.BackgroundProperty] = new Avalonia.Markup.Xaml.MarkupExtensions.DynamicResourceExtension("Rowl.Overlay");
        frame[!Border.BorderBrushProperty] = new Avalonia.Markup.Xaml.MarkupExtensions.DynamicResourceExtension("Rowl.Line");
        popup = new Popup { PlacementTarget = view, Placement = PlacementMode.BottomEdgeAlignedLeft, Child = frame, IsLightDismissEnabled = false };
        ((ISetLogicalParent)popup).SetParent(Editor);

        Editor.TextChanged += (_, _) =>
        {
            code.Text = Editor.Text;
            // A comment that begins changes the color of everything behind it.
            view.Redraw();
        };
        area.TextEntered += (_, _) => Offer(isAsked: false);
        area.LostFocus += (_, _) =>
        {
            popup.IsOpen = false;
            code.Leave();
        };
        area.Caret.PositionChanged += (_, _) =>
        {
            if (popup.IsOpen && code.WordsAt(area.Caret.Offset, isAsked: true)?.Start != start)
            {
                popup.IsOpen = false;
            }
        };
        area.AddHandler(InputElement.KeyDownEvent, OnKey, RoutingStrategies.Tunnel);
        Editor.ActualThemeVariantChanged += (_, _) => view.Redraw();
        Editor.AttachedToVisualTree += (_, _) =>
        {
            Take();
            code.PropertyChanged += OnChanged;
            code.Went += Go;
            code.Inserted += Insert;
        };
        Editor.DetachedFromVisualTree += (_, _) =>
        {
            popup.IsOpen = false;
            code.PropertyChanged -= OnChanged;
            code.Went -= Go;
            code.Inserted -= Insert;
        };
    }

    public TextEditor Editor { get; }

    private static StackPanel RowOf(CodeWord word)
    {
        var row = new StackPanel { Children = { new TextBlock { Text = word.Text, FontFamily = CodeLook.Font, TextTrimming = TextTrimming.CharacterEllipsis } } };
        if (word.About.Length > 0)
        {
            row.Children.Add(new TextBlock { Classes = { "quiet" }, Text = word.About, TextTrimming = TextTrimming.CharacterEllipsis });
        }
        return row;
    }

    private void OnChanged(object? sender, PropertyChangedEventArgs what)
    {
        if (what.PropertyName == nameof(code.Mistakes))
        {
            Editor.TextArea.TextView.InvalidateLayer(KnownLayer.Background);
        }
        else if (what.PropertyName == nameof(code.Text))
        {
            Take();
        }
    }

    /// <summary>Shows what the project has.</summary>
    private void Take()
    {
        if (Editor.Text != code.Text)
        {
            popup.IsOpen = false;
            var caret = Editor.CaretOffset;
            Editor.Text = code.Text;
            Editor.CaretOffset = Math.Min(caret, Editor.Document.TextLength);
        }
    }

    private void Go(int line, bool write)
    {
        line = Math.Clamp(line, 1, Editor.Document.LineCount);
        var there = Editor.Document.GetLineByNumber(line);
        Editor.CaretOffset = there.Offset + TextUtilities.GetLeadingWhitespace(Editor.Document, there).Length;
        Editor.ScrollTo(line, 1);
        if (write)
        {
            Editor.TextArea.Focus();
        }
    }

    /// <summary>Several lines go on lines of their own; the rest goes where the caret is.</summary>
    private void Insert(string text)
    {
        var (document, caret) = (Editor.Document, Editor.CaretOffset);
        if (text.EndsWith('\n') && document.GetLineByOffset(caret) is { } line)
        {
            var indent = document.GetText(TextUtilities.GetLeadingWhitespace(document, line));
            var isEmpty = line.Length == indent.Length;
            text = string.Join('\n', text.TrimEnd('\n').Split('\n').Select(one => indent + one));
            caret = isEmpty ? line.Offset : line.EndOffset;
            document.Replace(caret, isEmpty ? line.Length : 0, isEmpty ? text : "\n" + text);
            caret += isEmpty ? 0 : 1;
        }
        else
        {
            document.Insert(caret, text);
        }
        // The first thing to fill in is between the first quotation marks, else in the empty line.
        var place = text.IndexOf("\"\"", StringComparison.Ordinal);
        var second = text.IndexOf('\n', StringComparison.Ordinal);
        Editor.CaretOffset = caret + (place >= 0 ? place + 1 : second < 0 ? text.Length
            : text.IndexOf('\n', second + 1) is > 0 and var end ? end : text.Length);
        Editor.TextArea.Focus();
        Editor.TextArea.Caret.BringCaretToView();
    }

    // --- Words to choose from ---

    private void Offer(bool isAsked)
    {
        if (code.WordsAt(Editor.CaretOffset, isAsked) is not { } there)
        {
            popup.IsOpen = false;
            return;
        }
        start = there.Start;
        words.ItemsSource = there.Words.Take(MostWords).ToList();
        words.SelectedIndex = 0;
        var caret = Editor.TextArea.Caret.CalculateCaretRectangle();
        popup.PlacementRect = caret.Translate(-Editor.TextArea.TextView.ScrollOffset);
        popup.IsOpen = true;
        words.ScrollIntoView(0);
    }

    private void OnKey(object? sender, KeyEventArgs pressed)
    {
        if (pressed is { Key: Key.Space, KeyModifiers: KeyModifiers.Control })
        {
            pressed.Handled = true;
            Offer(isAsked: true);
            return;
        }
        if (!popup.IsOpen || pressed.KeyModifiers != KeyModifiers.None)
        {
            return;
        }
        var step = pressed.Key switch { Key.Down => 1, Key.Up => -1, Key.PageDown => 8, Key.PageUp => -8, _ => 0 };
        if (step != 0)
        {
            words.SelectedIndex = Math.Clamp(words.SelectedIndex + step, 0, words.ItemCount - 1);
            words.ScrollIntoView(words.SelectedIndex);
        }
        else if (pressed.Key is Key.Enter or Key.Tab)
        {
            Choose();
        }
        else if (pressed.Key == Key.Escape)
        {
            popup.IsOpen = false;
        }
        else
        {
            if (pressed.Key is Key.Back)
            {
                popup.IsOpen = false;
            }
            return;
        }
        pressed.Handled = true;
    }

    private void Choose()
    {
        popup.IsOpen = false;
        if (words.SelectedItem is CodeWord word)
        {
            var caret = Editor.CaretOffset;
            Editor.Document.Replace(start, caret - start, word.Text);
            Editor.CaretOffset = start + word.Text.Length;
        }
        Editor.TextArea.Focus();
    }

    private sealed class Indents : IIndentationStrategy
    {
        public void IndentLine(TextDocument document, DocumentLine line)
        {
            if (line.PreviousLine is { } before)
            {
                var now = TextUtilities.GetWhitespaceAfter(document, line.Offset);
                document.Replace(now.Offset, Math.Min(now.Length, line.Length), CodeHelp.IndentAfter(document.GetText(before)));
            }
        }

        public void IndentLines(TextDocument document, int beginLine, int endLine)
        {
            // What somebody has set in is theirs.
        }
    }

    private sealed class Colors(TextEditor editor) : DocumentColorizingTransformer
    {
        private ITextSourceVersion? version;
        private List<LuauPiece> pieces = [];

        protected override void ColorizeLine(DocumentLine line)
        {
            if (version is null || version != editor.Document.Version)
            {
                (version, pieces) = (editor.Document.Version, LuauText.Read(editor.Document.Text));
            }
            var (low, high) = (0, pieces.Count);
            while (low < high)
            {
                var middle = (low + high) / 2;
                (low, high) = pieces[middle].End <= line.Offset ? (middle + 1, high) : (low, middle);
            }
            for (var at = low; at < pieces.Count && pieces[at].At < line.EndOffset; at++)
            {
                var piece = pieces[at];
                var brush = CodeLook.BrushOf(editor, CodeLook.ColorOf(piece.Part));
                ChangeLinePart(Math.Max(piece.At, line.Offset), Math.Min(piece.End, line.EndOffset), part => part.TextRunProperties.SetForegroundBrush(brush));
            }
        }
    }

    /// <summary>A line with a mistake is seen from afar; what is wrong with it stands below the text.</summary>
    private sealed class Marks(TextEditor editor, CodeText code) : IBackgroundRenderer
    {
        public KnownLayer Layer => KnownLayer.Background;

        public void Draw(TextView textView, DrawingContext drawingContext)
        {
            if (!textView.VisualLinesValid)
            {
                return;
            }
            foreach (var line in textView.VisualLines)
            {
                var number = line.FirstDocumentLine.LineNumber;
                var wrong = code.Mistakes.Where(one => one.Line == number).ToList();
                if (wrong.Count == 0)
                {
                    continue;
                }
                var brush = CodeLook.BrushOf(editor, wrong.Any(one => one.IsBroken) ? "Rowl.Error" : "Rowl.Warning");
                var area = new Rect(0, line.VisualTop - textView.ScrollOffset.Y, textView.Bounds.Width, line.Height);
                using (drawingContext.PushOpacity(0.16))
                {
                    drawingContext.FillRectangle(brush, area);
                }
                drawingContext.FillRectangle(brush, area.WithWidth(3));
            }
        }
    }
}
