using Avalonia;
using Avalonia.Controls;
using Avalonia.Controls.Primitives;
using Avalonia.Layout;
using Avalonia.Media;

namespace EditorMobile;

/// <summary>
/// Draft B tablet shell: fixed panes (left hierarchy, center tabs, right
/// inspector, bottom tabs). In portrait the center pane spans the top and
/// hierarchy/inspector sit side by side below it, per the draft sketch.
/// Pane contents follow <see cref="PanelRegistry"/> groupings.
/// </summary>
public sealed class TabletShell
{
    private readonly EditorState _state;
    private readonly Grid _root = new();
    private readonly Border _leftPane;
    private readonly Border _centerPane;
    private readonly Border _rightPane;
    private readonly Border _bottomPane;
    private readonly TextBlock _sceneLabel = new() { FontSize = 13, Foreground = Ui.MutedBrush };
    private readonly ComboBox _sceneCombo = new() { MinHeight = 48, HorizontalAlignment = HorizontalAlignment.Stretch };
    private readonly StackPanel _objectsPanel = new();
    private readonly Panel _centerHost = new Grid();
    private readonly Panel _sahnePreviewHost = new Grid();
    private readonly StackPanel _storyPanel = new();
    private readonly StackPanel _locPanel = new();
    private readonly TextBlock _scriptText = new() { FontSize = 13, TextWrapping = TextWrapping.NoWrap };
    private readonly WrapPanel _centerTabs = new() { Orientation = Orientation.Horizontal };
    private readonly WrapPanel _rightTabs = new() { Orientation = Orientation.Horizontal };
    private readonly WrapPanel _bottomTabs = new() { Orientation = Orientation.Horizontal };
    private readonly Panel _rightHost = new Grid();
    private readonly StackPanel _inspectorHost = new();
    private readonly StackPanel _historyPanel = new();
    private readonly Panel _bottomHost = new Grid();
    private readonly StackPanel _assetsPanel = new();
    private readonly StackPanel _consolePanel = new();
    private readonly StackPanel _issuesPanel = new();
    private readonly TextBlock _playerStatus = new() { FontSize = 14, Foreground = Ui.MutedBrush };
    private readonly Button _playButton;

    private Selection? _inspectorBuiltFor;
    private string _centerTab = "scene";
    private string _rightTab = "inspector";
    private string _bottomTab = "assets";
    private bool _portrait;
    private bool _arranged;

    private readonly Dictionary<string, Control> _centerContents = new();
    private readonly Dictionary<string, Control> _rightContents = new();
    private readonly Dictionary<string, Control> _bottomContents = new();

    public TabletShell(EditorState state)
    {
        _state = state;
        _playButton = Ui.ActionButton("▶ Sına", () =>
        {
            _centerTab = "scene";
            _state.Player.Toggle(_state.CurrentScene, _state.AddLog);
            _state.Notify();
        });
        _playButton.MinWidth = 110;

        _root.RowDefinitions.Add(new RowDefinition(GridLength.Auto));
        _root.RowDefinitions.Add(new RowDefinition(new GridLength(2, GridUnitType.Star)));
        _root.RowDefinitions.Add(new RowDefinition(new GridLength(1, GridUnitType.Star)));
        _root.RowDefinitions.Add(new RowDefinition(new GridLength(150)));
        _root.ColumnDefinitions.Add(new ColumnDefinition(new GridLength(1, GridUnitType.Star)));
        _root.ColumnDefinitions.Add(new ColumnDefinition(new GridLength(1.8, GridUnitType.Star)));
        _root.ColumnDefinitions.Add(new ColumnDefinition(new GridLength(1.25, GridUnitType.Star)));

        var topBar = BuildTopBar();
        Grid.SetRow(topBar, 0);
        Grid.SetColumn(topBar, 0);
        Grid.SetColumnSpan(topBar, 3);
        _root.Children.Add(topBar);

        _leftPane = Ui.PaneBorder(BuildLeft());
        _centerPane = Ui.PaneBorder(BuildCenter());
        _rightPane = Ui.PaneBorder(BuildRight());
        _bottomPane = Ui.PaneBorder(BuildBottom());
        foreach (var pane in new[] { _leftPane, _centerPane, _rightPane, _bottomPane })
            _root.Children.Add(pane);
        ArrangeFor(portrait: false);

        _sceneCombo.ItemsSource = _state.Project.Scenes.Select(s => s.Title).ToList();
        _sceneCombo.SelectionChanged += (_, _) =>
        {
            var title = _sceneCombo.SelectedItem?.ToString();
            var scene = _state.Project.Scenes.FirstOrDefault(s => s.Title == title);
            if (scene is not null && !ReferenceEquals(scene, _state.CurrentScene)) _state.SetScene(scene);
        };
        _scriptText.Text = string.IsNullOrWhiteSpace(_state.ScriptText) ? "secim.luau gömülü kaynağı bulunamadı." : _state.ScriptText;

        _state.Changed += Refresh;
        Refresh();
    }

