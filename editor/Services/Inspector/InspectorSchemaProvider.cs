using System;
using System.Collections.Generic;
using System.Collections.ObjectModel;

namespace RowlEngine.Editor.Services.Inspector
{
    /// <summary>
    /// Faz 4 Dilim 4 — static Inspector schema. Maps component type keys
    /// (plus the synthetic <c>"node"</c> section) to the field descriptors
    /// the Inspector renders and validates. Unknown component types yield
    /// an empty schema (their bespoke editors keep working; they simply get
    /// no dynamic widgets or field badges yet — progressive coverage).
    /// Ranges mirror the limits already hardcoded in the component views so
    /// the schema documents, rather than changes, accepted values.
    /// </summary>
    public static class InspectorSchemaProvider
    {
        /// <summary>Node-level section (title + chapter assignment).</summary>
        public static IReadOnlyList<InspectorFieldDescriptor> NodeFields { get; } =
            new ReadOnlyCollection<InspectorFieldDescriptor>(new[]
            {
                new InspectorFieldDescriptor(
                    InspectorFieldDescriptor.Keys.NodeTitle, RowlEngine.Editor.Services.Strings.EditorStrings.T("Schema.NodeTitle"),
                    InspectorFieldKind.Text, "node",
                    Hint: RowlEngine.Editor.Services.Strings.EditorStrings.T("Schema.NodeTitle.Hint")),
                new InspectorFieldDescriptor(
                    InspectorFieldDescriptor.Keys.NodeChapter, RowlEngine.Editor.Services.Strings.EditorStrings.T("Schema.NodeChapter"),
                    InspectorFieldKind.Chapter, "node",
                    Hint: RowlEngine.Editor.Services.Strings.EditorStrings.T("Schema.NodeChapter.Hint")),
            });

