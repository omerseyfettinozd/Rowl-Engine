// SPDX-License-Identifier: FSL-1.1-MIT
using System.Text;
using System.Text.Json;
using System.Text.Json.Nodes;
using System.Text.Json.Serialization.Metadata;
using Rowl.Bridge;
using Rowl.Editor.Core.Commands;
using Rowl.Editor.Core.Models;

namespace Rowl.Editor.Core.Services;

/// <summary>Reads the open project. Only commands change it.</summary>
public interface IProject
{
    string Folder { get; }

    Task<ProjectOutline> OutlineAsync();

    /// <summary>The whole story at once.</summary>
    Task<StoryFlow> FlowAsync();

    /// <summary>What the command <c>paste</c> needs to put copies of these elsewhere.</summary>
    Task<string> CopyAsync(IEnumerable<string> ids);

    Task<SceneContent> SceneAsync(string scene);

    Task<ComponentContent> ComponentAsync(string component);

    Task<IReadOnlyList<Issue>> IssuesAsync();

    /// <summary>Texts that players would not see as they are meant, in any language.</summary>
    Task<IReadOnlyList<Issue>> TextIssuesAsync();

    /// <summary>What is written in a file or in the part of it that has an id; null if there is nothing.</summary>
    Task<JsonNode?> WrittenAsync(string target);

    /// <summary>Where a text is written, titles and names before others.</summary>
    Task<SearchAnswer> SearchAsync(string text, int count);

    /// <summary>All images, sounds and other files of the project.</summary>
    Task<IReadOnlyList<AssetEntry>> AssetsAsync();

    /// <summary>Every place that uses something: an id, or <c>asset:</c> and a path.</summary>
    /// <param name="expression">Only where this expression of the character <paramref name="what"/> is asked for.</param>
    Task<IReadOnlyList<Place>> UsesAsync(string what, string? expression = null);

    /// <summary>The kinds of components, those of the project itself too.</summary>
    Task<IReadOnlyList<ComponentKind>> TypesAsync();

    /// <summary>Draws a scene into <paramref name="pixels"/> and tells what could not be shown.</summary>
    Task<PictureAbout> DrawAsync(PictureView view, int width, int height, Memory<byte> pixels);

    /// <summary>All screens of the player, those of the engine first.</summary>
    Task<IReadOnlyList<ScreenEntry>> ScreensAsync();

    /// <summary>What is written in a screen that comes with the engine.</summary>
    Task<JsonNode?> ReadyScreenAsync(string name);

    /// <summary>What can be written into the parts of screens.</summary>
    Task<ScreenParts> ScreenPartsAsync();

    /// <summary>What can be written into a style.</summary>
    Task<StyleParts> StylePartsAsync();

    /// <summary>The files with scripts, then what is written in single scenes.</summary>
    Task<IReadOnlyList<ScriptEntry>> ScriptsAsync();

    /// <param name="about">The file, or the id of the component.</param>
    Task<string> ScriptTextAsync(string about);

    /// <summary>What is not right with a script, before it runs.</summary>
    Task<IReadOnlyList<ScriptMistake>> CheckScriptAsync(string text);

    /// <summary>A script as blocks, or a condition as one value.</summary>
    Task<BlockAnswer> BlocksAsync(string text, bool isCondition = false);

    /// <param name="before">What stays the same is written as in this text.</param>
    Task<BlockWritten> TextOfBlocksAsync(JsonNode blocks, string before);

    Task<BlockWritten> TextOfConditionAsync(JsonNode? value);

    /// <summary>Everything that has a name for scripts, by the library it is in.</summary>
    Task<IReadOnlyDictionary<string, IReadOnlyList<string>>> ScriptNamesAsync();

    /// <summary>The languages of the game, and how far each of them is.</summary>
    Task<GameLanguages> LanguagesAsync();

    /// <summary>Everything that a player reads, with what it is in a language.</summary>
    Task<IReadOnlyList<TranslationRow>> TranslationsAsync(string language);

    /// <summary>Draws a screen of the player, such as <c>{"screen": "title"}</c>, or what is said in a style.</summary>
    Task<PictureAbout> DrawScreenAsync(JsonObject look, int width, int height, Memory<byte> pixels);

    /// <summary>Plays something, or tells how loud it is; see <see cref="Sound.SoundRoom"/>.</summary>
    Task<JsonNode?> HearAsync(JsonObject wanted);

