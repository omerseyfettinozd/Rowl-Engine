// SPDX-License-Identifier: FSL-1.1-MIT
using System.Net;
using System.Net.Sockets;
using System.Text;
using System.Text.Json.Nodes;
using System.Text.RegularExpressions;
using Rowl.Editor.Core.Commands;
using Rowl.Editor.Core.Exporting;
using Rowl.Editor.Core.Panels;
using Rowl.Editor.Core.Services;
using Rowl.Editor.Core.Sharing;
using Rowl.Editor.Core.ViewModels;
using Rowl.Tests;
using static Rowl.Editor.Core.Tests.InterfaceThread;

namespace Rowl.Editor.Core.Tests;

/// <summary>Two authors and one project.</summary>
public sealed partial class ShareTests : IDisposable
{
    private readonly string place = Directory.CreateTempSubdirectory("rowl-share-").FullName;

    private sealed class NoStore : ITextStore
    {
        public string? Read() => null;

        public void Write(string layout)
        {
        }
    }

    public ShareTests()
    {
        Words.Language = "tr";
        ProjectSession.IsSilent = true;
    }

    public void Dispose()
    {
        Words.Language = "tr";
        foreach (var file in Directory.EnumerateFiles(place, "*", SearchOption.AllDirectories))
        {
            // What is kept for sharing is read-only.
            File.SetAttributes(file, FileAttributes.Normal);
        }
        Directory.Delete(place, recursive: true);
    }

    private string Common => Path.Combine(place, "common");

    /// <summary>One person at a computer of their own.</summary>
    private sealed class Author(ShellViewModel shell, string who) : IDisposable
    {
        public ShellViewModel Shell => shell;

        public ShareViewModel Panel => (ShareViewModel)shell.Panels!.Get(BuiltInPanels.Share);

        public ShareRoom Room => shell.Services!.Shares;

        public string Folder => shell.Folder!;

        public async Task<IReadOnlyList<(string Id, string Title)>> ScenesAsync() =>
            [.. (await shell.Services!.Project.OutlineAsync()).Scenes.Select(one => (one.Id, one.Title))];

        public async Task<string> TitleAsync(string scene) => (await ScenesAsync()).Single(one => one.Id == scene).Title;

        public Task RenameAsync(string scene, string title) => shell.Services!.Commands.DispatchAsync(
            new EngineCommand(new JsonObject { ["do"] = "set", ["target"] = scene, ["path"] = "/title", ["value"] = title }));

        public async Task SendAsync()
        {
            Panel.Who = who;
            await Panel.SendAsync();
        }

        public void Dispose() => shell.Dispose();
    }

    private ShellViewModel Shell(string name)
    {
        var registry = new PanelRegistry();
        BuiltInPanels.AddTo(registry);
        var places = new ExportPlaces("", Path.Combine(place, name, "keys", "author.key"), "");
        var shelf = new ProjectShelf(Path.Combine(place, name, "Rowl"), Path.Combine(place, name, "own"));
        return new ShellViewModel(registry, new NoStore()) { Places = places, Shelf = shelf };
    }

    /// <summary>Ada has a game and shares it.</summary>
    private async Task<Author> AdaAsync()
    {
        var ada = new Author(Shell("ada"), "Ada");
        Assert.True(await ada.Shell.OpenAsync(ProjectShelf.Make(Template.All.Single(one => one.Id == "choice"), "Fener", place)));
        Directory.CreateDirectory(Common);
        ada.Panel.Who = "Ada";
        ada.Panel.Address = Common;
        await ada.Panel.ConnectAsync();
        Assert.Equal(Common, ada.Room.Address);
        await ada.SendAsync();
        Assert.Equal("Gönderildi.", ada.Room.Done);
        return ada;
    }