        private static readonly Dictionary<string, IReadOnlyList<InspectorFieldDescriptor>> Schemas =
            new(StringComparer.Ordinal)
            {
                ["dialogue"] = new ReadOnlyCollection<InspectorFieldDescriptor>(new[]
                {
                    new InspectorFieldDescriptor(
                        InspectorFieldDescriptor.Keys.DialogueSpeaker, RowlEngine.Editor.Services.Strings.EditorStrings.T("Schema.Speaker"),
                        InspectorFieldKind.Text, "dialogue"),
                    new InspectorFieldDescriptor(
                        InspectorFieldDescriptor.Keys.DialogueText, "Diyalog Metni",
                        InspectorFieldKind.MultilineText, "dialogue"),
                    new InspectorFieldDescriptor(
                        InspectorFieldDescriptor.Keys.DialogueContentId, "Content ID",
                        InspectorFieldKind.Text, "dialogue",
                        Hint: RowlEngine.Editor.Services.Strings.EditorStrings.T("Schema.ContentId.Hint")),
                    new InspectorFieldDescriptor(
                        InspectorFieldDescriptor.Keys.DialogueSpeakerFontSize, RowlEngine.Editor.Services.Strings.EditorStrings.T("Schema.SpeakerFontSize"),
                        InspectorFieldKind.Range, "dialogue", Min: 10, Max: 64, Step: 2),
                    new InspectorFieldDescriptor(
                        InspectorFieldDescriptor.Keys.DialogueFontSize, "Metin Boyutu",
                        InspectorFieldKind.Range, "dialogue", Min: 12, Max: 64, Step: 2),
                    new InspectorFieldDescriptor(
                        InspectorFieldDescriptor.Keys.DialogueSpeakerColor, RowlEngine.Editor.Services.Strings.EditorStrings.T("Schema.SpeakerColor"),
                        InspectorFieldKind.Color, "dialogue"),
                    new InspectorFieldDescriptor(
                        InspectorFieldDescriptor.Keys.DialogueTextColor, "Metin Rengi",
                        InspectorFieldKind.Color, "dialogue"),
                    new InspectorFieldDescriptor(
                        InspectorFieldDescriptor.Keys.DialogueBoxColor, "Kutu Rengi",
                        InspectorFieldKind.Color, "dialogue"),
                    new InspectorFieldDescriptor(
                        InspectorFieldDescriptor.Keys.DialogueBoxOpacity, RowlEngine.Editor.Services.Strings.EditorStrings.T("Schema.BoxOpacity"),
                        InspectorFieldKind.Range, "dialogue", Min: 0, Max: 1, Step: 0.05),
                    new InspectorFieldDescriptor(
                        InspectorFieldDescriptor.Keys.DialogueTextSpeed, RowlEngine.Editor.Services.Strings.EditorStrings.T("Schema.TextSpeed"),
                        InspectorFieldKind.Range, "dialogue", Min: 5, Max: 100, Step: 5),
                    new InspectorFieldDescriptor(
                        InspectorFieldDescriptor.Keys.DialogueBlipPitch, "Blip Perdesi",
                        InspectorFieldKind.Range, "dialogue", Min: 0.5, Max: 2.0, Step: 0.05),
                    new InspectorFieldDescriptor(
                        InspectorFieldDescriptor.Keys.DialogueBlipVolume, RowlEngine.Editor.Services.Strings.EditorStrings.T("Schema.BlipVolume"),
                        InspectorFieldKind.Range, "dialogue", Min: 0, Max: 1, Step: 0.05),
                    new InspectorFieldDescriptor(
                        InspectorFieldDescriptor.Keys.DialogueBlipSound, "Blip Sesi",
                        InspectorFieldKind.Asset, "dialogue",
                        AssetKind: InspectorAssetKind.Audio,
                        Hint: RowlEngine.Editor.Services.Strings.EditorStrings.T("Schema.BlipSound.Hint")),
                }),
                ["background"] = new ReadOnlyCollection<InspectorFieldDescriptor>(new[]
                {
                    new InspectorFieldDescriptor(
                        InspectorFieldDescriptor.Keys.BackgroundTexture, RowlEngine.Editor.Services.Strings.EditorStrings.T("Schema.BackgroundTexture"),
                        InspectorFieldKind.Asset, "background",
                        AssetKind: InspectorAssetKind.Image),
                    new InspectorFieldDescriptor(
                        InspectorFieldDescriptor.Keys.BackgroundOpacity, RowlEngine.Editor.Services.Strings.EditorStrings.T("Schema.Opacity"),
                        InspectorFieldKind.Range, "background", Min: 0, Max: 1, Step: 0.05),
                    new InspectorFieldDescriptor(
                        InspectorFieldDescriptor.Keys.BackgroundScale, RowlEngine.Editor.Services.Strings.EditorStrings.T("Schema.Scale"),
                        InspectorFieldKind.Range, "background", Min: 0.1, Max: 5.0, Step: 0.1),
                }),
                ["character"] = new ReadOnlyCollection<InspectorFieldDescriptor>(new[]
                {
                    new InspectorFieldDescriptor(
                        InspectorFieldDescriptor.Keys.CharacterSprite, RowlEngine.Editor.Services.Strings.EditorStrings.T("Schema.CharacterSprite"),
                        InspectorFieldKind.Asset, "character",
                        AssetKind: InspectorAssetKind.Image),
                    new InspectorFieldDescriptor(
                        InspectorFieldDescriptor.Keys.CharacterVoiceBlip, "Ses Blip'i",
                        InspectorFieldKind.Asset, "character",
                        AssetKind: InspectorAssetKind.Audio,
                        Hint: RowlEngine.Editor.Services.Strings.EditorStrings.T("Schema.Optional.Hint")),
                }),
                ["audio"] = new ReadOnlyCollection<InspectorFieldDescriptor>(new[]
                {
                    new InspectorFieldDescriptor(
                        InspectorFieldDescriptor.Keys.AudioBgmTrack, RowlEngine.Editor.Services.Strings.EditorStrings.T("Schema.BgmTrack"),
                        InspectorFieldKind.Asset, "audio",
                        AssetKind: InspectorAssetKind.Audio,
                        Hint: RowlEngine.Editor.Services.Strings.EditorStrings.T("Schema.Optional.Hint")),
                    new InspectorFieldDescriptor(
                        InspectorFieldDescriptor.Keys.AudioSfxTrack, RowlEngine.Editor.Services.Strings.EditorStrings.T("Schema.SfxTrack"),
                        InspectorFieldKind.Asset, "audio",
                        AssetKind: InspectorAssetKind.Audio,
                        Hint: RowlEngine.Editor.Services.Strings.EditorStrings.T("Schema.Optional.Hint")),
                }),
                ["choice"] = new ReadOnlyCollection<InspectorFieldDescriptor>(new[]
                {
                    new InspectorFieldDescriptor(
                        InspectorFieldDescriptor.Keys.ChoiceOptionText, RowlEngine.Editor.Services.Strings.EditorStrings.T("Schema.ChoiceText"),
                        InspectorFieldKind.Text, "choice"),
                    new InspectorFieldDescriptor(
                        InspectorFieldDescriptor.Keys.ChoiceOptionTarget, RowlEngine.Editor.Services.Strings.EditorStrings.T("Schema.ChoiceTarget"),
                        InspectorFieldKind.Text, "choice",
                        Hint: RowlEngine.Editor.Services.Strings.EditorStrings.T("Schema.ChoiceTarget.Hint")),
                }),
                ["script"] = new ReadOnlyCollection<InspectorFieldDescriptor>(new[]
                {
                    new InspectorFieldDescriptor(
                        InspectorFieldDescriptor.Keys.ScriptPath, "Betik Yolu",
                        InspectorFieldKind.Asset, "script",
                        AssetKind: InspectorAssetKind.Script,
                        Hint: RowlEngine.Editor.Services.Strings.EditorStrings.T("Schema.ScriptPath.Hint")),
                }),
            };

        /// <summary>Descriptors for one component type (empty when unknown).</summary>
        public static IReadOnlyList<InspectorFieldDescriptor> ForComponent(string? typeKey)
        {
            if (string.IsNullOrEmpty(typeKey))
                return Array.Empty<InspectorFieldDescriptor>();
            return Schemas.TryGetValue(typeKey, out var schema)
                ? schema
                : Array.Empty<InspectorFieldDescriptor>();
        }

        /// <summary>Range descriptor lookup by validation key (null when absent/not a range).</summary>
        public static InspectorFieldDescriptor? FindRange(string key)
        {
            foreach (var schema in Schemas.Values)
                foreach (var field in schema)
                    if (field.Kind == InspectorFieldKind.Range &&
                        string.Equals(field.Key, key, StringComparison.Ordinal))
                        return field;
            return null;
        }
    }
}
