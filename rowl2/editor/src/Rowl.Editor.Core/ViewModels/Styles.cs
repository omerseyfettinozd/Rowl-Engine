// SPDX-License-Identifier: FSL-1.1-MIT
using System.Text.Json.Nodes;
using CommunityToolkit.Mvvm.ComponentModel;
using Rowl.Bridge;
using Rowl.Editor.Core.Cast;
using Rowl.Editor.Core.Models;
using Rowl.Editor.Core.Panels;
using Rowl.Editor.Core.Services;

namespace Rowl.Editor.Core.ViewModels;

/// <summary>
/// How what is said and the options look. One of them is seen with a line and some options; its values
/// are in the inspector.
/// </summary>
public sealed partial class StylesViewModel : TreeViewModel, IPictures
{
    private const int LongestSide = 4096;

    /// <summary>What a new style can begin as; the first one is what the engine has anyway.</summary>
    private static readonly (string Name, string Data)[] Beginnings =
    [
        ("Dark", "{}"),
        ("Paper", """
            {"box_color": "#F5EFE0", "box_opacity": 0.97, "border_color": "#C8B48A", "border_thickness": 2, "corner_radius": 6, "text_color": "#2B2418", "speaker_color": "#9A3B1E",
             "option": {"background_color": "#F5EFE0", "text_color": "#2B2418", "border_color": "#C8B48A", "hover_color": "#E4D3A8", "disabled_color": "#D8D0BE", "corner_radius": 6}}
            """),
        ("Glass", """
            {"box_color": "#FFFFFF", "box_opacity": 0.16, "border_color": "#FFFFFF66", "border_thickness": 1, "corner_radius": 22, "text_color": "#FFFFFF", "speaker_color": "#FFE3A3",
             "option": {"background_color": "#FFFFFF33", "text_color": "#FFFFFF", "border_color": "#FFFFFF66", "hover_color": "#FFFFFF66", "disabled_color": "#FFFFFF1A", "border_thickness": 1, "corner_radius": 32}}
            """),
        ("Plain", """
            {"box_opacity": 0, "border_thickness": 0, "text_color": "#FFFFFF", "text_alignment": "center", "speaker_color": "#FFFFFF",
             "option": {"background_color": "#00000066", "text_color": "#FFFFFF", "border_thickness": 0, "hover_color": "#000000B3", "disabled_color": "#00000033", "corner_radius": 0}}
            """),
    ];

    private IReadOnlyList<StyleEntry> styles = [];
    private string? game;
    private byte[] pixels = [];
    private (int Width, int Height) size;
    private bool drawing;
    private bool old;
    private bool stale = true;
    private string? scene;

    /// <summary>The style that is seen; the first one until somebody chooses.</summary>
    private string? seen;

    public StylesViewModel(IEditorServices services)
        : base(services)
    {
        On<ProjectChanged>(_ =>
        {
            stale = true;
            Redraw();
        });
        On<SubjectBrought>(_ => Arrive());
        On<SelectionChanged>(_ =>
        {
            if (Services.Selection.Scene != scene)
            {
                Redraw();
            }
        });
        Redraw();
    }

    public override bool HasMarks => false;

    public override string NewName => Words.Get("Styles.New");

    public override string Empty => Words.Get("Styles.Empty");

    /// <summary>An option looks as if a player was at it.</summary>
    [ObservableProperty]
    public partial bool Touches { get; set; }

    partial void OnTouchesChanged(bool value) => Redraw();

    /// <summary>What cannot be shown.</summary>
    [ObservableProperty]
    public partial string? Told { get; private set; }

    /// <summary>The font of all texts that ask for no other; null for the one of the engine.</summary>
    [ObservableProperty]
    public partial string? GameFont { get; private set; }

    [ObservableProperty]
    public partial bool HasStyle { get; private set; }

    public double Shape { get; private set; } = 16.0 / 9;

    public event Action<int, int, ReadOnlyMemory<byte>>? PictureReady;

    /// <summary>How many pictures were drawn.</summary>
    public int Drawn { get; private set; }

    /// <summary>Whether everything is done and seen.</summary>
    public bool IsSettled => !drawing && !old && !stale;

    // --- The picture ---

    public void Resize(int width, int height)
    {
        var wanted = (Math.Clamp(width, 0, LongestSide), Math.Clamp(height, 0, LongestSide));
        if (wanted != size)
        {
            size = wanted;
            Redraw();
        }
    }

    private async void Redraw()
    {
        old = true;
        if (drawing)
        {
            return;
        }
        drawing = true;
        while (old && !IsClosed)
        {
            old = false;
            try
            {
                if (stale)
                {
                    await ReadAsync();
                }
                if (!old)
                {
                    await DrawAsync();
                }
            }
            catch (BridgeException error)
            {
                Told = Mistakes.InWords(error);
            }
            catch (ObjectDisposedException)
            {
            }
        }
        drawing = false;
    }

