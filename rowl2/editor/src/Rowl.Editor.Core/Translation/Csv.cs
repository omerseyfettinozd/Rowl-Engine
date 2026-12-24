// SPDX-License-Identifier: FSL-1.1-MIT
using System.Buffers;
using System.Text;

namespace Rowl.Editor.Core.Translation;

/// <summary>Tables as spreadsheet programs write and read them (RFC 4180).</summary>
public static class Csv
{
    private static readonly char[] Signs = [',', ';', '\t'];
    private static readonly SearchValues<char> Special = SearchValues.Create("\",;\t\r\n");

    /// <summary>With the sign by which spreadsheet programs know that the letters are UTF-8.</summary>
    public static string Write(IEnumerable<IReadOnlyList<string>> rows)
    {
        var text = new StringBuilder("\uFEFF");
        foreach (var row in rows)
        {
            for (var at = 0; at < row.Count; at++)
            {
                var cell = row[at];
                text.Append(at > 0 ? "," : "");
                // Some programs take away spaces around a cell that stands without marks.
                if (cell.AsSpan().ContainsAny(Special) || (cell.Length > 0 && (char.IsWhiteSpace(cell[0]) || char.IsWhiteSpace(cell[^1]))))
                {
                    text.Append('"').Append(cell.Replace("\"", "\"\"", StringComparison.Ordinal)).Append('"');
                }
                else
                {
                    text.Append(cell);
                }
            }
            text.Append("\r\n");
        }
        return text.ToString();
    }

    /// <summary>The rows of a table; null if a mark is never closed.</summary>
    public static IReadOnlyList<IReadOnlyList<string>>? Read(string text)
    {
        text = text.TrimStart('\uFEFF');
        var between = Between(text);
        var (rows, row, cell) = (new List<IReadOnlyList<string>>(), new List<string>(), new StringBuilder());
        var (quoted, any) = (false, false);
        void EndRow()
        {
            if (any || row.Count > 0)
            {
                row.Add(cell.ToString());
                rows.Add(row);
            }
            cell.Clear();
            (row, any) = ([], false);
        }
        for (var at = 0; at < text.Length; at++)
        {
            var letter = text[at];
            if (quoted)
            {
                if (letter != '"')
                {
                    cell.Append(letter);
                }
                else if (at + 1 < text.Length && text[at + 1] == '"')
                {
                    cell.Append('"');
                    at++;
                }
                else
                {
                    quoted = false;
                }
            }
            else if (letter == '"' && cell.Length == 0)
            {
                (quoted, any) = (true, true);
            }
            else if (letter == between)
            {
                row.Add(cell.ToString());
                cell.Clear();
            }
            else if (letter is '\r' or '\n')
            {
                EndRow();
            }
            else
            {
                cell.Append(letter);
                any = true;
            }
        }
        if (quoted)
        {
            return null;
        }
        EndRow();
        return rows;
    }

    /// <summary>In many countries a comma is part of a number, so programs there put something else between cells.</summary>
    private static char Between(string text)
    {
        var end = text.AsSpan().IndexOfAny('\r', '\n');
        var first = end < 0 ? text : text[..end];
        return Signs.MaxBy(sign => first.Count(letter => letter == sign));
    }
}
