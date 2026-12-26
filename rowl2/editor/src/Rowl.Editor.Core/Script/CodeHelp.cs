// SPDX-License-Identifier: FSL-1.1-MIT
using System.Text.RegularExpressions;

namespace Rowl.Editor.Core.Script;

/// <summary>Something that may be written at a place in a script.</summary>
/// <param name="Text">What is written.</param>
/// <param name="About">What it does, for people.</param>
public sealed record CodeWord(string Text, string About);

/// <param name="Start">Where the word begins that they would take the place of.</param>
public sealed record CodeWords(int Start, IReadOnlyList<CodeWord> Words);

/// <summary>Knows what can be written in a script: what the engine says, and the names of the project.</summary>
/// <param name="names">The answer of the engine to <c>script_names</c>.</param>
public sealed partial class CodeHelp(IReadOnlyDictionary<string, IReadOnlyList<string>> names, IReadOnlyList<CodeWord> variables, IReadOnlyList<string> sounds)
{
    /// <summary>These are no libraries, but what texts in brackets can be.</summary>
    private static readonly string[] Lists = ["moments", "channels", "changes", "sound", "signatures"];

    /// <summary>The functions of the engine with everything that has to be in the brackets, to write one into a script.</summary>
    public static IReadOnlyList<CodeWord> Beginnings { get; } =
    [
        .. new (string Name, string Text)[]
        {
            ("var_get", "rowl.var_get(\"\")"), ("var_set", "rowl.var_set(\"\", 0)"),
            ("var_change", "rowl.var_change(\"\", \"add\", 1)"), ("get", "rowl.get(\"\", \"position\")"),
            ("set", "rowl.set(\"\", \"position\", {0, 0}, 1)"), ("play", "rowl.play(\"\")"), ("stop", "rowl.stop(\"music\")"),
            ("on_enter", "function on_enter()\n    \nend\n"), ("on_line", "function on_line(line)\n    \nend\n"),
            ("on_choice", "function on_choice(number)\n    \nend\n"), ("on_exit", "function on_exit()\n    \nend\n"),
            ("random", "math.random(1, 6)"), ("if", "if  then\n    \nend\n"),
        }.Select(one => new CodeWord(one.Text, Core.Words.Get($"Code.Do.{one.Name}"))),
    ];

    /// <summary>What fits at this place; null if there is nothing to say.</summary>
    /// <param name="isAsked">Somebody wants to see all, also before a letter is there.</param>
    public CodeWords? At(string text, int caret, bool isAsked = false)
    {
        var start = caret;
        while (start > 0 && LuauText.IsWord(text[start - 1]))
        {
            start--;
        }
        var inside = LuauText.Read(text[..caret]).LastOrDefault();
        if (inside.Length > 0 && inside.End == caret && inside.Part == LuauPart.Comment)
        {
            return null;
        }
        if (inside.Length > 0 && inside.Part == LuauPart.Text && IsOpen(text, inside, caret))
        {
            // The whole text in the quotation marks is one name.
            return Fitting(text, inside.At + 1, caret, InText(text, inside.At), isAsked: true);
        }
        if (start > 0 && text[start - 1] is '.' or ':')
        {
            var end = start - 1;
            var from = end;
            while (from > 0 && LuauText.IsWord(text[from - 1]))
            {
                from--;
            }
            var library = text[from..end];
            return Lists.Contains(library) || library.Length == 0 || !names.TryGetValue(library, out var functions) ? null
                : Fitting(text, start, caret, functions.Select(name => new CodeWord(name, library == "rowl" ? $"{SignatureOf(name)}{AboutOf(name)}" : "")), isAsked: true);
        }
        if ((start == caret && !isAsked) || (start < caret && char.IsAsciiDigit(text[start])))
        {
            return null;
        }
        var libraries = names.Keys.Where(name => name.Length > 0 && !Lists.Contains(name)).Select(name => new CodeWord(name, name == "rowl" ? Core.Words.Get("Code.Rowl") : ""));
        var functionsAlone = names.GetValueOrDefault("", []).Select(name => new CodeWord(name, ""));
        var own = WordsOf(text, start).Select(name => new CodeWord(name, ""));
        var all = libraries.Concat(functionsAlone).Concat(LuauText.Keywords.Select(name => new CodeWord(name, ""))).Concat(own).DistinctBy(one => one.Text);
        return Fitting(text, start, caret, all, isAsked);
    }

