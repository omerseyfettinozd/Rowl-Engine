using Avalonia;
using Avalonia.Controls;
using Avalonia.Controls.Primitives;
using Avalonia.Input;
using Avalonia.Layout;
using Avalonia.Media;

namespace EditorMobile;

/// <summary>
/// Draft A phone shell: one primary panel plus a bottom tab bar
/// [Sahne][Yazma][Seçim][Sına]. Row/object selection half-opens the Denetçi
/// bottom sheet; the sheet handle drags between closed / half / full.
/// Panel placement comes from <see cref="PanelRegistry"/>.
/// </summary>
public sealed class PhoneShell
{
    private readonly EditorState _state;
    private readonly Grid _root = new();
    private readonly Grid _primaryHost = new();
    private readonly Dictionary<string, Control> _tabContents = new();
    private readonly Dictionary<string, Button> _tabButtons = new();
    private readonly Dictionary<string, WrapPanel> _chipPanels = new();
    private readonly StackPanel _objectsPanel = new();
    private readonly StackPanel _linesPanel = new();
    private readonly StackPanel _choicesPanel = new();
    private readonly WrapPanel _contextPanel = new() { Orientation = Orientation.Horizontal };
    private readonly Panel _sahnePreviewHost = new Grid();
    private readonly Panel _sinaPreviewHost = new Grid();
    private readonly TextBlock _headerScene = new() { FontSize = 13, Foreground = Ui.MutedBrush };
    private readonly TextBlock _sheetTitle = new() { FontSize = 16, FontWeight = FontWeight.Bold };
    private readonly ScrollViewer _sheetScroll = new();
    private readonly Border _sheet;
    private readonly TextBlock _sinaStatus = new() { FontSize = 14, Foreground = Ui.MutedBrush };
    private readonly Button _playButton;

    private string _tab = "Sahne";
    private string _sheetPanel = "inspector";
    private bool _sheetOpen;
    private bool _dragging;
    private bool _dragMoved;
    private double _dragStartY;
    private double _dragStartHeight;
    private double _primaryHeight;
    private Selection? _lastSelection;
    private Selection? _inspectorBuiltFor;
    private string _inspectorBuiltPanel = "";

    // Cached search panel (palette hosted in the sheet; see PanelRegistry).
    private StackPanel? _searchPanel;
    private TextBox? _searchBox;
    private StackPanel? _searchResults;

    public PhoneShell(EditorState state)
    {
        _state = state;
        _playButton = Ui.ActionButton("", () =>
        {
            _state.Player.Toggle(_state.CurrentScene, _state.AddLog);
            _state.Notify();
        });
        _playButton.HorizontalAlignment = HorizontalAlignment.Stretch;

        _root.RowDefinitions.Add(new RowDefinition(GridLength.Auto));
        _root.RowDefinitions.Add(new RowDefinition(new GridLength(1, GridUnitType.Star)));
        _root.RowDefinitions.Add(new RowDefinition(GridLength.Auto));
        _root.RowDefinitions.Add(new RowDefinition(GridLength.Auto));

        _root.Children.Add(BuildTopBar());
        Grid.SetRow(_primaryHost, 1);
        _root.Children.Add(_primaryHost);
        BuildTabContents();

        var contextBar = new Border
        {
            Background = Ui.BarBrush,
            Padding = new Thickness(6, 4),
            Child = _contextPanel,
        };
        Grid.SetRow(contextBar, 2);
        _root.Children.Add(contextBar);

        var tabBar = new UniformGrid { Columns = 4 };
        foreach (var tab in PanelRegistry.PhoneTabs)
        {
            var button = new Button
            {
                Content = tab,
                MinHeight = 56,
                FontSize = 15,
                HorizontalContentAlignment = HorizontalAlignment.Center,
                VerticalContentAlignment = VerticalAlignment.Center,
            };
            var captured = tab;
            button.Click += (_, _) => SwitchTab(captured);
            _tabButtons[tab] = button;
            tabBar.Children.Add(button);
        }
        Grid.SetRow(tabBar, 3);
        _root.Children.Add(tabBar);

        _sheet = BuildSheet(out var handle);
        _primaryHost.Children.Add(_sheet);
        WireSheetDrag(handle);

        _primaryHost.SizeChanged += (_, e) =>
        {
            _primaryHeight = e.NewSize.Height;
            if (_sheetOpen && !_dragging) UpdateSheetHeight(full: _sheet.Height > 0.6 * _primaryHeight);
        };

        _state.Changed += Refresh;
        Refresh();
    }

