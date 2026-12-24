// SPDX-License-Identifier: FSL-1.1-MIT
using System.Text;
using System.Text.Encodings.Web;
using System.Text.Json;
using System.Text.RegularExpressions;

namespace Rowl.Editor.Core.Services;

/// <summary>
/// A small game to begin with. In its files <c>@Template.…</c> stands for words, which are written in the
/// language of whoever begins, and every id is a new one in each project.
/// </summary>
public sealed partial record Template(string Id, string Icon)
{
    private const string Root = "templates/";

    public static IReadOnlyList<Template> All { get; } = [new("empty", "Plus"), new("novel", "Image"), new("choice", "Choice")];

    public string Name => Words.Get($"Template.{Id}");

    public string About => Words.Get($"Template.{Id}.About");

    /// <summary>Writes its files into a folder that is empty.</summary>
    internal void Write(string folder, string name)
    {
        var assembly = typeof(Template).Assembly;
        var ids = new Dictionary<string, string>(StringComparer.OrdinalIgnoreCase);
        var own = $"{Root}{Id}/";
        foreach (var resource in assembly.GetManifestResourceNames())
        {
            var file = resource.Replace('\\', '/');
            if (!file.StartsWith(own, StringComparison.Ordinal))
            {
                continue;
            }
            var path = Path.Combine([folder, .. file[own.Length..].Split('/')]);
            Directory.CreateDirectory(Path.GetDirectoryName(path)!);
            using var from = assembly.GetManifestResourceStream(resource)!;
            if (file.EndsWith(".json", StringComparison.Ordinal))
            {
                using var reader = new StreamReader(from, Encoding.UTF8);
                File.WriteAllText(path, Fill(reader.ReadToEnd(), name, ids));
            }
            else
            {
                using var to = new FileStream(path, FileMode.CreateNew);
                from.CopyTo(to);
            }
        }
    }

    private static string Fill(string text, string name, Dictionary<string, string> ids)
    {
        text = IdShape().Replace(text, found =>
        {
            if (!ids.TryGetValue(found.Value, out var id))
            {
                ids[found.Value] = id = Guid.CreateVersion7().ToString();
            }
            return id;
        });
        return WordShape().Replace(text, found => Quoted(found.Groups[1].Value switch
        {
            "language" => Words.Language,
            "Template.Name" => name,
            var key => Words.Get(key),
        }));
    }

    private static string Quoted(string text) => $"\"{JsonEncodedText.Encode(text, JavaScriptEncoder.UnsafeRelaxedJsonEscaping)}\"";

    [GeneratedRegex("[0-9a-f]{8}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{12}")]
    private static partial Regex IdShape();

    [GeneratedRegex("\"@([A-Za-z0-9.]+)\"")]
    private static partial Regex WordShape();
}