    public Control Root => _root;

    /// <summary>Portrait: center on top, hierarchy/inspector below; landscape: three columns.</summary>
    public void ArrangeFor(bool portrait)
    {
        if (_arranged && portrait == _portrait) return;
        _arranged = true;
        _portrait = portrait;
        if (portrait)
        {
            Place(_centerPane, row: 1, col: 0, rowSpan: 1, colSpan: 3);
            Place(_leftPane, row: 2, col: 0, rowSpan: 1, colSpan: 1);
            Place(_rightPane, row: 2, col: 1, rowSpan: 1, colSpan: 2);
        }
        else
        {
            Place(_leftPane, row: 1, col: 0, rowSpan: 2, colSpan: 1);
            Place(_centerPane, row: 1, col: 1, rowSpan: 2, colSpan: 1);
            Place(_rightPane, row: 1, col: 2, rowSpan: 2, colSpan: 1);
        }
        Place(_bottomPane, row: 3, col: 0, rowSpan: 1, colSpan: 3);
    }

    private static void Place(Control pane, int row, int col, int rowSpan, int colSpan)
    {
        Grid.SetRow(pane, row);
        Grid.SetColumn(pane, col);
        Grid.SetRowSpan(pane, rowSpan);
        Grid.SetColumnSpan(pane, colSpan);
    }

    private Border BuildTopBar()
    {
        var title = new TextBlock { Text = $"Rowl — {_state.Project.Name}", FontSize = 16, FontWeight = FontWeight.Bold };
        var titles = new StackPanel { Children = { title, _sceneLabel } };
        var menuButton = new Button
        {
            Content = "☰ Paneller",
            MinHeight = 48,
            VerticalContentAlignment = VerticalAlignment.Center,
            Flyout = BuildMenuFlyout(),
        };
        var bar = new Grid();
        bar.ColumnDefinitions.Add(new ColumnDefinition(new GridLength(1, GridUnitType.Star)));
        bar.ColumnDefinitions.Add(new ColumnDefinition(GridLength.Auto));
        bar.ColumnDefinitions.Add(new ColumnDefinition(GridLength.Auto));
        bar.Children.Add(titles);
        Grid.SetColumn(menuButton, 1);
        bar.Children.Add(menuButton);
        Grid.SetColumn(_playButton, 2);
        bar.Children.Add(_playButton);
        return new Border { Background = Ui.BarBrush, Padding = new Thickness(10, 6), Child = bar };
    }

    private MenuFlyout BuildMenuFlyout()
    {
        var flyout = new MenuFlyout();
        foreach (var panel in PanelRegistry.All)
        {
            var item = new MenuItem { Header = $"{panel.Title} ({panel.TabletPane})" };
            var captured = panel;
            item.Click += (_, _) => OnMenuPanel(captured);
            flyout.Items.Add(item);
        }
        return flyout;
    }

    private void OnMenuPanel(PanelDescriptor panel)
    {
        switch (panel.TabletPane)
        {
            case "Merkez": _centerTab = panel.Id; break;
            case "Sag": _rightTab = panel.Id; break;
            case "Alt": _bottomTab = panel.Id; break;
            case "Ust palet":
                _centerTab = "story";
                _state.AddLog("Genel Arama üst paleti bu prototipte yok; Hikâye Grafiği açıldı.");
                break;
            default: break; // Sol: hierarchy pane is always visible.
        }
        Refresh();
    }

    private Control BuildLeft()
    {
        // Grid rows (not a StackPanel) so the list gets the remaining pane
        // height instead of its full content height.
        var grid = new Grid();
        grid.RowDefinitions.Add(new RowDefinition(GridLength.Auto));
        grid.RowDefinitions.Add(new RowDefinition(GridLength.Auto));
        grid.RowDefinitions.Add(new RowDefinition(new GridLength(1, GridUnitType.Star)));
        grid.Children.Add(Ui.Header("Hiyerarşi"));
        Grid.SetRow(_sceneCombo, 1);
        grid.Children.Add(_sceneCombo);
        var scroller = new ScrollViewer { Content = _objectsPanel };
        Grid.SetRow(scroller, 2);
        grid.Children.Add(scroller);
        return grid;
    }