    public Control Root => _root;

    private Border BuildTopBar()
    {
        var title = new TextBlock
        {
            Text = _state.Project.Name,
            FontSize = 16,
            FontWeight = FontWeight.Bold,
            TextTrimming = TextTrimming.CharacterEllipsis,
        };
        var titleStack = new StackPanel { Spacing = 0, Children = { title, _headerScene } };

        var menuButton = new Button
        {
            Content = "☰",
            FontSize = 20,
            Width = 56,
            Height = 48,
            HorizontalContentAlignment = HorizontalAlignment.Center,
            VerticalContentAlignment = VerticalAlignment.Center,
            Flyout = BuildMenuFlyout(),
        };
        var searchButton = new Button
        {
            Content = "Ara",
            MinHeight = 48,
            MinWidth = 52,
            VerticalContentAlignment = VerticalAlignment.Center,
        };
        searchButton.Click += (_, _) => OpenSheetPanel("search");

        var playButton = new Button
        {
            Content = "▶",
            FontSize = 18,
            Width = 52,
            Height = 48,
            HorizontalContentAlignment = HorizontalAlignment.Center,
            VerticalContentAlignment = VerticalAlignment.Center,
        };
        playButton.Click += (_, _) =>
        {
            SwitchTab("Sına");
            _state.Player.Toggle(_state.CurrentScene, _state.AddLog);
            _state.Notify();
        };

        var bar = new Grid { Margin = new Thickness(4, 2) };
        bar.ColumnDefinitions.Add(new ColumnDefinition(GridLength.Auto));
        bar.ColumnDefinitions.Add(new ColumnDefinition(new GridLength(1, GridUnitType.Star)));
        bar.ColumnDefinitions.Add(new ColumnDefinition(GridLength.Auto));
        bar.ColumnDefinitions.Add(new ColumnDefinition(GridLength.Auto));
        bar.Children.Add(menuButton);
        Grid.SetColumn(titleStack, 1);
        bar.Children.Add(titleStack);
        Grid.SetColumn(searchButton, 2);
        bar.Children.Add(searchButton);
        Grid.SetColumn(playButton, 3);
        bar.Children.Add(playButton);

        return new Border { Background = Ui.BarBrush, Padding = new Thickness(4, 4), Child = bar };
    }

    private MenuFlyout BuildMenuFlyout()
    {
        var flyout = new MenuFlyout();
        var issueCount = _state.Issues().Count;
        foreach (var panel in PanelRegistry.All)
        {
            var suffix = panel.Phone switch
            {
                PhonePanelBehavior.PrimaryTab => " — sekme",
                PhonePanelBehavior.BottomSheet => " — alttan sayfa",
                PhonePanelBehavior.ModeOnly => " — yalnız ilgili kipte",
                _ => " — telefonda gizli",
            };
            var header = panel.Title + suffix
                + (panel.Id == "issues" && issueCount > 0 ? $" ({issueCount})" : "");
            var item = new MenuItem { Header = header };
            var captured = panel;
            item.Click += (_, _) => OnMenuPanel(captured);
            flyout.Items.Add(item);
        }
        return flyout;
    }

    private void OnMenuPanel(PanelDescriptor panel)
    {
        switch (panel.Phone)
        {
            case PhonePanelBehavior.PrimaryTab:
            case PhonePanelBehavior.ModeOnly:
                SwitchTab(panel.PhoneTab);
                break;
            case PhonePanelBehavior.BottomSheet:
                OpenSheetPanel(panel.Id);
                break;
            case PhonePanelBehavior.DesktopTabletOnly:
                _state.AddLog($"{panel.Title} telefon kipinde gizli (DesktopTabletOnly).");
                OpenSheetPanel("console");
                break;
        }
    }

    private void BuildTabContents()
    {
        _tabContents["Sahne"] = TabScroll(StackPanelOf(
            ChipPanel("Sahne"),
            _sahnePreviewHost,
            Ui.Header("Nesneler"),
            _objectsPanel));
        _tabContents["Yazma"] = TabScroll(StackPanelOf(
            ChipPanel("Yazma"),
            Ui.Muted($"{_state.CurrentScene.Lines.Count} satır — satıra dokununca Denetçi yarı açılır."),
            _linesPanel));
        _tabContents["Seçim"] = TabScroll(StackPanelOf(
            ChipPanel("Seçim"),
            Ui.Muted("Seçenek satırları. Hedef sahne ve koşul Denetçi'de düzenlenir."),
            _choicesPanel));
        _tabContents["Sına"] = BuildSinaTab();
        foreach (var content in _tabContents.Values)
        {
            content.IsVisible = false;
            _primaryHost.Children.Add(content);
        }
        _tabContents["Sahne"].IsVisible = true;
    }

