namespace RowlEngine.Editor.Services.Search;

/// <summary>
/// Faz 4 Dilim 2 — searchable node field taxonomy. Every value maps to one
/// snapshot string inside <see cref="NodeSearchDocument"/>; the label is the
/// Turkish badge shown in the result list.
/// </summary>
public enum NodeSearchField
{
    Title,
    NodeId,
    Speaker,
    DialogueText,
    ChoiceOption,
    ContentId,
    Variable,
    Condition,
    Asset,
    Script,
    ColorTag,
    NodeKind,
}

public static class NodeSearchFieldLabels
{
    public static string Label(NodeSearchField field) => field switch
    {
        NodeSearchField.Title => RowlEngine.Editor.Services.Strings.EditorStrings.T("Search.Field.Title"),
        NodeSearchField.NodeId => "Kimlik",
        NodeSearchField.Speaker => RowlEngine.Editor.Services.Strings.EditorStrings.T("Search.Field.Speaker"),
        NodeSearchField.DialogueText => "Diyalog",
        NodeSearchField.ChoiceOption => RowlEngine.Editor.Services.Strings.EditorStrings.T("Search.Field.ChoiceOption"),
        NodeSearchField.ContentId => RowlEngine.Editor.Services.Strings.EditorStrings.T("Search.Field.ContentId"),
        NodeSearchField.Variable => RowlEngine.Editor.Services.Strings.EditorStrings.T("Search.Field.Variable"),
        NodeSearchField.Condition => RowlEngine.Editor.Services.Strings.EditorStrings.T("Search.Field.Condition"),
        NodeSearchField.Asset => "Asset",
        NodeSearchField.Script => "Script",
        NodeSearchField.ColorTag => "Renk Etiketi",
        NodeSearchField.NodeKind => RowlEngine.Editor.Services.Strings.EditorStrings.T("Search.Field.NodeKind"),
        _ => field.ToString(),
    };

    /// <summary>Lower weight wins: title/id matches outrank body matches.</summary>
    public static int Weight(NodeSearchField field) => field switch
    {
        NodeSearchField.Title => 0,
        NodeSearchField.NodeId => 0,
        NodeSearchField.Speaker => 1,
        NodeSearchField.ContentId => 1,
        NodeSearchField.ColorTag => 1,
        NodeSearchField.NodeKind => 1,
        NodeSearchField.DialogueText => 2,
        NodeSearchField.ChoiceOption => 2,
        NodeSearchField.Variable => 3,
        NodeSearchField.Condition => 3,
        NodeSearchField.Asset => 4,
        NodeSearchField.Script => 4,
        _ => 5,
    };
}
