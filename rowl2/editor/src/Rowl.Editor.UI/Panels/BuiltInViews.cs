// SPDX-License-Identifier: FSL-1.1-MIT
using System.Collections.Specialized;
using Avalonia;
using Avalonia.Controls;
using Avalonia.Data.Converters;
using Avalonia.Media;
using Rowl.Editor.Core.ViewModels;

namespace Rowl.Editor.UI.Panels;

public sealed partial class ScenesView : UserControl
{
    public ScenesView() => InitializeComponent();

    /// <summary>Objects inside of others stand further to the right.</summary>
    public static IValueConverter Indent { get; } =
        new FuncValueConverter<int, Thickness>(depth => new Thickness(depth * 14, 0, 0, 0));
}

/// <summary>
/// The rows are made here and not by templates: those make everything anew whenever a panel moves, and
/// the author would lose the place they are writing at.
/// </summary>
public sealed partial class InspectorView : UserControl
{
    private readonly InspectorViewModel model;
    private readonly ILongTextHost longText;

    public InspectorView(InspectorViewModel model, ILongTextHost longText)
    {
        (this.model, this.longText) = (model, longText);
        DataContext = model;
        InitializeComponent();
        model.Components.CollectionChanged += (_, what) =>
        {
            if (what.Action == NotifyCollectionChangedAction.Add)
            {
                Components.Children.AddRange(what.NewItems!.Cast<ComponentViewModel>().Select(Rows));
            }
            else
            {
                Fill();
            }
        };
        Fill();
    }

    private void Fill()
    {
        Components.Children.Clear();
        Components.Children.AddRange(model.Components.Select(Rows));
    }

    private StackPanel Rows(ComponentViewModel component)
    {
        var rows = new StackPanel();
        rows.Children.Add(new TextBlock { Text = component.Title, FontWeight = FontWeight.SemiBold, FontSize = 15 });
        rows.Children.AddRange(component.Fields.Select(field => new FieldView(field, longText)));
        return rows;
    }
}

public sealed partial class IssuesView : UserControl
{
    public IssuesView() => InitializeComponent();
}

/// <summary>The controls of the panels that come with the editor.</summary>
public static class BuiltInViews
{
    public static void AddTo(PanelViewRegistry views, ILongTextHost longText)
    {
        views.Add(BuiltInPanels.Scenes, model => new ScenesView { DataContext = model });
        views.Add(BuiltInPanels.Script, model => new ScriptView((ScriptViewModel)model));
        views.Add(BuiltInPanels.Flow, model => new FlowView((FlowViewModel)model));
        views.Add(BuiltInPanels.Inspector, model => new InspectorView((InspectorViewModel)model, longText));
        views.Add(BuiltInPanels.Issues, model => new IssuesView { DataContext = model });
        views.Add(BuiltInPanels.Scene, model =>
        {
            var scene = (SceneViewModel)model;
            return new ScenePanel(scene, new CopySceneView(scene));
        });
    }
}