    /// <summary>Can gets it from the home screen.</summary>
    private async Task<Author> CanAsync()
    {
        var can = new Author(Shell("can"), "Can");
        var home = can.Shell.Home!;
        home.OpenSharedCommand.Execute(null);
        Assert.Equal(Environment.UserName, home.ShareWho);
        Assert.False(home.JoinCommand.CanExecute(null));
        (home.ShareAddressText, home.ShareWho) = (Common, "Can");
        await home.JoinCommand.ExecuteAsync(null);
        Assert.Null(home.Notice);
        Assert.Equal(Path.Combine(place, "can", "Rowl", "common"), can.Shell.Folder);
        await can.Room.RefreshAsync();
        return can;
    }

    private void Two(Func<Author, Author, Task> test) => Run(async () =>
    {
        using var ada = await AdaAsync();
        using var can = await CanAsync();
        await test(ada, can);
    });

    [Fact]
    public void What_others_did_is_seen_first_and_is_one_step_that_can_be_taken_back() => Two(async (ada, can) =>
    {
        var scenes = await ada.ScenesAsync();
        var (first, second) = (scenes[0], scenes[1]);
        await ada.RenameAsync(first.Id, "Ada'nın sahnesi");
        await ada.Room.RefreshAsync();
        Assert.True(ada.Room.Files > 0);
        ada.Room.Note = " İlk sahne ";
        await ada.SendAsync();
        Assert.Equal((0, 0, "İlk sahne"), (ada.Room.Files, ada.Room.Unsent, ada.Room.Last[0].Note));
        Assert.Equal("", ada.Room.Note);

        await can.RenameAsync(second.Id, "Can'ın sahnesi");
        await can.Room.RefreshAsync();
        Assert.Equal("1 dosyan gönderilmeyi bekliyor.", can.Panel.Waiting);
        Assert.Null(can.Panel.Coming);
        await can.Panel.LookAsync();
        Assert.Equal("Ada 1 paylaşım göndermiş", can.Panel.Coming);
        Assert.Equal(("Ada", "İlk sahne", true), (can.Room.Coming![0].Who, can.Room.Coming[0].Note, can.Room.Coming[0].IsSent));
        Assert.Equal(first.Title, await can.TitleAsync(first.Id));

        var (changed, steps) = (0, new List<int>());
        using var one = can.Shell.Services!.Events.Subscribe<ProjectChanged>(_ => changed++);
        using var other = can.Shell.Services!.Events.Subscribe<HistoryChanged>(history => steps.Add(history.Undo));
        await can.Panel.TakeAsync();
        await Until(() => changed > 0 && steps.Count > 0, "everybody hears of it");
        Assert.Equal((1, 2), (changed, steps[^1]));
        Assert.Equal("Ada'dan 1 dosya geldi. Tek adımda geri alabilirsin.", can.Room.Done);
        Assert.Equal("Ada'nın sahnesi", await can.TitleAsync(first.Id));
        Assert.Equal("Başkalarından yeni bir şey yok.", can.Panel.Coming);
        await can.Shell.UndoCommand.ExecuteAsync(null);
        Assert.Equal((first.Title, "Can'ın sahnesi"), (await can.TitleAsync(first.Id), await can.TitleAsync(second.Id)));
        await can.Shell.RedoCommand.ExecuteAsync(null);

        // What is written meanwhile is about the next time.
        can.Room.Note = "Bu gider";
        var sending = can.SendAsync();
        can.Room.Note = "Bu kalır";
        await sending;
        Assert.Equal(("Bu gider", "Bu kalır"), (can.Room.Last[0].Note, can.Room.Note));
        Assert.Equal("Gönderildi.", can.Room.Done);
        await ada.Panel.TakeAsync();
        Assert.Equal("Can'dan 1 dosya geldi. Tek adımda geri alabilirsin.", ada.Room.Done);
        Assert.Equal("Can'ın sahnesi", await ada.TitleAsync(second.Id));
        await ada.Panel.TakeAsync();
        Assert.Equal("Yeni bir şey yoktu.", ada.Room.Done);
    });