    /// <summary>Makes a game that players get, such as <c>{"export": "start", "for": "linux"}</c>. Tells how that stands.</summary>
    Task<JsonNode?> ExportAsync(JsonObject order);

    /// <summary>
    /// Works on the project with others, such as <c>{"share": "about"}</c>. Tells how that stands. When
    /// taking or sending is over, everybody hears that the project may be another one now.
    /// </summary>
    Task<JsonNode?> ShareAsync(JsonObject order);

    /// <summary>Plays the game, and tells how it stands; see <see cref="Playing.GameRoom"/>.</summary>
    Task<JsonNode?> PlayAsync(JsonObject order);

    /// <summary>Takes the newest picture of the game at once.</summary>
    /// <param name="number">That of the last one; it becomes that of this one.</param>
    /// <returns>Whether there was a newer one.</returns>
    bool Frame(ref ulong number, ref byte[] pixels, out int width, out int height);

    /// <summary>What happened, the newest first.</summary>
    /// <param name="before">Only what was before this moment.</param>
    /// <param name="scene">Only what changed this scene.</param>
    /// <param name="named">Only what the author gave a name.</param>
    Task<IReadOnlyList<PastMoment>> HistoryAsync(int count, ulong? before = null, string? scene = null, bool named = false);

    /// <summary>What is different now from what it was right after a moment.</summary>
    Task<IReadOnlyList<PastFile>> CompareAsync(ulong moment);

    /// <summary>What was in a file right after a moment; null if that is what is in it now, or if it was not there.</summary>
    Task<string?> TextAtAsync(ulong moment, string file);

    Task<PastSteps> StepsAsync();

    /// <summary>Looks for changes of other programs.</summary>
    Task RefreshAsync();
}

/// <summary>
/// An open project. The engine has one thread of its own: calls go there one after the other, so the
/// interface never waits. What happens is told on the thread that opened the project.
/// </summary>
public sealed class ProjectSession : IProject, ICommandBus, IDisposable
{
    private readonly IEventBus events;
    private readonly SynchronizationContext? home = SynchronizationContext.Current;
    private readonly WorkQueue queue = new("engine");

    /// <summary>A picture that takes long does not keep anybody from hearing something.</summary>
    private readonly WorkQueue ears = new("ears");

    /// <summary>A game takes its time to begin, and nobody else waits for that.</summary>
    private readonly WorkQueue game = new("game");
    private readonly WorkQueue export = new("export");

    /// <summary>Looking at what waits to be sent reads the whole folder.</summary>
    private readonly WorkQueue share = new("share");

    /// <summary>Something is taken or sent; it may write into the project.</summary>
    private bool isBringing;
    private volatile EngineProject engine = null!;
    private IDisposable listening = null!;

    private ProjectSession(string folder, IEventBus events)
    {
        Folder = folder;
        this.events = events;
    }

    /// <summary>Whatever is played takes its time, but nobody hears it. For tests.</summary>
    public static bool IsSilent { get; set; }

    public string Folder { get; }

    public static async Task<ProjectSession> OpenAsync(string folder, IEventBus events)
    {
        var session = new ProjectSession(folder, events);
        try
        {
            await session.queue.Run(session.Start);
        }
        catch
        {
            session.queue.Dispose();
            session.ears.Dispose();
            session.game.Dispose();
            session.export.Dispose();
            session.share.Dispose();
            throw;
        }
        return session;
    }

    public Task<ProjectOutline> OutlineAsync() =>
        Ask(project => Read(project.Outline(), EngineJson.Default.ProjectOutline));

    public Task<StoryFlow> FlowAsync() =>
        Ask(project => Read(project.Ask("""{"ask": "flow"}"""), EngineJson.Default.StoryFlow));

    public Task<string> CopyAsync(IEnumerable<string> ids)
    {
        var what = new JsonObject { ["ask"] = "copy", ["ids"] = new JsonArray([.. ids.Select(id => (JsonNode)id)]) }.ToJsonString();
        return Ask(project => Encoding.UTF8.GetString(project.Ask(what)));
    }

    public Task<SceneContent> SceneAsync(string scene) =>
        Ask(project => Read(project.Scene(scene), EngineJson.Default.SceneContent));

    public Task<ComponentContent> ComponentAsync(string component) =>
        Ask(project => Read(project.Component(component), EngineJson.Default.ComponentContent));

    public Task<IReadOnlyList<Issue>> IssuesAsync() =>
        Ask(project => Read(project.Problems(), EngineJson.Default.IReadOnlyListIssue));