    private Control BuildCenter()
    {
        _centerPlayButton = CenterPlayButton();
        var sahneButtons = new WrapPanel
        {
            Orientation = Orientation.Horizontal,
            Children =
            {
                _centerPlayButton,
                Ui.ActionButton("Sonraki satır", () =>
                {
                    if (!_state.Player.Playing) _state.Player.Toggle(_state.CurrentScene, _state.AddLog);
                    else _state.Player.Advance();
                    _state.Notify();
                }),
            },
        };
        var sahnePanel = new StackPanel
        {
            Spacing = 8,
            Children =
            {
                _sahnePreviewHost,
                sahneButtons,
                _playerStatus,
                Ui.Muted("Nesne seçimi sol bölmededir; alanlar sağ bölmedeki Denetçi'de düzenlenir."),
            },
        };
        _centerContents["scene"] = new ScrollViewer { Content = sahnePanel };
        _centerContents["story"] = new ScrollViewer { Content = _storyPanel };
        _centerContents["localization"] = new ScrollViewer { Content = _locPanel };
        _centerContents["script"] = new ScrollViewer
        {
            Content = _scriptText,
            HorizontalScrollBarVisibility = ScrollBarVisibility.Auto,
        };
        // Center tabs that have no dedicated panel fall back to the story list.
        _centerContents["choice"] = _centerContents["story"];
        _centerContents["play"] = _centerContents["scene"];
        _centerContents["play-controls"] = _centerContents["scene"];
        foreach (var content in _centerContents.Values.Distinct())
        {
            content.IsVisible = false;
            _centerHost.Children.Add(content);
        }
        _centerContents["scene"].IsVisible = true;

        var grid = TabbedGrid(_centerTabs, _centerHost);
        return grid;
    }

    private Button? _centerPlayButton;

    private Button CenterPlayButton()
    {
        var button = Ui.ActionButton("▶ Sınamayı başlat/durdur", () =>
        {
            _state.Player.Toggle(_state.CurrentScene, _state.AddLog);
            _state.Notify();
        });
        button.MinWidth = 180;
        return button;
    }

    private Control BuildRight()
    {
        var aiPanel = new StackPanel
        {
            Spacing = 6,
            Children =
            {
                Ui.Header("Yapay Zekâ Yardımcısı"),
                Ui.Body("İlk çıkışta kapalı (K45). Bu prototipte de kapalıdır; içerik üretilmez."),
            },
        };
        _rightContents["inspector"] = new ScrollViewer { Content = _inspectorHost };
        _rightContents["history"] = new ScrollViewer { Content = _historyPanel };
        _rightContents["ai"] = aiPanel;
        foreach (var content in _rightContents.Values)
        {
            content.IsVisible = false;
            _rightHost.Children.Add(content);
        }
        _rightContents["inspector"].IsVisible = true;

        return TabbedGrid(_rightTabs, _rightHost);
    }

    private Control BuildBottom()
    {
        _bottomContents["assets"] = new ScrollViewer { Content = _assetsPanel };
        _bottomContents["console"] = new ScrollViewer { Content = _consolePanel };
        _bottomContents["issues"] = new ScrollViewer { Content = _issuesPanel };
        foreach (var content in _bottomContents.Values)
        {
            content.IsVisible = false;
            _bottomHost.Children.Add(content);
        }
        _bottomContents["assets"].IsVisible = true;

        return TabbedGrid(_bottomTabs, _bottomHost);
    }

    private static Grid TabbedGrid(Control tabs, Control host)
    {
        var grid = new Grid();
        grid.RowDefinitions.Add(new RowDefinition(GridLength.Auto));
        grid.RowDefinitions.Add(new RowDefinition(new GridLength(1, GridUnitType.Star)));
        grid.Children.Add(tabs);
        Grid.SetRow(host, 1);
        grid.Children.Add(host);
        return grid;
    }

    private void FillTabs(WrapPanel host, string pane, string currentId, Action<string> onPick)
    {
        host.Children.Clear();
        foreach (var descriptor in PanelRegistry.TabletPane(pane))
        {
            var captured = descriptor;
            var button = Ui.ActionButton(descriptor.Title,
                () => onPick(captured.Id), descriptor.Id == currentId);
            button.Margin = new Thickness(0, 0, 6, 6);
            button.MinWidth = 104;
            host.Children.Add(button);
        }
    }

