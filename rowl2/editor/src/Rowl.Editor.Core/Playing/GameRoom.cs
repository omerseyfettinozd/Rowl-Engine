// SPDX-License-Identifier: FSL-1.1-MIT
using System.Text.Json;
using System.Text.Json.Nodes;
using CommunityToolkit.Mvvm.ComponentModel;
using Rowl.Bridge;
using Rowl.Editor.Core.Models;
using Rowl.Editor.Core.Services;
using Rowl.Editor.Core.Sound;
using Rowl.Editor.Core.ViewModels;

namespace Rowl.Editor.Core.Playing;

/// <summary>
/// The game while the author plays it, whichever panel they began it in. It is asked how it stands only
/// while it runs; what is changed in the project meanwhile is seen in it a moment later.
/// </summary>
public sealed partial class GameRoom : ObservableObject, IDisposable
{
    public const double Slowest = 0.25;

    public const double Fastest = 8;

    private static readonly TimeSpan Often = TimeSpan.FromMilliseconds(60);

    private readonly IProject project;
    private readonly IEventBus events;
    private readonly SoundRoom sounds;
    private readonly HashSet<string> stops = [];
    private readonly List<JsonObject> hands = [];
    private Dictionary<string, JsonNode?> last = [];
    private (int Width, int Height, double Scale) size = (1280, 720, 1);
    private string shown = "";
    private (string? Scene, string? Line, bool Keeps) begun;
    private bool isSending;
    private bool isClosed;
    private int turn;

    public GameRoom(IProject project, IEventBus events, SoundRoom sounds) => (this.project, this.events, this.sounds) = (project, events, sounds);

    [ObservableProperty]
    public partial GameState State { get; private set; } = GameState.None;

    /// <summary>It was asked to begin, and has not yet.</summary>
    [ObservableProperty]
    public partial bool IsStarting { get; private set; }

    [ObservableProperty]
    public partial string? Notice { get; private set; }

    /// <summary>How wide the game is for each part of its height, as the author wants it.</summary>
    [ObservableProperty]
    public partial double Shape { get; private set; } = 16.0 / 9;

    [ObservableProperty]
    public partial bool IsMuted { get; set; }

    /// <summary>Whoever begins in the middle has the variables of the last time.</summary>
    [ObservableProperty]
    public partial bool KeepsValues { get; set; }

    public double Speed { get; private set; } = 1;

    /// <summary>The language of the player; null for that of the author.</summary>
    public string? Language { get; private set; }

    public bool IsOn => IsStarting || State.Running;

    /// <summary>Whether the game stands still when it comes to this scene, line or component that asks.</summary>
    public bool StopsAt(string? id) => id is not null && stops.Contains(id);

    /// <summary>Whether the game is at this scene, line or component now.</summary>
    public bool IsAt(string? id) => id is not null && State.Running && (id == State.Scene || id == State.Component || id == State.Line);

    public int StopCount => stops.Count;

    /// <summary>Marks this place, or takes the mark away.</summary>
    public void ToggleStop(string id)
    {
        if (!stops.Remove(id))
        {
            stops.Add(id);
        }
        TellStops();
    }

    public void ClearStops()
    {
        stops.Clear();
        TellStops();
    }

    private void TellStops()
    {
        TellRunning(new JsonObject { ["play"] = "stops", ["ids"] = Stops() });
        OnPropertyChanged(nameof(StopCount));
        events.Publish(new GameMoved());
    }

    private JsonArray Stops() => new([.. stops.Order(StringComparer.Ordinal).Select(id => (JsonNode)id)]);

    /// <summary>Begins as for a player, with the title; one that runs ends.</summary>
    public Task StartAsync() => StartAsync(null, null);

    /// <summary>Begins with a scene, or with a line or a component of it that asks.</summary>
    public Task StartAsync(string? scene, string? line) => StartAsync(scene, line, KeepsValues);

