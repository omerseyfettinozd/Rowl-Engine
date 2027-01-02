// SPDX-License-Identifier: FSL-1.1-MIT
using System.Text.Json.Nodes;
using Rowl.Bridge;
using Rowl.Editor.Core.Script;
using Rowl.Editor.Core.Services;
using Rowl.Editor.Core.Sharing;

namespace Rowl.Editor.Core.ViewModels.Lessons;

/// <summary>What somebody else does with the project of a lesson.</summary>
public enum LessonCompany
{
    None,

    /// <summary>The author connects a folder; then the friend writes a line.</summary>
    Writes,

    /// <summary>Both have changed the same lines before the lesson begins.</summary>
    Clashes,
}

/// <summary>
/// Somebody who works on the project of a lesson as well. There is nobody: what they do is really done, with
/// a project of their own that is gone afterwards, and comes by the common place as it does from anybody.
/// </summary>
internal static class LessonFriend
{
    private static readonly TimeSpan Often = TimeSpan.FromMilliseconds(100);

    private static string Name => Words.Get("Lesson.Friend");

    /// <summary>The line that the friend writes.</summary>
    public static string Line => Words.Get("Lesson.Friend.Line");

    /// <summary>An empty folder beside the project of a lesson, which can be its common place.</summary>
    public static string PlaceFor(string project)
    {
        project = Path.TrimEndingDirectorySeparator(project);
        var (into, name) = (Path.GetDirectoryName(project)!, Words.Get("Lesson.Friend.Place", Path.GetFileName(project)));
        var place = Path.Combine(into, name);
        if (!Directory.Exists(place) || Directory.EnumerateFileSystemEntries(place).Any())
        {
            place = ProjectShelf.Free(into, name);
        }
        Directory.CreateDirectory(place);
        return place;
    }

    /// <summary>The friend adds a line to the first scene and sends it.</summary>
    public static Task WriteAsync(string common) => VisitAsync(common, Words.Get("Lesson.Friend.Wrote"), script =>
    {
        // Whoever takes the lesson again has it already.
        if (script.Parts().LastOrDefault(one => one.Kind == PartKind.Line) is { } last && script.Parts().All(one => one.Text != Line))
        {
            script.InsertLine(last.Key, SceneScript.NewId(), Teller.Nobody, Line, script.Look(PartKind.Line) ?? new BoxLook([], []), "");
        }
    });

    /// <summary>A project that is shared, and in which both have changed the same two lines since.</summary>
    public static async Task ClashAsync(string project)
    {
        var common = PlaceFor(project);
        var place = Directory.CreateTempSubdirectory("rowl-friend-").FullName;
        try
        {
            using var author = new Company(await ProjectSession.OpenAsync(project, new EventBus()), ShareKeys.Here is { Length: > 0 } here ? here : Words.Get("Lesson.Friend.You"), place);
            if (!await author.Room.BeginAsync(common, author.Room.Who, "", ""))
            {
                throw new IOException(author.Room.Notice);
            }
            await author.SendAsync("");
            await VisitAsync(common, Words.Get("Lesson.Friend.Changed"), script => Rewrite(script, "Theirs"));
            await author.EditAsync(script => Rewrite(script, "Mine"));
        }
        finally
        {
            Clear(place);
        }
    }

    /// <summary>A mod of a game that nobody needs afterwards.</summary>
    public static string MakeMod(Template game, Template? changes, string name, string into)
    {
        var place = Directory.CreateTempSubdirectory("rowl-friend-").FullName;
        try
        {
            var ids = new Dictionary<string, string>(StringComparer.OrdinalIgnoreCase);
            var from = Directory.CreateDirectory(Path.Combine(place, "game")).FullName;
            game.Write(from, game.Name, ids);
            var made = ProjectShelf.MakeMod(from, name, changes is null && ShareKeys.Here is { Length: > 0 } here ? here : Name, into);
            changes?.Write(made, game.Name, ids);
            return made;
        }
        finally
        {
            Clear(place);
        }
    }

    private static void Rewrite(SceneScript script, string whose)
    {
        var lines = script.Parts().Where(one => one.Kind == PartKind.Line).Take(2).ToList();
        for (var at = 0; at < lines.Count; at++)
        {
            script.Write(lines[at].Key, Words.Get($"Lesson.Friend.{whose}.{at + 1}"), false);
        }
    }

    private static async Task VisitAsync(string common, string note, Action<SceneScript> edit)
    {
        var place = Directory.CreateTempSubdirectory("rowl-friend-").FullName;
        try
        {
            var folder = Path.Combine(place, "project");
            await GetAsync(common, folder);
            using var friend = new Company(await ProjectSession.OpenAsync(folder, new EventBus()), Name, place);
            await friend.Room.RefreshAsync();
            await friend.EditAsync(edit);
            await friend.Room.RefreshAsync();
            if (friend.Room.Files > 0)
            {
                await friend.SendAsync(note);
            }
        }
        finally
        {
            Clear(place);
        }
    }

    /// <summary>Gets the project from the common place, as the home screen does it.</summary>
    private static async Task GetAsync(string common, string folder)
    {
        var state = await AskAsync(new JsonObject { ["get"] = "start", ["address"] = common, ["folder"] = folder, ["who"] = Name, ["name"] = "", ["secret"] = "" });
        while ((bool?)state?["running"] == true)
        {
            await Task.Delay(Often);
            state = await AskAsync(new JsonObject { ["get"] = "now" });
        }
        if ((string?)state?["folder"] is null)
        {
            throw new IOException(state?["error"] is { } error ? ShareRoom.InWords(error) : Words.Get("Share.Error.broken"));
        }
    }

    private static Task<JsonNode?> AskAsync(JsonObject order)
    {
        var json = order.ToJsonString();
        return Task.Run(() => JsonNode.Parse(EngineProject.Get(json)));
    }

    private static void Clear(string place)
    {
        try
        {
            foreach (var file in Directory.EnumerateFiles(place, "*", SearchOption.AllDirectories))
            {
                // What is kept for sharing is read-only.
                File.SetAttributes(file, FileAttributes.Normal);
            }
            Directory.Delete(place, recursive: true);
        }
        catch (Exception error) when (error is IOException or UnauthorizedAccessException)
        {
            // The system clears its temporary folder by itself.
        }
    }

    /// <summary>One of the two, with the project open.</summary>
    private sealed class Company : IDisposable
    {
        private readonly ProjectSession session;

        /// <param name="keys">A folder for who they are, so that it is not taken for who the author is.</param>
        public Company(ProjectSession session, string who, string keys)
        {
            this.session = session;
            Room = new ShareRoom(session, new EventBus(), Path.Combine(keys, "share.json"));
            Room.Keys.Keep(who, "", "", "");
        }

        public ShareRoom Room { get; }

        public async Task EditAsync(Action<SceneScript> edit)
        {
            if ((await session.OutlineAsync()).Project?.StartScene is { } scene)
            {
                await session.DispatchAsync(new ScriptCommand(scene, "write", edit));
            }
        }

        public async Task SendAsync(string note)
        {
            Room.Note = note;
            await Room.SendAsync();
            if (Room.Notice is { } wrong)
            {
                throw new IOException(wrong);
            }
        }

        public void Dispose()
        {
            Room.Dispose();
            session.Dispose();
        }
    }
}
