// SPDX-License-Identifier: FSL-1.1-MIT
using System.Text.Json.Nodes;
using CommunityToolkit.Mvvm.ComponentModel;
using Rowl.Bridge;
using Rowl.Editor.Core.Services;
using Rowl.Editor.Core.ViewModels;

namespace Rowl.Editor.Core.Sharing;

/// <summary>What is done with the common place while others go on.</summary>
public enum ShareJob
{
    Look,
    Take,
    Send,
}

/// <summary>Something that somebody gave to the others.</summary>
/// <param name="IsSent">Whether the others can have it already.</param>
public sealed record ShareExchange(string Who, DateTimeOffset When, string Note, int Files, bool IsSent)
{
    internal static IReadOnlyList<ShareExchange> All(JsonNode? list) => list is JsonArray all
        ? [.. all.OfType<JsonObject>().Select(one => new ShareExchange(
            (string?)one["who"] ?? "", DateTimeOffset.FromUnixTimeSeconds((long?)one["when"] ?? 0),
            (string?)one["note"] ?? "", (int?)one["files"] ?? 0, (bool?)one["is_sent"] ?? false))]
        : [];
}

/// <summary>What both changed, and somebody has to decide.</summary>
/// <param name="All">Each as the engine tells it.</param>
/// <param name="Others">Where what the other side has lies, for pictures and sounds.</param>
/// <param name="From">Who the others are.</param>
/// <param name="Job">What goes on afterwards.</param>
public sealed record ShareConflicts(IReadOnlyList<JsonObject> All, IReadOnlyDictionary<string, string> Others, IReadOnlyList<string> From, ShareJob Job);

/// <summary>
/// Gives and takes what was done on a project, one thing after the other. That goes on while the author
/// does something else, whether its panel is seen or not.
/// </summary>
public sealed partial class ShareRoom : ObservableObject, IDisposable
{
    private static readonly TimeSpan Often = TimeSpan.FromMilliseconds(120);

    /// <summary>What a conflict is about.</summary>
    private static readonly string[] Sides = ["base", "mine", "theirs"];

    private readonly IProject project;
    private readonly IDisposable listening;
    private readonly Dictionary<string, JsonNode> answers = [];

    /// <summary>What was asked about each key that was not decided for good yet.</summary>
    private readonly Dictionary<string, JsonObject> asked = [];
    private int turn;

    /// <summary>The place changes right now.</summary>
    private bool isMoving;

    public ShareRoom(IProject project, IEventBus events, string? keys)
    {
        ArgumentNullException.ThrowIfNull(events);
        this.project = project;
        Keys = new(keys);
        listening = events.Subscribe<EngineRestarted>(_ =>
        {
            if (IsBusy)
            {
                // What the new engine says is about nothing that was wanted here.
                turn++;
                (Step, Progress, IsStopping, Notice, Job) = ("", null, false, Words.Get("Share.Error.broken"), null);
            }
        });
    }

    public ShareKeys Keys { get; }

    /// <summary>What the others see: what was said last, else the name of the person at this computer.</summary>
    public string Who => Keys.Who is { Length: > 0 } who ? who : ShareKeys.Here;

    /// <summary>Whether the engine has told where the project stands.</summary>
    [ObservableProperty]
    public partial bool IsKnown { get; private set; }

    /// <summary>The common place; null while there is none.</summary>
    [ObservableProperty]
    public partial string? Address { get; private set; }

    /// <summary>How many files are not as they were at the last exchange.</summary>
    [ObservableProperty]
    public partial int Files { get; private set; }

    /// <summary>How many exchanges the others did not get yet.</summary>
    [ObservableProperty]
    public partial int Unsent { get; private set; }

    /// <summary>The last exchanges, the newest first.</summary>
    [ObservableProperty]
    public partial IReadOnlyList<ShareExchange> Last { get; private set; } = [];

    /// <summary>What the others sent and is not here yet; null while nobody looked.</summary>
    [ObservableProperty]
    public partial IReadOnlyList<ShareExchange>? Coming { get; private set; }

    /// <summary>What is done now.</summary>
    [ObservableProperty]
    [NotifyPropertyChangedFor(nameof(IsBusy))]
    public partial ShareJob? Job { get; private set; }

    [ObservableProperty]
    public partial string Step { get; private set; } = "";

    /// <summary>From 0 to 1; null while nobody can tell.</summary>
    [ObservableProperty]
    public partial double? Progress { get; private set; }

    /// <summary>What did not work, and what to do about it.</summary>
    [ObservableProperty]
    public partial string? Notice { get; private set; }

    /// <summary>What did not work but stops nobody, such as looking without a network.</summary>
    [ObservableProperty]
    public partial string? Quiet { get; private set; }

    /// <summary>What came of the last thing that was done.</summary>
    [ObservableProperty]
    public partial string? Done { get; private set; }

    [ObservableProperty]
    public partial ShareConflicts? Conflicts { get; private set; }

