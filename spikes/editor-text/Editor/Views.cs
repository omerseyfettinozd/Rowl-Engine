using Avalonia;
using Avalonia.Automation;
using Avalonia.Controls;
using Avalonia.Controls.Primitives;
using Avalonia.Controls.Templates;
using Avalonia.Input;
using Avalonia.Media;
using Avalonia.Threading;
using Avalonia.VisualTree;
using AvaloniaEdit;

namespace K41;

/// Ölçümün üç metin denetimine aynı yoldan davranması için.
public interface ITextView
{
    Control Root { get; }
    /// Odağı ve imleci verilen karaktere (belge içi konum) götürür, görünür kılar; girdi alacak denetimi döner.
    Task<InputElement> Place(int offset);
    ScrollViewer Scroller { get; }
    string Text { get; }
}

/// Kontrol: PR #25'teki tek `TextBox`.
public sealed class BoxView : ITextView
{
    private readonly TextBox _box = new() { AcceptsReturn = true, TextWrapping = TextWrapping.Wrap };
    private string _model = "";

    public BoxView(string text)
    {
        _box.Text = _model = text;
        AutomationProperties.SetName(_box, "Diyalog metni");
        _box.TextChanged += (_, _) => _model = _box.Text ?? "";
    }

    public Control Root => _box;
    public ScrollViewer Scroller => _box.GetVisualDescendants().OfType<ScrollViewer>().First();
    public string Text => _model;

    public Task<InputElement> Place(int offset)
    {
        _box.Focus();
        _box.CaretIndex = _box.SelectionStart = _box.SelectionEnd = offset;
        return Task.FromResult<InputElement>(_box);
    }
}

/// Aday 1: AvaloniaEdit, sözdizimi renklendirmesi yok.
public sealed class EditView : ITextView
{
    private readonly TextEditor _editor = new()
    {
        WordWrap = true,
        ShowLineNumbers = false,
        FontSize = 14,
        HorizontalScrollBarVisibility = ScrollBarVisibility.Disabled,
        Padding = new Thickness(8, 4),
    };
    private string _model = "";

    public EditView(string text)
    {
        _editor.FontFamily = FontFamily.Default;
        _editor.Foreground = Brushes.White;
        _editor.Options.EnableHyperlinks = false;
        _editor.Options.EnableEmailHyperlinks = false;
        _editor.Text = _model = text;
        AutomationProperties.SetName(_editor, "Diyalog metni");
        _editor.TextChanged += (_, _) => _model = _editor.Text;
    }

    public Control Root => _editor;
    public ScrollViewer Scroller => _editor.GetVisualDescendants().OfType<ScrollViewer>().First();
    public string Text => _model;
    public TextEditor Editor => _editor;

    public Task<InputElement> Place(int offset)
    {
        _editor.TextArea.Focus();
        _editor.Select(offset, 0);
        _editor.CaretOffset = offset;
        _editor.TextArea.Caret.BringCaretToView();
        return Task.FromResult<InputElement>(_editor.TextArea);
    }
}

/// Aday 2: her diyalog satırı ayrı kısa `TextBox`; sanallaştırılmış listede yalnız görünenler var.
/// Denemede satır bölme (Enter) ve birleştirme (satır başında geri silme) var;
/// satırlar arası seçim ve ortak geri al yok.
public sealed class LinesView : ITextView
{
    public sealed class Line(string text) { public string Value = text; }

    private readonly System.Collections.ObjectModel.ObservableCollection<Line> _lines;
    private readonly ItemsControl _items;
    private readonly ScrollViewer _scroll;

    public LinesView(string text)
    {
        _lines = new(text.Split('\n').Select(l => new Line(l)));
        _items = new ItemsControl
        {
            ItemsSource = _lines,
            ItemsPanel = new FuncTemplate<Panel?>(() => new VirtualizingStackPanel()),
            ItemTemplate = new FuncDataTemplate<Line>((_, _) => Row(), supportsRecycling: true),
        };
        _scroll = new ScrollViewer { Content = _items, HorizontalScrollBarVisibility = ScrollBarVisibility.Disabled };
        AutomationProperties.SetName(_items, "Diyalog satırları");
    }

    public Control Root => _scroll;
    public ScrollViewer Scroller => _scroll;
    public string Text => string.Join('\n', _lines.Select(l => l.Value));

    private TextBox Row()
    {
        var box = new TextBox { TextWrapping = TextWrapping.Wrap, AcceptsReturn = false, MinHeight = 0, BorderThickness = new Thickness(0), Padding = new Thickness(8, 2) };
        var loading = false;
        box.DataContextChanged += (_, _) =>
        {
            if (box.DataContext is not Line line) return;
            loading = true;
            box.Text = line.Value;
            AutomationProperties.SetName(box, $"Satır {_lines.IndexOf(line) + 1}");
            loading = false;
        };
        box.TextChanged += (_, _) =>
        {
            if (!loading && box.DataContext is Line line) line.Value = box.Text ?? "";
        };
        box.AddHandler(InputElement.KeyDownEvent, (_, e) =>
        {
            if (box.DataContext is not Line line) return;
            var i = _lines.IndexOf(line);
            if (e.Key == Key.Enter)
            {
                var at = box.CaretIndex;
                var value = line.Value;
                box.Text = value[..at];
                _lines.Insert(i + 1, new Line(value[at..]));
                _ = Focus(i + 1, 0);
                e.Handled = true;
            }
            else if (e.Key == Key.Back && box.CaretIndex == 0 && box.SelectionStart == box.SelectionEnd && i > 0)
            {
                var previous = _lines[i - 1];
                var at = previous.Value.Length;
                _lines[i - 1] = new Line(previous.Value + line.Value);
                _lines.RemoveAt(i);
                _ = Focus(i - 1, at);
                e.Handled = true;
            }
        }, Avalonia.Interactivity.RoutingStrategies.Tunnel);
        return box;
    }

    private async Task<InputElement> Focus(int index, int column)
    {
        _items.ScrollIntoView(index);
        await Dispatcher.UIThread.InvokeAsync(() => { }, DispatcherPriority.Loaded);
        var box = (_items.ContainerFromIndex(index) as Visual)?.GetSelfAndVisualDescendants().OfType<TextBox>().First()
            ?? throw new InvalidOperationException($"satır {index} görünür değil");
        box.Focus();
        box.CaretIndex = box.SelectionStart = box.SelectionEnd = column;
        return box;
    }

    public Task<InputElement> Place(int offset)
    {
        var index = 0;
        while (index < _lines.Count - 1 && offset > _lines[index].Value.Length)
        {
            offset -= _lines[index].Value.Length + 1;
            index++;
        }
        return Focus(index, Math.Min(offset, _lines[index].Value.Length));
    }
}
