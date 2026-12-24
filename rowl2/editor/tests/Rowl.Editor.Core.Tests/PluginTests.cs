// SPDX-License-Identifier: FSL-1.1-MIT
using System.Diagnostics;
using System.IO.Compression;
using Rowl.Editor.Core.Services;

namespace Rowl.Editor.Core.Tests;

/// <summary>Which plugins there are, and which of them begin.</summary>
public sealed class PluginTests : IDisposable
{
    private sealed class Kept : ITextStore
    {
        public string? Text { get; private set; }

        public string? Read() => Text;

        public void Write(string layout) => Text = layout;
    }

    private readonly string place = Directory.CreateTempSubdirectory("rowl-plugins-").FullName;
    private readonly Kept store = new();

    private string Folder => Path.Combine(place, "plugins");

    public void Dispose() => Directory.Delete(place, recursive: true);

    private const string Good = """{"id": "ada.good", "version": "1.2.3", "editor": "^1.0", "file": "Good.dll", "name": {"en": "Good", "xx": "?"}, "author": "Ada"}""";

    private string Written(string manifest, string name = "one", params string[] files)
    {
        var folder = Directory.CreateDirectory(Path.Combine(place, name)).FullName;
        File.WriteAllText(Path.Combine(folder, PluginAbout.FileName), manifest);
        foreach (var file in files)
        {
            File.WriteAllText(Path.Combine(folder, file), "code");
        }
        return folder;
    }

    private string Packed(string folder, bool withFolder = false)
    {
        var file = Path.Combine(place, $"{Guid.NewGuid():N}.rowlplugin");
        ZipFile.CreateFromDirectory(folder, file, CompressionLevel.Fastest, withFolder);
        return file;
    }

    /// <summary>As after another start.</summary>
    private PluginList Next() => new(Folder, new SettingsService(store));

    [Fact]
    public void A_plugin_says_what_it_is()
    {
        var about = PluginAbout.Read(Written(Good));
        Assert.Equal(("ada.good", "1.2.3", "Good.dll", "Good", "Ada", ""), (about.Id, about.Version, about.File, about.Title, about.Author, about.Text));
        about = PluginAbout.Read(Written(Good.Replace("""{"en": "Good", "xx": "?"}""", "\"Plain\"", StringComparison.Ordinal)));
        Assert.Equal("Plain", about.Title);
        about = PluginAbout.Read(Written(Good.Replace("""{"en": "Good", "xx": "?"}""", "7", StringComparison.Ordinal)));
        Assert.Equal("ada.good", about.Title);
    }

    [Theory]
    [InlineData("{", "manifest")]
    [InlineData("[]", "manifest")]
    [InlineData("""{"id": "good"}""", "field", "id")]
    [InlineData("""{"id": "../ada.x"}""", "field", "id")]
    [InlineData("""{"id": "ada.x", "version": 1}""", "field", "version")]
    [InlineData("""{"id": "ada.x", "version": "1.0.0", "file": "../x.dll"}""", "field", "file")]
    [InlineData("""{"id": "ada.x", "version": "1.0.0", "file": "a\\x.dll"}""", "field", "file")]
    [InlineData("""{"id": "ada.x", "version": "1.0.0", "file": "x.exe"}""", "field", "file")]
    [InlineData("""{"id": "ada.x", "version": "1.0.0", "file": "x.dll"}""", "field", "editor")]
    [InlineData("""{"id": "ada.x", "version": "1.0.0", "file": "x.dll", "editor": "1"}""", "field", "editor")]
    [InlineData("""{"id": "ada.x", "version": "1.0.0", "file": "x.dll", "editor": "^0.9"}""", "old", "ada.x")]
    [InlineData("""{"id": "ada.x", "version": "1.0.0", "file": "x.dll", "editor": "^1.1"}""", "new", "ada.x")]
    [InlineData("""{"id": "ada.x", "version": "1.0.0", "file": "x.dll", "editor": "^2"}""", "new", "ada.x")]
    public void What_is_wrong_with_it_is_said(string manifest, string code, string? detail = null)
    {
        var error = Assert.Throws<PluginException>(() => PluginAbout.Read(Written(manifest)));
        Assert.Equal(code, error.Message);
        Assert.Equal(detail ?? error.Detail, error.Detail);
        Assert.True(Words.Has($"Settings.Plugins.Error.{code}"));
    }

