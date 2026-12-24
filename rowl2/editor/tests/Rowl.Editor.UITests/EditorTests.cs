// SPDX-License-Identifier: FSL-1.1-MIT
using System.Diagnostics;
using Avalonia;
using Avalonia.Controls;
using Avalonia.Controls.Primitives;
using Avalonia.Headless;
using Avalonia.Headless.XUnit;
using Avalonia.Input;
using Avalonia.Media;
using Avalonia.Styling;
using Avalonia.Threading;
using Avalonia.VisualTree;
using AvaloniaEdit;
using Rowl.Editor.Core;
using Rowl.Editor.Core.Panels;
using Rowl.Editor.Core.Services;
using Rowl.Editor.Core.ViewModels;
using Rowl.Editor.Desktop;
using Rowl.Editor.UI;
using Rowl.Editor.UI.Panels;
using Rowl.Editor.UI.Settings;
using Rowl.Editor.UI.Theme;
using Rowl.Tests;

[assembly: AvaloniaTestApplication(typeof(Rowl.Editor.UITests.TestApp))]
[assembly: CollectionBehavior(DisableTestParallelization = true)]

namespace Rowl.Editor.UITests;

public static class TestApp
{
    public static AppBuilder BuildAvaloniaApp()
    {
        Words.Language = "tr";
        return AppBuilder.Configure(() => new EditorApp(new TestPlatform())).UseSkia()
            .UseHeadless(new AvaloniaHeadlessPlatformOptions { UseHeadlessDrawing = false });
    }

    internal sealed class TestPlatform : IPlatform
    {
        public ILongTextHost LongText { get; } = new AvaloniaEditHost();

        public ITextStore Layouts { get; } = new Nowhere();

        public ITextStore Settings { get; } = new Nowhere();

        public bool IsTouch => false;

        public IProjectPicker Projects { get; } = new FolderPicker();

        public IEnumerable<IStyle> Styles => AvaloniaEditHost.Styles;
    }

    internal sealed class Nowhere : ITextStore
    {
        public string? Read() => null;

        public void Write(string layout)
        {
        }
    }
}

public sealed class EditorTests : IDisposable
{
    private static EditorApp App => (EditorApp)Application.Current!;

    private readonly GameFolder game = new();
    private readonly ShellViewModel shell;
    private readonly MainWindow window;

    public EditorTests()
    {
        var registry = new PanelRegistry();
        BuiltInPanels.AddTo(registry);
        shell = new ShellViewModel(registry, new TestApp.Nowhere());
        var views = new PanelViewRegistry();
        BuiltInViews.AddTo(views, new AvaloniaEditHost());
        window = new MainWindow(shell, new MainView(shell, views, new TestApp.TestPlatform(), App.Settings, App.Look));
        window.Show();
    }

    public void Dispose()
    {
        window.Close();
        shell.Dispose();
        game.Dispose();
    }

    private static async Task Until(Func<bool> reached, string what)
    {
        for (var watch = Stopwatch.StartNew(); !reached(); await Task.Delay(5))
        {
            Assert.True(watch.Elapsed < TimeSpan.FromSeconds(10), $"never happened: {what}");
        }
    }

    private IEnumerable<T> All<T>()
        where T : Visual => window.GetVisualDescendants().OfType<T>();

    private T Panel<T>(string id) => (T)shell.Panels!.Get(id);

    /// <summary>Opens the game and clicks its only object.</summary>
    private async Task Open()
    {
        Assert.True(await shell.OpenAsync(game.Folder), shell.Notice);
        await Until(() => Panel<ScenesViewModel>(BuiltInPanels.Scenes).Objects.Count == 1, "objects");
        window.UpdateLayout();
        Click(All<ListBox>().Single(list => list.Name == "Objects").GetVisualDescendants().OfType<ListBoxItem>().First());
        await Until(() => All<TextEditor>().Count() == 2, "the lines of the dialogue");
        window.UpdateLayout();
    }

    private void Click(Visual what)
    {
        var middle = what.TranslatePoint(new Point(what.Bounds.Width / 2, what.Bounds.Height / 2), window)!.Value;
        window.MouseDown(middle, MouseButton.Left);
        window.MouseUp(middle, MouseButton.Left);
    }

