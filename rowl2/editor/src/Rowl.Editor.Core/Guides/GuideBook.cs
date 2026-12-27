// SPDX-License-Identifier: FSL-1.1-MIT
using System.Collections.Concurrent;
using System.Globalization;
using System.Text;
using System.Text.Json;
using System.Text.RegularExpressions;
using Rowl.Editor.Core.ViewModels;

namespace Rowl.Editor.Core.Guides;

/// <summary>Where words were found.</summary>
/// <param name="At">The heading above it, as its place among the blocks; -1 for the top of the page.</param>
public sealed record GuideFound(GuidePage Page, int At, string Heading, string Text);

/// <summary>
/// The guide: for authors, for players, for those who make mods, and a reference that is made of what the
/// engine says about itself. Names of buttons and keys are never written in a page but taken from the
/// editor, so that a page cannot tell of a button that has another name now.
/// </summary>
public sealed partial class GuideBook
{
    private const string Folder = "guide/";
    private const string Fallback = "en";

    /// <summary>The pages by who reads them, in their order. Those that begin with <c>ref-</c> are made, but for the tags.</summary>
    private static readonly (string Group, string[] Pages)[] Order =
    [
        ("start", ["start", "editor"]),
        ("author",
        [
            "write", "flow", "stage", "characters", "sound", "video", "motion", "effects", "variables", "places", "phone", "extras", "screens", "scripts",
            "translate", "everyone", "test", "together", "export", "trouble",
        ]),
        ("player", ["play", "play-settings", "play-mods", "play-trouble"]),
        ("modder", ["mod", "mod-scripts", "mod-plugin", "editor-plugin"]),
        ("reference", ["ref-keys", "ref-tags", "ref-components", "ref-scripts", "ref-screens", "ref-files"]),
    ];

    private static readonly ConcurrentDictionary<string, string> Read = new();
    private readonly IReadOnlyList<NamedKeys> actions;
    private readonly List<string> missing = [];
    private Dictionary<string, string>? player;

    public GuideBook(IReadOnlyList<NamedKeys> actions)
    {
        this.actions = actions;
        var assembly = typeof(GuideBook).Assembly;
        Language = new[] { Words.Language, Words.Language.Split('-')[0] }
            .FirstOrDefault(one => assembly.GetManifestResourceInfo($"{Folder}{one}/start.md") is not null) ?? Fallback;
        var reference = new GuideReference(this);
        Pages = [.. Order.SelectMany(group => group.Pages.Select(id =>
            GuidePage.Read(id, group.Group, reference.Page(id) ?? Fill(TextOf($"{Language}/{id}.md")))))];
    }

    /// <summary>The language of the pages: that of the editor, or English as long as nobody translated them.</summary>
    public string Language { get; }

    public IReadOnlyList<GuidePage> Pages { get; }

    /// <summary>Names in the pages that the editor does not have. There are none, or a test fails.</summary>
    internal IReadOnlyList<string> Missing => missing;

    public static IEnumerable<string> Groups => Order.Select(one => one.Group);

    public GuidePage? Find(string id) => Pages.FirstOrDefault(one => one.Id == id);

    /// <summary>What helps in a panel.</summary>
    public static string PageOf(string? panel) => panel switch
    {
        BuiltInPanels.Script => "write",
        BuiltInPanels.Scenes or BuiltInPanels.Flow => "flow",
        BuiltInPanels.Scene or BuiltInPanels.Objects or BuiltInPanels.Assets or BuiltInPanels.Inspector => "stage",
        BuiltInPanels.Characters => "characters",
        BuiltInPanels.Sounds => "sound",
        BuiltInPanels.Motion => "motion",
        BuiltInPanels.Variables => "variables",
        BuiltInPanels.Items => "places",
        BuiltInPanels.Chats => "phone",
        BuiltInPanels.Achievements or BuiltInPanels.Gallery or BuiltInPanels.MusicRoom or BuiltInPanels.Endings => "extras",
        BuiltInPanels.Screens or BuiltInPanels.Styles => "screens",
        BuiltInPanels.Code => "scripts",
        BuiltInPanels.Translations => "translate",
        BuiltInPanels.Game or BuiltInPanels.Issues or BuiltInPanels.Log => "test",
        BuiltInPanels.Share => "together",
        BuiltInPanels.Export => "export",
        BuiltInPanels.History => "editor",
        _ => "start",
    };