    [Fact]
    public async Task What_is_added_stays_and_a_new_version_takes_its_place()
    {
        var list = Next();
        Assert.Empty(list.All);
        var changes = 0;
        list.Changed += () => changes++;
        var guest = await list.LookAsync(Packed(Written(Good, "one", "Good.dll")));
        Assert.Empty(list.All);
        Assert.Empty(Next().All);
        guest = await Next().LookAsync(Packed(Written(Good, "one", "Good.dll"), withFolder: true));
        list.Add(guest);
        Assert.Equal(1, changes);
        Assert.True(Assert.Single(list.All) is { IsOn: true, Runs: false, Waits: true });
        var began = Assert.Single(Next().Begin());
        Assert.True(File.Exists(Path.Combine(began.Folder, "Good.dll")));

        guest = await list.LookAsync(Packed(Written(Good.Replace("1.2.3", "2.0.0", StringComparison.Ordinal), "two", "Good.dll")));
        list.Add(guest);
        Assert.Equal("2.0.0", Assert.Single(list.All).About.Version);
        Assert.Equal("2.0.0", Assert.Single(Next().All).About.Version);
        Assert.Single(Directory.GetDirectories(Folder));

        list.Turn("ada.good", false);
        Assert.Empty(Next().Begin());
        Assert.False(Assert.Single(Next().All).IsOn);
        list.Remove("ada.good");
        Assert.Empty(list.All);
        Assert.Empty(Directory.GetDirectories(Folder));
    }

    [Fact]
    public async Task What_is_no_plugin_is_not_added()
    {
        async Task Fails(string file, string code)
        {
            Assert.Equal(code, (await Assert.ThrowsAsync<PluginException>(() => Next().LookAsync(file))).Message);
            Assert.Empty(Directory.GetDirectories(Folder));
        }
        var text = Path.Combine(place, "text.zip");
        await File.WriteAllTextAsync(text, "no zip", TestContext.Current.CancellationToken);
        await Fails(text, "none");
        await Fails(Path.Combine(place, "nowhere.zip"), "read");
        await Fails(Packed(Written(Good)), "file");
        var empty = Directory.CreateDirectory(Path.Combine(place, "empty")).FullName;
        await Fails(Packed(empty), "none");
        var outside = Path.Combine(place, "outside.zip");
        using (var zip = ZipFile.Open(outside, ZipArchiveMode.Create))
        {
            await using var entry = await zip.CreateEntry("../../outside.txt").OpenAsync(TestContext.Current.CancellationToken);
            entry.WriteByte(1);
        }
        await Fails(outside, "read");
        Assert.False(File.Exists(Path.Combine(place, "outside.txt")));
    }

    [Fact]
    public void One_that_nobody_can_read_can_be_taken_away()
    {
        Directory.CreateDirectory(Folder);
        Directory.Move(Written("{"), Path.Combine(Folder, "one"));
        var list = Next();
        var entry = Assert.Single(list.All);
        Assert.True(entry is { IsOn: false, Error: not null, Waits: false });
        Assert.Empty(list.Begin());
        list.Remove("one");
        Assert.Empty(Next().All);
    }

    [Fact]
    public void One_that_spoils_the_start_is_off_at_the_next_one()
    {
        Directory.CreateDirectory(Folder);
        Directory.Move(Written(Good), Path.Combine(Folder, "good"));
        Directory.Move(Written(Good.Replace("ada.good", "ada.bad", StringComparison.Ordinal)), Path.Combine(Folder, "bad"));
        var list = Next();
        list.Turn("ada.good", true);
        list.Turn("ada.bad", true);
        Assert.Equal(2, list.Begin().Count);
        Assert.Equal(2, Next().Begin().Count);

        // It was not seen to the end.
        list.Starts("ada.bad");
        var next = Next();
        Assert.Equal("ada.good", Assert.Single(next.Begin()).About.Id);
        Assert.Equal(Words.Get("Settings.Plugins.Fell"), next.All.Single(one => one.About.Id == "ada.bad").Error);
        next.Works();
        Assert.Single(Next().Begin());
        next.Turn("ada.bad", true);
        Assert.Equal(2, Next().Begin().Count);

        // The one that began with it is not there any more.
        File.WriteAllLines(Path.Combine(Folder, $"starting-{int.MaxValue}"), ["ada.bad"]);
        Assert.Single(Next().Begin());
        Assert.Empty(Directory.GetFiles(Folder));
    }

