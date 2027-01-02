// SPDX-License-Identifier: FSL-1.1-MIT
using System.Globalization;
using System.Text.RegularExpressions;

namespace Rowl.Editor.Core.Services;

/// <summary>What the running game says about what it could not do, in the words that the editor has for it.</summary>
public static partial class Problems
{
    /// <summary>Such as <c>story.script_failed: the script failed: scripts/a.luau:4: ...</c>; null if nobody has words for it.</summary>
    public static string? Known(string told)
    {
        if (Told().Match(told) is not { Success: true } parts || $"Issues.Code.{parts.Groups["code"].Value}" is var key && !Words.Has(key))
        {
            return null;
        }
        var says = Words.Get(key);
        if (says.Contains("{0}", StringComparison.Ordinal))
        {
            return null;
        }
        var rest = parts.Groups["rest"].Value;
        if (Place().Match(rest) is { Success: true } place)
        {
            says = $"{says}: {Words.Get("Issues.AtLine", place.Groups["file"].Value, int.Parse(place.Groups["line"].Value, CultureInfo.InvariantCulture))}";
        }
        return rest.EndsWith("the script took too long", StringComparison.Ordinal) ? $"{says}. {Words.Get("Log.TooLong")}" : says;
    }

    [GeneratedRegex(@"^(?<code>[a-z_]+\.[a-z_]+): (?<rest>.*)$", RegexOptions.Singleline)]
    private static partial Regex Told();

    [GeneratedRegex(@"(?<file>[^\s:/]+\.luau):(?<line>\d{1,6})")]
    private static partial Regex Place();
}