    private Control BuildSinaTab()
    {
        var nextButton = Ui.ActionButton("Sonraki satır", () =>
        {
            if (!_state.Player.Playing) _state.Player.Toggle(_state.CurrentScene, _state.AddLog);
            else _state.Player.Advance();
            _state.Notify();
        });
        var replayButton = Ui.ActionButton("Baştan başlat", () =>
        {
            _state.Player.Replay(_state.CurrentScene, _state.AddLog);
            _state.Notify();
        });
        var buttons = new WrapPanel
        {
            Orientation = Orientation.Horizontal,
            Margin = new Thickness(0, 8, 0, 0),
            Children = { _playButton, nextButton, replayButton },
        };
        return TabScroll(StackPanelOf(
            ChipPanel("Sına"),
            Ui.Header("Sına"),
            _sinaPreviewHost,
            buttons,
            _sinaStatus));
    }

    private static StackPanel StackPanelOf(params Control[] children)
    {
        var panel = new StackPanel { Margin = new Thickness(10, 6, 10, 12) };
        foreach (var child in children) panel.Children.Add(child);
        return panel;
    }

    private static ScrollViewer TabScroll(Control content) => new()
    {
        Content = content,
        HorizontalScrollBarVisibility = ScrollBarVisibility.Disabled,
    };

    private WrapPanel ChipPanel(string tab)
    {
        var panel = new WrapPanel { Orientation = Orientation.Horizontal, Margin = new Thickness(0, 0, 0, 6) };
        _chipPanels[tab] = panel;
        return panel;
    }

    private Border BuildSheet(out Border handle)
    {
        var grip = new Border
        {
            Width = 52,
            Height = 5,
            CornerRadius = new CornerRadius(3),
            Background = new SolidColorBrush(Color.Parse("#8A8A8A")),
            HorizontalAlignment = HorizontalAlignment.Center,
            VerticalAlignment = VerticalAlignment.Center,
        };
        handle = new Border
        {
            Height = 36,
            Background = Brushes.Transparent,
            Cursor = new Cursor(StandardCursorType.Hand),
            Child = grip,
        };
        var closeButton = Ui.ActionButton("Kapat", CloseSheet);
        closeButton.MinWidth = 88;
        var header = new Grid();
        header.ColumnDefinitions.Add(new ColumnDefinition(new GridLength(1, GridUnitType.Star)));
        header.ColumnDefinitions.Add(new ColumnDefinition(GridLength.Auto));
        header.Children.Add(_sheetTitle);
        Grid.SetColumn(closeButton, 1);
        header.Children.Add(closeButton);

        var body = new StackPanel { Spacing = 6 };
        body.Children.Add(handle);
        body.Children.Add(header);
        _sheetScroll.Content = body;
        // Inspector content goes into a host below the header.
        _sheetBodyHost = new StackPanel { Spacing = 6 };
        body.Children.Add(_sheetBodyHost);

        var sheet = new Border
        {
            Background = Ui.SheetBrush,
            BorderBrush = Ui.DividerBrush,
            BorderThickness = new Thickness(0, 1, 0, 0),
            Padding = new Thickness(12, 2, 12, 12),
            VerticalAlignment = VerticalAlignment.Bottom,
            HorizontalAlignment = HorizontalAlignment.Stretch,
            IsVisible = false,
            ZIndex = 10,
            Child = _sheetScroll,
        };
        return sheet;
    }

    private StackPanel _sheetBodyHost = new();

