// SPDX-License-Identifier: FSL-1.1-MIT
using System.Text;
using System.Text.RegularExpressions;

namespace Rowl.Editor.Core.Guides;

public enum GuideBlockKind
{
    Heading,
    Smaller,
    Text,
    Item,
    Step,
    Note,
    Code,
    Table,
}

/// <summary>A few words that look the same.</summary>
/// <param name="Link">The id of another page.</param>
public sealed record GuidePiece(string Text, bool IsStrong = false, bool IsCode = false, string? Link = null);

/// <summary>A heading, a paragraph, a row of a list, or a table.</summary>
/// <param name="Rows">Of a table: its rows, the head first, each with its cells.</param>
/// <param name="Number">Of a step.</param>
public sealed record GuideBlock(GuideBlockKind Kind, IReadOnlyList<GuidePiece> Pieces, IReadOnlyList<IReadOnlyList<IReadOnlyList<GuidePiece>>>? Rows = null, int Number = 0)
{
    /// <summary>What it says, without how it looks.</summary>
    public string Said => Rows is null ? Plain(Pieces) : string.Join('\n', Rows.Select(row => string.Join(" · ", row.Select(Plain))));

    private static string Plain(IEnumerable<GuidePiece> pieces) => string.Concat(pieces.Select(one => one.Text));
}

/// <summary>
/// A page of the guide. It is written in a small part of Markdown, so that it is read in the editor and
/// as a file: headings, paragraphs, lists, tables, notes and code, with bold words, code and links in them.
/// </summary>
/// <param name="Markdown">As it is written, with every name already in it.</param>
public sealed partial record GuidePage(string Id, string Group, string Title, string Markdown, IReadOnlyList<GuideBlock> Blocks)
{
    public static GuidePage Read(string id, string group, string markdown)
    {
        ArgumentNullException.ThrowIfNull(markdown);
        var lines = markdown.ReplaceLineEndings("\n").Split('\n');
        if (!lines[0].StartsWith("# ", StringComparison.Ordinal))
        {
            throw new FormatException($"{id} has no title.");
        }
        return new GuidePage(id, group, lines[0][2..].Trim(), markdown, [.. Blocked(lines[1..])]);
    }

    private static IEnumerable<GuideBlock> Blocked(string[] lines)
    {
        for (var at = 0; at < lines.Length; at++)
        {
            var line = lines[at];
            if (line.Length == 0)
            {
                continue;
            }
            if (line.StartsWith("```", StringComparison.Ordinal))
            {
                var end = Array.FindIndex(lines, at + 1, one => one.StartsWith("```", StringComparison.Ordinal));
                if (end < 0)
                {
                    throw new FormatException($"Code without an end: {line}");
                }
                yield return new(GuideBlockKind.Code, [new(string.Join('\n', lines[(at + 1)..end]), IsCode: true)]);
                at = end;
            }
            else if (line.StartsWith('|'))
            {
                var rows = lines.Skip(at).TakeWhile(one => one.StartsWith('|')).ToList();
                at += rows.Count - 1;
                yield return new(GuideBlockKind.Table, [], [.. rows.Where((_, row) => row != 1).Select(Cells)]);
            }
            else if (line.StartsWith("### ", StringComparison.Ordinal))
            {
                yield return new(GuideBlockKind.Smaller, Pieces(line[4..]));
            }
            else if (line.StartsWith("## ", StringComparison.Ordinal))
            {
                yield return new(GuideBlockKind.Heading, Pieces(line[3..]));
            }
            else if (line.StartsWith("- ", StringComparison.Ordinal))
            {
                yield return new(GuideBlockKind.Item, Pieces(line[2..]));
            }
            else if (line.StartsWith("> ", StringComparison.Ordinal))
            {
                yield return new(GuideBlockKind.Note, Pieces(line[2..]));
            }
            else if (Step().Match(line) is { Success: true } step)
            {
                yield return new(GuideBlockKind.Step, Pieces(line[step.Length..]), Number: int.Parse(step.Groups[1].Value, System.Globalization.CultureInfo.InvariantCulture));
            }
            else
            {
                yield return new(GuideBlockKind.Text, Pieces(line));
            }
        }
    }

    private static List<IReadOnlyList<GuidePiece>> Cells(string row) =>
        [.. Wall().Split(row.Trim().Trim('|')).Select(cell => Pieces(cell.Trim().Replace("\\|", "|", StringComparison.Ordinal)))];

    private static List<GuidePiece> Pieces(string text)
    {
        var pieces = new List<GuidePiece>();
        var rest = 0;
        foreach (Match found in Inline().Matches(text))
        {
            Add(text[rest..found.Index]);
            rest = found.Index + found.Length;
            if (found.Groups["code"] is { Success: true } code)
            {
                pieces.Add(new(code.Value, IsCode: true));
            }
            else if (found.Groups["strong"] is { Success: true } strong)
            {
                pieces.Add(new(strong.Value, IsStrong: true));
            }
            else
            {
                pieces.Add(new(found.Groups["name"].Value, Link: found.Groups["link"].Value));
            }
        }
        Add(text[rest..]);
        return pieces;

        void Add(string plain)
        {
            if (plain.Length > 0)
            {
                pieces.Add(new(plain));
            }
        }
    }

    [GeneratedRegex(@"`(?<code>[^`]+)`|\*\*(?<strong>[^*]+)\*\*|\[(?<name>[^\]]+)\]\((?<link>[\w-]+)\.md\)")]
    private static partial Regex Inline();

    [GeneratedRegex(@"^(\d+)\. ")]
    private static partial Regex Step();

    [GeneratedRegex(@"(?<!\\)\|")]
    private static partial Regex Wall();
}

/// <summary>Writes tables and the like.</summary>
internal sealed class GuideWriter
{
    private readonly StringBuilder text = new();

    public GuideWriter Line(string line = "")
    {
        text.Append(line).Append('\n');
        return this;
    }

    /// <summary>A block with room after it.</summary>
    public GuideWriter Block(string block) => Line(block).Line();

    public GuideWriter Table(IReadOnlyList<string> head, IEnumerable<IReadOnlyList<string>> rows)
    {
        Row(head);
        Line($"|{string.Concat(head.Select(_ => "---|"))}");
        foreach (var row in rows)
        {
            Row(row);
        }
        return Line();
    }

    private void Row(IEnumerable<string> cells) => Line($"| {string.Join(" | ", cells.Select(one => one.Replace("|", "\\|", StringComparison.Ordinal)))} |");

    public override string ToString() => text.ToString().TrimEnd('\n') + "\n";
}