    [Fact]
    public void The_author_decides_what_both_changed_or_leaves_it() => Two(async (ada, can) =>
    {
        var scenes = await ada.ScenesAsync();
        var (first, second) = (scenes[0].Id, scenes[1].Id);
        var picture = Path.Combine("assets", "images", "town.jpg");
        await ada.RenameAsync(first, "Liman (Ada)");
        await ada.RenameAsync(second, "Kule (Ada)");
        File.WriteAllBytes(Path.Combine(ada.Folder, picture), [0xff, 1]);
        await ada.SendAsync();
        await can.RenameAsync(first, "Liman (Can)");
        await can.RenameAsync(second, "Kule (Can)");
        File.WriteAllBytes(Path.Combine(can.Folder, picture), [0xff, 2, 2]);

        await can.SendAsync();
        var panel = can.Panel;
        await Until(() => panel.Rows.Count == 3, "what both changed");
        Assert.Equal(("Ada'nınki", 3), (panel.Theirs, panel.Left));
        var title = panel.Rows.Single(row => row.Mine.Text == "Liman (Can)");
        Assert.Equal(("Liman (Can) › Başlık", "Liman (Ada)", "Liman (Can)"), (title.Where, title.Theirs.Text, title.Written));
        var town = panel.Rows.Single(row => row.Key.StartsWith("assets/", StringComparison.Ordinal));
        Assert.Equal(("town.jpg", "1 KB", (string?)null), (town.Where, town.Mine.Text, town.Written));
        Assert.Equal(Path.Combine(can.Folder, picture), town.Mine.Picture);
        Assert.Equal([0xff, 1], File.ReadAllBytes(town.Theirs.Picture!));
        // Nothing is looked for while somebody decides.
        await panel.LookAsync();
        Assert.Null(can.Room.Coming);
        Assert.NotNull(can.Room.Conflicts);

        can.Room.GiveUp();
        Assert.Null(can.Room.Conflicts);
        Assert.Empty(can.Room.Answers);
        Assert.Equal("Liman (Can)", await can.TitleAsync(first));

        await can.SendAsync();
        await Until(() => panel.Rows.Count == 3, "asked again");
        panel.ChooseAll(mine: false);
        Assert.Equal(0, panel.Left);
        panel.Write(title.Key, "Liman (ikimiz)");
        panel.Choose(town.Key, mine: true);
        Assert.Equal(("value", "Liman (ikimiz)", "mine"), (panel.ChoiceOf(title.Key), panel.WrittenFor(title.Key), panel.ChoiceOf(town.Key)));
        var going = can.Room.ContinueAsync();
        // It is too late for something else.
        panel.ChooseAll(mine: true);
        Assert.Equal("value", panel.ChoiceOf(title.Key));
        await going;
        Assert.Null(can.Room.Conflicts);
        Assert.StartsWith("Gönderildi.", can.Room.Done, StringComparison.Ordinal);
        Assert.Equal(("Liman (ikimiz)", "Kule (Ada)"), (await can.TitleAsync(first), await can.TitleAsync(second)));
        await ada.Panel.TakeAsync();
        Assert.Equal("Liman (ikimiz)", await ada.TitleAsync(first));
        Assert.Equal([0xff, 2, 2], File.ReadAllBytes(Path.Combine(ada.Folder, picture)));
    });

    [Fact]
    public void What_was_decided_about_something_else_is_asked_again() => Two(async (ada, can) =>
    {
        var scenes = await ada.ScenesAsync();
        var (first, second) = (scenes[0].Id, scenes[1].Id);
        await ada.RenameAsync(first, "Bir (Ada)");
        await ada.RenameAsync(second, "İki (Ada)");
        await ada.SendAsync();
        await can.RenameAsync(first, "Bir (Can)");
        await can.RenameAsync(second, "İki (Can)");
        await can.SendAsync();
        var panel = can.Panel;
        await Until(() => panel.Rows.Count == 2, "what both changed");
        var changed = panel.Rows.Single(row => row.Theirs.Text == "Bir (Ada)").Key;
        var same = panel.Rows.Single(row => row.Theirs.Text == "İki (Ada)").Key;
        panel.ChooseAll(mine: true);

        // Meanwhile somebody sends something else under the same key.
        await ada.RenameAsync(first, "Bir (Ada, yine)");
        await ada.SendAsync();
        await can.Room.ContinueAsync();
        await Until(() => panel.Rows.Any(row => row.Theirs.Text == "Bir (Ada, yine)"), "asked about the new one");
        Assert.Null(panel.ChoiceOf(changed));
        Assert.Equal("mine", panel.ChoiceOf(same));
        Assert.Equal(1, panel.Left);

        panel.Choose(changed, mine: false);
        await can.Room.ContinueAsync();
        Assert.Null(can.Room.Conflicts);
        Assert.Equal(("Bir (Ada, yine)", "İki (Can)"), (await can.TitleAsync(first), await can.TitleAsync(second)));
    });

