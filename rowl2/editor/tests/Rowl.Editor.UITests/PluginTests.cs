// SPDX-License-Identifier: FSL-1.1-MIT
using System.Diagnostics;
using System.IO.Compression;
using System.Text.Json.Nodes;
using Avalonia;
using Avalonia.Controls;
using Avalonia.Headless;
using Avalonia.Headless.XUnit;
using Avalonia.Input;
using Avalonia.VisualTree;
using Rowl.Editor.Core;
using Rowl.Editor.Core.Commands;
using Rowl.Editor.Core.Panels;
using Rowl.Editor.Core.Services;
using Rowl.Editor.Core.ViewModels;
using Rowl.Editor.Desktop;
using Rowl.Editor.UI;
using Rowl.Editor.UI.Panels;
using Rowl.Editor.UI.Plugins;
using Rowl.Editor.UI.Settings;
using Rowl.Tests;

namespace Rowl.Editor.UITests;

/// <summary>Plugins of others, good ones and bad ones, in the real editor.</summary>
public sealed class PluginTests : IDisposable
{
    private const string Words1 = "rowl-samples.word-count";

    private static EditorApp App => (EditorApp)Application.Current!;

    private readonly GameFolder game = new();
    private readonly string place = Directory.CreateTempSubdirectory("rowl-plugins-").FullName;
    private readonly SettingsService settings = new(new TestApp.Nowhere());
    private ShellViewModel shell = null!;
    private MainWindow? window;

    private string Folder => Path.Combine(place, "plugins");

    public void Dispose()
    {
        window?.Close();
        shell?.Dispose();
        game.Dispose();
        Directory.Delete(place, recursive: true);
    }

    /// <summary>Where the build put a plugin.</summary>
    private static string Built(string name) => Path.GetFullPath(Path.Combine(
        AppContext.BaseDirectory, "../../../../../plugins", name, "bin", Path.GetFileName(Path.GetDirectoryName(AppContext.BaseDirectory.TrimEnd('/', '\\')))!, "net10.0"));

    private string Unpacked(string name)
    {
        var to = Directory.CreateDirectory(Path.Combine(place, name)).FullName;
        foreach (var file in Directory.GetFiles(Built(name)))
        {
            File.Copy(file, Path.Combine(to, Path.GetFileName(file)));
        }
        return to;
    }

    private string Packed(string folder, string name)
    {
        var file = Path.Combine(place, name);
        ZipFile.CreateFromDirectory(folder, file);
        return file;
    }

    /// <summary>One of the plugins that do something wrong.</summary>
    private void AddBad(string kind)
    {
        var from = Path.Combine(place, "Misbehaving");
        from = Directory.Exists(from) ? from : Unpacked("Misbehaving");
        var to = Directory.CreateDirectory(Path.Combine(Folder, kind)).FullName;
        File.Copy(Path.Combine(from, "Misbehaving.dll"), Path.Combine(to, "Misbehaving.dll"));
        var about = new JsonObject
        {
            ["id"] = $"bad.{kind.ToLowerInvariant()}",
            ["version"] = "1.0.0",
            ["editor"] = "^1",
            ["file"] = "Misbehaving.dll",
            ["class"] = kind,
            ["name"] = kind,
        };
        File.WriteAllText(Path.Combine(to, PluginAbout.FileName), about.ToJsonString());
        settings.Change(now => now with { Plugins = [.. now.Plugins, $"bad.{kind.ToLowerInvariant()}"] });
    }

    /// <summary>The editor as it is after a start with these plugins.</summary>
    private PluginList Start(string? trial = null)
    {
        ProjectSession.IsSilent = true;
        App.Settings.Change(now => now with { HidesHints = true });
        var list = new PluginList(Folder, settings) { Trial = trial };
        var room = new PluginRoom(list, Path.Combine(place, "data"));
        var registry = new PanelRegistry();
        BuiltInPanels.AddTo(registry);
        var views = new PanelViewRegistry();
        BuiltInViews.AddTo(views, new AvaloniaEditHost());
        room.Start(registry, views);
        shell = new ShellViewModel(registry, new TestApp.Nowhere()) { Commands = room.Commands };
        room.Told += shell.Tell;
        window = new MainWindow(shell, new MainView(
            shell, views, new TestApp.TestPlatform(), App.Settings, App.Look, new LanguageFolder(Path.Combine(place, "languages")), list));
        window.Show();
        list.Works();
        return list;
    }

