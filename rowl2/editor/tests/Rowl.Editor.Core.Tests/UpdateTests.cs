// SPDX-License-Identifier: FSL-1.1-MIT
using Rowl.Editor.Core.Services;
using Rowl.Editor.Core.ViewModels;
using Xunit;

namespace Rowl.Editor.Core.Tests;

public sealed class UpdateTests : IDisposable
{
    private readonly string folder = Directory.CreateTempSubdirectory("rowl-updates-").FullName;

    private sealed class Store : ITextStore
    {
        public string? Text { get; private set; }

        public string? Read() => Text;

        public void Write(string layout) => Text = layout;
    }

    public void Dispose() => Directory.Delete(folder, true);

    private static UpdatePage Page(EditorUpdates? updates)
    {
        using var settings = new SettingsViewModel(
            new SettingsService(new Store()), () => (false, false), new ActionRegistry(), new LanguageFolder("none"), updates);
        return settings.Pages.OfType<UpdatePage>().Single();
    }

    [Fact]
    public async Task The_licenses_are_read_when_somebody_wants_to_see_them()
    {
        var asked = 0;
        var page = new LicensesPage(() =>
        {
            asked++;
            return new MemoryStream("a\r\n\nb"u8.ToArray());
        });
        Assert.Equal(0, asked);
        await page.ReadAsync();
        await page.ReadAsync();
        Assert.Equal(1, asked);
        Assert.Equal(["a", "", "b"], page.Lines);
        Assert.False(page.IsMissing);

        var none = new LicensesPage(() => null);
        await none.ReadAsync();
        Assert.True(none.IsMissing);
        var broken = new LicensesPage(() => throw new IOException());
        await broken.ReadAsync();
        Assert.True(broken.IsMissing);
    }

    /// <summary>Stands for the program that starts the editor.</summary>
    private string Launcher(string body)
    {
        var file = Path.Combine(folder, "rowl");
        File.WriteAllText(file, "#!/bin/sh\n" + body);
        if (!OperatingSystem.IsWindows())
        {
            File.SetUnixFileMode(file, UnixFileMode.UserRead | UnixFileMode.UserWrite | UnixFileMode.UserExecute);
        }
        return file;
    }

    [Fact]
    public async Task An_editor_without_that_program_says_where_new_versions_come_from()
    {
        var page = Page(null);
        Assert.True(page.IsElsewhere && !page.CanUpdate && page.Notice is null);
        await page.InstallAsync("file");
        Assert.Null(page.Notice);
        new EditorUpdates().Works();
    }

    [Fact]
    public async Task The_answer_is_said_in_words()
    {
        Assert.SkipWhen(OperatingSystem.IsWindows(), "the program is a script");
        File.WriteAllText(Path.Combine(folder, "release.json"), """{"version": "1.2"}""");
        async Task<string?> Said(string answer)
        {
            var launcher = Launcher($"[ \"$1\" = --update ] && [ \"$2\" = 'a b' ] || exit 7\ncat <<'E'\n{answer}\nE\n");
            var page = Page(new EditorUpdates(launcher, folder: folder));
            Assert.Equal("Rowl 1.2", page.Version);
            Assert.True(page.CanUpdate);
            await page.InstallAsync("a b");
            Assert.True(page.CanUpdate);
            return page.Notice;
        }
        Assert.Contains("Rowl 1.3 hazır", await Said("""{"version": "1.3"}"""), StringComparison.Ordinal);
        Assert.Contains("zaten kurulu", await Said("""{"version": null}"""), StringComparison.Ordinal);
        Assert.Contains("imzalamamış", await Said("""{"error": "stranger", "text": "x"}"""), StringComparison.Ordinal);
        Assert.Contains("no room", await Said("""{"error": "write", "text": "no room"}"""), StringComparison.Ordinal);
        Assert.Contains("bozuk", await Said("""{"error": "one of tomorrow"}"""), StringComparison.Ordinal);
        Assert.Contains("yazılamadı", await Said("nothing"), StringComparison.Ordinal);
        var gone = Page(new EditorUpdates(Path.Combine(folder, "gone")));
        await gone.InstallAsync("a b");
        Assert.Contains("yazılamadı", gone.Notice, StringComparison.Ordinal);
    }

    [Fact]
    public void It_says_that_it_works_and_what_did_not()
    {
        var good = Path.Combine(folder, "good");
        var updates = new EditorUpdates("rowl", good, "2.0");
        Assert.False(File.Exists(good));
        updates.Works();
        Assert.True(File.Exists(good));
        Assert.Contains("Rowl 2.0 açılamadı", Page(updates).Notice, StringComparison.Ordinal);
        new EditorUpdates("rowl", Path.Combine(folder, "no", "folder")).Works();
    }
}