    /// <summary>What was decided about <see cref="Conflicts"/>: <c>"mine"</c>, <c>"theirs"</c> or <c>{"value": …}</c>.</summary>
    public IReadOnlyDictionary<string, JsonNode> Answers => answers;

    /// <summary>What the author writes about what they did.</summary>
    [ObservableProperty]
    public partial string Note { get; set; } = "";

    public bool IsBusy => Job is not null;

    /// <summary>Somebody wants it to end, and a network may take a while to let go.</summary>
    [ObservableProperty]
    public partial bool IsStopping { get; private set; }

    /// <summary>Asks how things stand.</summary>
    public async Task RefreshAsync()
    {
        if (await AskAsync(new JsonObject { ["share"] = "about" }) is not { } about)
        {
            return;
        }
        if (about["error"] is { } error)
        {
            Notice = InWords(error);
        }
        else
        {
            Show(about);
        }
        IsKnown = true;
    }

    /// <summary>Says where the common place is, and keeps who does it.</summary>
    /// <param name="secret">Empty keeps the one that is there for that server.</param>
    public async Task<bool> BeginAsync(string address, string who, string name, string secret)
    {
        ArgumentNullException.ThrowIfNull(address);
        if (await MoveAsync(new JsonObject { ["share"] = "begin", ["address"] = address }) is not { } about)
        {
            return false;
        }
        (Notice, Quiet, Done) = (null, null, null);
        if (about["error"] is { } error)
        {
            Notice = InWords(error);
            return false;
        }
        var there = (string?)about["address"] ?? address;
        // The secret is for the server that somebody typed, and for no other one.
        var typed = ShareAddress.HostOf(address) == ShareAddress.HostOf(there) ? secret : "";
        Keys.Keep(who, there, name, typed);
        if (there != Address)
        {
            Forget();
        }
        Show(about);
        IsKnown = true;
        Done = Words.Get("Share.Connected");
        return true;
    }

    /// <summary>One after the other, and not while something is on its way.</summary>
    private async Task<JsonNode?> MoveAsync(JsonObject order)
    {
        if (IsBusy || isMoving)
        {
            return null;
        }
        isMoving = true;
        try
        {
            return await AskAsync(order);
        }
        finally
        {
            isMoving = false;
        }
    }

    /// <summary>Forgets the common place. Nothing is lost here or there.</summary>
    public async Task EndAsync()
    {
        if (await MoveAsync(new JsonObject { ["share"] = "end" }) is not { } about)
        {
            return;
        }
        (Notice, Quiet, Done) = (null, null, null);
        if (about["error"] is { } error)
        {
            Notice = InWords(error);
            return;
        }
        Forget();
        Show(about);
    }

    /// <summary>Not while something waits to be decided: that would be decided about other things then.</summary>
    public Task LookAsync() => Conflicts is null ? RunAsync(ShareJob.Look) : Task.CompletedTask;

    public Task TakeAsync() => RunAsync(ShareJob.Take);

    public Task SendAsync() => RunAsync(ShareJob.Send);

    /// <summary>Goes on with what asked, with what was decided.</summary>
    public Task ContinueAsync() => Conflicts is { } open ? RunAsync(open.Job) : Task.CompletedTask;

    /// <summary>Decides about one conflict.</summary>
    public void Answer(string key, JsonNode answer)
    {
        if (IsBusy)
        {
            return;
        }
        answers[key] = answer;
        OnPropertyChanged(nameof(Answers));
    }

    /// <summary>Nothing happens to the project.</summary>
    public void GiveUp()
    {
        if (!IsBusy)
        {
            (Notice, Quiet, Done) = (null, null, null);
            Decided();
        }
    }

    /// <summary>The author does not want to wait any more. The end of it is still heard.</summary>
    public async void Stop()
    {
        if (IsBusy && !IsStopping)
        {
            (IsStopping, Step, Progress) = (true, Words.Get("Share.Stopping"), null);
            await AskAsync(new JsonObject { ["share"] = "stop" });
        }
    }

    public void Dispose()
    {
        turn++;
        listening.Dispose();
    }

    /// <summary>A sentence for what the engine says did not work.</summary>
    public static string InWords(JsonNode error)
    {
        ArgumentNullException.ThrowIfNull(error);
        var key = $"Share.Error.{(string?)error["code"]}";
        var text = (string?)error["text"] ?? "";
        return Words.Has(key) ? Words.Get(key, text) : text;
    }

    private void Forget()
    {
        Coming = null;
        Decided();
    }

    private void Decided()
    {
        answers.Clear();
        asked.Clear();
        Conflicts = null;
        OnPropertyChanged(nameof(Answers));
    }

    private void Show(JsonNode about)
    {
        Address = (string?)about["address"];
        // While something is done only the address is told.
        if (about["files"] is not null || Address is null)
        {
            (Files, Unsent, Last) = ((int?)about["files"] ?? 0, (int?)about["unsent"] ?? 0, ShareExchange.All(about["last"]));
        }
    }