    /// <summary>What is seen at the place of the scene.</summary>
    private byte[] Seen()
    {
        using var frame = window.CaptureRenderedFrame()!;
        using var file = new MemoryStream();
        var scene = All<CopySceneView>().Single();
        var corner = scene.TranslatePoint(default, window)!.Value;
        var place = new PixelRect((int)corner.X, (int)corner.Y, (int)scene.Bounds.Width, (int)scene.Bounds.Height);
        var bytes = new byte[place.Width * place.Height * 4];
        unsafe
        {
            fixed (byte* start = bytes)
            {
                frame.CopyPixels(place, (nint)start, bytes.Length, place.Width * 4);
            }
        }
        return bytes;
    }

    [AvaloniaFact]
    public void The_empty_editor_opens()
    {
        Assert.Equal("Rowl Editör", window.Title);
        Assert.Contains(All<TextBlock>(), text => text.Text == "Bir proje klasörü aç");
        Assert.NotNull(window.CaptureRenderedFrame());
    }

    [AvaloniaFact]
    public async Task A_line_is_written_and_seen_at_once()
    {
        await Open();
        Assert.Equal("Oyun — Rowl Editör", window.Title);
        await Until(() => Panel<SceneViewModel>(BuiltInPanels.Scene).Drawn > 0, "a picture");
        var before = game.SceneText;
        var first = Seen();
        // The picture is in the middle and not the grey of nothing.
        Assert.True(first.Distinct().Count() > 8);
        var editor = All<TextEditor>().First();
        editor.BringIntoView();
        window.UpdateLayout();
        Click(editor);
        editor.CaretOffset = editor.Text.Length;
        window.KeyTextInput(" Şu kediye bak");
        await Until(() => game.SceneText.Contains("Merhaba. Şu kediye bak", StringComparison.Ordinal), "the file");
        Assert.Equal(before.Replace("Merhaba.", "Merhaba. Şu kediye bak", StringComparison.Ordinal), game.SceneText);
        await Until(() => !Seen().AsSpan().SequenceEqual(first), "another picture");
        window.KeyPressQwerty(PhysicalKey.Z, RawInputModifiers.Control);
        await Until(() => game.SceneText == before, "the old file");
        await Until(() => editor.Text == "Merhaba.", "the old text");
        await Until(() => Seen().AsSpan().SequenceEqual(first), "the old picture");
    }

    [AvaloniaFact]
    public async Task A_click_into_a_half_seen_text_selects_nothing()
    {
        var text = string.Join(' ', Enumerable.Repeat("uzun bir satır", 20));
        game.SceneText = game.SceneText.Replace("Merhaba.", text, StringComparison.Ordinal);
        await Open();
        var editor = All<TextEditor>().First();
        var scroll = editor.FindAncestorOfType<ScrollViewer>()!;
        // Only the upper edge of the text is seen.
        window.Height -= scroll.Bounds.Height - editor.TranslatePoint(default, scroll)!.Value.Y - 12;
        Dispatcher.UIThread.RunJobs();
        var place = editor.TranslatePoint(new Point(40, 8), window)!.Value;
        window.MouseDown(place, MouseButton.Left);
        Dispatcher.UIThread.RunJobs();
        window.MouseMove(place);
        window.MouseUp(place, MouseButton.Left);
        Dispatcher.UIThread.RunJobs();
        window.KeyTextInput("X");
        Assert.Equal(text.Length + 1, editor.Text.Length);
    }