    public Task<IReadOnlyList<Issue>> TextIssuesAsync() =>
        Ask(project => Read(project.Ask("""{"ask": "text_problems"}"""), EngineJson.Default.IReadOnlyListIssue));

    public Task<JsonNode?> WrittenAsync(string target) => Ask(project => Written(project, target));

    private static JsonNode? Written(EngineProject project, string target) =>
        JsonNode.Parse(project.Ask(new JsonObject { ["ask"] = "file", ["target"] = target }.ToJsonString()));

    public Task<SearchAnswer> SearchAsync(string text, int count) => Ask(
        project => Read(project.Ask(new JsonObject { ["ask"] = "search", ["text"] = text, ["count"] = count }.ToJsonString()), EngineJson.Default.SearchAnswer));

    public Task<IReadOnlyList<ComponentKind>> TypesAsync() =>
        Ask(project => Read(project.Ask("""{"ask": "types"}"""), EngineJson.Default.IReadOnlyListComponentKind));

    public Task<IReadOnlyList<Place>> UsesAsync(string what, string? expression = null) =>
        Ask(project => Read(project.Ask(new JsonObject { ["ask"] = "uses", ["what"] = what, ["expression"] = expression }.ToJsonString()), EngineJson.Default.IReadOnlyListPlace));

    public Task<IReadOnlyList<AssetEntry>> AssetsAsync() =>
        Ask(project => Read(project.Ask("""{"ask": "assets"}"""), EngineJson.Default.IReadOnlyListAssetEntry));

    public Task<PictureAbout> DrawAsync(PictureView view, int width, int height, Memory<byte> pixels) =>
        Draw(JsonSerializer.Serialize(view, EngineJson.Default.PictureView), width, height, pixels);

    public Task<PictureAbout> DrawScreenAsync(JsonObject look, int width, int height, Memory<byte> pixels) =>
        Draw(look.ToJsonString(), width, height, pixels);

    private Task<PictureAbout> Draw(string view, int width, int height, Memory<byte> pixels) =>
        Ask(project =>
        {
            project.Snapshot(view, width, height, pixels.Span);
            return Read(project.SnapshotAbout(), EngineJson.Default.PictureAbout);
        });

    /// <summary>
    /// The first scene in RGBA pixels, or nothing when there is none. It is one question, so that it is
    /// still answered when the project is closed right after it.
    /// </summary>
    public Task<(int Height, byte[] Pixels)?> CoverAsync(int width) =>
        Ask<(int, byte[])?>(project =>
        {
            var about = Read(project.Outline(), EngineJson.Default.ProjectOutline).Project;
            if (about?.StartScene is not { } scene || about.Resolution is not [> 0 and var wide, > 0 and var high])
            {
                return null;
            }
            var height = Math.Clamp((int)((long)width * high / wide), 1, 2 * width);
            var pixels = new byte[width * height * 4];
            project.Snapshot(JsonSerializer.Serialize(PictureView.Of(scene), EngineJson.Default.PictureView), width, height, pixels);
            return (height, pixels);
        });

    public Task<IReadOnlyList<ScreenEntry>> ScreensAsync() =>
        Ask(project => Read(project.Ask("""{"ask": "screens"}"""), EngineJson.Default.IReadOnlyListScreenEntry));

    public Task<JsonNode?> ReadyScreenAsync(string name) =>
        Ask(project => JsonNode.Parse(project.Ask(new JsonObject { ["ask"] = "ready_screen", ["name"] = name }.ToJsonString())));

    /// <summary>It is the same as long as the engine is.</summary>
    private Task<ScreenParts>? parts;

    public Task<ScreenParts> ScreenPartsAsync() => parts is { IsFaulted: false, IsCanceled: false } known ? known
        : parts = Ask(project => Read(project.Ask("""{"ask": "screen_parts"}"""), EngineJson.Default.ScreenParts));

    private Task<IReadOnlyDictionary<string, IReadOnlyList<string>>>? scriptNames;
    private Task<StyleParts>? styleParts;

    public Task<StyleParts> StylePartsAsync() => styleParts is { IsFaulted: false, IsCanceled: false } known ? known
        : styleParts = Ask(project => Read(project.Ask("""{"ask": "style_parts"}"""), EngineJson.Default.StyleParts));

