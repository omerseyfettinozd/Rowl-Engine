using System.Collections.ObjectModel;
using System.Text.Json.Nodes;
using Avalonia;
using Avalonia.Automation;
using Avalonia.Controls;
using Avalonia.Controls.Templates;
using Avalonia.Layout;
using Avalonia.Media;

namespace K41;

/// Hiyerarşi: sanallaştırılmış düz liste (Avalonia 11 `TreeView`i sanallaştırmıyor).
public sealed class HierarchyView : UserControl
{
    public sealed record Row(int Scene, int Object, string Text);

    private readonly Doc _doc;
    private readonly bool[] _open = new bool[Doc.Scenes];
    private readonly ObservableCollection<Row> _rows = [];
    public ListBox List { get; } = new();

    public HierarchyView(Doc doc)
    {
        _doc = doc;
        _open[0] = true;
        List.ItemsSource = _rows;
        List.ItemTemplate = new FuncDataTemplate<Row>((_, _) =>
        {
            var t = new TextBlock();
            t.DataContextChanged += (_, _) =>
            {
                if (t.DataContext is not Row row) return;
                t.Text = row.Text;
                t.Margin = new Thickness(row.Object >= 0 ? 20 : 0, 0, 0, 0);
            };
            return t;
        }, supportsRecycling: true);
        AutomationProperties.SetName(List, "Hiyerarşi");
        Rebuild();
        List.SelectionChanged += (_, _) =>
        {
            if (List.SelectedItem is not Row row) return;
            if (row.Object >= 0) _doc.Select(row.Object);
            else
            {
                _open[row.Scene] = !_open[row.Scene];
                Rebuild();
            }
        };
        var dock = new DockPanel();
        var header = new TextBlock { Text = $"{Doc.Scenes * Doc.PerScene} nesne", Margin = new Thickness(6) };
        DockPanel.SetDock(header, Avalonia.Controls.Dock.Top);
        dock.Children.Add(header);
        dock.Children.Add(List);
        Content = dock;
        doc.SelectionChanged += () =>
        {
            var row = _rows.FirstOrDefault(r => r.Object == doc.Selected);
            if (row is not null && !Equals(List.SelectedItem, row)) List.SelectedItem = row;
        };
    }

    public void OpenAll()
    {
        Array.Fill(_open, true);
        Rebuild();
    }

    private void Rebuild()
    {
        _rows.Clear();
        for (var s = 0; s < Doc.Scenes; s++)
        {
            _rows.Add(new Row(s, -1, $"{(_open[s] ? "▼" : "▶")} Sahne {s + 1}"));
            if (!_open[s]) continue;
            for (var o = 0; o < Doc.PerScene; o++)
            {
                var i = s * Doc.PerScene + o;
                _rows.Add(new Row(s, i, _doc.Objects[i].Name));
            }
        }
    }
}

/// Denetçi: JSON şemadan kurulur; denetimler bir kez yaratılır, seçimde değerler yenilenir.
public sealed class InspectorView : UserControl
{
    private readonly Doc _doc;
    private readonly Dictionary<string, Action<JsonNode?>> _load = [];
    private readonly TextBlock _title = new() { FontSize = 18 };
    private bool _loading;

    public InspectorView(Doc doc)
    {
        _doc = doc;
        var undo = new Button { Content = "Geri al" };
        undo.Click += (_, _) => doc.Undo();
        var redo = new Button { Content = "Yinele" };
        redo.Click += (_, _) => doc.Redo();
        var root = new StackPanel { Spacing = 4, Margin = new Thickness(8) };
        root.Children.Add(_title);
        root.Children.Add(new StackPanel { Orientation = Orientation.Horizontal, Spacing = 6, Children = { undo, redo } });
        foreach (var group in doc.Groups)
        {
            var body = new StackPanel { Spacing = 4 };
            foreach (var field in group.Fields)
            {
                var label = new TextBlock { Text = field.Label, Width = 130, VerticalAlignment = VerticalAlignment.Center };
                var control = Build(field);
                AutomationProperties.SetName(control, field.Label);
                AutomationProperties.SetLabeledBy(control, label);
                body.Children.Add(new DockPanel { Children = { label, control } });
            }
            root.Children.Add(new Expander { Header = group.Title, Content = body, IsExpanded = true, HorizontalAlignment = HorizontalAlignment.Stretch });
        }
        Content = new ScrollViewer { Content = root };
        Load();
        doc.SelectionChanged += Load;
        doc.FieldChanged += (key, source) =>
        {
            if (ReferenceEquals(source, this) || !_load.TryGetValue(key, out var load)) return;
            _loading = true;
            load(doc.Current.Values[key]);
            _loading = false;
        };
    }

    private void Load()
    {
        _loading = true;
        _title.Text = _doc.Current.Name;
        foreach (var (key, load) in _load) load(_doc.Current.Values[key]);
        _loading = false;
    }

    private void Set(string key, JsonNode? value)
    {
        if (!_loading) _doc.Set(key, value, this);
    }

