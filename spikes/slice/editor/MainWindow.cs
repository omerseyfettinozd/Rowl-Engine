using System.Diagnostics;
using System.Text.Json;
using Avalonia;
using Avalonia.Controls;
using Avalonia.Layout;
using Avalonia.Media;
using Avalonia.Media.Imaging;
using Avalonia.Threading;

namespace SliceEditor;

/// <summary>
/// M3 editör penceresi. Sol: Frame JSON'dan Canvas önizlemesi (tasarım uzayı
/// 1920x1080, letterbox ölçekli; ADR 0008 kopya kipi — GPU gömme yok).
/// Sağ: seçili satır metni, Uygula (slice_set_line_text), İlerle, seçimler.
/// </summary>
internal sealed class MainWindow : Window
{
    private const double DesignW = 1920.0;
    private const double DesignH = 1080.0;

    private readonly string _workGameDir;
    private readonly bool _selfTest;
    private readonly Canvas _stage = new() { Background = new SolidColorBrush(Color.FromRgb(32, 32, 32)) };
    private readonly TextBox _lineTextBox = new()
    {
        Text = "",
        AcceptsReturn = true,
        TextWrapping = TextWrapping.Wrap,
        MinHeight = 96,
    };
    private readonly TextBlock _lineIdText = new() { Text = "(satır yok)" };
    private readonly TextBlock _statusText = new() { Text = "", TextWrapping = TextWrapping.Wrap };
    private readonly Button _applyButton = new() { Content = "Uygula", HorizontalAlignment = HorizontalAlignment.Stretch };
    private readonly Button _advanceButton = new() { Content = "İlerle", HorizontalAlignment = HorizontalAlignment.Stretch };
    private readonly Dictionary<string, Bitmap?> _bitmapCache = new();

    private SliceBridge? _bridge;
    private FrameDto? _lastFrame;
    private string? _lastFrameText;
    private string? _previewText;
    private bool _finished;
    private bool _selfTestStarted;
    private DispatcherTimer? _watchdog;

    public MainWindow(string workGameDir, string saveDir, bool selfTest)
    {
        _workGameDir = workGameDir;
        _selfTest = selfTest;
        Title = "Rowl Slice Editör";
        Width = 1280;
        Height = 760;

        // ---- Sağ panel -------------------------------------------------
        var right = new StackPanel { Spacing = 10, Margin = new Thickness(12) };
        right.Children.Add(new TextBlock { Text = "Seçili satır", FontWeight = FontWeight.SemiBold });
        right.Children.Add(_lineTextBox);
        right.Children.Add(_lineIdText);
        right.Children.Add(_applyButton);
        right.Children.Add(_advanceButton);
        right.Children.Add(new Separator());
        right.Children.Add(_statusText);

        _applyButton.Click += (_, _) =>
        {
            try { ApplyLineText(); }
            catch (Exception ex)
            {
                _statusText.Text = $"Hata: {ex.Message}";
                RefreshPreview(overwriteLineText: false);
            }
        };
        _advanceButton.Click += (_, _) => AdvanceOrChoose(() => _bridge!.Advance());

        // ---- Yerleşim --------------------------------------------------
        _stage.SizeChanged += (_, _) =>
        {
            if (_lastFrame is { } f) RenderPreview(f);
        };
        var previewBorder = new Border
        {
            Child = _stage,
            BorderBrush = new SolidColorBrush(Color.FromRgb(70, 70, 70)),
            BorderThickness = new Thickness(1),
        };
        var grid = new Grid { ColumnDefinitions = new ColumnDefinitions("*,340") };
        grid.Children.Add(previewBorder);
        var rightScroll = new ScrollViewer { Content = right };
        Grid.SetColumn(rightScroll, 1);
        grid.Children.Add(rightScroll);
        Content = grid;

        // ---- Köprü -----------------------------------------------------
        try
        {
            _bridge = new SliceBridge(workGameDir, saveDir);
        }
        catch (Exception ex)
        {
            _statusText.Text = $"Hata: {ex.Message}";
            _applyButton.IsEnabled = false;
            _advanceButton.IsEnabled = false;
        }

        Closed += (_, _) =>
        {
            _watchdog?.Stop();
            _bridge?.Dispose();
            _bridge = null;
        };
        Opened += OnOpened;
    }