    public Task<IReadOnlyList<ScriptEntry>> ScriptsAsync() =>
        Ask(project => Read(project.Ask("""{"ask": "scripts"}"""), EngineJson.Default.IReadOnlyListScriptEntry));

    public Task<string> ScriptTextAsync(string about) =>
        Ask(project => Read(project.Ask(new JsonObject { ["ask"] = "script", ["about"] = about }.ToJsonString()), EngineJson.Default.ScriptText).Text);

    public Task<IReadOnlyList<ScriptMistake>> CheckScriptAsync(string text) => Ask(
        project => Read(project.Ask(new JsonObject { ["ask"] = "check_script", ["text"] = text }.ToJsonString()), EngineJson.Default.IReadOnlyListScriptMistake));

    public Task<BlockAnswer> BlocksAsync(string text, bool isCondition = false) => Ask(
        project => Read(project.Ask(new JsonObject { ["ask"] = "blocks", ["text"] = text, ["condition"] = isCondition }.ToJsonString()), EngineJson.Default.BlockAnswer));

    public Task<BlockWritten> TextOfBlocksAsync(JsonNode blocks, string before)
    {
        var question = new JsonObject { ["ask"] = "from_blocks", ["blocks"] = blocks, ["before"] = before }.ToJsonString();
        return Ask(project => Read(project.Ask(question), EngineJson.Default.BlockWritten));
    }

    public Task<BlockWritten> TextOfConditionAsync(JsonNode? value)
    {
        var question = new JsonObject { ["ask"] = "from_condition", ["value"] = value }.ToJsonString();
        return Ask(project => Read(project.Ask(question), EngineJson.Default.BlockWritten));
    }

    /// <summary>The engine says the same as long as it runs.</summary>
    public Task<IReadOnlyDictionary<string, IReadOnlyList<string>>> ScriptNamesAsync() => scriptNames is { IsFaulted: false, IsCanceled: false } known ? known
        : scriptNames = Ask<IReadOnlyDictionary<string, IReadOnlyList<string>>>(
            project => Read(project.Ask("""{"ask": "script_names"}"""), EngineJson.Default.DictionaryStringIReadOnlyListString));

    public Task<GameLanguages> LanguagesAsync() =>
        Ask(project => Read(project.Ask("""{"ask": "languages"}"""), EngineJson.Default.GameLanguages));

    public Task<IReadOnlyList<TranslationRow>> TranslationsAsync(string language) => Ask(
        project => Read(project.Ask(new JsonObject { ["ask"] = "translations", ["language"] = language }.ToJsonString()), EngineJson.Default.IReadOnlyListTranslationRow));

    public Task<IReadOnlyList<PastMoment>> HistoryAsync(int count, ulong? before = null, string? scene = null, bool named = false) => Ask(project => Read(
        project.Ask(new JsonObject { ["ask"] = "history", ["count"] = count, ["before"] = before, ["scene"] = scene, ["named"] = named }.ToJsonString()),
        EngineJson.Default.IReadOnlyListPastMoment));

    public Task<IReadOnlyList<PastFile>> CompareAsync(ulong moment) => Ask(
        project => Read(project.Ask(new JsonObject { ["ask"] = "compare", ["moment"] = moment }.ToJsonString()), EngineJson.Default.IReadOnlyListPastFile));

    public Task<string?> TextAtAsync(ulong moment, string file) => Ask(project => Read(
        project.Ask(new JsonObject { ["ask"] = "moment", ["moment"] = moment, ["file"] = file }.ToJsonString()),
        EngineJson.Default.DictionaryStringString).GetValueOrDefault(file));

    public Task<PastSteps> StepsAsync() => Ask(project => Read(project.Ask("""{"ask": "steps"}"""), EngineJson.Default.PastSteps));

    public Task<JsonNode?> HearAsync(JsonObject wanted)
    {
        var json = wanted.ToJsonString();
        return ears.Run(() => JsonNode.Parse(engine.Hear(json)));
    }

    public Task<JsonNode?> ExportAsync(JsonObject order)
    {
        ArgumentNullException.ThrowIfNull(order);
        var json = order.ToJsonString();
        return export.Run(() => JsonNode.Parse(engine.Export(json)));
    }

