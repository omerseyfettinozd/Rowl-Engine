using System;
using System.Collections.Generic;
using System.Linq;
using Dock.Avalonia.Controls;
using Dock.Model.Controls;
using Dock.Model.Core;
using Dock.Model.Mvvm;
using Dock.Model.Mvvm.Controls;
using EditorDockSpike.Panels;

namespace EditorDockSpike.Docking;

/// <summary>
/// Varsayılan düzeni kayıt defterinden kurar. Tek bir panel adı geçmez: her panel
/// <see cref="PanelDescriptor.Slot"/> bölgesindeki araç yuvasına sekme olarak girer.
/// </summary>
public sealed class RegistryDockFactory : Factory
{
    private readonly PanelRegistry _registry;

    public RegistryDockFactory(PanelRegistry registry) => _registry = registry;

    // Reconciliation work counters (cumulative). BenchRunner snapshots them around
    // a layout load to report how much scanning/removing/adding a reconcile did.
    public int ReconcileCalls { get; private set; }
    public int ReconcileToolsScanned { get; private set; }
    public int ReconcileToolsRemoved { get; private set; }
    public int ReconcilePanelsAdded { get; private set; }

    /// <summary>Kayıt defterindeki panel için Dock araç modeli (yalnız kimlik + başlık taşır).</summary>
    public Tool CreatePanelTool(PanelDescriptor p) => new()
    {
        Id = p.Id,
        Title = $"{p.Icon} {p.Title}",
        CanClose = true,
        CanFloat = true,
        CanPin = true,
    };

    public override IRootDock CreateLayout()
    {
        var slots = Enum.GetValues<DockSlot>().ToDictionary(s => s, s => CreateSlotDock(s));
        foreach (var p in _registry.All)
            AddToSlot(slots[p.Slot], CreatePanelTool(p));

        var middle = Split(Orientation.Vertical, (slots[DockSlot.Center], 0.72), (slots[DockSlot.Bottom], 0.28));
        var main = Split(Orientation.Horizontal, (slots[DockSlot.Left], 0.2), (middle, 0.58), (slots[DockSlot.Right], 0.22));
        main.Id = "main";

        var root = CreateRootDock();
        root.Id = "root";
        root.IsCollapsable = false;
        root.VisibleDockables = CreateList<IDockable>(main);
        root.ActiveDockable = main;
        root.DefaultDockable = main;
        return root;
    }

    public override void InitLayout(IDockable layout)
    {
        DefaultHostWindowLocator = () => new HostWindow();
        base.InitLayout(layout);
    }

    /// <summary>
    /// Kayıtlı düzeni kayıt defteriyle uzlaştırır: tanınmayan kimlikleri atar,
    /// düzende olmayan yeni panelleri varsayılan bölgelerine ekler.
    /// </summary>
    public void Reconcile(IRootDock root)
    {
        ReconcileCalls++;
        var tools = Collect(root).ToList();
        ReconcileToolsScanned += tools.Count;
        foreach (var (owner, tool) in tools)
        {
            if (!_registry.TryGet(tool.Id, out _) && owner.VisibleDockables?.Remove(tool) == true)
                ReconcileToolsRemoved++;
        }

        var present = tools.Select(t => t.Tool.Id).ToHashSet(StringComparer.Ordinal);
        var firstToolDock = FindAll<IToolDock>(root).FirstOrDefault();
        foreach (var p in _registry.All.Where(p => !present.Contains(p.Id)))
        {
            var target = FindAll<IToolDock>(root).FirstOrDefault(d => d.Id == SlotId(p.Slot)) ?? firstToolDock;
            if (target is not null) { AddDockable(target, CreatePanelTool(p)); target.ActiveDockable ??= target.VisibleDockables?.LastOrDefault(); ReconcilePanelsAdded++; }
        }
    }

    private static string SlotId(DockSlot slot) => "slot-" + slot.ToString().ToLowerInvariant();

    private IToolDock CreateSlotDock(DockSlot slot)
    {
        var dock = CreateToolDock();
        dock.Id = SlotId(slot);
        dock.Alignment = slot switch
        {
            DockSlot.Left => Alignment.Left,
            DockSlot.Right => Alignment.Right,
            DockSlot.Bottom => Alignment.Bottom,
            _ => Alignment.Top,
        };
        dock.VisibleDockables = CreateList<IDockable>();
        return dock;
    }

    private static void AddToSlot(IToolDock dock, Tool tool)
    {
        dock.VisibleDockables ??= new System.Collections.ObjectModel.ObservableCollection<IDockable>();
        dock.VisibleDockables.Add(tool);
        dock.ActiveDockable ??= tool;
    }

    private IProportionalDock Split(Orientation orientation, params (IDock Dock, double Proportion)[] parts)
    {
        var split = CreateProportionalDock();
        split.Orientation = orientation;
        split.VisibleDockables = CreateList<IDockable>();
        foreach (var (dock, proportion) in parts)
        {
            if (dock is IToolDock { VisibleDockables.Count: 0 }) continue;
            if (split.VisibleDockables.Count > 0) split.VisibleDockables.Add(CreateProportionalDockSplitter());
            dock.Proportion = proportion;
            split.VisibleDockables.Add(dock);
        }
        return split;
    }

    private static IEnumerable<(IDock Owner, IDockable Tool)> Collect(IDock dock)
    {
        foreach (var d in dock.VisibleDockables ?? Enumerable.Empty<IDockable>())
        {
            if (d is IDock child)
                foreach (var x in Collect(child)) yield return x;
            else if (d is ITool)
                yield return (dock, d);
        }
        if (dock is IRootDock root)
        {
            foreach (var w in root.Windows ?? Enumerable.Empty<IDockWindow>())
                if (w.Layout is IDock wl)
                    foreach (var x in Collect(wl)) yield return x;
            foreach (var pinned in new[] { root.LeftPinnedDockables, root.RightPinnedDockables, root.TopPinnedDockables, root.BottomPinnedDockables })
                foreach (var d in pinned ?? Enumerable.Empty<IDockable>())
                    if (d is ITool) yield return (root, d);
        }
    }

    public static IEnumerable<T> FindAll<T>(IDock dock) where T : class
    {
        if (dock is T self) yield return self;
        foreach (var d in dock.VisibleDockables ?? Enumerable.Empty<IDockable>())
            if (d is IDock child)
                foreach (var x in FindAll<T>(child)) yield return x;
        if (dock is IRootDock root)
            foreach (var w in root.Windows ?? Enumerable.Empty<IDockWindow>())
                if (w.Layout is IDock wl)
                    foreach (var x in FindAll<T>(wl)) yield return x;
    }
}