    /// <summary>What has to be in the brackets, as the engine says it: <c>(sound: string, more: Sound?)</c>.</summary>
    private string SignatureOf(string name)
    {
        var (functions, signatures) = (names.GetValueOrDefault("rowl", []), names.GetValueOrDefault("signatures", []));
        var at = functions.ToList().IndexOf(name);
        return at >= 0 && at < signatures.Count && signatures[at].StartsWith('(') ? signatures[at].Replace(" -> ()", "", StringComparison.Ordinal) + "\n" : "";
    }

    private static string AboutOf(string name) => Core.Words.Get($"Code.Do.{name}");

    private static bool IsOpen(string text, LuauPiece piece, int caret) =>
        piece.End == caret && text[piece.At] is '"' or '\'' && (piece.Length == 1 || text[caret - 1] != text[piece.At]);

    /// <summary>What a text can be, by the function that it is for.</summary>
    private IEnumerable<CodeWord> InText(string text, int mark)
    {
        var line = text[(text.LastIndexOf('\n', Math.Max(mark - 1, 0)) + 1)..mark].TrimEnd();
        if (line.EndsWith("var_set(", StringComparison.Ordinal) || line.EndsWith("var_change(", StringComparison.Ordinal))
        {
            return variables;
        }
        if (line.EndsWith("var_get(", StringComparison.Ordinal))
        {
            // The game writes this one itself.
            return variables.Append(new CodeWord("installed_mods", AboutOf("installed_mods")));
        }
        IEnumerable<CodeWord> Of(string list) => names.GetValueOrDefault(list, []).Select(name => new CodeWord(name, ""));
        if (HowToChange().IsMatch(line))
        {
            return Of("changes");
        }
        if (line.EndsWith("rowl.on(", StringComparison.Ordinal))
        {
            return Of("moments");
        }
        if (line.EndsWith("rowl.play(", StringComparison.Ordinal))
        {
            return sounds.Select(name => new CodeWord(name, ""));
        }
        return line.EndsWith("rowl.stop(", StringComparison.Ordinal) || line.Replace(" ", "", StringComparison.Ordinal).EndsWith("channel=", StringComparison.Ordinal) ? Of("channels") : [];
    }

    private static CodeWords? Fitting(string text, int start, int caret, IEnumerable<CodeWord> all, bool isAsked)
    {
        var begun = text[start..caret];
        // Those that begin like this come first; the others may be meant as well.
        var fitting = all.Where(one => one.Text.Contains(begun, StringComparison.OrdinalIgnoreCase))
            .OrderBy(one => one.Text.StartsWith(begun, StringComparison.OrdinalIgnoreCase) ? 0 : 1).ToList();
        // Nothing is left to say when the only one is there already.
        return fitting.Count == 0 || (fitting.Count == 1 && fitting[0].Text == begun) || (!isAsked && begun.Length < 2) ? null : new CodeWords(start, fitting);
    }

    /// <summary>The names that are in the script already, without the one that is being written.</summary>
    private static IEnumerable<string> WordsOf(string text, int writing)
    {
        var quiet = LuauText.Read(text).Where(piece => piece.Part is LuauPart.Comment or LuauPart.Text or LuauPart.Number or LuauPart.Keyword).ToList();
        var next = 0;
        for (var at = 0; at < text.Length;)
        {
            if (next < quiet.Count && quiet[next].At == at)
            {
                at = quiet[next++].End;
            }
            else if (LuauText.IsWord(text[at]))
            {
                var start = at;
                while (at < text.Length && LuauText.IsWord(text[at]))
                {
                    at++;
                }
                if (start != writing && at - start > 1)
                {
                    yield return text[start..at];
                }
            }
            else
            {
                at++;
            }
        }
    }

    /// <summary>The second value of <c>rowl.var_change("gold", "add", 1)</c>.</summary>
    [GeneratedRegex("""var_change\(\s*("[^"]*"|'[^']*')\s*,$""")]
    private static partial Regex HowToChange();

    [GeneratedRegex(@"(\b(then|do|else|repeat)|[{(]|\bfunction\b[^()]*\([^()]*\))\s*$")]
    private static partial Regex Opening();

    /// <summary>What a new line begins with: as far inside as the one before, and further after the beginning of a block.</summary>
    public static string IndentAfter(string line)
    {
        var indent = line[..^line.TrimStart().Length];
        var opens = Opening().IsMatch(line);
        return opens ? indent + "    " : indent;
    }
}