    public async Task<JsonNode?> ShareAsync(JsonObject order)
    {
        ArgumentNullException.ThrowIfNull(order);
        var (json, wanted) = (order.ToJsonString(), (string?)order["share"]);
        var answer = await share.Run(() => JsonNode.Parse(engine.Share(json)));
        var isRunning = (bool?)answer?["running"] == true;
        if (wanted is "take" or "send" && isRunning)
        {
            isBringing = true;
        }
        else if (isBringing && wanted is "now" or "stop" && !isRunning)
        {
            isBringing = false;
            await TakenAsync(answer);
        }
        return answer;
    }

    /// <summary>
    /// The engine writes what others did by itself and tells nobody. Without a count of files something
    /// may have been written before it went wrong, such as when it could not be sent afterwards.
    /// </summary>
    private Task TakenAsync(JsonNode? answer) => (int?)answer?["files"] == 0 ? Task.CompletedTask : Change(project =>
    {
        // This also makes the game that is played read its files again.
        if (!project.Refresh())
        {
            Tell(new ProjectChanged(null));
        }
    });

    public Task<JsonNode?> PlayAsync(JsonObject order)
    {
        ArgumentNullException.ThrowIfNull(order);
        if (IsSilent && (string?)order["play"] == "start")
        {
            order["muted"] = true;
        }
        var json = order.ToJsonString();
        return game.Run(() => JsonNode.Parse(engine.Play(json)));
    }

    public bool Frame(ref ulong number, ref byte[] pixels, out int width, out int height) => engine.Frame(ref number, ref pixels, out width, out height);

    public Task RefreshAsync() => Ask(project => project.Refresh());

    public Task DispatchAsync(IEditorCommand command) => Change(project => command.Run(new Writer(project)));

    private Task Turn(Action<EngineProject> step)
    {
        events.Publish(new HistoryTurned());
        return Change(step);
    }

    public Task UndoAsync() => Turn(project => project.Undo());

    public Task RedoAsync() => Turn(project => project.Redo());

    /// <summary>What was asked before is still done, and is over with this.</summary>
    public void Dispose()
    {
        _ = queue.Run(() =>
        {
            Stop();
        });
        queue.Dispose();
        ears.Dispose();
        game.Dispose();
        export.Dispose();
        share.Dispose();
    }

    private static T Read<T>(byte[] json, JsonTypeInfo<T> type) =>
        JsonSerializer.Deserialize(json, type) ?? throw new JsonException("The engine answered nothing.");

    private void Start()
    {
        var opened = EngineProject.Open(Folder);
        try
        {
            listening = opened.Subscribe(what =>
                Tell(new ProjectChanged(what.Kind == EngineEventKind.Changed ? what.Id : null)));
            if (IsSilent)
            {
                opened.Hear("""{"hear": "mute"}""");
            }
        }
        catch
        {
            opened.Dispose();
            throw;
        }
        engine = opened;
        var (undo, redo) = opened.Steps();
        Tell(new HistoryChanged(undo, redo));
    }

    private void Stop()
    {
        listening.Dispose();
        engine.Dispose();
    }

    private Task Change(Action<EngineProject> work) => Ask(project =>
    {
        work(project);
        var (undo, redo) = project.Steps();
        Tell(new HistoryChanged(undo, redo));
        return true;
    });

    private Task<T> Ask<T>(Func<EngineProject, T> work) => queue.Run(() =>
    {
        try
        {
            return work(engine);
        }
        catch (BridgeException error) when (error.Code is BridgeError.Panic or BridgeError.InvalidHandle)
        {
            // Everything is on the disk already, the steps to take back too.
            // It is closed when another project broke the engine down, or when it could not be opened
            // the last time.
            Stop();
            if (error.Code == BridgeError.Panic)
            {
                Engine.Shutdown();
            }
            Start();
            Tell(new EngineRestarted(error.Message));
            Tell(new ProjectChanged(null));
            throw;
        }
    });

    private void Tell<T>(T what)
        where T : notnull
    {
        if (home is null)
        {
            events.Publish(what);
        }
        else
        {
            home.Post(_ => events.Publish(what), null);
        }
    }

    private sealed class Writer(EngineProject project) : IProjectWriter
    {
        public void Set(string id, string path, string? json, bool join) => project.Set(id, path, json, join);

        public CommandAnswer Run(JsonObject command)
        {
            var answer = JsonNode.Parse(project.Run(command.ToJsonString()));
            string[] All(string name) => [.. (answer?[name] as JsonArray)?.Select(one => (string?)one).OfType<string>() ?? []];
            return new CommandAnswer(All("made"), All("assets"));
        }

        public JsonNode? Written(string target) => ProjectSession.Written(project, target);
    }
}
