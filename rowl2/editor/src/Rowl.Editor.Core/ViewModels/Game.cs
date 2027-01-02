// SPDX-License-Identifier: FSL-1.1-MIT
using System.Collections.ObjectModel;
using System.ComponentModel;
using System.Text.Json;
using System.Text.Json.Nodes;
using CommunityToolkit.Mvvm.ComponentModel;
using Rowl.Bridge;
using Rowl.Editor.Core.Models;
using Rowl.Editor.Core.Panels;
using Rowl.Editor.Core.Playing;
using Rowl.Editor.Core.Services;

namespace Rowl.Editor.Core.ViewModels;

/// <summary>A variable of the game that is played, as JSON that can be written over.</summary>
public sealed partial class WatchedVariable(string name) : ObservableObject
{
    public string Name { get; } = name;

    [ObservableProperty]
    public partial JsonNode? Value { get; internal set; }

    /// <summary>It has just got another value.</summary>
    [ObservableProperty]
    public partial bool IsNew { get; internal set; }

    /// <summary>Texts without quotes, the rest as JSON.</summary>
    [ObservableProperty]
    public partial string Text { get; internal set; } = "";
}

/// <param name="Number">Counted from one, for the keyboard.</param>
public sealed record ShownOption(GameOption Option, string Text, int Number);

/// <summary>The panel in which the author plays the game.</summary>
public sealed partial class GameViewModel : PanelViewModel, IDoes
{
    /// <summary>What a picture of the game can be like; null is that of the project.</summary>
    public static readonly IReadOnlyList<(string Key, double? Shape)> Shapes =
        [("Own", null), ("Phone", 20.0 / 9), ("PhoneHigh", 9.0 / 20), ("Tablet", 4.0 / 3), ("TabletHigh", 3.0 / 4), ("Screen", 16.0 / 9), ("Wide", 21.0 / 9)];

    public static readonly IReadOnlyList<double> Speeds = [0.5, 1, 2, 4, 8];

    private ProjectOutline? outline;
    private (string Scene, JsonObject? Written)? written;
    private double own = 16.0 / 9;
    private int turn;
    private int changes;
    private bool isFull;
    private (string? Scene, int? Index) place;

    public GameViewModel(IEditorServices services)
        : base(services)
    {
        Room.PropertyChanged += OnRoom;
        On<ProjectChanged>(_ =>
        {
            written = null;
            changes++;
            Load();
        });
        On<SelectionChanged>(_ => OnPropertyChanged(nameof(CanStartHere)));
        On<GameStopped>(async _ =>
        {
            Stopping?.Invoke();
            await GoAsync();
            Stopped?.Invoke();
        });
        Load();
        Fill();
    }

    public GameRoom Room => Services.Game;

    public GameState State => Room.State;

    public ObservableCollection<WatchedVariable> Variables { get; } = [];

    /// <summary>Which of the <see cref="Shapes"/> it is.</summary>
    public string ShapeKey { get; private set; } = "Own";

    /// <summary>What the player is asked now.</summary>
    [ObservableProperty]
    public partial IReadOnlyList<ShownOption> Options { get; private set; } = [];

    /// <summary>Where the story is, in words.</summary>
    [ObservableProperty]
    public partial string Where { get; private set; } = "";

    /// <summary>What is written there.</summary>
    [ObservableProperty]
    public partial string Says { get; private set; } = "";

    /// <summary>Warns of scenes that can harm players who are sensitive to light.</summary>
    [ObservableProperty]
    public partial string? Danger { get; private set; }

    [ObservableProperty]
    public partial IReadOnlyList<GameLanguage> Languages { get; private set; } = [];

    [ObservableProperty]
    public partial string? Notice { get; private set; }

    public bool CanStartHere => Services.Selection.Scene is not null;

    public override void Dispose()
    {
        Room.PropertyChanged -= OnRoom;
        base.Dispose();
    }

    public string KeysOf(string action) => Services.KeysOf(action);

    public void SetShape(string key)
    {
        ShapeKey = key;
        Fit();
        OnPropertyChanged(nameof(ShapeKey));
    }

    private void Fit() => Room.SetShape(Shapes.First(one => one.Key == ShapeKey).Shape ?? own);

    /// <summary>Begins where the author is.</summary>
    public Task StartHereAsync() => PlayHereAsync(Services);