    private async Task ReadAsync()
    {
        stale = false;
        ProjectOutline outline;
        string font;
        try
        {
            outline = await Services.Project.OutlineAsync();
            font = outline.Project is { } project ? Json.Text((await Services.Project.WrittenAsync(project.Id))?["font"]) : "";
        }
        catch (BridgeException)
        {
            // The next one who asks tries again.
            stale = true;
            throw;
        }
        if (stale || IsClosed)
        {
            old = true;
            return;
        }
        var before = styles;
        (styles, game, GameFont) = (outline.Styles, outline.Project?.Id, font.Length > 0 ? font : null);
        if (outline.Project?.Resolution is [> 0, > 0] shape && (double)shape[0] / shape[1] is var now && now != Shape)
        {
            Shape = now;
            OnPropertyChanged(nameof(Shape));
        }
        seen = styles.Any(one => one.Id == seen) ? seen : styles.Count > 0 ? styles[0].Id : null;
        HasStyle = seen is not null;
        Fill();
        if (Services.Selection.Subject is { } subject && before.Any(one => one.Id == subject.Id) && styles.All(one => one.Id != subject.Id))
        {
            // What the inspector shows is gone.
            Services.Selection.SelectSubject(null);
        }
        Arrive();
    }

    private void Arrive()
    {
        if (Services.Selection.Take(BuiltInPanels.Styles, id => styles.Any(one => one.Id == id)) is { } subject)
        {
            Show(subject.Id);
        }
    }

    private async Task DrawAsync()
    {
        scene = Services.Selection.Scene;
        var ((width, height), style) = (size, seen);
        if (style is null || width == 0 || height == 0 || IsClosed)
        {
            Told = null;
            return;
        }
        var bytes = width * height * 4;
        if (pixels.Length < bytes)
        {
            pixels = new byte[bytes];
        }
        var look = new JsonObject
        {
            ["style"] = style,
            ["scene"] = scene,
            ["speaker"] = Words.Get("Usual.Speaker"),
            ["text"] = Words.Get("Usual.Line"),
            ["options"] = new JsonArray(Words.Get("Usual.Option", 1), Words.Get("Usual.Option", 2)),
            ["touches"] = Touches,
        };
        var about = await Services.Project.DrawScreenAsync(look, width, height, pixels.AsMemory(0, bytes));
        if (IsClosed || style != seen)
        {
            old = true;
            return;
        }
        Told = about.Problems.Count == 0 ? null : string.Join('\n', about.Problems);
        Drawn++;
        PictureReady?.Invoke(width, height, pixels.AsMemory(0, bytes));
    }

    // --- Which one ---

    protected override IReadOnlyList<TreeRow> All() => [.. styles.Select(one => new TreeRow(one.Id, one.Name, "Sliders", 0))];

    protected override void OnSelected(TreeRow? row)
    {
        if (row is null)
        {
            return;
        }
        Services.Selection.SelectSubject(new Subject(row.Id));
        if (seen != row.Id)
        {
            seen = row.Id;
            Redraw();
        }
    }

    public override void Again(TreeRow row) => OnSelected(row);

    public override void Rename(TreeRow row, string name)
    {
        name = name.Trim();
        if (name.Length > 0 && name != row.Name)
        {
            Run(Set(row.Id, "/name", name));
        }
    }

    // --- What can be done ---

    public override IReadOnlyList<Offer> New() =>
        [.. Beginnings.Select(one => new Offer("Sliders", Words.Get($"Styles.Like.{one.Name}"), "", () => _ = AddAsync(one.Name, one.Data)))];

    private async Task AddAsync(string name, string data)
    {
        var command = new JsonObject
        {
            ["do"] = "add_file",
            ["kind"] = "style",
            ["name"] = CharacterSheet.Free(Words.Get($"Styles.Like.{name}"), [.. styles.Select(one => one.Name)]),
            ["data"] = JsonNode.Parse(data),
        };
        if (await RunAsync(command) is [var id, ..])
        {
            Want(id);
        }
    }

    private async Task DuplicateAsync(string id)
    {
        if (await RunAsync(new JsonObject { ["do"] = "duplicate", ["ids"] = new JsonArray(id) }) is [var made, ..])
        {
            Want(made);
        }
    }