    private void WireSheetDrag(Border handle)
    {
        handle.PointerPressed += (_, e) =>
        {
            _dragging = true;
            _dragMoved = false;
            _dragStartY = e.GetPosition(_sheet).Y;
            _dragStartHeight = double.IsNaN(_sheet.Height) ? 0 : _sheet.Height;
            e.Pointer.Capture(handle);
        };
        handle.PointerMoved += (_, e) =>
        {
            if (!_dragging) return;
            var dy = e.GetPosition(_sheet).Y - _dragStartY;
            if (Math.Abs(dy) > 4) _dragMoved = true;
            var maxHeight = Math.Max(180, 0.72 * _primaryHeight);
            _sheet.Height = Math.Clamp(_dragStartHeight - dy, 120, maxHeight);
        };
        handle.PointerReleased += (_, _) =>
        {
            if (!_dragging) return;
            _dragging = false;
            if (!_dragMoved)
            {
                CloseSheet();
                return;
            }
            var current = double.IsNaN(_sheet.Height) ? 0 : _sheet.Height;
            if (_primaryHeight > 0 && current < 0.30 * _primaryHeight) CloseSheet();
            else if (_primaryHeight > 0 && current > 0.60 * _primaryHeight) UpdateSheetHeight(full: true);
            else UpdateSheetHeight(full: false);
        };
    }

    private void SwitchTab(string tab)
    {
        _tab = tab;
        Refresh();
    }

    private void OpenSheetPanel(string panelId)
    {
        _sheetPanel = panelId;
        _sheetOpen = true;
        _sheet.IsVisible = true;
        UpdateSheetHeight(full: false);
        Refresh();
        UpdateSheetHeight(full: false);
    }

    private void CloseSheet()
    {
        _sheetOpen = false;
        _sheet.IsVisible = false;
        RefreshSheetHeader();
    }

    private void UpdateSheetHeight(bool full)
    {
        var height = _primaryHeight > 0 ? _primaryHeight : _root.Bounds.Height;
        if (height <= 0) return;
        _sheet.Height = (full ? 0.66 : 0.48) * height;
    }

    private void Refresh()
    {
        // Selection arriving from any list half-opens the inspector sheet.
        if (!ReferenceEquals(_state.Selected, _lastSelection))
        {
            _lastSelection = _state.Selected;
            if (_state.Selected is not null)
            {
                _sheetPanel = "inspector";
                _sheetOpen = true;
                _sheet.IsVisible = true;
            }
        }

        _headerScene.Text = _state.CurrentScene.Title;

        foreach (var (tab, content) in _tabContents)
            content.IsVisible = tab == _tab;
        foreach (var (tab, button) in _tabButtons)
            button.Background = tab == _tab ? Ui.SelectedBrush : Brushes.Transparent;

        foreach (var panel in _chipPanels.Values) FillChips(panel);

        _sahnePreviewHost.Children.Clear();
        _sahnePreviewHost.Children.Add(ScenePreview.Build(_state, 230));
        _sinaPreviewHost.Children.Clear();
        _sinaPreviewHost.Children.Add(ScenePreview.Build(_state, 200));

        Ui.Fill(_objectsPanel, _state.CurrentScene.Objects.Select(obj => RowBuilders.ObjectRow(_state, obj)));
        Ui.Fill(_linesPanel, _state.CurrentScene.Lines.Select((line, i) => RowBuilders.LineRow(_state, line, i)));
        Ui.Fill(_choicesPanel, _state.CurrentScene.Choices.Select((c, i) => RowBuilders.ChoiceRow(_state, c, i)));

        _playButton.Content = _state.Player.Playing ? "■ Durdur" : "▶ Başlat";
        _sinaStatus.Text = _state.Player.StatusText
            + $" — {_state.CurrentScene.Title}";

        FillContextBar();
        RefreshSheet();
    }

    private void FillChips(WrapPanel panel)
    {
        panel.Children.Clear();
        foreach (var scene in _state.Project.Scenes)
        {
            var captured = scene;
            var button = Ui.ActionButton(scene.Title, () => _state.SetScene(captured),
                ReferenceEquals(scene, _state.CurrentScene));
            button.Margin = new Thickness(0, 0, 6, 6);
            button.MinWidth = 96;
            panel.Children.Add(button);
        }
    }