    [Fact]
    public void Leaving_forgets_the_place_and_nothing_else() => Two(async (_, can) =>
    {
        await can.Panel.LeaveAsync();
        Assert.Null(can.Room.Address);
        Assert.False(can.Panel.IsConnected);
        Assert.True(Directory.EnumerateFileSystemEntries(Common).Any());
        Assert.NotEmpty(await can.ScenesAsync());
    });

    [Fact]
    public void Who_stops_when_the_line_goes_dead_has_stopped_it() => Run(async () =>
    {
        using var ada = await AdaAsync();
        using var server = new TcpListener(IPAddress.Loopback, 0);
        server.Start();
        ada.Panel.Address = $"http://127.0.0.1:{((IPEndPoint)server.LocalEndpoint).Port}/fener.git";
        await ada.Room.BeginAsync(ada.Panel.Address, "Ada", "", "");
        var accepted = server.AcceptTcpClientAsync(TestContext.Current.CancellationToken);
        var sending = ada.Panel.SendAsync();
        (await accepted).Dispose();
        server.Stop();
        // The engine knows it by now, but nobody here has asked it yet.
        Thread.Sleep(400);
        ada.Room.Stop();
        await sending;
        Assert.Equal(("Durduruldu.", (string?)null), (ada.Room.Quiet, ada.Room.Notice));
    });

    [Fact]
    public void While_something_is_done_the_place_stays_and_a_stop_is_heard() => Run(async () =>
    {
        using var ada = await AdaAsync();
        // A server that never answers.
        using var server = new TcpListener(IPAddress.Loopback, 0);
        server.Start();
        var address = $"http://127.0.0.1:{((IPEndPoint)server.LocalEndpoint).Port}/fener.git";
        ada.Room.Keys.Keep("Ada", "https://github.com/ada/fener", "", "gizli-belirtec");
        ada.Panel.Address = address;
        await ada.Room.BeginAsync(address, "Ada", "", "");
        var accepted = server.AcceptTcpClientAsync(TestContext.Current.CancellationToken);
        var sending = ada.Panel.SendAsync();
        using (var client = await accepted)
        {
            var heard = new byte[4096];
            var count = await client.GetStream().ReadAsync(heard, TestContext.Current.CancellationToken);
            // A secret for another server goes nowhere else.
            Assert.DoesNotContain("authorization", Encoding.ASCII.GetString(heard, 0, count), StringComparison.OrdinalIgnoreCase);
            Assert.True(ada.Room.IsBusy);
            Assert.False(await ada.Room.BeginAsync(Common, "Ada", "", ""));
            await ada.Room.EndAsync();
            Assert.Equal(address, ada.Room.Address);
            foreach (var order in new[] { new JsonObject { ["share"] = "begin", ["address"] = Common }, new JsonObject { ["share"] = "end" } })
            {
                Assert.Equal("busy", (string?)(await ada.Shell.Services!.Project.ShareAsync(order))!["error"]!["code"]);
            }
            ada.Room.Stop();
            Assert.Equal((true, "Durduruluyor…"), (ada.Room.IsStopping, ada.Room.Step));
        }
        server.Stop();
        await sending;
        Assert.False(ada.Room.IsBusy);
        Assert.Equal(("Durduruldu.", (string?)null), (ada.Room.Quiet, ada.Room.Notice));

        // Without a network, looking says so calmly.
        await ada.Panel.LookAsync();
        Assert.Contains("ulaşılamıyor", ada.Room.Quiet, StringComparison.Ordinal);
        Assert.Null(ada.Room.Notice);
        await ada.Panel.TakeAsync();
        Assert.Contains("ulaşılamıyor", ada.Room.Notice, StringComparison.Ordinal);
        Assert.False(await ada.Room.BeginAsync("fener", "Ada", "", ""));
        Assert.StartsWith("Bu bir ortak yer adresi değil.", ada.Room.Notice, StringComparison.Ordinal);
    });