    /// <summary>Everything that is said and asked in these scenes looks like that from now on.</summary>
    private async Task UseAsync(string style, IReadOnlyList<string>? scenes)
    {
        try
        {
            scenes ??= [.. (await Services.Project.OutlineAsync()).Scenes.Select(one => one.Id)];
            var commands = new JsonArray();
            foreach (var one in scenes)
            {
                var parts = (await Services.Project.SceneAsync(one)).Objects.SelectMany(item => item.Components);
                foreach (var part in parts.Where(part => part.Type is "rowl.dialogue" or "rowl.choice"))
                {
                    commands.Add(Set(part.Id, "/data/box_style", style));
                }
            }
            var count = commands.Count;
            if (count > 0)
            {
                await RunAsync(new JsonObject { ["do"] = "many", ["label"] = "style", ["commands"] = commands });
            }
            if (count == 0)
            {
                Notice = Words.Get("Styles.NothingSaid");
            }
            else if (Notice is null)
            {
                // It went well, so it does not stand where mistakes do.
                Services.Events.Publish(new Noticed(Words.Get("Styles.Used", count)));
            }
        }
        catch (Exception error) when (error is BridgeException or ObjectDisposedException)
        {
            Notice = error is BridgeException told ? Mistakes.InWords(told) : null;
        }
    }

    private async Task ShowUsesAsync(TreeRow row)
    {
        try
        {
            await UsesList.ShowAsync(Services, row.Id, row.Name, () => IsClosed);
        }
        catch (Exception error) when (error is BridgeException or ObjectDisposedException)
        {
            Notice = error is BridgeException told ? Mistakes.InWords(told) : null;
        }
    }

    public override IReadOnlyList<Offer> Offers()
    {
        if (Selected is not { } row)
        {
            return New();
        }
        var offers = new List<Offer> { Same("Edit", "rename"), Same("Plus", "duplicate") };
        if (Services.Selection.Scene is { } here)
        {
            offers.Add(new Offer("Talk", Words.Get("Styles.UseHere"), "", () => _ = UseAsync(row.Id, [here])));
        }
        offers.Add(new Offer("Book", Words.Get("Styles.UseAll"), "", () => _ = UseAsync(row.Id, null)));
        offers.Add(new Offer("Search", Words.Get("Variables.Uses"), "", () => _ = ShowUsesAsync(row)));
        offers.Add(Same("Trash", "remove", isDanger: true));
        return offers;
    }

    public override bool Can(string what) => what == "menu" || (Selected is not null && what is "rename" or "duplicate" or "remove");

    public override void Do(string what)
    {
        if (!Can(what))
        {
            return;
        }
        switch (what)
        {
            case "duplicate":
                _ = DuplicateAsync(Selected!.Id);
                break;
            case "remove":
                Remove(Selected!.Id);
                break;
            default:
                Ask(what);
                break;
        }
    }

    public override Task PasteAsync(string? text) => Task.CompletedTask;

    public override bool CanDrop(TreeRow row, TreeRow on, DropPlace place) => false;

    public override void Drop(TreeRow row, TreeRow on, DropPlace place)
    {
    }

    // --- The font of the game ---

    /// <summary>The fonts that the game can have for all of its texts.</summary>
    public async Task<IReadOnlyList<Offer>> FontsAsync()
    {
        try
        {
            var names = FontNames.All(await Services.Project.AssetsAsync()).ToList();
            return
            [
                new Offer(GameFont is null ? "Check" : "", Words.Get("Styles.EngineFont"), "", () => UseFont(null)),
                .. names.Select(name => new Offer(name == GameFont ? "Check" : "", name, "", () => UseFont(name))),
                new Offer("Plus", Words.Get("Styles.AddFont"), "", () => Ask("import-font")),
            ];
        }
        catch (Exception error) when (error is BridgeException or ObjectDisposedException)
        {
            return [];
        }
    }

    private void UseFont(string? name)
    {
        if (game is { } project && name != GameFont)
        {
            Run(name is null ? new JsonObject { ["do"] = "unset", ["target"] = project, ["path"] = "/font" } : Set(project, "/font", name));
        }
    }

    /// <summary>Takes fonts into the project; the game has the first one from now on.</summary>
    public async Task ImportFontsAsync(IReadOnlyList<string> paths)
    {
        try
        {
            var done = await AssetImport.RunAsync(Services.Commands, paths, "");
            Notice = AssetsViewModel.InWords(done);
            var fonts = (await Services.Project.AssetsAsync()).Where(one => one.Kind == "font").Select(one => one.Asset).ToHashSet();
            if (done.Assets.FirstOrDefault(fonts.Contains) is { } font)
            {
                UseFont(FontNames.Of(font));
            }
            else if (done.Assets.Count > 0)
            {
                Notice = Words.Get("Styles.NoFont");
            }
        }
        catch (Exception error) when (error is BridgeException or ObjectDisposedException)
        {
            Notice = error is BridgeException told ? Mistakes.InWords(told) : null;
        }
    }
}