    private void FillContextBar()
    {
        _contextPanel.Children.Clear();
        void Add(string text, Action onClick)
        {
            var button = Ui.ActionButton(text, onClick);
            button.Margin = new Thickness(2);
            _contextPanel.Children.Add(button);
        }

        var selected = _state.Selected;
        if (selected?.Line is { } line && ReferenceEquals(line.Scene, _state.CurrentScene))
        {
            var scene = line.Scene;
            var index = scene.Lines.IndexOf(line);
            Add("Düzelt", () => OpenSheetPanel("inspector"));
            Add("Kopyala", () =>
            {
                scene.Lines.Insert(index + 1, new DialogueLine
                {
                    Scene = scene,
                    Speaker = line.Speaker,
                    Text = line.Text,
                });
                _state.AddLog($"Satır kopyalandı: {line.Speaker}");
                _state.Notify();
            });
            Add("Yukarı", () =>
            {
                if (index > 0) { (scene.Lines[index], scene.Lines[index - 1]) = (scene.Lines[index - 1], scene.Lines[index]); _state.Notify(); }
            });
            Add("Aşağı", () =>
            {
                if (index + 1 < scene.Lines.Count) { (scene.Lines[index], scene.Lines[index + 1]) = (scene.Lines[index + 1], scene.Lines[index]); _state.Notify(); }
            });
            Add("Sil", () =>
            {
                scene.Lines.Remove(line);
                _state.AddLog($"Satır silindi: {line.Speaker}");
                _state.ClearSelection();
            });
        }
        else if (selected?.Choice is { } choice && ReferenceEquals(choice.Scene, _state.CurrentScene))
        {
            var scene = choice.Scene;
            var index = scene.Choices.IndexOf(choice);
            Add("Seçenek ekle", () =>
            {
                var added = new ChoiceOption
                {
                    Scene = scene,
                    Label = "yeni",
                    Text = "Yeni seçenek",
                    To = scene.Id,
                };
                scene.Choices.Insert(index + 1, added);
                _state.AddLog("Seçenek eklendi (bellekte).");
                _state.Select(new Selection(SelectionKind.Choice, Choice: added), $"Seçim seçildi: {added.Text} ({scene.Title})");
            });
            Add("Koşul", () => OpenSheetPanel("inspector"));
            Add("Sil", () =>
            {
                scene.Choices.Remove(choice);
                _state.AddLog($"Seçenek silindi: {choice.Text}");
                _state.ClearSelection();
            });
        }
        else if (selected?.Object is { } obj)
        {
            Add("Düzelt", () => OpenSheetPanel("inspector"));
            Add(obj.Active ? "Pasif yap" : "Etkin yap", () =>
            {
                obj.Active = !obj.Active;
                _state.AddLog($"Nesne {(obj.Active ? "etkin" : "pasif")} yapıldı: {obj.Name}");
                _state.Notify();
            });
        }
        else
        {
            Add("+ Satır", () =>
            {
                var scene = _state.CurrentScene;
                var added = new DialogueLine
                {
                    Scene = scene,
                    Speaker = _state.Project.CharacterNames.FirstOrDefault() ?? "Evelyn",
                    Text = "Yeni satır — Denetçi'den yazın.",
                };
                scene.Lines.Add(added);
                _state.AddLog("+ Satır (bellekte).");
                _state.Select(new Selection(SelectionKind.Dialogue, Line: added), $"Satır seçildi: {added.Speaker} ({scene.Title})");
            });
            Add("+ Seçim", () =>
            {
                var scene = _state.CurrentScene;
                var added = new ChoiceOption
                {
                    Scene = scene,
                    Label = "yeni",
                    Text = "Yeni seçenek",
                    To = scene.Id,
                };
                scene.Choices.Add(added);
                _state.AddLog("+ Seçim (bellekte).");
                _state.Select(new Selection(SelectionKind.Choice, Choice: added), $"Seçim seçildi: {added.Text} ({scene.Title})");
            });
            Add("▶ Sına", () => SwitchTab("Sına"));
        }
    }

    private void RefreshSheetHeader()
    {
        var descriptor = PanelRegistry.ById(_sheetPanel);
        _sheetTitle.Text = _sheetPanel == "inspector" && _state.Selected is not null
            ? $"Denetçi — {_state.Selected.Title}"
            : descriptor.Title;
    }

