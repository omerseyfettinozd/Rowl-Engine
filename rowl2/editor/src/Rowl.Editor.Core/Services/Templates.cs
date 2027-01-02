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
    public static Template Example { get; } = new("door", "Book") { Others = [$"{Root}choice/assets/", Sounds] };

    /// <summary>The same, and the game already remembers something.</summary>
    public static Template Remembers { get; } = new("door-known", "Book") { Below = "door", Others = [$"{Root}choice/assets/", Sounds] };

    /// <summary>Three things in it are broken, for the lesson in which they are found.</summary>
    public static Template Broken { get; } = new("repair", "Book") { Others = [$"{Root}choice/assets/"] };

    /// <summary>A room in which nothing can be chosen yet.</summary>
    public static Template Look { get; } = new("look", "Book") { Others = [Room, $"{Root}choice/assets/"] };

    /// <summary>The same room with a drawer and a door, but without a key.</summary>
    public static Template Carry { get; } = new("carry", "Book") { Others = [Room, $"{Root}choice/assets/"] };

    /// <summary>A map with two of its three places.</summary>
    public static Template Map { get; } = new("map", "Book") { Others = [$"{Root}choice/assets/"] };

    /// <summary>Two people who could write to each other.</summary>
    public static Template Talk { get; } = new("talk", "Book") { Others = [$"{Root}choice/assets/"] };

    /// <summary>Somebody whom the player helps or not.</summary>
    public static Template Closer { get; } = new("closer", "Book") { Others = [$"{Root}choice/assets/", Sounds] };

    /// <summary>Two people who talk, but whose faces do not move.</summary>
    public static Template Alive { get; } = new("alive", "Book") { Others = [$"{Root}choice/assets/"] };

    /// <summary>Two scenes, outside and inside, in which nothing moves.</summary>
    public static Template Shots { get; } = new("shots", "Book") { Others = [Room, $"{Root}choice/assets/", Sounds] };

    /// <summary>Three scenes, and a fire and a film to put into them.</summary>
    public static Template Film { get; } = new("film", "Book") { Others = [$"{Root}choice/assets/"] };

    /// <summary>A purse with nothing in it.</summary>
    public static Template Purse { get; } = new("purse", "Book") { Others = [$"{Root}choice/assets/"] };

    /// <summary>Two people who talk, and something that could be their voices.</summary>
    public static Template Voices { get; } = new("voices", "Book") { Others = [$"{Root}alive/assets/", $"{Root}choice/assets/", Sounds] };

    /// <summary>Two ways that come together, and a place to which nobody comes.</summary>
    public static Template Big { get; } = new("big", "Book") { Others = [$"{Root}choice/assets/"] };

    /// <summary>A garden with flowers to water and a door, and something that remembers both.</summary>
    public static Template Prize { get; } = new("prize", "Book") { Others = [$"{Root}choice/assets/"] };

    /// <summary>A way through four pictures with music.</summary>
    public static Template Trip { get; } = new("trip", "Book") { Others = [$"{Root}choice/assets/", Sounds] };

    /// <summary>A menu that is wider than the picture, with small letters.</summary>
    public static Template Wide { get; } = new("wide", "Book") { Others = [$"{Root}choice/assets/"] };

    /// <summary>Two neighbours whom the player helps as often as they want.</summary>
    public static Template Friends { get; } = new("friends", "Book") { Others = [$"{Root}choice/assets/"] };

    /// <summary>A jump that always works, and a scene for when it does not.</summary>
    public static Template Dice { get; } = new("dice", "Book") { Others = [$"{Root}choice/assets/"] };

    /// <summary>A jar that a short script puts money into.</summary>
    public static Template Jar { get; } = new("jar", "Book") { Others = [$"{Root}choice/assets/"] };

    /// <summary>A room with a lamp that a script could put out.</summary>
    public static Template Lamp { get; } = new("lamp", "Book") { Others = [Room, $"{Root}choice/assets/", Sounds] };

    /// <summary>Three scripts that do not do what they should, each of them for another reason.</summary>
    public static Template Mend { get; } = new("mend", "Book") { Others = [$"{Root}choice/assets/"] };

    /// <summary>A short story, and the table that a translator sent back with one mistake in it.</summary>
    public static Template Abroad { get; } = new("abroad", "Book") { Others = [$"{Root}choice/assets/"] };

    /// <summary>Three scenes, each with something that keeps somebody from playing it.</summary>
    public static Template Everyone { get; } = new("everyone", "Book") { Others = [Room, $"{Root}room/assets/", $"{Root}choice/assets/"] };

    /// <summary>It ends as it should not, and nothing says why: a number is set where it should grow.</summary>
    public static Template Trace { get; } = new("trace", "Book") { Others = [$"{Root}choice/assets/"] };

    /// <summary>One picture in two scenes, and more that nothing uses.</summary>
    public static Template Files { get; } = new("files", "Book") { Others = [$"{Root}choice/assets/"] };

    /// <summary>A short scene for two.</summary>
    public static Template Together { get; } = new("together", "Book") { Others = [$"{Root}choice/assets/"] };

    /// <summary>A small game that mods are made of.</summary>
    public static Template Harbour { get; } = new("harbour", "Book") { Others = [$"{Root}choice/assets/"] };

    /// <summary>What a mod changes in <see cref="Harbour"/>: an option, and the scene that it leads to.</summary>
    public static Template HarbourMod { get; } = new("harbour-mod", "Puzzle");

    /// <summary>The same with that scene in the game itself.</summary>
    public static Template HarbourWhole { get; } = new("harbour-mod", "Book") { Below = "harbour", Others = [$"{Root}choice/assets/"] };

    /// <summary>A mod of <see cref="Harbour"/> with a script that nothing runs yet.</summary>
    public static Template HarbourCode { get; } = new("harbour-code", "Puzzle");

    private const string Room = $"{Root}room/assets/";

    /// <summary>The whole game that one can look into.</summary>
    public static Template Sample => All.Single(one => one.IsSample);

    private const string Sounds = "lesson/assets/";

    /// <summary>Whether it is a whole game to look into, which has its own name and words in two languages.</summary>
    public bool IsSample { get; private init; }

    /// <summary>The template whose files it has as well, but for those that it has itself.</summary>
    private string? Below { get; init; }

    /// <summary>Folders with files that it has besides its own ones.</summary>
    private IReadOnlyList<string> Others { get; init; } = [];

    public string Name => Words.Get($"Template.{Id}");

    public string About => Words.Get($"Template.{Id}.About");

    /// <summary>Writes its files into a folder that is empty.</summary>
    internal void Write(string folder, string name) => Write(folder, name, new Dictionary<string, string>(StringComparer.OrdinalIgnoreCase));

    /// <param name="ids">The ids that were given so far, so that one template can be written over another.</param>
    internal void Write(string folder, string name, Dictionary<string, string> ids)
    {
        var assembly = typeof(Template).Assembly;
        var own = $"{Root}{Id}/";
        var words = IsSample ? SampleWords.Read(Id, Words.Language) : null;
        var all = assembly.GetManifestResourceNames();
        var files = all.Select(one => one.Replace('\\', '/')).ToHashSet(StringComparer.Ordinal);
        foreach (var resource in all)
        {
            var file = resource.Replace('\\', '/');
            var place = file.StartsWith(own, StringComparison.Ordinal) ? file[own.Length..]
                : Below is not null && file.StartsWith($"{Root}{Below}/", StringComparison.Ordinal) && file[(Root.Length + Below.Length + 1)..] is var shared && !files.Contains(own + shared) ? shared
                : Others.FirstOrDefault(one => file.StartsWith(one, StringComparison.Ordinal)) is { } other ? $"assets/{file[other.Length..]}"
                : null;
            if (place is null)
            {
                continue;
            }
            if (words is null && ScriptShape().Match(place) is { Success: true } named)
            {
                // The name of a script is a word too; those who use it have the same one.
                place = $"assets/{Words.Get(named.Groups[1].Value)["asset:".Length..]}";
            }
            if (TableShape().Match(place) is { Success: true } table)
            {
                place = $"{Words.Get(table.Groups[1].Value)}.csv";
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
            else if (file.EndsWith(".luau", StringComparison.Ordinal) || file.EndsWith(".csv", StringComparison.Ordinal))
            {
                using var reader = new StreamReader(from, Encoding.UTF8);
                var text = reader.ReadToEnd();
                File.WriteAllText(path, words?.Script(text) ?? Fill(text, name, ids));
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
        } + found.Groups[2].Value));
    }

    private static string Quoted(string text) => $"\"{JsonEncodedText.Encode(text, JavaScriptEncoder.UnsafeRelaxedJsonEscaping)}\"";

    [GeneratedRegex("[0-9a-f]{8}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{12}")]
    private static partial Regex IdShape();

    /// <summary>A word, or a variable with a word as its name that is compared with a number.</summary>
    [GeneratedRegex("\"@([A-Za-z0-9.]+)( [<>=]+ [0-9]+)?\"")]
    private static partial Regex WordShape();

    [GeneratedRegex(@"/(Template\.[A-Za-z0-9.]+)\.luau$")]
    private static partial Regex ScriptShape();

    [GeneratedRegex(@"^(Template\.[A-Za-z0-9.]+)\.csv$")]
    private static partial Regex TableShape();
}
