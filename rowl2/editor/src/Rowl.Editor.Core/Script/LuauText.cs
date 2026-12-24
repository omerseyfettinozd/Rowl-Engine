// SPDX-License-Identifier: FSL-1.1-MIT
namespace Rowl.Editor.Core.Script;

public enum LuauPart
{
    Comment,
    Text,
    Number,
    Keyword,

    /// <summary>What the engine and the language bring, such as <c>rowl</c> and <c>math</c>.</summary>
    Known,

    /// <summary>A name before a bracket.</summary>
    Call,
}

/// <param name="At">Where it begins in the whole text.</param>
public readonly record struct LuauPiece(int At, int Length, LuauPart Part)
{
    public int End => At + Length;
}

/// <summary>What is seen in other colors in a script. The engine decides what is right; this only looks.</summary>
public static class LuauText
{
    public static IReadOnlyList<string> Keywords { get; } =
    [
        "and", "break", "continue", "do", "else", "elseif", "end", "false", "for", "function", "if", "in", "local", "nil", "not", "or", "repeat",
        "return", "then", "true", "until", "while",
    ];

    private static readonly HashSet<string> IsKeyword = [.. Keywords];
    private static readonly HashSet<string> IsKnown =
        ["rowl", "math", "string", "table", "coroutine", "utf8", "bit32", "print", "pairs", "ipairs", "has", "tostring", "tonumber", "type", "select", "error", "assert", "pcall"];

    /// <summary>All pieces in their order; what is not among them looks like any text.</summary>
    public static List<LuauPiece> Read(string text)
    {
        var pieces = new List<LuauPiece>();
        // The places in texts between backticks that are open, with the braces open in each.
        var places = new Stack<int>();
        var at = 0;
        var before = ' ';
        while (at < text.Length)
        {
            var (start, letter) = (at, text[at]);
            if (letter == '-' && At(text, at + 1) == '-')
            {
                at = Long(text, at + 2) ?? EndOfLine(text, at);
                pieces.Add(new LuauPiece(start, at - start, LuauPart.Comment));
                continue;
            }
            if (letter is '"' or '\'')
            {
                at = Quoted(text, at + 1, letter);
                pieces.Add(new LuauPiece(start, at - start, LuauPart.Text));
            }
            else if (letter == '`' || (letter == '}' && places.TryPeek(out var open) && open == 0))
            {
                if (letter == '}')
                {
                    places.Pop();
                }
                (at, var isPlace) = Between(text, at + 1);
                if (isPlace)
                {
                    places.Push(0);
                }
                pieces.Add(new LuauPiece(start, at - start, LuauPart.Text));
            }
            else if (Long(text, at) is { } end)
            {
                at = end;
                pieces.Add(new LuauPiece(start, at - start, LuauPart.Text));
            }
            else if (IsWord(letter))
            {
                while (at < text.Length && (IsWord(text[at]) || (char.IsAsciiDigit(letter) && text[at] == '.' && char.IsAsciiDigit(At(text, at + 1)))))
                {
                    at++;
                }
                if (PartOf(text, start, at, before) is { } part)
                {
                    pieces.Add(new LuauPiece(start, at - start, part));
                }
            }
            else
            {
                if (letter is '{' or '}' && places.TryPop(out var braces))
                {
                    places.Push(braces + (letter == '{' ? 1 : -1));
                }
                at += letter == '.' && At(text, at + 1) == '.' ? 2 : 1;
            }
            if (!char.IsWhiteSpace(letter))
            {
                // Two dots put texts together; what follows is no field.
                before = at - start == 2 && letter == '.' ? ' ' : text[at - 1];
            }
        }
        return pieces;
    }

    private static LuauPart? PartOf(string text, int start, int end, char before)
    {
        if (char.IsAsciiDigit(text[start]))
        {
            return LuauPart.Number;
        }
        var (word, isField) = (text[start..end], before is '.' or ':');
        if (!isField && IsKeyword.Contains(word))
        {
            return LuauPart.Keyword;
        }
        if (!isField && IsKnown.Contains(word))
        {
            return LuauPart.Known;
        }
        while (end < text.Length && text[end] == ' ')
        {
            end++;
        }
        return At(text, end) == '(' ? LuauPart.Call : null;
    }

    internal static bool IsWord(char letter) => char.IsLetterOrDigit(letter) || letter == '_';

    private static char At(string text, int at) => at < text.Length ? text[at] : '\0';

    private static int EndOfLine(string text, int at) => text.IndexOf('\n', at) is >= 0 and var end ? end : text.Length;

    /// <summary>Where a text or comment such as <c>[=[ .. ]=]</c> ends that begins here.</summary>
    private static int? Long(string text, int at)
    {
        if (At(text, at) != '[')
        {
            return null;
        }
        var signs = at + 1;
        while (At(text, signs) == '=')
        {
            signs++;
        }
        if (At(text, signs) != '[')
        {
            return null;
        }
        var close = $"]{new string('=', signs - at - 1)}]";
        return text.IndexOf(close, signs, StringComparison.Ordinal) is >= 0 and var end ? end + close.Length : text.Length;
    }

    private static int Quoted(string text, int at, char mark)
    {
        for (; at < text.Length; at++)
        {
            if (text[at] == '\\')
            {
                at++;
            }
            else if (text[at] == '\n')
            {
                return at;
            }
            else if (text[at] == mark)
            {
                return at + 1;
            }
        }
        return text.Length;
    }

    private static (int End, bool IsPlace) Between(string text, int at)
    {
        for (; at < text.Length; at++)
        {
            if (text[at] == '\\')
            {
                at++;
            }
            else if (text[at] is '`' or '{')
            {
                return (at + 1, text[at] == '{');
            }
        }
        return (text.Length, false);
    }
}
