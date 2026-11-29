using System;
using System.Collections.Generic;
using System.IO;
using RowlEngine.Editor.ViewModels;

namespace RowlEngine.Editor.Services;

/// <summary>
/// Service responsible for persisting story graphs and active story files to disk atomically.
/// </summary>
public static class StoryGraphDocumentWriter
{
    public static bool SaveFullStoryGraph(
        string assetsPath,
        string assetsJsonPath,
        IEnumerable<NodeViewModel> nodes,
        IEnumerable<ConnectionViewModel> connections,
        ulong startId = 101,
        Action<string>? log = null,
        GraphStructureDocument? structure = null)
    {
        if (StoryGraphFormatGuard.IsNewerOnDisk(assetsPath, assetsJsonPath, out int newer))
        {
            log?.Invoke(StoryGraphFormatGuard.Message(newer));
            return false;
        }
        try
        {
            // Canonical location is Assets/json/. The legacy Assets/ copy is no
            // longer written; a stale one is removed best-effort so readers can
            // never disagree about which graph is current.
            Directory.CreateDirectory(assetsJsonPath);
            string content = StoryGraphSerializer.SerializeFullStoryGraph(nodes, connections, startId, structure);
            var sourceBefore = Localization.SourceCatalogSyncService.CaptureBefore(assetsJsonPath);
            ProjectFileSystem.WriteAllTextAtomically(Path.Combine(assetsJsonPath, "full_story_graph.json"), content);
            Localization.SourceCatalogSyncService.SyncAfterSave(assetsJsonPath, sourceBefore, log);
            try
            {
                string legacyPath = Path.Combine(assetsPath, "full_story_graph.json");
                string canonicalPath = Path.Combine(assetsJsonPath, "full_story_graph.json");
                if (!string.Equals(legacyPath, canonicalPath, StringComparison.OrdinalIgnoreCase) &&
                    File.Exists(legacyPath))
                {
                    File.Delete(legacyPath);
                }
            }
            catch (Exception cleanupEx)
            {
                log?.Invoke(string.Format(RowlEngine.Editor.Services.Strings.EditorStrings.T("Graph.Log.LegacyCopyNotRemoved"), cleanupEx.Message));
            }
            return true;
        }
        catch (Exception ex)
        {
            log?.Invoke(string.Format(RowlEngine.Editor.Services.Strings.EditorStrings.T("Graph.Log.SaveFailed"), ex.Message));
            return false;
        }
    }

    public static bool SaveActiveStory(
        string assetsJsonPath,
        NodeViewModel? node,
        Action<string>? log = null)
    {
        if (node == null) return false;
        try
        {
            Directory.CreateDirectory(assetsJsonPath);
            string json = StoryGraphSerializer.SerializeActiveStory(node);
            ProjectFileSystem.WriteAllTextAtomically(Path.Combine(assetsJsonPath, "active_story.json"), json);
            return true;
        }
        catch (Exception ex)
        {
            log?.Invoke(string.Format(RowlEngine.Editor.Services.Strings.EditorStrings.T("Graph.Log.ActiveSaveFailed"), ex.Message));
            return false;
        }
    }
}