    /// <summary>Null if the project was closed meanwhile, or the engine broke down.</summary>
    private async Task<JsonNode?> AskAsync(JsonObject order)
    {
        try
        {
            return await project.ShareAsync(order);
        }
        catch (BridgeException error)
        {
            Notice = Mistakes.InWords(error);
            return null;
        }
        catch (ObjectDisposedException)
        {
            return null;
        }
    }

    private async Task RunAsync(ShareJob job)
    {
        if (IsBusy || isMoving || Address is not { } address)
        {
            return;
        }
        var own = ++turn;
        // Looking happens by itself; what was told before stays until it finds something.
        var keeps = job == ShareJob.Look;
        (Step, Progress, Notice, Quiet, Done, Job) = (Words.Get("Share.Step.look"), null, keeps ? Notice : null, null, keeps ? Done : null, job);
        var key = Keys.For(address);
        var note = Note;
        var state = await AskAsync(new JsonObject
        {
            ["share"] = job.ToString().ToLowerInvariant(),
            ["who"] = Who,
            ["name"] = key?.Name ?? "",
            ["secret"] = key?.Secret ?? "",
            ["note"] = job == ShareJob.Send ? note.Trim() : "",
            ["answers"] = new JsonObject(answers.Select(one => KeyValuePair.Create(one.Key, (JsonNode?)one.Value.DeepClone()))),
        });
        while (own == turn && (bool?)state?["running"] == true)
        {
            Tell(state);
            await Task.Delay(Often);
            state = own == turn ? await AskAsync(new JsonObject { ["share"] = "now" }) : null;
        }
        if (own != turn)
        {
            return;
        }
        if (state is not null)
        {
            End(job, state);
            // Somebody may write about the next thing already.
            if (job == ShareJob.Send && (bool?)state["sent"] == true && Note == note)
            {
                Note = "";
            }
            await RefreshAsync();
        }
        if (own == turn)
        {
            (Step, Progress, IsStopping, Job) = ("", null, false, null);
        }
    }

    private void Tell(JsonNode state)
    {
        if (IsStopping)
        {
            return;
        }
        var step = (string?)state["step"] ?? "look";
        var (done, all) = ((long?)state["done"] ?? 0, (long?)state["all"] ?? 0);
        Progress = all > 0 ? (double)done / all : null;
        Step = Words.Get($"Share.Step.{step}");
    }

    private void End(ShareJob job, JsonNode state)
    {
        if (state["error"] is { } error)
        {
            // What was decided stays, to try again.
            if ((string?)error["code"] == "stopped")
            {
                Quiet = InWords(error);
            }
            else if (IsStopping && (string?)error["code"] == "offline")
            {
                // The line went dead just before the engine heard of it; whoever wanted to stop has what they wanted.
                Quiet = Words.Get("Share.Error.stopped");
            }
            else if (job == ShareJob.Look)
            {
                Quiet = InWords(error);
            }
            else
            {
                Notice = InWords(error);
            }
        }
        else if (state["conflicts"] is JsonArray conflicts)
        {
            Ask(job, [.. conflicts.OfType<JsonObject>()], state);
        }
        else if (state["coming"] is JsonArray coming)
        {
            Coming = ShareExchange.All(coming);
            if (Coming.Count > 0)
            {
                (Notice, Done) = (null, null);
            }
        }
        else if (state["files"] is not null)
        {
            var (files, from) = ((int?)state["files"] ?? 0, Names(state["from"]));
            var came = files > 0 && from.Count > 0
                ? Words.Get("Share.Came", string.Join(", ", from.Take(from.Count - 1).Append(Endings.From(from[^1]))), files)
                : null;
            Done = job == ShareJob.Send ? came is null ? Words.Get("Share.Sent") : $"{Words.Get("Share.Sent")} {came}"
                : came ?? Words.Get("Share.Nothing");
            Coming = [];
            Decided();
        }
        else
        {
            Notice = Words.Get("Share.Error.broken");
        }
    }

    /// <summary>
    /// What was decided stays only for what is just as it was: under the same key there may be something
    /// else now, because somebody sent more meanwhile.
    /// </summary>
    private void Ask(ShareJob job, IReadOnlyList<JsonObject> all, JsonNode state)
    {
        foreach (var one in all)
        {
            var key = (string?)one["key"] ?? "";
            if (asked.TryGetValue(key, out var before) && !Sides.All(side => JsonNode.DeepEquals(before[side], one[side])))
            {
                answers.Remove(key);
            }
            asked[key] = one;
        }
        var others = (state["others"] as JsonObject)?.ToDictionary(one => one.Key, one => (string?)one.Value ?? "") ?? [];
        Conflicts = new(all, others, Names(state["from"]), job);
        OnPropertyChanged(nameof(Answers));
    }

    private static IReadOnlyList<string> Names(JsonNode? list) =>
        list is JsonArray all ? [.. all.Select(one => (string?)one).OfType<string>()] : [];
}