    private void RefreshSheet()
    {
        RefreshSheetHeader();
        if (!_sheetOpen) return;
        _sheet.IsVisible = true;

        // Rebuilding the inspector on every refresh would drop text being
        // typed (e.g. while playback ticks). Rebuild only on selection or
        // sheet-panel change; Apply already shows the applied values.
        if (_sheetPanel == "inspector"
            && ReferenceEquals(_state.Selected, _inspectorBuiltFor)
            && _inspectorBuiltPanel == "inspector")
        {
            RefreshSheetHeader();
            return;
        }
        if (_sheetPanel != "inspector") _inspectorBuiltFor = null;

        Control body = _sheetPanel switch
        {
            "inspector" => InspectorView.Build(_state, CloseSheet),
            "hierarchy" => ListSheet(_state.CurrentScene.Objects.Select(obj => RowBuilders.ObjectRow(_state, obj))),
            "assets" => ListSheet(_state.Assets().Select(a => RowBuilders.TextRow(a))),
            "console" => ListSheet(Enumerable.Reverse(_state.LogLines).Select(l => RowBuilders.TextRow(l, muted: true))),
            "issues" => ListSheet(_state.Issues().Select(i => RowBuilders.TextRow(i))),
            "history" => ListSheet(Enumerable.Reverse(_state.History).Select(h => RowBuilders.TextRow(h, muted: true))),
            "search" => BuildSearchPanel(),
            _ => InspectorView.Build(_state, CloseSheet),
        };
        _sheetBodyHost.Children.Clear();
        _sheetBodyHost.Children.Add(body);
        if (_sheetPanel == "inspector")
        {
            _inspectorBuiltFor = _state.Selected;
            _inspectorBuiltPanel = "inspector";
        }
        if (double.IsNaN(_sheet.Height) || _sheet.Height == 0) UpdateSheetHeight(full: false);
    }

    private static Control ListSheet(IEnumerable<Control> rows)
    {
        var panel = new StackPanel();
        foreach (var row in rows) panel.Children.Add(row);
        if (panel.Children.Count == 0) panel.Children.Add(Ui.Muted("Kayıt yok."));
        return panel;
    }

    private Control BuildSearchPanel()
    {
        if (_searchPanel is not null) return _searchPanel;
        _searchBox = new TextBox
        {
            PlaceholderText = "Ara: sahne, konuşmacı, metin",
            MinHeight = 48,
            FontSize = 15,
        };
        _searchResults = new StackPanel();
        _searchBox.TextChanged += (_, _) => RefreshSearchResults(_searchBox.Text ?? "");
        _searchPanel = new StackPanel
        {
            Spacing = 8,
            Children = { Ui.Header("Genel Arama"), _searchBox, _searchResults },
        };
        RefreshSearchResults("");
        return _searchPanel;
    }

    private void RefreshSearchResults(string query)
    {
        if (_searchResults is null) return;
        _searchResults.Children.Clear();
        var q = query.Trim().ToLowerInvariant();
        var shown = 0;
        foreach (var scene in _state.Project.Scenes)
        {
            if (shown >= 20) break;
            if (q.Length == 0 || scene.Title.ToLowerInvariant().Contains(q))
            {
                var capturedScene = scene;
                var first = scene.Lines.FirstOrDefault();
                if (first is not null && shown < 20)
                {
                    _searchResults.Children.Add(SearchRow(scene.Title, first.Speaker, first.Text, () =>
                    {
                        _state.SetScene(capturedScene);
                        _state.Select(new Selection(SelectionKind.Dialogue, Line: first),
                            $"Satır seçildi: {first.Speaker} ({capturedScene.Title})");
                    }));
                    shown++;
                }
            }
            foreach (var line in scene.Lines)
            {
                if (shown >= 20) break;
                if (q.Length == 0) continue;
                if (line.Text.ToLowerInvariant().Contains(q) || line.Speaker.ToLowerInvariant().Contains(q))
                {
                    var capturedScene = scene;
                    var capturedLine = line;
                    _searchResults.Children.Add(SearchRow(scene.Title, line.Speaker, line.Text, () =>
                    {
                        _state.SetScene(capturedScene);
                        _state.Select(new Selection(SelectionKind.Dialogue, Line: capturedLine),
                            $"Satır seçildi: {capturedLine.Speaker} ({capturedScene.Title})");
                    }));
                    shown++;
                }
            }
        }
        if (shown == 0) _searchResults.Children.Add(Ui.Muted("Sonuç yok."));
    }

    private static Button SearchRow(string sceneTitle, string speaker, string text, Action onClick)
    {
        var button = Ui.TouchButton("", onClick);
        button.Content = new StackPanel
        {
            Spacing = 2,
            Children =
            {
                new TextBlock { Text = $"{sceneTitle} — {speaker}", FontSize = 15, FontWeight = FontWeight.Bold },
                new TextBlock { Text = text, FontSize = 14, TextWrapping = TextWrapping.Wrap, MaxLines = 2 },
            },
        };
        return button;
    }
}
