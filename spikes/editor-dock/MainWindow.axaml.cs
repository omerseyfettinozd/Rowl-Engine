using System;
using System.Diagnostics;
using System.Linq;
using Avalonia.Controls;
using Avalonia.Controls.Recycling;
using Avalonia.Controls.Templates;
using Avalonia.Interactivity;
using Avalonia.Markup.Xaml;
using Dock.Avalonia.Controls;
using Dock.Model.Controls;
using Dock.Model.Mvvm.Controls;
using EditorDockSpike.Bench;
using EditorDockSpike.Docking;
using EditorDockSpike.Panels;

namespace EditorDockSpike;

public partial class MainWindow : Window
{
    private readonly PanelRegistry _registry = EditorPanels.Create();
    private readonly RegistryDockFactory _factory;
    private readonly LayoutStore _store;
    private readonly SpikeOptions _options;
    private readonly DockControl _dock;
    private readonly TextBlock _status;
    private readonly FrameRecorder _frames;
    public double LayoutLoadMsAtStartup { get; private set; } = -1;

    public MainWindow() : this(new SpikeOptions()) { }

    public MainWindow(SpikeOptions options)
    {
        AvaloniaXamlLoader.Load(this);
        _options = options;
        _factory = new RegistryDockFactory(_registry);
        _store = new LayoutStore(options.LayoutPath);
        _dock = this.FindControl<DockControl>("Dock")!;
        _status = this.FindControl<TextBlock>("Status")!;
        _frames = new FrameRecorder(this);

        // Tek genel şablon: Dock'taki her araç, kimliğiyle kayıt defterinden görünümünü alır.
        // ControlRecycling görünümü kimliğe göre saklar; panel taşınınca durumu kaybolmaz.
        ControlRecyclingDataTemplate.SetControlRecycling(_dock, new ControlRecycling { TryToUseIdAsKey = true });
        _dock.DataTemplates.Add(new FuncDataTemplate<Tool>((tool, _) =>
            _registry.TryGet(tool.Id, out var p) ? p.CreateView() : new TextBlock { Text = $"Bilinmeyen panel: {tool.Id}" }, supportsRecycling: true));

        _dock.Factory = _factory;
        var sw = Stopwatch.StartNew();
        ApplyLayout(_options.Fresh ? null : SafeLoad());
        LayoutLoadMsAtStartup = sw.Elapsed.TotalMilliseconds;

        // Kullanıcı sürüklerken kare süresini ölç (gerçek pencere, gerçek fare).
        _dock.PropertyChanged += (_, e) =>
        {
            if (e.Property != DockControl.IsDraggingDockProperty) return;
            if (_dock.IsDraggingDock) _frames.Start();
            else if (_frames.IsRunning) Report("Sürükleme", _frames.Stop());
        };

        BuildPanelsMenu();
        Opened += (_, _) =>
        {
            var opened = Program.SinceMain.Elapsed.TotalMilliseconds;
            RequestAnimationFrame(__ =>
            {
                var firstFrame = Program.SinceMain.Elapsed.TotalMilliseconds;
                var sinceProcess = (DateTime.Now - Process.GetCurrentProcess().StartTime).TotalMilliseconds;
                Console.WriteLine($"[açılış] Main→Opened {opened:0} ms | Main→ilk kare {firstFrame:0} ms | süreç→ilk kare {sinceProcess:0} ms | açılışta düzen yükleme {LayoutLoadMsAtStartup:0.0} ms");
                if (_options.Bench) _ = new BenchRunner(this, _dock, _factory, _store, _frames).RunAsync(opened, firstFrame, sinceProcess);
            });
        };
        Closing += (_, _) => { if (!_options.Bench && _dock.Layout is IRootDock r) _store.Save(r); };
    }

    public PanelRegistry Registry => _registry;

    public void ApplyLayout(LayoutStore.LayoutFile? loaded)
    {
        var windows = new System.Collections.Generic.List<LayoutStore.FloatWindow>();
        var layout = loaded is null ? _factory.CreateLayout() : LayoutStore.Restore(loaded, _factory, _registry, out windows);
        if (_dock.Layout is IRootDock old)
            foreach (var w in (old.Windows ?? new System.Collections.ObjectModel.ObservableCollection<Dock.Model.Core.IDockWindow>()).ToList())
                _factory.CloseWindow(w);
        _factory.InitLayout(layout);
        _dock.Layout = layout;
        LayoutStore.RestoreWindows(layout, windows, _factory, _registry);
        if (loaded is not null) _factory.Reconcile(layout);
    }

    private LayoutStore.LayoutFile? SafeLoad()
    {
        try { return _store.TryLoad(); }
        catch (Exception e) { Console.WriteLine($"[düzen] okunamadı, varsayılan kullanılıyor: {e.Message}"); return null; }
    }

    private void BuildPanelsMenu()
    {
        var menu = this.FindControl<MenuItem>("PanelsMenu")!;
        foreach (var p in _registry.All)
        {
            var item = new MenuItem { Header = $"{p.Icon} {p.Title}" };
            item.Click += (_, _) => ShowPanel(p);
            menu.Items.Add(item);
        }
    }

    /// <summary>Kapatılmış paneli varsayılan yerine geri açar; açıksa öne getirir.</summary>
    private void ShowPanel(PanelDescriptor p)
    {
        if (_dock.Layout is not IRootDock root) return;
        var existing = _factory.FindDockable(root, d => d.Id == p.Id);
        if (existing is not null) { _factory.SetActiveDockable(existing); return; }
        _factory.Reconcile(root);
    }

    private void Report(string what, FrameStats s)
    {
        var line = $"[{what}] {s}";
        Console.WriteLine(line);
        _status.Text = line;
    }

    private void OnSave(object? sender, RoutedEventArgs e)
    {
        if (_dock.Layout is not IRootDock root) return;
        var ms = Samples.Time(() => _store.Save(root));
        _status.Text = $"Düzen kaydedildi ({ms:0.0} ms): {_store.Path}";
    }

    private void OnLoad(object? sender, RoutedEventArgs e)
    {
        var ms = Samples.Time(() => { ApplyLayout(SafeLoad()); UpdateLayout(); });
        _status.Text = $"Düzen yüklendi ({ms:0.0} ms)";
    }

    private void OnReset(object? sender, RoutedEventArgs e) => ApplyLayout(null);
}
