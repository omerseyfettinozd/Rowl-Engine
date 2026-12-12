using EditorDockSpike.Bench;
using EditorDockSpike.Views;

namespace EditorDockSpike.Panels;

/// <summary>Editörün panelleri. Her satır bir panel: kimlik, ad, simge, görünüm, varsayılan yer.</summary>
public static class EditorPanels
{
    // Factories are timed (ViewCounters.CreateTimed) so the bench can attribute
    // construction time to the phase that triggered it; with --view-cache a
    // cache hit skips the factory entirely and neither counter moves.
    public static PanelRegistry Create() => new PanelRegistry()
        .Register(new("hierarchy", "Hiyerarşi", "🌳", () => ViewCounters.CreateTimed("hierarchy", () => new HierarchyView()), DockSlot.Left))
        .Register(new("graph", "Düğüm Grafiği", "🕸", () => ViewCounters.CreateTimed("graph", () => new NodeGraphView()), DockSlot.Center))
        .Register(new("inspector", "Denetçi", "🔍", () => ViewCounters.CreateTimed("inspector", () => new InspectorView()), DockSlot.Right))
        .Register(new("log", "Günlük", "📜", () => ViewCounters.CreateTimed("log", () => new LogView()), DockSlot.Bottom));
}
