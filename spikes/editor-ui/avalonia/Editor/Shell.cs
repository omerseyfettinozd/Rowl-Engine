using Avalonia;
using Avalonia.Controls;
using Avalonia.Controls.Templates;
using Dock.Avalonia.Controls;
using Dock.Model.Controls;
using Dock.Model.Core;
using Dock.Model.Mvvm;
using Dock.Model.Mvvm.Controls;
using Dock.Serializer;

namespace K41;

public sealed class Editor
{
    public Doc Doc { get; } = new();
    public HierarchyView Hierarchy { get; }
    public SceneView Scene { get; }
    public InspectorView Inspector { get; }
    public TextPanel Text { get; }

    public Editor()
    {
        Hierarchy = new HierarchyView(Doc);
        Scene = new SceneView(Doc);
        Inspector = new InspectorView(Doc);
        Text = new TextPanel(Doc);
    }

    public static readonly (string Id, string Title)[] Panels =
        [("Hierarchy", "Hiyerarşi"), ("Scene", "Sahne"), ("Inspector", "Denetçi"), ("Text", "Metin")];

    public Control Panel(string id) => id switch
    {
        "Hierarchy" => Hierarchy,
        "Scene" => Scene,
        "Inspector" => Inspector,
        _ => Text,
    };
}

/// Dock içeriği: panel denetimi tek tanedir, hangi konakta gösteriliyorsa oraya taşınır.
public sealed class PanelHost : Decorator
{
    public PanelHost(Control panel)
    {
        // Ekran okuyucu ağacı ilk bağlanışta kurulur: boşta olan panel hemen yerleştirilir.
        if (panel.Parent is null) Child = panel;
        AttachedToVisualTree += (_, _) =>
        {
            if (ReferenceEquals(Child, panel)) return;
            if (panel.Parent is Decorator old) old.Child = null;
            Child = panel;
        };
    }
}

public sealed class PanelTool : Tool;

public sealed class DockFactory : Factory
{
    private ToolDock Single(string id, double proportion)
    {
        var tool = new PanelTool { Id = id, Title = DesktopShell.Title(id), CanClose = false };
        return new ToolDock { Id = id + "Dock", Proportion = proportion, VisibleDockables = CreateList<IDockable>(tool), ActiveDockable = tool };
    }

    public override IRootDock CreateLayout()
    {
        var middle = new ProportionalDock
        {
            Id = "Middle",
            Proportion = 0.54,
            Orientation = Orientation.Vertical,
            VisibleDockables = CreateList<IDockable>(Single("Scene", 0.6), new ProportionalDockSplitter(), Single("Text", 0.4)),
        };
        var main = new ProportionalDock
        {
            Id = "Main",
            Orientation = Orientation.Horizontal,
            VisibleDockables = CreateList<IDockable>(Single("Hierarchy", 0.2), new ProportionalDockSplitter(), middle, new ProportionalDockSplitter(), Single("Inspector", 0.26)),
        };
        var root = CreateRootDock();
        root.Id = "Root";
        root.VisibleDockables = CreateList<IDockable>(main);
        root.ActiveDockable = main;
        root.DefaultDockable = main;
        return root;
    }
}

public static class DesktopShell
{
    public static string Title(string id) => Editor.Panels.First(p => p.Id == id).Title;

    public static Control Build(Editor editor, out Action save)
    {
        var factory = new DockFactory();
        var serializer = new DockSerializer();
        var path = Config.Get("layout");
        IRootDock? layout = null;
        if (path is not null && File.Exists(path))
        {
            try
            {
                layout = serializer.Deserialize<IRootDock?>(File.ReadAllText(path));
                Log.Event("rowl.editor", "layout.restored");
            }
            catch (Exception e)
            {
                Log.Event("rowl.editor", "layout.error", ("error", e.Message));
            }
        }
        layout ??= factory.CreateLayout();
        var control = new DockControl { Factory = factory, InitializeFactory = true, InitializeLayout = true, Layout = layout };
        control.DataTemplates.Add(new FuncDataTemplate<IDockable>(
            (d, _) => d is Tool t ? new PanelHost(editor.Panel(t.Id)) : null, supportsRecycling: false));
        save = () =>
        {
            if (path is null || control.Layout is not IRootDock current) return;
            try
            {
                File.WriteAllText(path, serializer.Serialize(current));
                Log.Event("rowl.editor", "layout.saved");
            }
            catch (Exception e)
            {
                Log.Event("rowl.editor", "layout.error", ("error", e.Message));
                Console.Error.WriteLine("layout: " + e.Message);
            }
        };
        return control;
    }
}

/// Telefon: tek panel + sekmeler (karar 3, sade kip).
public static class PhoneShell
{
    public static TabControl Build(Editor editor)
    {
        var tabs = new TabControl { Padding = new Thickness(0), Margin = new Thickness(0, 32, 0, 0) };
        tabs.ItemsSource = Editor.Panels
            .Select(p => new TabItem { Header = p.Title, FontSize = 16, MinHeight = 48, Content = editor.Panel(p.Id) })
            .ToList();
        tabs.SelectedIndex = 3;
        return tabs;
    }
}