    private async Task OpenPanel(string id)
    {
        if (shell.Panels is null)
        {
            Assert.True(await shell.OpenAsync(game.Folder), shell.Notice);
        }
        shell.Arrange(desk => desk.Open(id, shell.Room));
        window!.UpdateLayout();
        window.CaptureRenderedFrame()?.Dispose();
    }

    private IEnumerable<T> All<T>()
        where T : Visual => window!.GetVisualDescendants().OfType<T>();

    private bool Reads(string text) => All<TextBlock>().Any(one => one.IsEffectivelyVisible && one.Text?.Contains(text, StringComparison.Ordinal) == true);

    private async Task Until(Func<bool> reached, string what)
    {
        for (var watch = Stopwatch.StartNew(); !reached(); await Task.Delay(5))
        {
            Assert.True(watch.Elapsed < TimeSpan.FromSeconds(10), $"never happened: {what}; {shell.Notice}");
        }
    }

    private void Click(Visual what)
    {
        window!.UpdateLayout();
        var middle = what.TranslatePoint(new Point(what.Bounds.Width / 2, what.Bounds.Height / 2), window)!.Value;
        window.MouseDown(middle, MouseButton.Left);
        window.MouseUp(middle, MouseButton.Left);
    }

    private void Keep(string name)
    {
        using var frame = window!.CaptureRenderedFrame();
        if (Environment.GetEnvironmentVariable("ROWL_PICTURES") is { Length: > 0 } folder)
        {
            frame!.Save(Path.Combine(folder, $"{name}.png"), new Avalonia.Media.Imaging.PngBitmapEncoderOptions());
        }
    }

    [AvaloniaFact]
    public async Task A_plugin_has_a_panel_and_a_command()
    {
        var list = Start(Unpacked("WordCount"));
        Assert.True(Assert.Single(list.All) is { Runs: true, Error: null }, list.All[0].Error);
        Assert.Contains(shell.Registry.All, one => one.Id == $"{Words1}.words" && one.Title == "Kelime sayacı");
        await OpenPanel($"{Words1}.words");
        ListBox List() => All<ListBox>().Single(one => Avalonia.Automation.AutomationProperties.GetName(one) == "Sahneler");
        await Until(() => List().ItemCount > 0, "the scenes");
        Keep("plugin");
        var before = All<TextBlock>().First(one => one.Text?.Contains(" kelime, yaklaşık", StringComparison.Ordinal) == true).Text!;

        // It counts again when the author writes, and again when that is taken back.
        var scene = (string)((ListBoxItem)List().Items[0]!).Tag!;
        await shell.Services!.Commands.DispatchAsync(new EngineCommand(new JsonObject
        {
            ["do"] = "set",
            ["target"] = scene,
            ["path"] = "/title",
            ["value"] = "Orman",
        }));
        await Until(() => Reads("Orman"), "the new title");
        await shell.Services.Commands.UndoAsync();
        await Until(() => !((ListBoxItem)List().Items[0]!).Content!.ToString()!.Contains("Orman", StringComparison.Ordinal), "the old title");

        Assert.True(shell.Actions.Find($"{Words1}.tell").TryRun());
        await Until(() => shell.Notice?.StartsWith("Kelime sayacı: ", StringComparison.Ordinal) == true, "what the command says");
        Assert.EndsWith(before, shell.Notice, StringComparison.Ordinal);
    }