    private static void ShowOnly(Dictionary<string, Control> contents, string id)
    {
        var visible = contents.Where(kv => kv.Key == id).Select(kv => kv.Value).Distinct().ToHashSet();
        foreach (var content in contents.Values.Distinct())
            content.IsVisible = visible.Contains(content);
        if (visible.Count == 0 && contents.TryGetValue("story", out var fallback))
            fallback.IsVisible = true;
        if (visible.Count == 0 && contents.TryGetValue("inspector", out var inspectorFallback))
            inspectorFallback.IsVisible = true;
    }

    private void Refresh()
    {
        _sceneLabel.Text = _state.CurrentScene.Title;
        if (_sceneCombo.SelectedItem?.ToString() != _state.CurrentScene.Title)
            _sceneCombo.SelectedItem = _state.CurrentScene.Title;

        FillTabs(_centerTabs, "Merkez", _centerTab, id => { _centerTab = id; Refresh(); });
        FillTabs(_rightTabs, "Sag", _rightTab, id => { _rightTab = id; Refresh(); });
        FillTabs(_bottomTabs, "Alt", _bottomTab, id => { _bottomTab = id; Refresh(); });

        Ui.Fill(_objectsPanel, _state.CurrentScene.Objects.Select(obj => RowBuilders.ObjectRow(_state, obj)));

        _sahnePreviewHost.Children.Clear();
        _sahnePreviewHost.Children.Add(ScenePreview.Build(_state, 240));
        _playerStatus.Text = _state.Player.StatusText;
        _playButton.Content = _state.Player.Playing ? "■ Durdur" : "▶ Sına";
        if (_centerPlayButton is not null)
            _centerPlayButton.Content = _state.Player.Playing ? "■ Sınamayı durdur" : "▶ Sınamayı başlat";

        _storyPanel.Children.Clear();
        _storyPanel.Children.Add(Ui.Header("Diyalog satırları"));
        for (var i = 0; i < _state.CurrentScene.Lines.Count; i++)
            _storyPanel.Children.Add(RowBuilders.LineRow(_state, _state.CurrentScene.Lines[i], i));
        _storyPanel.Children.Add(Ui.Header("Seçimler"));
        for (var i = 0; i < _state.CurrentScene.Choices.Count; i++)
            _storyPanel.Children.Add(RowBuilders.ChoiceRow(_state, _state.CurrentScene.Choices[i], i));
        if (_state.CurrentScene.Choices.Count == 0)
            _storyPanel.Children.Add(Ui.Muted("Bu sahnede seçim yok."));

        _locPanel.Children.Clear();
        _locPanel.Children.Add(Ui.Header("Yerelleştirme — TR"));
        foreach (var line in _state.CurrentScene.Lines)
        {
            _locPanel.Children.Add(RowBuilders.TextRow($"{line.Speaker}: {line.Text}"));
            _locPanel.Children.Add(RowBuilders.TextRow("EN: çeviri yok (bu prototipte boş)", muted: true));
        }

        ShowOnly(_centerContents, _centerContents.ContainsKey(_centerTab) ? _centerTab : "story");

        // Skip rebuilding while the same selection stays (see PhoneShell):
        // a rebuild would drop text being typed in the fields.
        if (!ReferenceEquals(_state.Selected, _inspectorBuiltFor))
        {
            _inspectorHost.Children.Clear();
            _inspectorHost.Children.Add(InspectorView.Build(_state, () => _state.ClearSelection()));
            _inspectorBuiltFor = _state.Selected;
        }
        Ui.Fill(_historyPanel, Enumerable.Reverse(_state.History).Select(h => RowBuilders.TextRow(h, muted: true)));
        if (_state.History.Count == 0) _historyPanel.Children.Add(Ui.Muted("Kayıt yok."));
        ShowOnly(_rightContents, _rightContents.ContainsKey(_rightTab) ? _rightTab : "inspector");

        Ui.Fill(_assetsPanel, _state.Assets().Select(a => RowBuilders.TextRow(a)));
        Ui.Fill(_consolePanel, Enumerable.Reverse(_state.LogLines).Select(l => RowBuilders.TextRow(l, muted: true)));
        Ui.Fill(_issuesPanel, _state.Issues().Select(i => RowBuilders.TextRow(i)));
        if (_state.Issues().Count == 0) _issuesPanel.Children.Add(Ui.Muted("Sorun yok."));
        ShowOnly(_bottomContents, _bottomContents.ContainsKey(_bottomTab) ? _bottomTab : "assets");
    }
}
