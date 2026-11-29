using EditorDockSpike.Views;

namespace EditorDockSpike.Panels;

/// <summary>Editörün panelleri. Her satır bir panel: kimlik, ad, simge, görünüm, varsayılan yer.</summary>
public static class EditorPanels
{
    public static PanelRegistry Create() => new PanelRegistry()
        .Register(new("hierarchy", "Hiyerarşi", "🌳", () => new HierarchyView(), DockSlot.Left))
        .Register(new("graph", "Düğüm Grafiği", "🕸", () => new NodeGraphView(), DockSlot.Center))
        .Register(new("inspector", "Denetçi", "🔍", () => new InspectorView(), DockSlot.Right))
        .Register(new("log", "Günlük", "📜", () => new LogView(), DockSlot.Bottom));
}