    /// <summary>Where all of these words are close together: titles first, then headings, then the text.</summary>
    public IReadOnlyList<GuideFound> Search(string query)
    {
        ArgumentNullException.ThrowIfNull(query);
        var words = Bare(query).Split(' ', StringSplitOptions.RemoveEmptyEntries);
        if (words.Length == 0)
        {
            return [];
        }
        var found = new List<(int Rank, GuideFound Found)>();
        foreach (var page in Pages)
        {
            if (HasAll(page.Title))
            {
                found.Add((0, new(page, -1, page.Title, page.Blocks.FirstOrDefault(one => one.Kind == GuideBlockKind.Text)?.Said ?? "")));
            }
            var (at, heading, isTaken) = (-1, page.Title, HasAll(page.Title));
            for (var number = 0; number < page.Blocks.Count; number++)
            {
                var block = page.Blocks[number];
                if (block.Kind is GuideBlockKind.Heading or GuideBlockKind.Smaller)
                {
                    (at, heading, isTaken) = (number, block.Said, false);
                    if (HasAll(heading))
                    {
                        isTaken = true;
                        found.Add((1, new(page, at, heading, page.Blocks.ElementAtOrDefault(number + 1)?.Said ?? "")));
                    }
                }
                // One place below each heading is enough. The heading counts too: its words are not repeated below it.
                else if (!isTaken && block.Said.Split('\n').FirstOrDefault(line => words.Any(word => Has(line, word)) && HasAll($"{page.Title} {heading} {line}")) is { } said)
                {
                    isTaken = true;
                    found.Add((HasAll(said) ? 2 : 3, new(page, at, heading, said)));
                }
            }
        }
        return [.. found.OrderBy(one => one.Rank).Select(one => one.Found)];

        bool HasAll(string text) => Bare(text) is var bare && words.All(word => Begins(bare, word));
        static bool Has(string text, string word) => Begins(Bare(text), word);
    }

    /// <summary>Whether a word begins like this: who looks for a car does not want to read about scars.</summary>
    private static bool Begins(string text, string word)
    {
        for (var at = text.IndexOf(word, StringComparison.Ordinal); at >= 0; at = text.IndexOf(word, at + 1, StringComparison.Ordinal))
        {
            if (at == 0 || !char.IsLetterOrDigit(word[0]) || !char.IsLetterOrDigit(text[at - 1]))
            {
                return true;
            }
        }
        return false;
    }

    /// <summary>
    /// Small letters without their signs. For Turkish a c and a ç are different letters, but whoever has
    /// another keyboard writes one for the other.
    /// </summary>
    private static string Bare(string text) => string.Concat(text.Normalize(NormalizationForm.FormD)
        .Where(one => CharUnicodeInfo.GetUnicodeCategory(one) != UnicodeCategory.NonSpacingMark)
        .Select(one => one == 'ı' ? 'i' : char.ToLowerInvariant(one)));

    internal static string TextOf(string file) => Read.GetOrAdd(file, static name =>
    {
        using var stream = typeof(GuideBook).Assembly.GetManifestResourceStream(Folder + name)
            ?? throw new FileNotFoundException($"The guide has no {name}.");
        using var reader = new StreamReader(stream);
        return reader.ReadToEnd().ReplaceLineEndings("\n");
    });

    internal static JsonElement JsonOf(string file)
    {
        using var read = JsonDocument.Parse(TextOf(file));
        return read.RootElement.Clone();
    }

    /// <summary>The actions that have keys, with these as they are now.</summary>
    internal IEnumerable<NamedKeys> Keys => actions.Where(one => one.Keys.Length > 0);

    /// <summary>
    /// Puts the names into a text: <c>{{Panel.Scene}}</c> is a word of the editor, <c>{{player:save}}</c> one
    /// that players see, <c>{{key:play}}</c> the keys of an action.
    /// </summary>
    internal string Fill(string text) => string.Join('\n', text.Split('\n').Select(line =>
    {
        // Headings are bold as they are.
        var mark = line.StartsWith('#') ? "" : "**";
        return Name().Replace(line, found =>
        {
            var (kind, key) = (found.Groups[1].Value, found.Groups[2].Value);
            return kind switch
            {
                "key" => KeysIn(key),
                "player" => $"{mark}{OfPlayer(key)}{mark}",
                _ => $"{mark}{OfEditor(key)}{mark}",
            };
        });
    }));

    internal string OfEditor(string key)
    {
        if (!Words.Has(key))
        {
            missing.Add(key);
        }
        return Words.Get(key).TrimEnd('…', ':');
    }

    private string OfPlayer(string key)
    {
        player ??= JsonOf($"player/{Language}.json").GetProperty("words").EnumerateObject().ToDictionary(one => one.Name, one => one.Value.GetString()!);
        if (player.TryGetValue(key, out var word))
        {
            return word.TrimEnd('…', ':');
        }
        missing.Add($"player:{key}");
        return key;
    }

    private string KeysIn(string id)
    {
        if (actions.FirstOrDefault(one => one.Id == id) is not { } action)
        {
            missing.Add($"key:{id}");
            return id;
        }
        return action.Keys.Length == 0 ? $"({Words.Get("Settings.Keys.None")})" : Said(action.Keys);
    }

    internal static string Said(string keys) => string.Join(" / ", KeyNames.Each(keys).Select(one => $"`{one}`"));

    [GeneratedRegex(@"\{\{(?:([a-z]+):)?([^{}]+)\}\}")]
    private static partial Regex Name();
}
