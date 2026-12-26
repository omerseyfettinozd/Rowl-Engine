// SPDX-License-Identifier: FSL-1.1-MIT
using System.Globalization;

namespace Rowl.Editor.Core.Sharing;

/// <summary>
/// Turkish glues "from" and "of" onto a name, and which letters those are depends on the name. Other
/// languages get the name as it is, and say the rest around it.
/// </summary>
internal static class Endings
{
    private const string Vowels = "aâeıiîoöuûü";

    private static bool IsTurkish => Words.Language.StartsWith("tr", StringComparison.OrdinalIgnoreCase);

    /// <summary>Such as <c>Ada'dan</c>.</summary>
    public static string From(string name)
    {
        if (!IsTurkish || name.Length == 0)
        {
            return name;
        }
        var lower = name.ToLower(CultureInfo.GetCultureInfo("tr"));
        var hard = "fstkçşhp".Contains(lower[^1], StringComparison.Ordinal) ? "t" : "d";
        var back = "aâıouû".Contains(Vowel(lower), StringComparison.Ordinal) ? "an" : "en";
        return $"{name}'{hard}{back}";
    }

    /// <summary>Such as <c>Ada'nın</c>.</summary>
    public static string Of(string name)
    {
        if (!IsTurkish || name.Length == 0)
        {
            return name;
        }
        var lower = name.ToLower(CultureInfo.GetCultureInfo("tr"));
        var vowel = Vowel(lower) switch
        {
            'a' or 'â' or 'ı' => "ı",
            'o' or 'u' or 'û' => "u",
            'ö' or 'ü' => "ü",
            _ => "i",
        };
        var link = Vowels.Contains(lower[^1], StringComparison.Ordinal) ? "n" : "";
        return $"{name}'{link}{vowel}n";
    }

    /// <summary>The last one decides.</summary>
    private static char Vowel(string lower) => lower.LastOrDefault(Vowels.Contains);
}