    [Fact]
    public void Why_nothing_came_is_told_on_the_home_screen() => Run(async () =>
    {
        using var shell = Shell("can");
        var home = shell.Home!;
        home.OpenSharedCommand.Execute(null);
        (home.ShareAddressText, home.ShareWho) = (Path.Combine(place, "nowhere"), "Can");
        await home.JoinCommand.ExecuteAsync(null);
        Assert.NotNull(home.Notice);
        Assert.Null(shell.Panels);
        Assert.True(home.IsJoining);
        Assert.Null(home.JoinStep);
        home.ChooseCommand.Execute(Template.All[0]);
        Assert.False(home.IsJoining);
    });

    [Fact]
    public void A_secret_is_kept_for_its_server_only_and_read_by_nobody_else()
    {
        var file = ShareKeys.Beside(Path.Combine(place, "keys", "author.key"))!;
        var keys = new ShareKeys(file);
        Assert.Equal(("", (ShareKey?)null), (keys.Who, keys.For("https://github.com/a/b")));
        keys.Keep(" Ada ", "https://github.com/a/b.git", "", " gizli ");
        Assert.Equal("Ada", keys.Who);
        foreach (var same in new[] { "https://github.com/x/y", "git@github.com:a/b.git", "ssh://git@github.com/a/b", "github.com/a/b", "HTTPS://GitHub.com/a", "https://me@github.com/a/b" })
        {
            Assert.Equal("gizli", keys.For(same)?.Secret);
        }
        foreach (var other in new[] { "https://gitlab.com/a/b", "https://github.com.example.org/a/b", "https://github.com@example.org/a/b", "https://example.org/github.com/b", "http://github.com/a/b", "/github.com/a", "github.com" })
        {
            Assert.Null(keys.For(other));
        }
        // Another name without a new secret keeps the old one.
        keys.Keep("Ada L.", "https://github.com/a/b", "ada", "");
        Assert.Equal(new ShareKey("ada", "gizli"), keys.For("https://github.com/a/b"));
        Assert.DoesNotContain("gizli", keys.For("https://github.com/a/b")!.ToString(), StringComparison.Ordinal);
        if (!OperatingSystem.IsWindows())
        {
            Assert.Equal(UnixFileMode.UserRead | UnixFileMode.UserWrite, File.GetUnixFileMode(file));
        }
        Assert.Equal([file], Directory.GetFiles(Path.GetDirectoryName(file)!));
        keys.Forget("https://gitlab.com/a/b");
        if (!OperatingSystem.IsWindows())
        {
            // What cannot be read right now is not written over.
            var before = File.ReadAllText(file);
            File.SetUnixFileMode(file, UnixFileMode.None);
            keys.Keep("Can", "https://gitlab.com/a/b", "", "yeni");
            File.SetUnixFileMode(file, UnixFileMode.UserRead | UnixFileMode.UserWrite);
            Assert.Equal(before, File.ReadAllText(file));
        }
        Assert.NotNull(keys.For("https://github.com/a/b"));
        keys.Forget("https://github.com/x");
        Assert.Null(keys.For("https://github.com/a/b"));
        Assert.DoesNotContain("gizli", File.ReadAllText(file), StringComparison.Ordinal);
        Assert.Equal("Ada L.", keys.Who);
        File.WriteAllText(file, "{ broken");
        Assert.Equal(("", (ShareKey?)null), (keys.Who, keys.For("https://github.com/a/b")));
    }