    private async Task StartAsync(string? scene, string? line, bool keeps, bool isHeld = false)
    {
        var own = ++turn;
        sounds.Stop();
        begun = (scene, line, keeps);
        (IsStarting, Notice, shown) = (true, null, "");
        try
        {
            // What was written until now is in the project once this is answered.
            var outline = await project.OutlineAsync();
            if (own != turn || isClosed)
            {
                return;
            }
            var values = new JsonObject();
            if (keeps && scene is not null)
            {
                foreach (var (name, value) in last.Where(one => one.Value is not null && outline.Variables.Any(known => known.Name == one.Key)))
                {
                    values[name] = value!.DeepClone();
                }
            }
            var (sent, pace, marks) = (size, Speed, Stops().ToJsonString());
            var order = new JsonObject
            {
                ["play"] = "start",
                ["scene"] = scene,
                ["line"] = line,
                ["values"] = values,
                ["size"] = new JsonArray(size.Width, size.Height),
                ["scale"] = size.Scale,
                ["language"] = Language,
                ["muted"] = IsMuted,
                ["stops"] = Stops(),
                ["speed"] = Speed,
            };
            var answer = await project.PlayAsync(order);
            if (own != turn || isClosed)
            {
                return;
            }
            // In this order: there is never a moment in which no game seems to be on.
            Take(answer);
            IsStarting = false;
            // What came while it began.
            if (size != sent)
            {
                TellSize();
            }
            if (Speed != pace)
            {
                SetSpeed(Speed);
            }
            if (Stops().ToJsonString() != marks)
            {
                TellStops();
            }
            if (isHeld)
            {
                Tell(new JsonObject { ["play"] = "pause" });
            }
            Watch(own);
        }
        catch (Exception error) when (error is BridgeException or ObjectDisposedException)
        {
            if (own == turn && !isClosed)
            {
                IsStarting = false;
                // The one before may still be there.
                Stop();
                Notice = error is BridgeException told ? Mistakes.InWords(told) : null;
            }
        }
    }

    public void Stop()
    {
        turn++;
        IsStarting = false;
        Take(null);
        Tell(new JsonObject { ["play"] = "stop" });
    }

    /// <summary>Everything stands still, or goes on.</summary>
    public void TogglePause() => Tell(new JsonObject { ["play"] = State.IsStill ? "go_on" : "pause" });

    /// <summary>The next line, and nothing more.</summary>
    public void Step() => Tell(new JsonObject { ["play"] = "step" });

    /// <summary>The line before.</summary>
    public void Back() => Tell(new JsonObject { ["play"] = "back" });

    /// <summary>Takes one of the options of the state.</summary>
    public void Choose(GameOption option)
    {
        if (State.Options.Where(one => one.Open).ToList().FindIndex(one => one.Id == option.Id) is >= 0 and var at)
        {
            Tell(new JsonObject { ["play"] = "choose", ["option"] = at });
        }
    }

    public void SetSpeed(double times)
    {
        Speed = Math.Clamp(times, Slowest, Fastest);
        OnPropertyChanged(nameof(Speed));
        TellRunning(new JsonObject { ["play"] = "speed", ["times"] = Speed });
    }

    /// <summary>The last game had variables that all saves share; the next one begins with them.</summary>
    public bool HasLasting { get; private set; }

    /// <summary>Gives those variables their defaults, as for a new player.</summary>
    public void Forget()
    {
        last = [];
        Tell(new JsonObject { ["play"] = "forget" });
    }

    public void SetVariable(string name, JsonNode? value) => TellRunning(new JsonObject { ["play"] = "set", ["name"] = name, ["value"] = value?.DeepClone() });

    /// <summary>A game that runs begins anew where it is, since players choose it before they play.</summary>
    public void SetLanguage(string? language)
    {
        if (language != Language)
        {
            Language = language;
            OnPropertyChanged(nameof(Language));
            Again();
        }
    }

    partial void OnIsMutedChanged(bool value) => Again();

    private void Again()
    {
        if (IsStarting)
        {
            _ = StartAsync(begun.Scene, begun.Line, begun.Keeps);
        }
        else if (State.Running)
        {
            // With what the player has done until here. Lines without an id cannot be found.
            var line = State.Scene is null ? null : State.Line ?? (State.Index is null ? State.Component : null);
            _ = StartAsync(State.Scene, line, keeps: true, State.IsStill);
        }
    }

    public void SetShape(double shape) => Shape = shape;

    /// <summary>The picture has this many pixels from now on.</summary>
    /// <param name="scale">Pixels for each point of the interface.</param>
    public void Resize(int width, int height, double scale)
    {
        if (width > 0 && height > 0 && size != (width, height, scale))
        {
            size = (width, height, scale);
            TellSize();
        }
    }

    private void TellSize() =>
        TellRunning(new JsonObject { ["play"] = "size", ["size"] = new JsonArray(size.Width, size.Height), ["scale"] = size.Scale });