    /// <summary>The ways to begin.</summary>
    public IReadOnlyList<Offer> Starts()
    {
        var all = new List<Offer> { new("Rewind", Words.Get("Action.play-start"), "play-start", () => _ = Room.StartAsync()) };
        if (Services.Selection.Scene is { } scene)
        {
            all.Add(new("Image", Words.Get("Game.FromScene"), "", () => _ = Room.StartAsync(scene, null)));
            if (Guid.TryParse(Services.Selection.Line, out _))
            {
                all.Add(new("Play", Words.Get("Game.FromLine"), "play", () => _ = StartHereAsync()));
            }
        }
        all.Add(new(Room.KeepsValues ? "Check" : "Var", Words.Get("Game.KeepsValues"), "", () => Room.KeepsValues = !Room.KeepsValues));
        if (Room.HasLasting)
        {
            all.Add(new("Undo", Words.Get("Game.Forget"), "", Room.Forget));
        }
        if (Room.StopCount > 0)
        {
            all.Add(new("Pin", Words.Get("Game.ClearStops", Room.StopCount), "", Room.ClearStops, IsDanger: true));
        }
        return all;
    }

    /// <summary>Begins at the line that somebody is at, or else with the scene, or else as for a player.</summary>
    internal static Task PlayHereAsync(IEditorServices services) => services.Selection.Scene is { } scene
        ? services.Game.StartAsync(scene, Guid.TryParse(services.Selection.Line, out _) ? services.Selection.Line : null)
        : services.Game.StartAsync();

    /// <summary>Begins there and shows the game.</summary>
    internal static void PlayFrom(IEditorServices services, string? scene, string? line)
    {
        services.Events.Publish(new PanelAsked(BuiltInPanels.Game, Here: true));
        _ = services.Game.StartAsync(scene, line);
    }

    /// <summary>What can be done with a place of the story when it comes to playing.</summary>
    /// <param name="line">A line, or the component that asks; without it the scene is meant.</param>
    internal static IReadOnlyList<Offer> OffersFor(IEditorServices services, string scene, string? line = null) =>
    [
        new Offer("Play", Words.Get("Game.FromHere"), "play", () => PlayFrom(services, scene, line)),
        new Offer(services.Game.StopsAt(line ?? scene) ? "Check" : "Pin", Words.Get("Action.play-mark"), "play-mark", () => services.Game.ToggleStop(line ?? scene)),
    ];

    /// <summary>Marks the line that somebody is at, or else the scene.</summary>
    internal static void Mark(IEditorServices services)
    {
        if ((Guid.TryParse(services.Selection.Line, out _) ? services.Selection.Line : services.Selection.Scene) is { } place)
        {
            services.Game.ToggleStop(place);
        }
    }

    /// <summary>Gives a variable what somebody wrote.</summary>
    /// <returns>Whether that can be its value.</returns>
    public bool Write(WatchedVariable variable, string text)
    {
        var type = outline?.Variables.FirstOrDefault(one => one.Name == variable.Name)?.Type;
        JsonNode? value;
        if (type == "string" || type is null && variable.Value?.GetValueKind() == JsonValueKind.String)
        {
            value = text;
        }
        else
        {
            try
            {
                value = JsonNode.Parse(text);
            }
            catch (JsonException)
            {
                Notice = Words.Get("Game.NoValue", text, variable.Name);
                return false;
            }
        }
        Notice = null;
        Room.SetVariable(variable.Name, value);
        return true;
    }

    /// <summary>The game came to a mark; the author is about to be shown where that is.</summary>
    public event Action? Stopping;

    /// <summary>The author has been shown where the game stopped.</summary>
    public event Action? Stopped;

    /// <summary>Shows the author the place where the game is.</summary>
    public async Task GoAsync()
    {
        if (State.Scene is not { } scene)
        {
            return;
        }
        try
        {
            var at = State.Index is { } index ? $"/data/lines/{index}/text" : "";
            Services.Selection.SelectScene(scene);
            if (State.Component is { } asks && State.Index is null)
            {
                Services.Selection.Bring(new Subject($"{asks}/prompt"), BuiltInPanels.Script);
                Services.Events.Publish(new PanelAsked(BuiltInPanels.Script));
            }
            else if (State.Component is { } part)
            {
                await Places.GoAsync(Services, new Places.Spot("", part, at, scene, null));
            }
        }
        catch (Exception error) when (error is BridgeException or ObjectDisposedException)
        {
            // It is gone since; the game finds that out too.
        }
    }

    public bool Can(string what) => what switch
    {
        "follow" => State.Scene is not null,
        _ => false,
    };

    public void Do(string what)
    {
        if (what == "follow")
        {
            _ = GoAsync();
        }
    }

    private void OnRoom(object? sender, PropertyChangedEventArgs what)
    {
        if (what.PropertyName == nameof(GameRoom.State))
        {
            if (isFull != State.Fullscreen)
            {
                isFull = State.Fullscreen;
                Services.Events.Publish(new RoomAsked(BuiltInPanels.Game, isFull));
            }
            Fill();
            OnPropertyChanged(nameof(State));
        }
        else if (what.PropertyName == nameof(GameRoom.Notice))
        {
            Notice = Room.Notice;
        }
        else
        {
            OnPropertyChanged(nameof(Room));
        }
    }