    [Fact]
    public void Two_editors_do_not_disturb_each_other()
    {
        Assert.SkipUnless(File.Exists("/usr/bin/sleep"), "Needs a small program.");
        using var own = Process.GetCurrentProcess();
        var program = Path.Combine(place, own.ProcessName);
        File.Copy("/usr/bin/sleep", program);
        using var other = Process.Start(program, "60");
        try
        {
            Directory.CreateDirectory(Folder);
            Directory.Move(Written(Good), Path.Combine(Folder, "good"));
            var marker = Path.Combine(Folder, $"starting-{other.Id}");
            var asked = Path.Combine(Folder, $"{other.Id}-1.asked");
            File.WriteAllLines(marker, ["ada.good"]);
            Directory.CreateDirectory(asked);
            var list = Next();
            list.Turn("ada.good", true);
            Assert.Single(list.Begin());
            list.Starts("ada.good");
            list.Works();
            Assert.True(File.Exists(marker));
            Assert.True(Directory.Exists(asked));

            // It ended before it could be seen.
            other.Kill();
            other.WaitForExit();
            Assert.Empty(Next().Begin());
            Assert.False(Directory.Exists(asked));
        }
        finally
        {
            other.Kill();
        }
    }

    [Fact]
    public async Task One_that_runs_keeps_its_files_until_the_next_start()
    {
        var list = Next();
        list.Add(await list.LookAsync(Packed(Written(Good, "one", "Good.dll"))));
        list = Next();
        var before = Assert.Single(list.Begin());
        list.Began("ada.good");
        list.Add(await list.LookAsync(Packed(Written(Good.Replace("1.2.3", "2.0.0", StringComparison.Ordinal), "two", "Good.dll"))));
        Assert.True(File.Exists(Path.Combine(before.Folder, "Good.dll")));
        Assert.True(Assert.Single(list.All) is { Runs: true, IsNew: true, Waits: true });
        list.Turn("ada.good", false);
        Assert.True(list.All[0].Waits);
        Assert.Equal("2.0.0", Assert.Single(Next().All).About.Version);
        Assert.Single(Directory.GetDirectories(Folder));
    }

    [Fact]
    public void Of_two_that_are_the_same_the_newer_one_counts()
    {
        Directory.CreateDirectory(Folder);
        Directory.Move(Written(Good), Path.Combine(Folder, "a"));
        Directory.Move(Written(Good.Replace("1.2.3", "1.10.0", StringComparison.Ordinal)), Path.Combine(Folder, "b"));
        Directory.Move(Written(Good.Replace("1.2.3", "1.9.0", StringComparison.Ordinal)), Path.Combine(Folder, "c"));
        Assert.Equal("1.10.0", Assert.Single(Next().All).About.Version);
    }

    [Fact]
    public void Trying_one_does_not_change_the_one_that_is_kept()
    {
        Directory.CreateDirectory(Folder);
        Directory.Move(Written(Good), Path.Combine(Folder, "good"));
        Next().Turn("ada.good", true);
        var trial = Written(Good, "mine");
        var list = new PluginList(Folder, new SettingsService(store)) { Trial = trial };
        Assert.Equal(trial, Assert.Single(list.Begin()).Folder);
        list.Starts("ada.good");
        Assert.Single(Next().Begin());
        list.Turn("ada.good", false);
        Assert.False(list.All[0].IsOn);
        list.Remove("ada.good");
        Assert.Empty(list.All);
        Assert.True(Assert.Single(Next().All).IsOn);
    }

    [Fact]
    public void Somebody_can_try_one_and_start_without_any()
    {
        var folder = Written(Good, "mine", "Good.dll");
        var list = new PluginList(Folder, new SettingsService(store)) { Trial = folder };
        Assert.Equal(folder, Assert.Single(list.Begin()).Folder);
        list.Remove("ada.good");
        Assert.True(File.Exists(Path.Combine(folder, "Good.dll")));
        list = new(Folder, new SettingsService(store)) { Trial = folder, IsOff = true };
        Assert.Empty(list.Begin());
        list = new(Folder, new SettingsService(store)) { Trial = place };
        Assert.Empty(list.Begin());
    }

    [Fact]
    public void A_mistake_is_kept_until_the_next_start()
    {
        Directory.CreateDirectory(Folder);
        Directory.Move(Written(Good), Path.Combine(Folder, "good"));
        var list = Next();
        list.Turn("ada.good", true);
        list.Began("ada.good");
        Assert.False(list.All[0].Waits);
        list.Fail("ada.good", "why");
        Assert.True(list.All[0] is { Runs: false, Error: "why", Waits: false, IsOn: true });
        Assert.Null(Assert.Single(Next().Begin()).Error);
    }
}