    /// <summary>What the player does, see <c>PlayInput</c> of the engine. Nobody waits for it.</summary>
    public void Input(JsonObject what)
    {
        if (!State.Running || IsStarting)
        {
            return;
        }
        // Only where it is now counts as long as the one before was not told.
        if (hands is [.., var before] && (string?)what["input"] == "move" && (string?)before["input"] == "move" && JsonNode.DeepEquals(what["id"], before["id"]))
        {
            hands.RemoveAt(hands.Count - 1);
        }
        hands.Add(what);
        if (!isSending)
        {
            SendHands();
        }
    }

    private async void SendHands()
    {
        isSending = true;
        try
        {
            while (hands.Count > 0 && State.Running && !IsStarting && !isClosed)
            {
                var all = new JsonArray([.. hands]);
                hands.Clear();
                var own = turn;
                var answer = await project.PlayAsync(new JsonObject { ["play"] = "input", ["all"] = all });
                if (own == turn && !isClosed && !IsStarting)
                {
                    Take(answer);
                }
            }
        }
        catch (Exception error) when (error is BridgeException or ObjectDisposedException)
        {
            // Whoever watches it finds out what became of it.
        }
        finally
        {
            hands.Clear();
            isSending = false;
        }
    }

    /// <summary>Takes the newest picture; see <see cref="IProject.Frame"/>.</summary>
    public bool Frame(ref ulong number, ref byte[] pixels, out int width, out int height)
    {
        (width, height) = (0, 0);
        try
        {
            return State.Running && !isClosed && project.Frame(ref number, ref pixels, out width, out height);
        }
        catch (Exception error) when (error is BridgeException or ObjectDisposedException)
        {
            return false;
        }
    }

    public void Dispose()
    {
        isClosed = true;
        turn++;
    }

    private void TellRunning(JsonObject order)
    {
        // Whatever is told while it begins would only reach the one before.
        if (State.Running && !IsStarting)
        {
            Tell(order);
        }
    }

    private async void Tell(JsonObject order)
    {
        var own = turn;
        try
        {
            var answer = await project.PlayAsync(order);
            if (own == turn && !isClosed && !IsStarting)
            {
                Take(answer);
            }
        }
        catch (BridgeException error)
        {
            if (own == turn && !isClosed)
            {
                Notice = Mistakes.InWords(error);
            }
        }
        catch (ObjectDisposedException)
        {
        }
    }

    private async void Watch(int own)
    {
        try
        {
            while (own == turn && !isClosed && State.Running)
            {
                await Task.Delay(Often);
                if (own != turn || isClosed)
                {
                    return;
                }
                var answer = await project.PlayAsync(new JsonObject { ["play"] = "now" });
                if (own == turn && !isClosed)
                {
                    Take(answer);
                }
            }
        }
        catch (Exception error) when (error is BridgeException or ObjectDisposedException)
        {
            // The engine began anew, without the game.
            if (own == turn && !isClosed)
            {
                Take(null);
                Notice = error is BridgeException told ? Mistakes.InWords(told) : null;
            }
        }
    }

    private void Take(JsonNode? answer)
    {
        var text = answer?.ToJsonString() ?? "";
        if (text == shown && (answer is not null || !State.Running))
        {
            return;
        }
        shown = text;
        var state = answer is null ? GameState.None : answer.Deserialize(EngineJson.Default.GameState) ?? GameState.None;
        if (state.Variables.Count > 0)
        {
            last = state.Variables.ToDictionary(one => one.Name, one => one.Value);
        }
        HasLasting = state.Scene is null ? HasLasting : state.Lasting;
        var (before, stopped) = (State.Stopped, state.Stopped);
        var moved = (State.Running, State.Scene, State.Component, State.Line) != (state.Running, state.Scene, state.Component, state.Line);
        State = state;
        if (state.Error is { } error)
        {
            Notice = Words.Get("Game.Broken", error);
        }
        if (moved)
        {
            events.Publish(new GameMoved());
        }
        if (stopped is not null && stopped != before)
        {
            events.Publish(new GameStopped());
        }
    }
}

/// <summary>The game is somewhere else, or other places are marked for it to stop at.</summary>
public sealed record GameMoved;

/// <summary>The game has come to a mark of the author.</summary>
public sealed record GameStopped;