    [AvaloniaFact]
    public async Task Another_layout_keeps_the_controls()
    {
        await Open();
        var (editor, scene) = (All<TextEditor>().First(), All<CopySceneView>().Single());
        await Until(() => Panel<SceneViewModel>(BuiltInPanels.Scene).Drawn > 0, "a picture");
        shell.Layout = shell.Layout.Move(BuiltInPanels.Inspector, BuiltInPanels.Scenes, PanelSide.Below)
            .Move(BuiltInPanels.Scene, BuiltInPanels.Issues, PanelSide.Above);
        window.UpdateLayout();
        Assert.Same(editor, All<TextEditor>().First());
        Assert.Same(scene, All<CopySceneView>().Single());
        // Behind another panel it is not seen, and comes back as it was.
        shell.Layout = shell.Layout.Move(BuiltInPanels.Issues, BuiltInPanels.Inspector, PanelSide.Inside);
        window.UpdateLayout();
        Assert.Empty(All<TextEditor>());
        Click(All<ToggleButton>().Single(tab => tab.Tag as string == BuiltInPanels.Inspector));
        window.UpdateLayout();
        Assert.Same(editor, All<TextEditor>().First());
    }

    [AvaloniaFact]
    public async Task An_edge_is_moved_and_remembered()
    {
        await Open();
        var edge = All<GridSplitter>().First(edge => edge.ResizeDirection == GridResizeDirection.Columns);
        var from = edge.TranslatePoint(new Point(2, 200), window)!.Value;
        window.MouseDown(from, MouseButton.Left);
        window.MouseMove(from + new Point(100, 0));
        window.MouseUp(from + new Point(100, 0), MouseButton.Left);
        var share = ((SplitLayout)shell.Layout).Share;
        Assert.InRange(share, 0.28, 0.32);
    }

    [AvaloniaFact]
    public async Task A_phone_has_all_panels_in_one_box_and_a_larger_screen_its_own_again()
    {
        await shell.OpenAsync(game.Folder);
        var before = shell.Layout;
        window.Width = 360;
        Dispatcher.UIThread.RunJobs();

        Assert.Single(All<ScenesView>());
        Assert.Empty(All<CopySceneView>());
        Click(All<ToggleButton>().Single(tab => tab.Tag as string == BuiltInPanels.Scene));
        window.UpdateLayout();
        Assert.Empty(All<ScenesView>());
        Assert.Single(All<CopySceneView>());
        Assert.Equal(before, shell.Layout);

        window.Width = 1200;
        Dispatcher.UIThread.RunJobs();
        Assert.Single(All<ScenesView>());
        Assert.Single(All<CopySceneView>());
        Assert.Equal(before, shell.Layout);
    }

    [AvaloniaFact]
    public async Task A_project_is_copied_into_the_program_and_out_again()
    {
        var home = Path.Combine(Path.GetTempPath(), $"home-{Guid.NewGuid():N}");
        var away = Path.Combine(home, "away");
        Directory.CreateDirectory(away);
        try
        {
            Directory.CreateDirectory(Path.Combine(game.Folder, ".rowl", "cache"));
            await File.WriteAllTextAsync(Path.Combine(game.Folder, ".rowl", "cache", "picture"), "made again");
            Directory.CreateDirectory(Path.Combine(game.Folder, ".rowl-editor"));
            await File.WriteAllTextAsync(Path.Combine(game.Folder, ".rowl-editor", "notes.json"), "{}");
            using var from = await window.StorageProvider.TryGetFolderFromPathAsync(new Uri(game.Folder));
            using var into = await window.StorageProvider.TryGetFolderFromPathAsync(new Uri(away));

            var first = await FolderCopy.TakeAsync(from!, home);
            var second = await FolderCopy.TakeAsync(from!, home);
            await FolderCopy.GiveAsync(first, into!);
            await FolderCopy.GiveAsync(first, into!);

            Assert.Equal(first + " 2", second);
            var there = Path.Combine(away, Path.GetFileName(first));
            string[] ours = [.. Files(game.Folder).Where(file => !file.StartsWith(Path.Combine(".rowl", "cache"), StringComparison.Ordinal))];
            Assert.Contains(Path.Combine(".rowl-editor", "notes.json"), ours);
            Assert.Equal(ours, Files(first));
            Assert.Equal(ours, Files(there));
            Assert.Equal(ours, Files(there + " 2"));
            Assert.False(Directory.Exists(Path.Combine(first, ".rowl")));
            Assert.All(ours, file => Assert.Equal(
                File.ReadAllBytes(Path.Combine(game.Folder, file)), File.ReadAllBytes(Path.Combine(there, file))));
        }
        finally
        {
            Directory.Delete(home, recursive: true);
        }

        static string[] Files(string folder) =>
            [.. Directory.EnumerateFiles(folder, "*", SearchOption.AllDirectories)
                .Select(file => Path.GetRelativePath(folder, file)).Order(StringComparer.Ordinal)];
    }

