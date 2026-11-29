using System;
using System.Collections.Generic;
using System.IO;
using System.Linq;
using System.Text.Json;
using System.Text.Json.Serialization;
using Dock.Model.Controls;
using Dock.Model.Core;
using EditorDockSpike.Panels;

namespace EditorDockSpike.Docking;

/// <summary>
/// Düzen dosyası: yalnız panel kimlikleri, oranlar, sekme sırası, yüzen pencere sınırları.
/// Dock'un kendi seri hâle getiricisi (Dock.Serializer.SystemTextJson 11.3.11.22) MVVM modelinde
/// "object cycle ($.MdiBounds)" hatası verdiği için kendi küçük biçimimizi yazıyoruz; bu ayrıca
/// dosyayı Dock'un iç sınıf adlarından bağımsız tutar (Dock sürümü değişse de düzen okunur).
/// </summary>
public sealed class LayoutStore
{
    public const int Version = 1;
    public string Path { get; }
    private static readonly JsonSerializerOptions Json = new()
    {
        WriteIndented = true,
        NumberHandling = JsonNumberHandling.AllowNamedFloatingPointLiterals,
        DefaultIgnoreCondition = JsonIgnoreCondition.WhenWritingNull,
        Converters = { new JsonStringEnumConverter() },
    };

    public LayoutStore(string path) => Path = path;

    // ---- Dosya biçimi ----
    public sealed record Node(string Kind, string? Id, double Proportion, Orientation? Orientation,
        List<Node>? Children, List<string>? Panels, string? Active, Alignment? Alignment);
    public sealed record FloatWindow(double X, double Y, double Width, double Height, List<string> Panels, string? Active);
    public sealed record LayoutFile(int Version, Node Main, List<FloatWindow> Windows, Dictionary<string, List<string>> Pinned);

    public void Save(IRootDock root)
    {
        Directory.CreateDirectory(System.IO.Path.GetDirectoryName(Path)!);
        File.WriteAllText(Path, JsonSerializer.Serialize(Capture(root), Json));
    }

    public LayoutFile? TryLoad()
    {
        if (!File.Exists(Path)) return null;
        var file = JsonSerializer.Deserialize<LayoutFile>(File.ReadAllText(Path), Json);
        return file?.Version == Version ? file : null;
    }

    // ---- Dock modeli → dosya ----
    public static LayoutFile Capture(IRootDock root)
    {
        var main = root.VisibleDockables?.OfType<IDock>().FirstOrDefault() ?? throw new InvalidOperationException("Kök boş");
        var windows = new List<FloatWindow>();
        foreach (var w in root.Windows ?? Enumerable.Empty<IDockWindow>())
        {
            w.Save();
            if (w.Layout is not IDock wl) continue;
            var tools = RegistryDockFactory.FindAll<IToolDock>(wl).FirstOrDefault();
            var ids = tools?.VisibleDockables?.Select(d => d.Id).ToList() ?? new();
            if (ids.Count > 0) windows.Add(new(w.X, w.Y, w.Width, w.Height, ids, tools?.ActiveDockable?.Id));
        }
        var pinned = new Dictionary<string, List<string>>
        {
            ["Left"] = Ids(root.LeftPinnedDockables), ["Right"] = Ids(root.RightPinnedDockables),
            ["Top"] = Ids(root.TopPinnedDockables), ["Bottom"] = Ids(root.BottomPinnedDockables),
        };
        return new(Version, CaptureNode(main), windows, pinned);
    }

    private static List<string> Ids(IList<IDockable>? list) => list?.Select(d => d.Id).ToList() ?? new();

    private static Node CaptureNode(IDock dock) => dock switch
    {
        IProportionalDock p => new("split", p.Id, p.Proportion, p.Orientation,
            p.VisibleDockables!.OfType<IDock>().Select(CaptureNode).ToList(), null, null, null),
        IToolDock t => new("tools", t.Id, t.Proportion, null, null,
            t.VisibleDockables?.Select(d => d.Id).ToList() ?? new(), t.ActiveDockable?.Id, t.Alignment),
        _ => throw new NotSupportedException($"Bilinmeyen yuva türü: {dock.GetType().Name}"),
    };

    // ---- Dosya → Dock modeli ----
    public static IRootDock Restore(LayoutFile file, RegistryDockFactory f, PanelRegistry registry, out List<FloatWindow> pendingWindows)
    {
        var root = f.CreateRootDock();
        root.Id = "root";
        root.IsCollapsable = false;
        var main = RestoreNode(file.Main, f, registry);
        root.VisibleDockables = f.CreateList<IDockable>(main);
        root.ActiveDockable = main;
        root.DefaultDockable = main;
        pendingWindows = file.Windows;
        return root;
    }

    private static IDock RestoreNode(Node n, RegistryDockFactory f, PanelRegistry registry)
    {
        if (n.Kind == "split")
        {
            var p = f.CreateProportionalDock();
            p.Id = n.Id ?? "";
            p.Orientation = n.Orientation ?? Orientation.Horizontal;
            p.Proportion = n.Proportion;
            p.VisibleDockables = f.CreateList<IDockable>();
            foreach (var c in n.Children ?? new())
            {
                if (p.VisibleDockables.Count > 0) p.VisibleDockables.Add(f.CreateProportionalDockSplitter());
                p.VisibleDockables.Add(RestoreNode(c, f, registry));
            }
            return p;
        }
        var t = f.CreateToolDock();
        t.Id = n.Id ?? "";
        t.Proportion = n.Proportion;
        t.Alignment = n.Alignment ?? Alignment.Unset;
        t.VisibleDockables = f.CreateList<IDockable>();
        foreach (var id in n.Panels ?? new())
            if (registry.TryGet(id, out var desc)) t.VisibleDockables.Add(f.CreatePanelTool(desc));
        t.ActiveDockable = t.VisibleDockables.FirstOrDefault(d => d.Id == n.Active) ?? t.VisibleDockables.FirstOrDefault();
        return t;
    }

    /// <summary>Kök yerleşip DockControl'e bağlandıktan sonra yüzen pencereleri yeniden açar.</summary>
    public static void RestoreWindows(IRootDock root, List<FloatWindow> windows, RegistryDockFactory f, PanelRegistry registry)
    {
        var host = RegistryDockFactory.FindAll<IToolDock>(root).First();
        foreach (var w in windows)
        {
            IToolDock? target = null;
            foreach (var id in w.Panels)
            {
                if (!registry.TryGet(id, out var desc) || f.FindDockable(root, d => d.Id == id) is not null) continue;
                var tool = f.CreatePanelTool(desc);
                if (target is null)
                {
                    f.AddDockable(host, tool);
                    f.SplitToWindow(host, tool, w.X, w.Y, w.Width, w.Height);
                    target = RegistryDockFactory.FindAll<IToolDock>((IDock)root.Windows!.Last().Layout!).First();
                }
                else f.AddDockable(target, tool);
            }
        }
    }
}