    private void OnOpened(object? sender, EventArgs e)
    {
        RefreshPreview(overwriteLineText: true);
        if (!_selfTest) return;
        if (_finished || _selfTestStarted) return;
        _selfTestStarted = true;

        _watchdog = new DispatcherTimer { Interval = TimeSpan.FromSeconds(30) };
        _watchdog.Tick += (_, _) => FinishSelfTest(false, "zaman aşımı (30 s)");
        _watchdog.Start();
        try
        {
            RunSelfTest();
        }
        catch (Exception ex)
        {
            Console.Error.WriteLine(ex.ToString());
            FinishSelfTest(false, ex.Message);
        }
    }

    /// <summary>
    /// Selftest: pencere açıkken seçili satırı Uygula yoluyla değiştirir,
    /// frame JSON'da ve önizlemede yeni metni doğrular, Uygula→önizleme
    /// güncellenme süresini ölçüp PASS/FAIL yazarak çıkar.
    /// </summary>
    private async void RunSelfTest()
    {
      try
      {
        var tb = _lastFrame?.Textbox
            ?? throw new InvalidOperationException("önizlemede diyalog satırı (textbox) yok");
        _ = tb;

        // İlk kare çizildikten sonra ölç; açılış gecikmesi Uygula süresine karışmasın.
        await Dispatcher.UIThread.InvokeAsync(() => { }, DispatcherPriority.Loaded);
        const string marker = "D4 selftest satırı — Uygula ile güncellendi";
        _lineTextBox.Text = marker;
        var sw = Stopwatch.StartNew();
        ApplyLineText();
        // Loaded; layout ve render sonrası işlenir, süre önizleme yeniden çizilene kadardır.
        await Dispatcher.UIThread.InvokeAsync(() => { }, DispatcherPriority.Loaded);
        sw.Stop();
        var ms = sw.ElapsedMilliseconds;

        if (_lastFrame?.Textbox?.Text != marker)
        {
            throw new InvalidOperationException($"frame metni güncellenmedi: '{_lastFrame?.Textbox?.Text}'");
        }
        if (_previewText != marker)
        {
            throw new InvalidOperationException("önizleme metni güncellenmedi");
        }
        FinishSelfTest(true, ms.ToString());
      }
      catch (Exception ex)
      {
        Console.Error.WriteLine(ex.ToString());
        FinishSelfTest(false, ex.Message);
      }
    }

    private void FinishSelfTest(bool ok, string detail)
    {
        if (_finished) return;
        _finished = true;
        SliceEditorApp.SelfTestExitCode = ok ? 0 : 1;
        _watchdog?.Stop();
        if (ok)
        {
            Console.WriteLine($"SLICE_EDITOR_SELFTEST PASS {detail}");
            Environment.ExitCode = 0;
        }
        else
        {
            Console.WriteLine($"SLICE_EDITOR_SELFTEST FAIL {detail}");
            Environment.ExitCode = 1;
        }
        // Opened işlenirken senkron Close, yaşam döngüsü kapanışında NRE üretiyor; kapatmayı ertele.
        Dispatcher.UIThread.Post(() => Close());
    }

    private void ApplyLineText()
    {
        var bridge = _bridge ?? throw new InvalidOperationException("köprü açık değil");
        var tb = _lastFrame?.Textbox ?? throw new InvalidOperationException("uygulanacak satır yok");
        bridge.SetLineText(tb.LineId, _lineTextBox.Text ?? "");
        RefreshPreview(overwriteLineText: false);
        _statusText.Text = "Uygulandı.";
    }

    private void AdvanceOrChoose(Action action)
    {
        if (_bridge is null) return;
        try
        {
            action();
            RefreshPreview(overwriteLineText: true);
        }
        catch (Exception ex)
        {
            _statusText.Text = $"Hata: {ex.Message}";
        }
    }

