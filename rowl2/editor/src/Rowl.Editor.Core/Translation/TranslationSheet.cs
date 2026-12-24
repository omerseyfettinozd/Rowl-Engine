// SPDX-License-Identifier: FSL-1.1-MIT
using System.Text.Json.Nodes;
using Rowl.Editor.Core.Models;

namespace Rowl.Editor.Core.Translation;

/// <summary>What somebody sent back.</summary>
/// <param name="Language">What the table says it is in; null if it does not say.</param>
/// <param name="Rows">The cells of every text by the names of their columns.</param>
public sealed record TranslatedSheet(string? Language, IReadOnlyList<IReadOnlyDictionary<string, string>> Rows);

/// <summary>The translations as a table for people who have no editor.</summary>
public static class TranslationSheet
{
    private const string Id = "content_id";
    private const string Tongue = "language";
    private const string Source = "source_text";
    private const string Text = "translated_text";
    private const string Speaker = "translated_speaker";
    private const string AltText = "alt_text";

    private static readonly string[] Columns = [Id, Tongue, "kind", "place", "speaker", Source, Text, Speaker, "source_alt_text", AltText];

    public static string Write(string language, IEnumerable<TranslationRow> rows) => Csv.Write(
        [Columns, .. rows.Where(row => row.Id is not null).Select(row => (string[])
        [
            row.Id!, language, row.Kind, row.Place, row.OwnSpeaker, row.Own, row.Text.Length > 0 ? row.Text : row.Usual ?? "", row.Speaker, row.OwnAlt, row.AltText,
        ])]);

    /// <summary>Null if it is no such table.</summary>
    public static TranslatedSheet? Read(string text)
    {
        if (Csv.Read(text) is not { Count: > 0 } rows)
        {
            return null;
        }
        var names = rows[0].Select(name => name.Trim().ToLowerInvariant()).ToList();
        if (!names.Contains(Id) || !names.Contains(Text))
        {
            return null;
        }
        // What somebody added at the end of a row belongs to no column.
        var cells = rows.Skip(1).Select(row => (IReadOnlyDictionary<string, string>)names.Zip(row)
            .Where(cell => cell.First.Length > 0).DistinctBy(cell => cell.First).ToDictionary(cell => cell.First, cell => cell.Second)).ToList();
        var language = cells.Select(row => row.GetValueOrDefault(Tongue, "").Trim()).FirstOrDefault(name => name.Length > 0);
        return new TranslatedSheet(language, cells);
    }

    /// <summary>
    /// What is different in the table, as the command <c>translate</c> wants it. An empty cell says nothing:
    /// nobody has written there yet.
    /// </summary>
    /// <param name="unknown">How many rows are for a text that is not there any more.</param>
    public static JsonArray Changes(TranslatedSheet sheet, IReadOnlyList<TranslationRow> now, out int unknown)
    {
        unknown = 0;
        var known = now.Where(row => row.Id is not null).DistinctBy(row => row.Id).ToDictionary(row => row.Id!);
        var changes = new Dictionary<string, JsonObject>();
        foreach (var cells in sheet.Rows)
        {
            var id = cells.GetValueOrDefault(Id, "").Trim();
            // Some programs write ids in capital letters.
            if (!known.TryGetValue(id, out var row) && !known.TryGetValue(id.ToLowerInvariant(), out row))
            {
                unknown += id.Length > 0 ? 1 : 0;
                continue;
            }
            var change = new JsonObject { ["id"] = row.Id };
            void Take(string column, string name, string old)
            {
                if (cells.TryGetValue(column, out var cell) && cell.Trim().Length > 0 && Lines(cell, row.Own + old) is var text && text != old)
                {
                    change[name] = text;
                }
            }
            Take(Text, "text", row.Text.Length > 0 ? row.Text : row.Usual ?? "");
            Take(Speaker, "speaker", row.Speaker);
            Take(AltText, "alt_text", row.AltText);
            if (change.Count == 1)
            {
                continue;
            }
            if (change.ContainsKey("text") && row.Kind != "word" && cells.TryGetValue(Source, out var source) && source.Length > 0 && Lines(source, row.Own) is var from && from != row.Own)
            {
                // The author has written something else meanwhile, and somebody has to look at it.
                change["source"] = from;
            }
            changes[row.Id!] = change;
        }
        return new JsonArray([.. changes.Values]);
    }

    /// <summary>Spreadsheet programs may write the end of a line in another way.</summary>
    private static string Lines(string text, string like) =>
        like.Contains('\r', StringComparison.Ordinal) ? text : text.Replace("\r\n", "\n", StringComparison.Ordinal).Replace('\r', '\n');
}