    [AvaloniaFact]
    public async Task What_a_plugin_does_wrong_does_not_end_the_editor()
    {
        AddBad("AtStart");
        AddBad("InPanel");
        AddBad("WhenUsed");
        var list = Start();
        PluginEntry Entry(string kind) => list.All.Single(one => one.About.Title == kind);
        Assert.Equal((false, "InvalidOperationException: not today"), (Entry("AtStart").Runs, Entry("AtStart").Error));
        Assert.Null(shell.Registry.Find("bad.atstart.never"));
        Assert.True(Entry("InPanel").Runs && Entry("WhenUsed").Runs);

        // Without a name it is called as its plugin, and keys of the editor stay with it.
        Assert.Equal("InPanel", shell.Registry.Find("bad.inpanel.bad")!.Title);
        Assert.Equal("Ctrl+Alt+Shift+B", shell.Actions.KeysOf(shell.Actions.Find("bad.inpanel.bad")));
        Assert.False(shell.Actions.Find("bad.inpanel.bad").TryRun());
        Assert.True(await shell.OpenAsync(game.Folder), shell.Notice);
        foreach (var (command, why) in new[] { ("bad", "no command"), ("late", "too late") })
        {
            Assert.True(shell.Actions.Find($"bad.inpanel.{command}").TryRun());
            await Until(() => shell.Notice == $"InPanel: {why}", why);
        }
        await OpenPanel("bad.inpanel.bad");
        await Until(() => Reads("InvalidOperationException: no panel"), "why there is no panel");
        Assert.False(shell.Actions.Find("bad.inpanel.bad").TryRun());

        Assert.True(shell.Actions.Find("bad.whenused.fine").TryRun());
        await Until(() => shell.Notice == "WhenUsed: fine", "what works");
        await OpenPanel("bad.whenused.click");
        Click(All<Button>().Single(one => one.Content is "Break"));
        await Until(() => Entry("WhenUsed").Error is not null, "the mistake after the click");
        await Until(() => Reads("InvalidOperationException: clicked"), "why the panel is gone");
        Keep("plugin-stopped");
        Assert.False(shell.Actions.Find("bad.whenused.fine").TryRun());
        // The editor itself is as it was.
        Assert.True(shell.Actions.Find("settings").TryRun());
        await Until(() => All<SettingsView>().Any(), "the settings");
    }

    [AvaloniaFact]
    public async Task A_panel_without_a_size_is_taken_away()
    {
        AddBad("WhenUsed");
        var list = Start();
        await OpenPanel("bad.whenused.size");
        await Until(() => Reads("InvalidOperationException: no size"), "why the panel is gone");
        Assert.NotNull(list.All[0].Error);
        await OpenPanel(BuiltInPanels.Issues);
        Assert.Single(All<IssuesView>());
    }

    [AvaloniaFact]
    public async Task Somebody_adds_a_plugin_only_when_they_trust_it()
    {
        var file = Packed(Unpacked("WordCount"), "a.rowlplugin");
        var list = Start();
        Assert.True(shell.Actions.Find("settings").TryRun());
        await Until(() => All<SettingsView>().Any(), "the settings");
        var model = (SettingsViewModel)All<SettingsView>().Single().DataContext!;
        var page = model.Pages.OfType<PluginsPage>().Single();
        model.Page = page;
        window!.UpdateLayout();
        Assert.True(Reads(Words.Get("Settings.Plugins.Empty")));
        Button Of(string word) => All<Button>().Single(one => one.Content as string == Words.Get(word));

        await page.LookAsync(file);
        window.UpdateLayout();
        Assert.True(Reads("Kelime sayacı · 1.0.0 · Rowl") && Reads(Words.Get("Settings.Plugins.Trust")));
        Assert.Empty(settings.Now.Plugins);
        Keep("plugin-ask");
        Click(Of("Settings.Plugins.Refuse"));
        Assert.Null(page.Guest);
        Assert.Empty(Directory.GetDirectories(Folder));

        await page.LookAsync(file);
        Click(Of("Settings.Plugins.Accept"));
        window.UpdateLayout();
        Assert.True(Reads(Words.Get("Settings.Plugins.Begins")));
        Assert.Equal([Words1], settings.Now.Plugins);
        Keep("plugin-page");

        // Off and on again, and then away.
        var row = Assert.Single(page.Rows);
        Click(All<Avalonia.Controls.Primitives.ToggleButton>().Single(one => Avalonia.Automation.AutomationProperties.GetName(one) == "Kelime sayacı"));
        Assert.False(row.IsOn);
        Assert.Empty(settings.Now.Plugins);
        row.IsOn = true;
        Assert.True(Assert.Single(new PluginList(Folder, settings).Begin()).IsOn);
        Click(All<Button>().Single(one => Avalonia.Automation.AutomationProperties.GetName(one) == row.RemoveName));
        Assert.True(page.IsEmpty);
        Assert.Empty(Directory.GetDirectories(Folder));
        Assert.Empty(list.All);
    }
}
