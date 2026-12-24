// SPDX-License-Identifier: FSL-1.1-MIT
using System.Text;

namespace Rowl.Editor.Core.Translation;

/// <summary>
/// A language that nobody speaks but everybody can read: letters with marks, and texts as long as those
/// of the longest languages. It shows what does not fit before anybody has translated anything.
/// </summary>
public static class TrialLanguage
{
    public const string Code = "qps-Ploc";

    private const string From = "ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz";
    private const string To = "ÅßÇĐÉƑĜĤÎĴĶĻṀÑÖÞǪŔŠŢÛṼŴẊÝŽåƀçđéƒĝĥîĵķļɱñöþǫŕšţûṽŵẋýž";

    /// <summary>What stands in <c>{…}</c> and <c>&lt;…&gt;</c> is not for people, and stays.</summary>
    public static string Of(string text)
    {
        var made = new StringBuilder("[");
        var (letters, depth) = (0, 0);
        for (var at = 0; at < text.Length; at++)
        {
            var letter = text[at];
            var end = letter == '<' && depth == 0 ? text.IndexOf('>', at) : -1;
            if (end > at)
            {
                made.Append(text, at, end - at + 1);
                at = end;
                continue;
            }
            depth = letter switch { '{' => depth + 1, '}' => Math.Max(0, depth - 1), _ => depth };
            letters += depth == 0 ? 1 : 0;
            made.Append(depth == 0 && From.IndexOf(letter, StringComparison.Ordinal) is >= 0 and var known ? To[known] : letter);
        }
        // Short texts grow the most.
        var more = letters < 20 ? (letters + 1) / 2 : letters * 3 / 10;
        return made.Append(' ').Append('~', Math.Max(1, more)).Append(']').ToString();
    }
}