    [AvaloniaFact]
    public async Task A_wrong_number_is_told_beside_it()
    {
        await Open();
        var view = All<FieldView>().First(view => view.GetVisualDescendants().OfType<TextBlock>().Any(text => text.Text == "Ölçek"));
        var box = view.GetVisualDescendants().OfType<TextBox>().Single();
        Assert.Equal("1", box.Text);
        box.Text = "büyük";
        await Until(() => view.GetVisualDescendants().OfType<TextBlock>()
            .Any(text => text is { Text: "Bir sayı yaz", IsVisible: true }), "the mistake");
        box.Text = "1,5";
        await Until(() => game.SceneText.Contains("\"scale\": 1.5", StringComparison.Ordinal), "the file");
    }

    private T Named<T>(string name)
        where T : Control => All<T>().Single(control => control.Name == name);

    /// <summary>Keeps a picture of the window for people to look at, if they asked for it.</summary>
    private void Look(string name)
    {
        if (Environment.GetEnvironmentVariable("ROWL_PICTURES") is { Length: > 0 } folder)
        {
            Directory.CreateDirectory(folder);
            window.CaptureRenderedFrame()!.Save(Path.Combine(folder, $"{name}.png"), new Avalonia.Media.Imaging.PngBitmapEncoderOptions());
        }
    }

    [AvaloniaFact]
    public async Task A_color_is_seen_everywhere_at_once()
    {
        await Open();
        Look("editor-dark");
        var panel = () => ((ISolidColorBrush)window.Background!).Color.ToString();
        var before = panel();
        Click(Named<Button>("Settings"));
        window.UpdateLayout();
        await Until(() => All<SettingsView>().Any(), "the settings");
        Look("settings");
        var settings = (SettingsViewModel)All<SettingsView>().Single().DataContext!;
        settings.Page = settings.Pages.OfType<ColorsPage>().Single();
        window.UpdateLayout();
        Look("settings-colors");
        try
        {
            var box = All<ColorBox>().Single(one => one.Label == Words.Get("Color.Window"));
            box.GetVisualDescendants().OfType<TextBox>().Single().Text = "#223344";
            Dispatcher.UIThread.RunJobs();
            Assert.Equal(["Window"], App.Settings.Now.DarkColors.Keys);
            Assert.Equal("#ff223344", panel());
            Click(box.GetVisualDescendants().OfType<Button>().Single());
            window.UpdateLayout();
            Look("settings-picker");
            window.KeyPressQwerty(PhysicalKey.Escape, RawInputModifiers.None);
            App.Settings.Change(now => now with { Theme = ThemeChoice.Light });
            window.UpdateLayout();
            Look("settings-light");
            Assert.NotEqual("#ff223344", panel());
        }
        finally
        {
            App.Settings.Change(_ => new EditorSettings());
        }
        Assert.Equal(before, panel());
        window.KeyPressQwerty(PhysicalKey.Escape, RawInputModifiers.None);
        Assert.Empty(All<SettingsView>());
    }

    private async Task<SettingsViewModel> OpenSettings()
    {
        Click(Named<Button>("Settings"));
        await Until(() => All<SettingsView>().Any(), "the settings");
        window.UpdateLayout();
        return (SettingsViewModel)All<SettingsView>().Single().DataContext!;
    }

