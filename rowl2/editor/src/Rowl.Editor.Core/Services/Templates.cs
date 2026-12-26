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

    public static IReadOnlyList<Template> All { get; } = [new("empty", "Plus"), new("novel", "Image"), new("choice", "Choice"),
        new("phone", "Phone"), new("room", "Search"), new("frequency", "Play") { IsSample = true }];

    /// <summary>What the lessons begin with: nothing is written yet, but there are images and sounds to use.</summary>
    public static Template Story { get; } = new("empty", "Book") { Others = [$"{Root}choice/assets/", Sounds] };

    /// <summary>For whoever begins in the middle of the lessons.</summary>
    public static Template Example { get; } = new("choice", "Book") { Others = [Sounds] };

    private const string Sounds = "lesson/assets/";

    /// <summary>Whether it is a whole game to look into, which has its own name and words in two languages.</summary>
    public bool IsSample { get; private init; }

    /// <summary>Folders with files that it has besides its own ones.</summary>
    private IReadOnlyList<string> Others { get; init; } = [];

    public string Name => Words.Get($"Template.{Id}");

    public string About => Words.Get($"Template.{Id}.About");

    /// <summary>Writes its files into a folder that is empty.</summary>
    internal void Write(string folder, string name)
    {
        var assembly = typeof(Template).Assembly;
        var ids = new Dictionary<string, string>(StringComparer.OrdinalIgnoreCase);
        var own = $"{Root}{Id}/";
        var words = IsSample ? SampleWords.Read(Id, Words.Language) : null;
        foreach (var resource in assembly.GetManifestResourceNames())
        {
            var file = resource.Replace('\\', '/');
            var place = file.StartsWith(own, StringComparison.Ordinal) ? file[own.Length..]
                : Others.FirstOrDefault(one => file.StartsWith(one, StringComparison.Ordinal)) is { } other ? $"assets/{file[other.Length..]}"
                : null;
            if (place is null)
            {
                continue;
            }
            var path = Path.Combine([folder, .. place.Split('/')]);
            Directory.CreateDirectory(Path.GetDirectoryName(path)!);
            using var from = assembly.GetManifestResourceStream(resource)!;
            if (file.EndsWith(".json", StringComparison.Ordinal))
            {
                using var reader = new StreamReader(from, Encoding.UTF8);
                var text = reader.ReadToEnd();
                (path, text) = words?.File(path, text, name) ?? (path, text);
                File.WriteAllText(path, Fill(text, name, ids));
            }
            else if (words is not null && file.EndsWith(".luau", StringComparison.Ordinal))
            {
                using var reader = new StreamReader(from, Encoding.UTF8);
                File.WriteAllText(path, words.Script(reader.ReadToEnd()));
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
