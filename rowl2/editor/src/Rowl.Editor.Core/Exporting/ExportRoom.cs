// SPDX-License-Identifier: FSL-1.1-MIT
using System.Globalization;
using System.Text.Json.Nodes;
using CommunityToolkit.Mvvm.ComponentModel;
using Rowl.Bridge;
using Rowl.Editor.Core.Services;
using Rowl.Editor.Core.ViewModels;

namespace Rowl.Editor.Core.Exporting;

/// <summary>Where the parts of a finished game come from, and where it goes.</summary>
/// <param name="players">The folder with the players of all systems that came with the editor.</param>
/// <param name="key">The file with the secret of the author.</param>
/// <param name="outside">The folder where games go.</param>
public sealed class ExportPlaces(string players, string key, string outside)
{
    public string Players => players;

    public string Key => key;

    public string Out { get; private set; } = outside;

    /// <summary>Whether other programs can see that folder. Otherwise games and the key are given out one by one.</summary>
    public bool IsOpen { get; init; } = true;

    /// <summary>Lays out the players if that is still to be done.</summary>
    public Func<Task> Prepare { get; init; } = () => Task.CompletedTask;

    /// <summary>What nobody took last time, nobody will.</summary>
    public static void Clear(string? folder)
    {
        try
        {
            if (Directory.Exists(folder))
            {
                Directory.Delete(folder, recursive: true);
            }
        }
        catch (Exception error) when (error is IOException or UnauthorizedAccessException)
        {
            Activity.Note(error);
        }
    }

    /// <summary>Takes a copy of the key back that the author kept. One that is there already is never replaced.</summary>
    /// <returns>Whether it was a key.</returns>
    public async Task<bool> TakeKeyAsync(Stream copy)
    {
        ArgumentNullException.ThrowIfNull(copy);
        const int Length = 32;
        var read = new byte[Length + 1];
        if (await copy.ReadAtLeastAsync(read, read.Length, throwOnEndOfStream: false) != Length || File.Exists(Key))
        {
            return false;
        }
        Directory.CreateDirectory(Path.GetDirectoryName(Key)!);
        var half = $"{Key}.part";
        var options = new FileStreamOptions { Mode = FileMode.CreateNew, Access = FileAccess.Write };
        if (!OperatingSystem.IsWindows())
        {
            options.UnixCreateMode = UnixFileMode.UserRead | UnixFileMode.UserWrite;
        }
        // One that was left behind may be readable for others.
        File.Delete(half);
        try
        {
            await using (var file = new FileStream(half, options))
            {
                await file.WriteAsync(read.AsMemory(0, Length));
            }
            File.Move(half, Key, overwrite: false);
        }
        finally
        {
            File.Delete(half);
        }
        return true;
    }

    /// <summary>Somebody chose another folder for games.</summary>
    public event Action<string>? Moved;

    public void Move(string folder)
    {
        Out = folder;
        Moved?.Invoke(folder);
    }
}

/// <summary>A system that a game can be made for.</summary>
/// <param name="Id">As the engine calls it.</param>
/// <param name="IsThere">Whether the editor came with its player.</param>
public sealed record ExportTarget(string Id, string Icon, bool IsThere)
{
    public string Name => Words.Get($"Export.For.{Id}");

    /// <summary>What comes out, and what players do with it.</summary>
    public string Detail => Words.Get(IsThere ? $"Export.For.{Id}.about" : "Export.NoPlayer");
}

/// <summary>Something that breaks when the story is played.</summary>
public sealed record ExportMistake(string Text, string Where, string? Scene, string Message);

/// <summary>A game that was made.</summary>
public sealed record ExportedGame(ExportTarget Target, string File, long Size)
{
    public string Name => Path.GetFileName(File);

    /// <summary>Players wait for all of it before a game in a browser begins.</summary>
    public bool IsLong => IsWeb && Size > 100L << 20;

    public bool IsWeb => Target.Id == "web";

    public string InWords => Words.Get("Export.Size", Math.Max(0.1, Size / 1024.0 / 1024).ToString("0.0", CultureInfo.CurrentCulture));
}

/// <summary>
/// Makes games for players, one system after the other. That goes on while the author does something
/// else, whether its panel is seen or not.
/// </summary>
public sealed partial class ExportRoom : ObservableObject, IDisposable
{
    private static readonly TimeSpan Often = TimeSpan.FromMilliseconds(120);

    private readonly IProject project;
    private readonly ExportPlaces places;
    private readonly IDisposable listening;
    private readonly Queue<ExportTarget> waiting = new();
    private int turn;
    private WebShow? show;

    public ExportRoom(IProject project, IEventBus events, ExportPlaces places)
    {
        ArgumentNullException.ThrowIfNull(events);
        (this.project, this.places) = (project, places);
        listening = events.Subscribe<EngineRestarted>(_ =>
        {
            if (IsBusy)
            {
                // What the new engine says is about nothing that was wanted here.
                turn++;
                End(Words.Get("Export.Error.broken"));
            }
        });
    }

    /// <summary>The system that a game is made for now.</summary>
    [ObservableProperty]
    [NotifyPropertyChangedFor(nameof(IsBusy))]
    public partial ExportTarget? Now { get; private set; }

