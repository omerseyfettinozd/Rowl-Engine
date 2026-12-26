// SPDX-License-Identifier: FSL-1.1-MIT
using System.Diagnostics;
using System.Text.Json.Nodes;
using CommunityToolkit.Mvvm.ComponentModel;
using Rowl.Bridge;
using Rowl.Editor.Core.Services;
using Rowl.Editor.Core.ViewModels;

namespace Rowl.Editor.Core.Sound;

/// <summary>How loud something was on both sides: its highest sample and the average, from 0 to 1 and above.</summary>
public readonly record struct Level(double Left, double Right, double MeanLeft, double MeanRight)
{
    /// <summary>Nothing quieter than this is shown, in decibels.</summary>
    public const double Quietest = -60;

    public double Peak => Math.Max(Left, Right);

    public double Mean => Math.Max(MeanLeft, MeanRight);

    /// <summary>Louder than anything can play; it crackles.</summary>
    public bool IsTooLoud => Peak > 1;

    public static double Decibels(double level) => level > 0 ? Math.Max(20 * Math.Log10(level), Quietest) : Quietest;

    internal static Level Of(JsonNode? json)
    {
        double At(string what, int side) => (double?)json?[what]?[side] ?? 0;
        return new Level(At("peak", 0), At("peak", 1), At("mean", 0), At("mean", 1));
    }
}

/// <summary>What a file looks like.</summary>
/// <param name="Parts">The highest sample in each part of the same length.</param>
public sealed record Wave(double Seconds, double Peak, double Mean, IReadOnlyList<double> Parts);

/// <summary>
/// What the author hears, whichever panel they started it in: one file, or a scene as it is in the game. It
/// is asked how loud it is only while something plays.
/// </summary>
public sealed partial class SoundRoom : ObservableObject, IDisposable
{
    /// <summary>The channels of a scene, as the engine calls them.</summary>
    public static readonly IReadOnlyList<string> Channels = ["music", "sound", "voice", "ambience", "ui"];

    public static readonly IReadOnlyList<string> Filters = ["none", "telephone", "underwater", "cave"];

    /// <summary>All of a scene together, next to its <see cref="Channels"/>.</summary>
    public const string Everything = "all";

    private static readonly TimeSpan Pause = TimeSpan.FromMilliseconds(33);

    /// <summary>A file that did not begin until then never does.</summary>
    private static readonly TimeSpan Patience = TimeSpan.FromSeconds(3);

    private readonly IProject project;
    private readonly Dictionary<string, double> volumes = [];
    private readonly Stopwatch since = new();
    private JsonObject? duck;
    private bool isWatching;
    private bool isClosed;
    private int turn;

    public SoundRoom(IProject project) => this.project = project;

    /// <summary>It was looked how loud everything is.</summary>
    public event Action? Heard;

    /// <summary>The file that plays, or that did last.</summary>
    [ObservableProperty]
    public partial string? Asset { get; private set; }

    [ObservableProperty]
    public partial bool IsPlaying { get; private set; }

    /// <summary>The scene that is heard.</summary>
    [ObservableProperty]
    public partial string? Scene { get; private set; }

    /// <summary>Where the file is.</summary>
    public double Seconds { get; private set; }

    public Level File { get; private set; }

    /// <summary>What the speakers are called; empty if nobody knows, null while nothing was played.</summary>
    [ObservableProperty]
    public partial string? Speakers { get; private set; }

    /// <summary>What is heard comes much later than what is seen, as with Bluetooth.</summary>
    [ObservableProperty]
    public partial bool IsLate { get; private set; }

    /// <summary>Nothing can be heard, because the device has no speakers now. They are looked for all the time.</summary>
    [ObservableProperty]
    public partial bool IsSilent { get; private set; }

    [ObservableProperty]
    public partial string? Notice { get; private set; }

    /// <summary>The file begins again when it is over.</summary>
    [ObservableProperty]
    public partial bool Loops { get; set; }

    /// <summary>One of <see cref="Filters"/>.</summary>
    [ObservableProperty]
    public partial string Filter { get; set; } = "none";

    private Dictionary<string, Level> levels = [];

    /// <param name="channel">One of <see cref="Channels"/>, or <see cref="Everything"/>.</param>
    public Level Of(string channel) => levels.GetValueOrDefault(channel);

    partial void OnLoopsChanged(bool value) => Change();

    partial void OnFilterChanged(string value) => Change();

    private void Change()
    {
        if (IsPlaying)
        {
            Tell(new JsonObject { ["hear"] = "change", ["loop"] = Loops, ["filter"] = Filter });
        }
    }

    /// <summary>Plays a file from there on. Whatever played before ends.</summary>
    public void Play(string asset, double from = 0)
    {
        turn++;
        (Asset, Scene, Notice, Seconds) = (asset, null, null, from);
        IsPlaying = true;
        since.Restart();
        Tell(new JsonObject { ["hear"] = "file", ["asset"] = asset, ["from"] = from, ["loop"] = Loops, ["filter"] = Filter });
        Watch();
    }

    /// <summary>Plays this file, or ends it if it is the one that plays. It goes on where it was.</summary>
    public void Toggle(string asset)
    {
        if (!IsPlaying || Asset != asset)
        {
            Play(asset, Asset == asset ? Seconds : 0);
            return;
        }
        var there = Seconds;
        Stop();
        Seconds = there;
        Heard?.Invoke();
    }