    [Fact]
    public void A_name_at_one_server_is_not_told_to_another() => Run(async () =>
    {
        using var ada = await AdaAsync();
        ada.Panel.Address = "https://git.example.org/ada/fener";
        ada.Panel.Name = "ada-orada";
        ada.Room.Keys.Keep("Ada", ada.Panel.Address, "eski", "x");
        ada.Panel.Address += "-2";
        Assert.Equal("ada-orada", ada.Panel.Name);
        ada.Room.Keys.Keep("Ada", ada.Panel.Address, "", "");
        Assert.Equal(new ShareKey("eski", "x"), ada.Room.Keys.For(ada.Panel.Address));
        ada.Panel.Address = "https://github.com/ada/fener";
        Assert.Equal((false, ""), (ada.Panel.NeedsName, ada.Panel.Name));
        // Nothing goes anywhere under no name.
        File.Delete(Path.Combine(place, "ada", "keys", "share.json"));
        ada.Panel.Who = " ";
        Assert.False(ada.Panel.HasWho);
        await ada.Panel.SendAsync();
        Assert.Equal("", ada.Room.Keys.Who);
        ada.Panel.Who = "Ada";
        Assert.True(ada.Panel.HasWho);
    });

    [Theory]
    [InlineData("git@github.com:ada/fener.git", "github.com", "fener")]
    [InlineData("https://ada:x@codeberg.org/ada/fener/", "codeberg.org", "fener")]
    [InlineData("gitlab.com/a/b/c.git", "gitlab.com", "c")]
    public void The_editor_reads_an_address_as_the_engine_does(string typed, string host, string folder) => Run(async () =>
    {
        using var shell = Shell("ada");
        Assert.True(await shell.OpenAsync(ProjectShelf.Make(Template.All[0], "Fener", place)));
        var room = shell.Services!.Shares;
        Assert.True(await room.BeginAsync(typed, "Ada", "", "gizli"), room.Notice);
        Assert.Equal((host, host, folder), (ShareAddress.HostOf(typed), ShareAddress.HostOf(room.Address!), ShareAddress.FolderNameOf(typed)));
        Assert.Equal("gizli", room.Keys.For(room.Address!)?.Secret);
        Assert.DoesNotContain("gizli", string.Join(' ', Activity.After(0).Records.SelectMany(one => one.Data).Select(one => one.Value)), StringComparison.Ordinal);
    });

    [Theory]
    [InlineData("Ada", "Ada'dan", "Ada'nın")]
    [InlineData("Can", "Can'dan", "Can'ın")]
    [InlineData("Emre", "Emre'den", "Emre'nin")]
    [InlineData("Ümit", "Ümit'ten", "Ümit'in")]
    [InlineData("Onur", "Onur'dan", "Onur'un")]
    public void Turkish_names_get_their_endings(string name, string from, string of)
    {
        Assert.Equal((from, of), (Endings.From(name), Endings.Of(name)));
        Words.Language = "en";
        Assert.Equal((name, name), (Endings.From(name), Endings.Of(name)));
    }

    [GeneratedRegex("=> \"([a-z_]+)\",")]
    private static partial Regex Codes();

    [GeneratedRegex(@"\b(git|commit|push|pull|merge|branch|repo)\b", RegexOptions.IgnoreCase)]
    private static partial Regex Jargon();

    [Fact]
    public void Everything_that_can_go_wrong_has_words_for_authors()
    {
        var code = File.ReadAllText(Path.Combine(GameFolder.Engine, "crates/tools/rowl-share/src/error.rs"));
        code = code[code.IndexOf("fn code(", StringComparison.Ordinal)..code.IndexOf("impl fmt::Display", StringComparison.Ordinal)];
        var all = Codes().Matches(code).Select(one => one.Groups[1].Value).Distinct().Append("broken").ToList();
        Assert.True(all.Count > 15, $"{all.Count}");
        foreach (var language in new[] { "en", "tr" })
        {
            Assert.Equal([], all.Where(one => !Words.Keys(language).Contains($"Share.Error.{one}")));
            Words.Language = language;
            var said = Words.Keys(language).Where(key => key.StartsWith("Share.", StringComparison.Ordinal) || key.StartsWith("Home.Share", StringComparison.Ordinal)).Select(Words.Get);
            Assert.Equal([], said.Where(one => Jargon().IsMatch(one)));
        }
    }
}
