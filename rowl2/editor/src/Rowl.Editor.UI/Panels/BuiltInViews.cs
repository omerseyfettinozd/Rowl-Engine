// SPDX-License-Identifier: FSL-1.1-MIT
using Rowl.Editor.Core.ViewModels;

namespace Rowl.Editor.UI.Panels;

/// <summary>The controls of the panels that come with the editor.</summary>
public static class BuiltInViews
{
    public static void AddTo(PanelViewRegistry views, ILongTextHost longText)
    {
        views.Add(BuiltInPanels.Scenes, model => new TreePanel((TreeViewModel)model));
        views.Add(BuiltInPanels.Objects, model => new TreePanel((TreeViewModel)model));
        views.Add(BuiltInPanels.Assets, model => new AssetsView((AssetsViewModel)model));
        views.Add(BuiltInPanels.Characters, model => new CharactersView((CharactersViewModel)model));
        views.Add(BuiltInPanels.Sounds, model => new SoundsView((SoundsViewModel)model));
        views.Add(BuiltInPanels.Motion, model => new MotionView((MotionViewModel)model, longText));
        views.Add(BuiltInPanels.Screens, model => new ScreensView((ScreensViewModel)model));
        views.Add(BuiltInPanels.Styles, model => new StylesView((StylesViewModel)model));
        views.Add(BuiltInPanels.Variables, model => new TreePanel((TreeViewModel)model));
        views.Add(BuiltInPanels.Achievements, model => new TreePanel((TreeViewModel)model));
        views.Add(BuiltInPanels.Items, model => new TreePanel((TreeViewModel)model));
        views.Add(BuiltInPanels.Chats, model => new TreePanel((TreeViewModel)model));
        views.Add(BuiltInPanels.Gallery, model => new TreePanel((TreeViewModel)model));
        views.Add(BuiltInPanels.MusicRoom, model => new TreePanel((TreeViewModel)model));
        views.Add(BuiltInPanels.Endings, model => new TreePanel((TreeViewModel)model));
        views.Add(BuiltInPanels.Translations, model => new TranslationsView((TranslationsViewModel)model));
        views.Add(BuiltInPanels.Code, model => new CodeView((CodeViewModel)model, longText));
        views.Add(BuiltInPanels.Script, model => new ScriptView((ScriptViewModel)model));
        views.Add(BuiltInPanels.Flow, model => new FlowView((FlowViewModel)model));
        views.Add(BuiltInPanels.Inspector, model => new InspectorView((InspectorViewModel)model, longText));
        views.Add(BuiltInPanels.Issues, model => new IssuesView((IssuesViewModel)model));
        views.Add(BuiltInPanels.History, model => new HistoryView((HistoryViewModel)model));
        views.Add(BuiltInPanels.Export, model => new ExportView((ExportViewModel)model));
        views.Add(BuiltInPanels.Share, model => new ShareView((ShareViewModel)model));
        views.Add(BuiltInPanels.Game, model => new GameView((GameViewModel)model));
        views.Add(BuiltInPanels.Log, model => new LogView((LogViewModel)model));
        views.Add(BuiltInPanels.Guide, model => new GuideView(((GuidePanelViewModel)model).Guide));
        views.Add(BuiltInPanels.Scene, model =>
        {
            var scene = (SceneViewModel)model;
            return new ScenePanel(scene, new CopySceneView(scene));
        });
    }
}