    /// <summary>Plays what is heard when a scene begins.</summary>
    public async void PlayScene(string scene)
    {
        var own = ++turn;
        (IsPlaying, Seconds, Notice, Scene) = (false, 0, null, scene);
        since.Restart();
        try
        {
            var answer = project.HearAsync(new JsonObject { ["hear"] = "scene", ["scene"] = scene });
            // They are not those of the project while something is muted.
            foreach (var (channel, volume) in volumes)
            {
                SendVolume(channel, volume);
            }
            if (duck is not null)
            {
                Tell(duck);
            }
            var isEmpty = (int?)(await answer)?["sounds"] is null or 0;
            if (own != turn || isClosed)
            {
                return;
            }
            if (isEmpty)
            {
                (Scene, Notice) = (null, Words.Get("Sound.NoneInScene"));
                return;
            }
        }
        catch (BridgeException error)
        {
            if (own == turn && !isClosed)
            {
                (Scene, Notice) = (null, Mistakes.InWords(error));
            }
            return;
        }
        catch (ObjectDisposedException)
        {
            return;
        }
        Watch();
    }

    /// <summary>Ends all of it.</summary>
    public void Stop()
    {
        if (!IsPlaying && Scene is null)
        {
            return;
        }
        turn++;
        (IsPlaying, Scene, Seconds) = (false, null, 0);
        Tell(new JsonObject { ["hear"] = "stop" });
    }

    /// <summary>How loud a channel of the scene is from now on, only here.</summary>
    /// <param name="channel">One of <see cref="Channels"/>, or <see cref="Everything"/>.</param>
    public void SetVolume(string channel, double volume)
    {
        volumes[channel] = volume;
        if (Scene is not null)
        {
            SendVolume(channel, volume);
        }
    }

    private void SendVolume(string channel, double volume) =>
        Tell(new JsonObject { ["hear"] = "volume", ["channel"] = channel == Everything ? null : channel, ["value"] = volume });

    /// <summary>How the music of the scene gives way to a voice from now on, only here.</summary>
    public void SetDuck(double to, double down, double up)
    {
        duck = new JsonObject { ["hear"] = "duck", ["to"] = to, ["down"] = down, ["up"] = up };
        if (Scene is not null)
        {
            Tell(duck);
        }
    }

    /// <summary>Null if the file cannot be played.</summary>
    public async Task<Wave?> WaveAsync(string asset, int parts)
    {
        try
        {
            var wave = await project.HearAsync(new JsonObject { ["hear"] = "wave", ["asset"] = asset, ["parts"] = parts });
            return wave is null ? null : new Wave(
                (double?)wave["seconds"] ?? 0, (double?)wave["peak"] ?? 0, (double?)wave["mean"] ?? 0,
                [.. ((JsonArray?)wave["parts"] ?? []).Select(part => (double?)part ?? 0)]);
        }
        catch (Exception error) when (error is BridgeException or ObjectDisposedException)
        {
            return null;
        }
    }

    public void Dispose()
    {
        isClosed = true;
        turn++;
    }

    private async void Tell(JsonObject wanted)
    {
        try
        {
            await project.HearAsync(wanted);
        }
        catch (BridgeException error)
        {
            if (!isClosed)
            {
                Notice = Mistakes.InWords(error);
            }
        }
        catch (ObjectDisposedException)
        {
            // The project was closed meanwhile.
        }
    }

    private async void Watch()
    {
        if (isWatching)
        {
            return;
        }
        isWatching = true;
        try
        {
            // Until it is silent, so that nothing looks loud that is over. Whether it goes on is decided last:
            // something else may have begun meanwhile, and it relies on this one.
            do
            {
                var own = turn;
                var now = await project.HearAsync(new JsonObject { ["hear"] = "now" });
                if (isClosed)
                {
                    return;
                }
                Take(now, isOld: own != turn);
                await Task.Delay(Pause);
            }
            while (!isClosed && (IsPlaying || Scene is not null || levels.Values.Append(File).Any(level => level.Peak > 0)));
        }
        catch (Exception error) when (error is BridgeException or ObjectDisposedException)
        {
            turn++;
            (IsPlaying, Scene, Seconds, File, levels) = (false, null, 0, default, []);
        }
        finally
        {
            // Nobody looks any more whether that is still so.
            (isWatching, IsSilent) = (false, false);
        }
    }

    private void Take(JsonNode? now, bool isOld)
    {
        File = Level.Of(now?["file"]?["levels"]?[Everything]);
        levels = Channels.Append(Everything).ToDictionary(channel => channel, channel => Level.Of(now?["scene"]?["levels"]?[channel]));
        if (now?["speakers"] is { } speakers)
        {
            (Speakers, IsLate) = ((string?)speakers["name"] ?? "", (bool?)speakers["late"] ?? false);
        }
        IsSilent = (bool?)now?["silent"] ?? false;
        if (IsSilent)
        {
            // It begins as soon as there are speakers, so it is not the file that is broken.
            since.Restart();
        }
        if (IsPlaying && !isOld)
        {
            if (now?["file"]?["music"] is { } music)
            {
                Seconds = (double?)music["seconds"] ?? 0;
                since.Restart();
                if ((bool?)music["over"] == true)
                {
                    (IsPlaying, Seconds) = (false, 0);
                }
            }
            else if (since.Elapsed > Patience)
            {
                (IsPlaying, Seconds, Notice) = (false, 0, Words.Get("Sound.Failed"));
            }
        }
        Heard?.Invoke();
    }
}