    [AvaloniaFact]
    public async Task Everything_grows_with_the_scale_also_what_opens_above()
    {
        var settings = await OpenSettings();
        try
        {
            var small = Seen(Named<Button>("Close"));
            settings.Pages.OfType<AppearancePage>().Single().Scale = new("", 1.5);
            settings.Page = settings.Pages.OfType<ColorsPage>().Single();
            Dispatcher.UIThread.RunJobs();
            window.UpdateLayout();
            Assert.Equal(small * 1.5, Seen(Named<Button>("Close")), 0.5);
            Click(All<ColorBox>().First().GetVisualDescendants().OfType<Button>().Single());
            Dispatcher.UIThread.RunJobs();
            Look("settings-large");
            var plane = PopupParts<ColorPlane>().Single();
            Assert.Equal(plane.Bounds.Width * 1.5, Seen(plane), 0.5);
            App.Settings.Change(now => now with { HighContrast = true, Theme = ThemeChoice.Light, Scale = 1 });
            Dispatcher.UIThread.RunJobs();
            Look("settings-strong");
        }
        finally
        {
            App.Settings.Change(_ => new EditorSettings());
        }
    }

    [AvaloniaFact]
    public async Task A_color_is_chosen_with_the_pointer_and_the_keys()
    {
        var settings = await OpenSettings();
        settings.Page = settings.Pages.OfType<ColorsPage>().Single();
        Dispatcher.UIThread.RunJobs();
        try
        {
            var box = All<ColorBox>().Single(one => one.Label == Words.Get("Color.Panel"));
            Click(box.GetVisualDescendants().OfType<Button>().Single());
            Dispatcher.UIThread.RunJobs();
            var plane = PopupParts<ColorPlane>().Single();
            var top = TopLevel.GetTopLevel(plane)!;
            void Go(Control field, double x, double y)
            {
                var place = field.TranslatePoint(new Point(field.Bounds.Width * x, field.Bounds.Height * y), top)!.Value;
                top.MouseDown(place, MouseButton.Left);
                top.MouseUp(place, MouseButton.Left);
                Dispatcher.UIThread.RunJobs();
            }
            var lines = PopupParts<ColorLine>().ToList();
            Go(lines[0], 1 / 3.0, 0.5);
            Go(plane, 0.999, 0);
            Assert.Equal((0, 255, 0), (box.Color.Red, box.Color.Green, box.Color.Blue));
            Go(plane, 0.5, 0.999);
            Assert.Equal("#000000", box.Color.Hex);
            // Black forgets nothing.
            Go(plane, 0.999, 0);
            Assert.Equal("#00FF00", box.Color.Hex);
            Go(lines[1], 0.5, 0.5);
            Assert.Equal(0.5, box.Color.Solid, 2);
            plane.Focus();
            top.KeyPressQwerty(PhysicalKey.ArrowDown, RawInputModifiers.Shift);
            Assert.InRange(box.Color.Green, 220, 235);
            Assert.Equal(box.Color.ToString(), App.Settings.Now.DarkColors["Panel"]);
        }
        finally
        {
            App.Settings.Change(_ => new EditorSettings());
        }
    }

    [AvaloniaFact]
    public async Task Settings_fill_a_phone()
    {
        (window.MinWidth, window.Width) = (0, 360);
        window.Classes.Add("touch");
        Dispatcher.UIThread.RunJobs();
        var settings = await OpenSettings();
        settings.Page = settings.Pages.OfType<ColorsPage>().Single();
        Dispatcher.UIThread.RunJobs();
        Look("settings-phone");
        Assert.Equal(360, Named<Border>("Box").Bounds.Width);
        Assert.All(All<ColorBox>(), box => Assert.True(box.TranslatePoint(new Point(box.Bounds.Width, 0), window)!.Value.X <= 360));
        Assert.True(Named<Button>("Close").Bounds.Height >= 44);
    }

    /// <summary>How wide something is on the screen.</summary>
    private static double Seen(Visual what)
    {
        var top = TopLevel.GetTopLevel(what)!;
        return what.TranslatePoint(new Point(what.Bounds.Width, 0), top)!.Value.X - what.TranslatePoint(default, top)!.Value.X;
    }

    /// <summary>What is in menus and other things that open above the window.</summary>
    private IEnumerable<T> PopupParts<T>()
        where T : Visual => All<Button>().Select(button => button.Flyout).OfType<Flyout>().Where(flyout => flyout.IsOpen)
            .SelectMany(flyout => ((Visual)flyout.Content!).GetVisualDescendants().OfType<T>());
}
