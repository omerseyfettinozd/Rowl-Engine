// SPDX-License-Identifier: FSL-1.1-MIT
namespace Rowl.Editor.Core.Sharing;

/// <summary>What the editor reads in an address by itself, before the engine is asked.</summary>
public static class ShareAddress
{
    /// <summary>
    /// The server that gets a secret; null for a folder, and where it would go there unprotected. It reads an
    /// address the way the engine does, so a secret never goes to another server than the one that is asked.
    /// </summary>
    public static string? HostOf(string address)
    {
        ArgumentNullException.ThrowIfNull(address);
        var text = address.Trim().Trim('"');
        if (Path.IsPathFullyQualified(text))
        {
            return null;
        }
        var other = text.StartsWith("ssh://git@", StringComparison.Ordinal) ? text[10..]
            : text.StartsWith("git@", StringComparison.Ordinal) ? text[4..] : null;
        if (other is not null)
        {
            var end = other.IndexOfAny([':', '/']);
            text = end < 0 ? "" : $"https://{other[..end]}/{other[(end + 1)..]}";
        }
        else if (!text.Contains("://", StringComparison.Ordinal))
        {
            text = text.Contains('.', StringComparison.Ordinal) && text.Contains('/', StringComparison.Ordinal) ? $"https://{text}" : "";
        }
        var at = text.IndexOf("://", StringComparison.Ordinal);
        if (at < 0 || !text[..at].Equals("https", StringComparison.OrdinalIgnoreCase))
        {
            return null;
        }
        var host = text[(at + 3)..].Split('?', '#')[0].Split('/')[0];
        host = host[(host.LastIndexOf('@') + 1)..].ToLowerInvariant();
        return host.Length == 0 ? null : host;
    }

    /// <summary>Where somebody makes the secret; null for a server that the editor does not know.</summary>
    public static Uri? TokenPage(string? host) => host switch
    {
        "github.com" => new("https://github.com/settings/personal-access-tokens/new"),
        "gitlab.com" => new("https://gitlab.com/-/user_settings/personal_access_tokens"),
        "codeberg.org" => new("https://codeberg.org/user/settings/applications"),
        _ => null,
    };

    /// <summary>What a folder for the project is called: the last part of the address.</summary>
    public static string FolderNameOf(string address)
    {
        ArgumentNullException.ThrowIfNull(address);
        var last = address.Trim().Trim('"').Split('?', '#')[0].TrimEnd('/', '\\').Split('/', '\\', ':')[^1];
        return last.EndsWith(".git", StringComparison.OrdinalIgnoreCase) ? last[..^4] : last;
    }
}