    private Control Build(Field f)
    {
        switch (f.Type)
        {
            case "text":
            {
                var t = new TextBox();
                t.TextChanged += (_, _) => Set(f.Key, JsonValue.Create(t.Text ?? ""));
                _load[f.Key] = v => t.Text = v?.GetValue<string>() ?? "";
                return t;
            }
            case "number":
            {
                var n = new NumericUpDown { Minimum = (decimal)f.Min, Maximum = (decimal)f.Max, Increment = 1 };
                n.ValueChanged += (_, _) => Set(f.Key, JsonValue.Create((double)(n.Value ?? 0)));
                _load[f.Key] = v => n.Value = (decimal)Number(v);
                return n;
            }
            case "slider":
            {
                var s = new Slider { Minimum = f.Min, Maximum = f.Max };
                s.ValueChanged += (_, _) => Set(f.Key, JsonValue.Create(s.Value));
                _load[f.Key] = v => s.Value = Number(v);
                return s;
            }
            case "bool":
            {
                var c = new CheckBox();
                c.IsCheckedChanged += (_, _) => Set(f.Key, JsonValue.Create(c.IsChecked == true));
                _load[f.Key] = v => c.IsChecked = v?.GetValue<bool>() ?? false;
                return c;
            }
            case "color":
            {
                var p = new ColorPicker { IsAlphaEnabled = false, HorizontalAlignment = HorizontalAlignment.Left };
                p.ColorChanged += (_, e) => Set(f.Key, JsonValue.Create($"#{e.NewColor.R:x2}{e.NewColor.G:x2}{e.NewColor.B:x2}"));
                _load[f.Key] = v => p.Color = Color.Parse(v?.GetValue<string>() ?? "#ffffff");
                return p;
            }
            case "enum":
            {
                var c = new ComboBox { ItemsSource = f.Options, HorizontalAlignment = HorizontalAlignment.Stretch };
                c.SelectionChanged += (_, _) => { if (c.SelectedItem is string s) Set(f.Key, JsonValue.Create(s)); };
                _load[f.Key] = v => c.SelectedItem = v?.GetValue<string>();
                return c;
            }
            default:
            {
                var items = new StackPanel { Spacing = 2 };
                var input = new TextBox { Width = 110, Watermark = "yeni" };
                var add = new Button { Content = "Ekle" };
                string[] Current() => (_doc.Current.Values[f.Key] as JsonArray)?.Select(x => x!.GetValue<string>()).ToArray() ?? [];
                void Show(string[] values)
                {
                    items.Children.Clear();
                    for (var i = 0; i < values.Length; i++)
                    {
                        var index = i;
                        var remove = new Button { Content = "×" };
                        remove.Click += (_, _) => Commit(Current().Where((_, j) => j != index).ToArray());
                        items.Children.Add(new StackPanel { Orientation = Orientation.Horizontal, Spacing = 6, Children = { new TextBlock { Text = values[i], VerticalAlignment = VerticalAlignment.Center }, remove } });
                    }
                }
                void Commit(string[] values)
                {
                    _doc.Set(f.Key, new JsonArray(values.Select(x => (JsonNode?)JsonValue.Create(x)).ToArray()), this);
                    Show(values);
                }
                add.Click += (_, _) =>
                {
                    if (string.IsNullOrEmpty(input.Text)) return;
                    Commit([.. Current(), input.Text]);
                    input.Text = "";
                };
                _load[f.Key] = v => Show((v as JsonArray)?.Select(x => x!.GetValue<string>()).ToArray() ?? []);
                return new StackPanel { Spacing = 4, Children = { items, new StackPanel { Orientation = Orientation.Horizontal, Spacing = 6, Children = { input, add } } } };
            }
        }
    }

    private static double Number(JsonNode? v) => v is null ? 0 : double.Parse(v.ToJsonString(), System.Globalization.CultureInfo.InvariantCulture);
}

/// Uzun diyalog düzenleyici (Avalonia `TextBox`: IME, seçim, pano, geri al kendi içinde).
public sealed class TextPanel : UserControl
{
    private readonly Doc _doc;
    private readonly TextBlock _header = new() { Margin = new Thickness(6) };
    private bool _loading;
    public TextBox Box { get; } = new() { AcceptsReturn = true, TextWrapping = TextWrapping.Wrap };

    public TextPanel(Doc doc)
    {
        _doc = doc;
        AutomationProperties.SetName(Box, "Diyalog metni");
        var panel = new DockPanel();
        DockPanel.SetDock(_header, Avalonia.Controls.Dock.Top);
        panel.Children.Add(_header);
        panel.Children.Add(Box);
        Content = panel;
        Load();
        Box.TextChanged += (_, _) =>
        {
            if (_loading) return;
            _doc.Set("dialog", JsonValue.Create(Box.Text ?? ""), this);
            Count();
            if (Config.Get("keys") == "1") Console.WriteLine($"K41_EVENT TextChanged len={Box.Text?.Length}");
        };
        doc.SelectionChanged += Load;
        doc.FieldChanged += (key, source) => { if (key == "dialog" && !ReferenceEquals(source, this)) Load(); };
    }

    private void Load()
    {
        _loading = true;
        Box.Text = _doc.Current.Values["dialog"]?.GetValue<string>() ?? "";
        Count();
        _loading = false;
    }

    private void Count() => _header.Text = $"Diyalog ({Box.Text?.EnumerateRunes().Count()} karakter)";
}