    private void Load() => Show(async project => new Known(await project.OutlineAsync(), await project.LanguagesAsync()), known =>
    {
        if (known is null)
        {
            return;
        }
        outline = known.Outline;
        Languages = known.Languages.Languages;
        own = outline.Project?.Resolution is [> 0 and var wide, > 0 and var high] ? (double)wide / high : own;
        Fit();
        Fill();
    });

    private sealed record Known(ProjectOutline Outline, GameLanguages Languages);

    private void Fill()
    {
        var state = State;
        FillVariables(state);
        var flashes = state.Flashes.Select(one => outline?.Scenes.FirstOrDefault(scene => scene.Id == one.Scene)?.Title ?? one.Scene).ToList();
        Danger = flashes.Count == 0 ? null : Words.Get("Game.Flashes", string.Join(", ", flashes));
        if (!state.Running)
        {
            turn++;
            (Where, Says, Options) = ("", "", []);
            return;
        }
        var scene = outline?.Scenes.FirstOrDefault(one => one.Id == state.Scene)?.Title;
        Where = state.Over ? Words.Get("Game.Over")
            : state.Screen is { } screen && scene is null ? Words.Has($"Screens.Name.{screen}") ? Words.Get($"Screens.Name.{screen}") : screen
            : state.Index is { } index ? Words.Get("Issues.AtLine", scene ?? "", index + 1) : scene ?? "";
        if (state.Options.Count == 0)
        {
            // Nobody may take one of a question that is over.
            Options = [];
        }
        _ = ReadAsync(state);
    }

    private void FillVariables(GameState state)
    {
        var isThere = place == (state.Scene, state.Index);
        place = (state.Scene, state.Index);
        for (var at = Variables.Count - 1; at >= 0; at--)
        {
            if (!state.Variables.Any(one => one.Name == Variables[at].Name))
            {
                Variables.RemoveAt(at);
            }
        }
        for (var at = 0; at < state.Variables.Count; at++)
        {
            var (name, value) = state.Variables[at];
            var row = Variables.FirstOrDefault(one => one.Name == name);
            if (row is null)
            {
                Variables.Insert(Math.Min(at, Variables.Count), new WatchedVariable(name) { Value = value, Text = InWords(value) });
                continue;
            }
            var text = InWords(value);
            // It stays marked until the story goes on.
            (row.IsNew, row.Value, row.Text) = (row.Text != text || row.IsNew && isThere, value, text);
        }
    }

    private static string InWords(JsonNode? value) => value is JsonValue one && one.TryGetValue<string>(out var text) ? text : value?.ToJsonString(Plain) ?? "null";

    private static readonly JsonSerializerOptions Plain = new() { Encoder = System.Text.Encodings.Web.JavaScriptEncoder.UnsafeRelaxedJsonEscaping };

    /// <summary>The words of the author for where it is; the game itself may speak another language.</summary>
    private async Task ReadAsync(GameState state)
    {
        var asked = ++turn;
        if (state.Scene is not { } scene)
        {
            (Says, Options) = ("", []);
            return;
        }
        if (written?.Scene != scene)
        {
            try
            {
                var known = changes;
                var json = await Services.Project.WrittenAsync(scene) as JsonObject;
                if (IsClosed)
                {
                    return;
                }
                if (known == changes)
                {
                    written = (scene, json);
                }
                if (known != changes || asked != turn)
                {
                    // Somebody asks anew.
                    return;
                }
            }
            catch (Exception error) when (error is BridgeException or ObjectDisposedException)
            {
                return;
            }
        }
        var parts = (written?.Written?["objects"] as JsonArray ?? []).SelectMany(item => item?["components"] as JsonArray ?? []);
        var data = parts.FirstOrDefault(part => (string?)part?["id"] == state.Component)?["data"];
        Says = state.Index is { } index && data?["lines"] is JsonArray lines && index < lines.Count ? (string?)lines[index]?["text"] ?? "" : (string?)data?["prompt"] ?? "";
        // The id of an option in the picture is that of its component.
        var spots = parts.Where(part => (string?)part?["type"] == "rowl.hotspot").ToLookup(part => (string?)part!["id"], part => part!["data"]);
        var options = data?["options"] as JsonArray ?? [];
        var number = 0;
        Options = [.. state.Options.Select((option, at) => new ShownOption(
            option,
            (string?)(options.FirstOrDefault(one => (string?)one?["id"] == option.Id) ?? spots[option.Id].FirstOrDefault() ?? options.ElementAtOrDefault(at))?["text"] is { Length: > 0 } text ? text : Words.Get("Flow.NoText"),
            option.Open ? ++number : 0))];
    }
}