    /// <summary>What is done now.</summary>
    [ObservableProperty]
    public partial string Step { get; private set; } = "";

    /// <summary>From 0 to 1; null while nobody can tell.</summary>
    [ObservableProperty]
    public partial double? Progress { get; private set; }

    /// <summary>Why the last game was not made.</summary>
    [ObservableProperty]
    public partial string? Notice { get; private set; }

    /// <summary>What breaks for players; the author can fix it, or make the game all the same.</summary>
    [ObservableProperty]
    public partial IReadOnlyList<ExportMistake> Mistakes { get; private set; } = [];

    /// <summary>The games that were made, the newest first.</summary>
    [ObservableProperty]
    public partial IReadOnlyList<ExportedGame> Made { get; private set; } = [];

    public bool IsBusy => Now is not null;

    /// <param name="checks">Whether the story is played first, and nothing made if it breaks somewhere.</param>
    public void Start(IEnumerable<ExportTarget> targets, bool checks)
    {
        ArgumentNullException.ThrowIfNull(targets);
        Forget();
        waiting.Clear();
        foreach (var target in targets)
        {
            waiting.Enqueue(target);
        }
        _ = MakeAsync(++turn, checks);
    }

    /// <summary>What was told about the last try is of no use any more.</summary>
    public void Forget() => (Notice, Mistakes) = (null, []);

    /// <summary>Lets a browser on this device play a game that was made for browsers.</summary>
    /// <returns>Where.</returns>
    public Uri Show(ExportedGame game)
    {
        ArgumentNullException.ThrowIfNull(game);
        if (show is null)
        {
            show = WebShow.Of(game.File);
        }
        else
        {
            show.Show(game.File);
        }
        return show.Address;
    }

    /// <summary>The author does not want it any more.</summary>
    public async void Stop()
    {
        if (!IsBusy)
        {
            return;
        }
        turn++;
        End(null);
        try
        {
            await project.ExportAsync(new JsonObject { ["export"] = "stop" });
        }
        catch (Exception error) when (error is BridgeException or ObjectDisposedException)
        {
        }
    }

    public void Dispose()
    {
        turn++;
        show?.Dispose();
        listening.Dispose();
    }

    private void End(string? notice)
    {
        waiting.Clear();
        (Step, Progress, Notice, Now) = ("", null, notice, null);
    }

    private async Task MakeAsync(int own, bool checks)
    {
        try
        {
            // Laying out the players takes a while the first time, and that is part of it.
            Now = waiting.TryPeek(out var first) ? first : null;
            await places.Prepare();
            while (own == turn && waiting.TryDequeue(out var target))
            {
                (Progress, Step, Now) = (null, "", target);
                var state = await project.ExportAsync(new JsonObject
                {
                    ["export"] = "start",
                    ["for"] = target.Id,
                    ["players"] = places.Players,
                    ["key"] = places.Key,
                    ["out"] = places.Out,
                    ["checks"] = checks,
                });
                // The story is the same for all of them.
                checks = false;
                while (own == turn && (bool?)state?["running"] == true)
                {
                    Tell(state);
                    await Task.Delay(Often);
                    state = own == turn ? await project.ExportAsync(new JsonObject { ["export"] = "now" }) : null;
                }
                if (own != turn)
                {
                    return;
                }
                if ((string?)state?["file"] is not { } file)
                {
                    Fail(target, state);
                    return;
                }
                var size = (long?)state["size"] ?? 0;
                Made = [new ExportedGame(target, file, size), .. Made.Where(one => one.File != file)];
            }
            // Stopped while the players were laid out: what is shown belongs to whoever came after.
            if (own == turn)
            {
                End(null);
            }
        }
        catch (Exception error) when (error is BridgeException or ObjectDisposedException or IOException or UnauthorizedAccessException)
        {
            if (own == turn)
            {
                turn++;
                End(error switch
                {
                    BridgeException told => ViewModels.Mistakes.InWords(told),
                    ObjectDisposedException => null,
                    _ => Words.Get("Export.Error.write", error.Message),
                });
            }
        }
    }

    private void Tell(JsonNode state)
    {
        var step = (string?)state["step"] ?? "pack";
        var (done, all) = ((int?)state["done"] ?? 0, (int?)state["all"] ?? 0);
        Progress = all > 0 ? (double)done / all : null;
        Step = step == "pictures" ? Words.Get("Export.Step.pictures", done + 1, all) : Words.Get($"Export.Step.{step}");
    }

    private void Fail(ExportTarget target, JsonNode? state)
    {
        if (state?["mistakes"] is JsonArray found)
        {
            Mistakes = [.. found.OfType<JsonObject>().Select(one =>
            {
                var code = $"Issues.Code.{(string?)one["code"]}";
                var message = (string?)one["message"] ?? "";
                return new ExportMistake(Words.Has(code) ? Words.Get(code) : message, (string?)one["place"] ?? "", (string?)one["scene"], message);
            }).Distinct()];
            End(null);
            return;
        }
        var error = state?["error"];
        var why = $"Export.Error.{(string?)error?["code"] ?? "broken"}";
        var text = (string?)error?["text"] ?? "";
        End(target.Name + ": " + (Words.Has(why) ? Words.Get(why, text) : text));
    }
}