    private void RefreshPreview(bool overwriteLineText)
    {
        if (_bridge is null) return;
        try
        {
            var json = _bridge.FrameJson();
            var dto = JsonSerializer.Deserialize<FrameDto>(json)
                ?? throw new InvalidOperationException("frame JSON çözülemedi");
            _lastFrame = dto;
            RenderPreview(dto);

            var tb = dto.Textbox;
            _lineIdText.Text = tb is null ? "(satır yok)" : tb.LineId;
            // Kullanıcının yazmakta olduğu metnin üstüne yazma; İlerle/seçim
            // gibi konum değiştiren eylemlerde overwriteLineText zorlar.
            if (tb is not null
                && (overwriteLineText || _lastFrameText is null || _lineTextBox.Text == _lastFrameText))
            {
                _lineTextBox.Text = tb.Text;
            }
            _lastFrameText = tb?.Text;
            _applyButton.IsEnabled = tb is not null;
            _advanceButton.IsEnabled = !dto.Ended && dto.Choices.Count == 0;
            if (!string.IsNullOrEmpty(dto.Notice))
            {
                _statusText.Text = dto.Notice;
            }
        }
        catch (Exception ex)
        {
            _statusText.Text = $"Hata: {ex.Message}";
        }
    }

    private void RenderPreview(FrameDto dto)
    {
        _stage.Children.Clear();
        var w = _stage.Bounds.Width;
        var h = _stage.Bounds.Height;
        var scale = w > 0 && h > 0 ? Math.Min(w / DesignW, h / DesignH) : 1.0;
        var offX = (w - DesignW * scale) / 2;
        var offY = (h - DesignH * scale) / 2;

        // Arka plan.
        var bgBitmap = dto.Background is { } bg ? LoadBitmap(bg) : null;
        if (bgBitmap is not null)
        {
            var img = new Image
            {
                Source = bgBitmap,
                Stretch = Stretch.Fill,
                Width = DesignW * scale,
                Height = DesignH * scale,
            };
            Canvas.SetLeft(img, offX);
            Canvas.SetTop(img, offY);
            _stage.Children.Add(img);
        }
        else
        {
            var rect = new Border
            {
                Background = new SolidColorBrush(Color.FromRgb(46, 74, 46)),
                Width = DesignW * scale,
                Height = DesignH * scale,
            };
            Canvas.SetLeft(rect, offX);
            Canvas.SetTop(rect, offY);
            _stage.Children.Add(rect);
        }

        // Sprite'lar (arkadan öne).
        foreach (var s in dto.Sprites)
        {
            var bmp = LoadBitmap(s.Image);
            var ih = s.Height * DesignH;
            var iw = bmp is not null && bmp.PixelSize.Height > 0
                ? ih * bmp.PixelSize.Width / bmp.PixelSize.Height
                : ih * 0.5;
            var alpha = s.Tint.Length >= 4 ? Math.Clamp(s.Tint[3], 0f, 1f) : 1f;
            var img = new Image
            {
                Source = bmp,
                Stretch = Stretch.Fill,
                Width = iw * scale,
                Height = ih * scale,
                Opacity = alpha,
            };
            if (s.FlipX)
            {
                img.RenderTransformOrigin = new RelativePoint(0.5, 0.5, RelativeUnit.Relative);
                img.RenderTransform = new ScaleTransform(-1, 1);
            }
            Canvas.SetLeft(img, offX + (s.X * DesignW - iw / 2) * scale);
            Canvas.SetTop(img, offY + (s.YBottom * DesignH - ih) * scale);
            _stage.Children.Add(img);
        }

        // Diyalog kutusu (tasarım uzayında alt bant).
        var tb = dto.Textbox;
        _previewText = tb?.Text;
        if (tb is not null)
        {
            var pad = Math.Max(6, 14 * scale);
            var stack = new StackPanel { Spacing = Math.Max(2, 4 * scale) };
            if (!string.IsNullOrEmpty(tb.Speaker))
            {
                stack.Children.Add(new TextBlock
                {
                    Text = tb.Speaker,
                    FontWeight = FontWeight.SemiBold,
                    FontSize = Math.Max(11, 26 * scale),
                    Foreground = SpeakerBrush(tb.SpeakerColor),
                });
            }
            stack.Children.Add(new TextBlock
            {
                Text = tb.Text,
                FontSize = Math.Max(11, 28 * scale),
                TextWrapping = TextWrapping.Wrap,
                Foreground = Brushes.White,
            });
            var box = new Border
            {
                Background = new SolidColorBrush(Color.FromArgb(190, 10, 10, 10)),
                Padding = new Thickness(pad),
                Width = 1760 * scale,
                Height = 180 * scale,
                Child = stack,
            };
            Canvas.SetLeft(box, offX + 80 * scale);
            Canvas.SetTop(box, offY + 860 * scale);
            _stage.Children.Add(box);
        }

        // Seçim düğmeleri.
        if (dto.Choices.Count > 0)
        {
            var panel = new StackPanel
            {
                Spacing = 8,
                Width = 1760 * scale,
            };
            foreach (var choice in dto.Choices)
            {
                var choiceId = choice.Id;
                var button = new Button
                {
                    Content = choice.Hint is { Length: > 0 } hint && !choice.Enabled
                        ? $"{choice.Text} ({hint})"
                        : choice.Text,
                    IsEnabled = choice.Enabled,
                    HorizontalAlignment = HorizontalAlignment.Center,
                    MinWidth = Math.Max(120, 340 * scale),
                    FontSize = Math.Max(11, 24 * scale),
                };
                button.Click += (_, _) => AdvanceOrChoose(() => _bridge!.Choose(choiceId));
                panel.Children.Add(button);
            }
            Canvas.SetLeft(panel, offX + 80 * scale);
            Canvas.SetTop(panel, offY + 600 * scale);
            _stage.Children.Add(panel);
        }

        if (dto.Ended)
        {
            var ended = new TextBlock
            {
                Text = "Hikâye bitti",
                FontSize = Math.Max(14, 36 * scale),
                FontWeight = FontWeight.SemiBold,
                Foreground = Brushes.White,
                Width = DesignW * scale,
                TextAlignment = TextAlignment.Center,
            };
            Canvas.SetLeft(ended, offX);
            Canvas.SetTop(ended, offY + 480 * scale);
            _stage.Children.Add(ended);
        }

        if (!string.IsNullOrEmpty(dto.Notice))
        {
            var notice = new TextBlock
            {
                Text = dto.Notice,
                FontSize = Math.Max(10, 15 * scale),
                Foreground = Brushes.Yellow,
            };
            Canvas.SetLeft(notice, offX + 16 * scale);
            Canvas.SetTop(notice, offY + 12 * scale);
            _stage.Children.Add(notice);
        }
    }

    /// <summary>asset:... referansını game/assets altındaki dosyaya çevirir ve önbellekler.</summary>
    private Bitmap? LoadBitmap(string? assetRef)
    {
        if (string.IsNullOrEmpty(assetRef)) return null;
        if (_bitmapCache.TryGetValue(assetRef, out var cached)) return cached;

        var rel = assetRef.StartsWith("asset:", StringComparison.Ordinal) ? assetRef["asset:".Length..] : assetRef;
        var path = Path.Combine(_workGameDir, "assets", rel);
        Bitmap? bmp = null;
        try
        {
            if (File.Exists(path))
            {
                bmp = new Bitmap(path);
            }
        }
        catch
        {
            bmp = null;
        }
        _bitmapCache[assetRef] = bmp;
        return bmp;
    }

    private static IBrush SpeakerBrush(float[] rgba)
    {
        if (rgba.Length < 3) return Brushes.White;
        static byte Chan(float v) => (byte)Math.Round(Math.Clamp(v, 0f, 1f) * 255);
        return new SolidColorBrush(Color.FromRgb(Chan(rgba[0]), Chan(rgba[1]), Chan(rgba[2])));
    }
}
