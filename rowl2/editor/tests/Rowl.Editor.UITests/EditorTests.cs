// SPDX-License-Identifier: FSL-1.1-MIT
using System.Diagnostics;
using System.Text.Json.Nodes;
using Avalonia;
using Avalonia.Controls;
using Avalonia.Controls.Primitives;
using Avalonia.Headless;
using Avalonia.Headless.XUnit;
using Avalonia.Input;
using Avalonia.Layout;
using Avalonia.Media;
using Avalonia.Platform.Storage;
using Avalonia.Styling;
using Avalonia.Threading;
using Avalonia.VisualTree;
using AvaloniaEdit;
using Rowl.Editor.Core;
using Rowl.Editor.Core.Flow;
using Rowl.Editor.Core.Commands;
using Rowl.Editor.Core.Models;
using Rowl.Editor.Core.Motion;
using Rowl.Editor.Core.Exporting;
using Rowl.Editor.Core.Panels;
using Rowl.Editor.Core.Script;
using Rowl.Editor.Core.Services;
using Rowl.Editor.Core.Stage;
using Rowl.Editor.Core.Theme;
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

        public LanguageFolder Languages { get; } = new(Path.Combine(Path.GetTempPath(), "no-languages"));

        public bool IsTouch => false;

        public IProjectPicker Projects { get; } = new FolderPicker(Path.Combine(Path.GetTempPath(), "no-projects"));

        public string Own { get; } = Path.Combine(Path.GetTempPath(), "no-editor");

        public string Players { get; } = Path.Combine(Path.GetTempPath(), "no-players");

        public Stream Notices() => new MemoryStream(System.Text.Encoding.UTF8.GetBytes(
            string.Join('\n', Enumerable.Range(1, 20_000).Select(line => line % 9 == 0 ? "" : $"{line}. Permission is hereby granted, free of charge, to any person obtaining a copy of this software and associated documentation files"))));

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
    private readonly string place = Directory.CreateTempSubdirectory("rowl-home-").FullName;
    private readonly ProjectShelf shelf;
    private readonly ShellViewModel shell;
    private readonly MainWindow window;
    private readonly LanguageFolder languages = new(Path.Combine(Path.GetTempPath(), $"languages-{Guid.NewGuid():N}"));

    public EditorTests()
    {
        ProjectSession.IsSilent = true;
        App.Settings.Change(now => now with { HidesHints = true });
        var registry = new PanelRegistry();
        BuiltInPanels.AddTo(registry);
        shelf = new ProjectShelf(Path.Combine(place, "Rowl"), Path.Combine(place, "own")) { Draw = Pictures.Save };
        var places = new ExportPlaces(Path.Combine(place, "players"), Path.Combine(place, "own", "keys", "author.key"), Path.Combine(place, "Rowl", "Oyunlar"));
        shell = new ShellViewModel(registry, new TestApp.Nowhere()) { Shelf = shelf, Places = places };
        var views = new PanelViewRegistry();
        BuiltInViews.AddTo(views, new AvaloniaEditHost());
        window = new MainWindow(shell, new MainView(shell, views, new TestApp.TestPlatform(), App.Settings, App.Look, languages));
        window.Show();
    }

    public void Dispose()
    {
        window.Close();
        shell.Dispose();
        game.Dispose();
        Directory.Delete(place, recursive: true);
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

    private T Named<T>()
        where T : Visual => All<T>().Single();

    /// <summary>The tab of a panel.</summary>
    private Button Tab(string panel) => All<Button>().Single(button =>
        button.Classes.Contains("tab") && Avalonia.Automation.AutomationProperties.GetName(button) == Words.Get(shell.Registry.Find(panel)!.TitleKey));

    private T Panel<T>(string id) => (T)shell.Panels!.Get(id);

    private List<ListBoxItem> RowsOf(string panel) =>
        [.. All<TreePanel>().Single(tree => tree.DataContext == shell.Panels!.Get(panel)).GetVisualDescendants().OfType<ListBoxItem>().OrderBy(row => row.Bounds.Y)];

    /// <summary>Opens the game where all panels are seen, and clicks its only object.</summary>
    private async Task Open()
    {
        Assert.True(await shell.OpenAsync(game.Folder), shell.Notice);
        Assert.True(shell.Actions.Find("workspace-3").TryRun());
        await Until(() => Panel<ObjectsViewModel>(BuiltInPanels.Objects).Rows.Count == 1, "objects");
        window.UpdateLayout();
        Click(RowsOf(BuiltInPanels.Objects)[0]);
        await Until(() => All<TextEditor>().Count() == 2, "the lines of the dialogue");
        window.UpdateLayout();
    }

    private void Click(Visual what)
    {
        var middle = what.TranslatePoint(new Point(what.Bounds.Width / 2, what.Bounds.Height / 2), window)!.Value;
        window.MouseDown(middle, MouseButton.Left);
        window.MouseUp(middle, MouseButton.Left);
    }

    private static MenuFlyoutPresenter? lastMenu;

    /// <summary>Opens the menu of a button and takes what has this name.</summary>
    private void Pick(Button from, string name)
    {
        using var seen = Control.LoadedEvent.AddClassHandler<MenuFlyoutPresenter>((menu, _) => lastMenu = menu);
        lastMenu = null;
        Click(from);
        Dispatcher.UIThread.RunJobs();
        Assert.NotNull(lastMenu);
        var item = lastMenu.Items.OfType<MenuItem>().Single(item => (string?)item.Header == name);
        item.RaiseEvent(new Avalonia.Interactivity.RoutedEventArgs(MenuItem.ClickEvent));
        lastMenu.Close();
        Dispatcher.UIThread.RunJobs();
        window.UpdateLayout();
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
        Assert.Contains(All<TextBlock>(), text => text.Text == Words.Get("Home.EmptyTitle"));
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
        shell.Arrange(desk => desk.Move(BuiltInPanels.Inspector, BuiltInPanels.Scenes, PanelSide.Below)
            .Move(BuiltInPanels.Scene, BuiltInPanels.Issues, PanelSide.Above));
        window.UpdateLayout();
        Assert.Same(editor, All<TextEditor>().First());
        Assert.Same(scene, All<CopySceneView>().Single());
        // Behind another panel it is not seen, and comes back as it was.
        shell.Arrange(desk => desk.Move(BuiltInPanels.Issues, BuiltInPanels.Inspector, PanelSide.Inside));
        window.UpdateLayout();
        Assert.Empty(All<TextEditor>());
        Click(Tab(BuiltInPanels.Inspector));
        window.UpdateLayout();
        Assert.Same(editor, All<TextEditor>().First());
    }

    [AvaloniaFact]
    public async Task An_edge_is_moved_and_remembered()
    {
        await Open();
        var from = Named<DeskView>().TranslatePoint(new Point(((SplitLayout)shell.Desk.Now.Tiles!).Share * Named<DeskView>().Bounds.Width, 200), window)!.Value;
        window.MouseDown(from, MouseButton.Left);
        window.MouseMove(from + new Point(100, 0));
        window.MouseUp(from + new Point(100, 0), MouseButton.Left);
        var share = ((SplitLayout)shell.Desk.Now.Tiles!).Share;
        Assert.InRange(share, 0.28, 0.32);
    }

    [AvaloniaFact]
    public async Task A_phone_has_all_panels_in_one_box_and_a_larger_screen_its_own_again()
    {
        await shell.OpenAsync(game.Folder);
        Assert.True(shell.Actions.Find("workspace-3").TryRun());
        var before = shell.Desk.Now.Tiles;
        window.Width = 360;
        Dispatcher.UIThread.RunJobs();

        // What the workspace is there for comes first, and one button leads to the others.
        Assert.Single(All<CopySceneView>());
        Assert.Empty(All<TreePanel>());
        Assert.DoesNotContain(All<PanelTab>(), tab => tab.IsEffectivelyVisible);
        Look("phone-tabs");
        Pick(Assert.Single(All<BoxView>()).Chooser, Words.Get("Panel.Scenes"));
        Assert.Single(All<TreePanel>());
        Assert.Empty(All<CopySceneView>());
        Assert.Equal(before, shell.Desk.Now.Tiles);

        // Who takes a scene there wants to see it.
        Click(All<TreePanel>().Single().GetVisualDescendants().OfType<ListBoxItem>().Last());
        Dispatcher.UIThread.RunJobs();
        window.UpdateLayout();
        Assert.Single(All<CopySceneView>());

        // One row above, and nothing beyond the edges.
        var tools = Named<ToolRow>("Tools");
        Assert.Equal(tools.Bounds.Width, Named<Button>("More").Bounds.Right, 1);
        Assert.InRange(tools.Bounds.Height, 0, 48);
        Assert.All(tools.Children.Where(one => one.IsVisible), one => Assert.InRange(one.Bounds.Right, 0, tools.Bounds.Width + 1));
        Assert.False(Named<WorkspaceBar>("Workspaces").IsEffectivelyVisible);
        Assert.False(Named<Button>("Settings").IsEffectivelyVisible);

        // The workspaces are below; those without a place of their own are in a list.
        var places = Named<PhoneBar>("Places");
        Assert.True(places.TranslatePoint(default, window)!.Value.Y > window.Height - 80);
        var buttons = places.GetVisualDescendants().OfType<Button>().Where(one => one.Classes.Contains("place")).ToList();
        Assert.Equal(4, buttons.Count);
        Click(buttons[0]);
        Assert.Equal("write", shell.Desk.Current);
        Assert.Contains("front", buttons[0].Classes);
        Pick(buttons[3], Words.Get("Workspace.sound"));
        Assert.Equal("sound", shell.Desk.Current);
        Assert.Contains("front", buttons[3].Classes);
        Assert.Equal(Words.Get("Workspace.sound"), Avalonia.Automation.AutomationProperties.GetName(buttons[3]));
        Look("phone-places");
        var count = shell.Desk.Workspaces.Count;
        Pick(buttons[3], Words.Get("Workspace.New"));
        Assert.Equal(count + 1, shell.Desk.Workspaces.Count);
        Pick(buttons[3], Words.Get("Workspace.RemoveThis", WorkspaceBar.NameOf(shell.Desk.Now)));
        Assert.Equal(count, shell.Desk.Workspaces.Count);

        // A phone that lies has them beside the panels.
        (window.Width, window.Height) = (800, 380);
        Dispatcher.UIThread.RunJobs();
        Click(buttons[2]);
        Assert.Single(All<BoxView>());
        Assert.InRange(places.Bounds.Right, 1, 110);
        Look("phone-lying");
        (window.Width, window.Height) = (1200, 800);
        Dispatcher.UIThread.RunJobs();
        Assert.False(places.IsVisible);

        window.Width = 1200;
        Dispatcher.UIThread.RunJobs();
        Assert.Equal(2, All<TreePanel>().Count());
        Assert.Single(All<CopySceneView>());
        Assert.Equal(before, shell.Desk.Now.Tiles);
    }

    [AvaloniaFact]
    public async Task A_tablet_has_room_for_fingers()
    {
        window.Classes.Add("touch");
        Assert.True(await shell.OpenAsync(ProjectShelf.Make(Template.All.Single(one => one.Id == "choice"), "Fener", shelf.Home)));
        foreach (var (width, height, name) in new[] { (820, 1180, "upright"), (1180, 820, "lying") })
        {
            (window.Width, window.Height) = (width, height);
            foreach (var workspace in new[] { "write", "scene" })
            {
                shell.Arrange(desk => desk.GoTo(workspace));
                window.UpdateLayout();
                Dispatcher.UIThread.RunJobs();
                await Task.Delay(300);
                Dispatcher.UIThread.RunJobs();
                window.UpdateLayout();
                Look($"tablet-{name}-{workspace}");
                Assert.False(Named<PhoneBar>("Places").IsVisible);
                // What the workspace is there for is never narrower than a phone.
                Assert.InRange(All<BoxView>().Single(box => box.Front == BuiltInPanels.MainOf(shell.Desk.Now)).Bounds.Width, 370, width);
            }
        }
    }

    [AvaloniaFact]
    public async Task Files_can_be_chosen_where_nothing_can_be_dropped()
    {
        window.Classes.Add("touch");
        (window.Width, window.Height) = (360, 760);
        Assert.True(await shell.OpenAsync(ProjectShelf.Make(Template.All.Single(one => one.Id == "empty"), "Fener", shelf.Home)));
        foreach (var panel in new[] { BuiltInPanels.Sounds, BuiltInPanels.Characters })
        {
            shell.Arrange(desk => desk.Open(panel, shell.Room));
            await Until(() =>
            {
                Dispatcher.UIThread.RunJobs();
                window.UpdateLayout();
                return All<Button>().Any(one => one.IsEffectivelyVisible && one.Content as string == Core.Words.Get("Assets.Pick"));
            }, panel);
            Look($"choose-{panel}");
        }
        shell.Arrange(desk => desk.Open(BuiltInPanels.Export, shell.Room));
        List<ToggleButton> targets = [];
        await Until(() =>
        {
            Dispatcher.UIThread.RunJobs();
            window.UpdateLayout();
            targets = [.. All<ToggleButton>().Where(one => one.Classes.Contains("option") && one.IsEffectivelyVisible)];
            return targets.Count > 0;
        }, "what it can be made for");
        // All that is said about them can be read.
        Assert.All(targets, one => Assert.All(one.GetVisualDescendants().OfType<TextBlock>(), text =>
            Assert.InRange(text.TranslatePoint(new Point(0, text.Bounds.Height), one)!.Value.Y, 0, one.Bounds.Height)));
        Look("export-touch");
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

    /// <summary>Takes something with the pointer and lets go of it elsewhere.</summary>
    private void Drag(Point from, Point to, RawInputModifiers held = RawInputModifiers.None, MouseButton button = MouseButton.Left)
    {
        var pressed = held | (button == MouseButton.Left ? RawInputModifiers.LeftMouseButton : RawInputModifiers.RightMouseButton);
        window.MouseMove(from, held);
        window.MouseDown(from, button, held);
        window.MouseMove(from + ((to - from) / 2), pressed);
        window.MouseMove(to, pressed);
        Look($"drag-{++dragged}");
        window.MouseUp(to, button, held);
        window.UpdateLayout();
    }

    private int dragged;

    private Point Middle(Visual what) => what.TranslatePoint(new Point(what.Bounds.Width / 2, what.Bounds.Height / 2), window)!.Value;

    /// <summary>A place in the room of all panels, in parts of it.</summary>
    private Point In(double x, double y)
    {
        var desk = Named<DeskView>();
        return desk.TranslatePoint(new Point(desk.Bounds.Width * x, desk.Bounds.Height * y), window)!.Value;
    }

    [AvaloniaFact]
    public async Task Panels_are_taken_with_the_pointer()
    {
        await Open();
        Workspace Now() => shell.Desk.Now;
        string Order() => string.Join(' ', Now().Panels.Select(panel => panel["rowl.".Length..]));
        Look("desk");
        // Beside another one, into the box of another one, and to the outermost edge.
        Drag(Middle(Tab(BuiltInPanels.Issues)), In(0.45, 0.95));
        Assert.Equal("scenes objects scene game assets issues inspector", Order());
        Assert.Equal(BuiltInPanels.Issues, Now().Focus);
        Drag(Middle(Tab(BuiltInPanels.Issues)), Middle(Tab(BuiltInPanels.Scenes)) - new Point(30, 0));
        Assert.Equal([BuiltInPanels.Issues, BuiltInPanels.Scenes], Now().Tiles!.BoxOf(BuiltInPanels.Scenes)!.Tabs);
        Drag(Middle(Tab(BuiltInPanels.Issues)), In(0.5, 0.999));
        Assert.Equal("scenes objects scene game assets inspector issues", Order());
        Assert.True(((SplitLayout)Now().Tiles!).Stacked);

        // With Shift above the others, where it is moved, made larger, and brought back.
        Drag(Middle(Tab(BuiltInPanels.Issues)), In(0.5, 0.4), RawInputModifiers.Shift);
        var loose = Now().Loose.Single();
        Drag(Middle(Tab(BuiltInPanels.Issues)), Middle(Tab(BuiltInPanels.Issues)) + new Point(-100, 50));
        Assert.Equal(loose.Area.X - 100, Now().Loose.Single().Area.X, 3);
        Assert.Equal(loose.Area.Y + 50, Now().Loose.Single().Area.Y, 3);
        loose = Now().Loose.Single();
        var corner = Named<DeskView>().TranslatePoint(new Point(loose.Area.Right - 2, loose.Area.Bottom - 2), window)!.Value;
        Drag(corner, corner + new Point(40, 30));
        Assert.Equal(loose.Area.Width + 40, Now().Loose.Single().Area.Width, 3);
        Assert.Equal(loose.Area.Height + 30, Now().Loose.Single().Area.Height, 3);
        Look("desk-loose");

        // Escape brings back where it was.
        var before = shell.Desk;
        window.MouseDown(Middle(Tab(BuiltInPanels.Issues)), MouseButton.Left);
        window.MouseMove(In(0.1, 0.1), RawInputModifiers.LeftMouseButton);
        window.KeyPressQwerty(PhysicalKey.Escape, RawInputModifiers.None);
        window.MouseUp(In(0.1, 0.1), MouseButton.Left);
        Assert.Equal(before.Save(), shell.Desk.Save());

        // To another workspace, over its name.
        Drag(Middle(Tab(BuiltInPanels.Scene)), Middle(All<Button>().Single(button => button.Tag as string == "write")));
        Assert.False(Now().Has(BuiltInPanels.Scene));

        // Anywhere in a panel with Alt, and the edges with the other button.
        Drag(In(0.9, 0.8), In(0.001, 0.8), RawInputModifiers.Alt);
        Assert.Equal(BuiltInPanels.Inspector, Now().Tiles!.Panels.First());
        var share = ((SplitLayout)Now().Tiles!).Share;
        Drag(In(0.1, 0.9), In(0.2, 0.9), RawInputModifiers.Alt, MouseButton.Right);
        Assert.Equal(share + 0.1, ((SplitLayout)Now().Tiles!).Share, 2);
    }

    [AvaloniaFact]
    public async Task Panels_are_moved_and_closed_with_keys_while_somebody_writes()
    {
        await Open();
        Workspace Now() => shell.Desk.Now;
        var editor = All<TextEditor>().First();
        editor.BringIntoView();
        window.UpdateLayout();
        Click(editor);
        Assert.Equal(BuiltInPanels.Inspector, Now().Focus);
        window.KeyPressQwerty(PhysicalKey.F, RawInputModifiers.Alt);
        window.UpdateLayout();
        Assert.Empty(All<CopySceneView>());
        Look("desk-full");
        window.KeyPressQwerty(PhysicalKey.Escape, RawInputModifiers.None);
        window.UpdateLayout();
        Assert.Null(Now().Full);
        // Avalonia takes Alt+Left for a way back, too. Right after Escape only the press of Alt itself, which every
        // keyboard sends, tells it from the button of a phone.
        window.KeyPressQwerty(PhysicalKey.AltLeft, RawInputModifiers.Alt);
        window.KeyPressQwerty(PhysicalKey.ArrowLeft, RawInputModifiers.Alt);
        Assert.Equal(BuiltInPanels.Scene, Now().Focus);
        Assert.False(editor.IsKeyboardFocusWithin);
        window.KeyPressQwerty(PhysicalKey.ArrowRight, RawInputModifiers.Alt);
        Assert.True(editor.IsKeyboardFocusWithin);
        window.KeyPressQwerty(PhysicalKey.Digit1, RawInputModifiers.Alt | RawInputModifiers.Shift);
        window.UpdateLayout();
        Assert.False(Now().Has(BuiltInPanels.Inspector));
        window.KeyPressQwerty(PhysicalKey.Digit1, RawInputModifiers.Alt);
        window.UpdateLayout();
        Assert.Same(editor, All<TextEditor>().First());
        while (Now().Focus is not null)
        {
            window.KeyPressQwerty(PhysicalKey.Q, RawInputModifiers.Alt);
        }
        window.UpdateLayout();
        Look("desk-empty");
        Click(All<Button>().First(button => button is { Content: StackPanel { Children: [Icon, TextBlock { Text: "Denetçi" }] } }));
        window.UpdateLayout();
        Assert.Same(editor, All<TextEditor>().First());
        Assert.Equal("Merhaba.", editor.Text);
    }

    [AvaloniaFact]
    public async Task A_panel_has_a_window_of_its_own_until_that_is_closed()
    {
        await Open();
        var scene = Named<CopySceneView>();
        shell.Arrange(desk => desk.SetApart(BuiltInPanels.Scene, new Area(0, 0, 600, 400)));
        window.UpdateLayout();
        Assert.Empty(All<CopySceneView>());
        var own = (Window)TopLevel.GetTopLevel(scene)!;
        Assert.NotSame(window, own);
        Assert.Equal((600.0, 400.0), (own.Width, own.Height));
        own.Width = 700;
        await Until(() => shell.Desk.Apart.Single().Area.Width == 700, "the new size");
        own.Close();
        window.UpdateLayout();
        Assert.Same(scene, Named<CopySceneView>());
        Assert.True(shell.Desk.Now.Has(BuiltInPanels.Scene));
    }

    /// <summary>What somebody does who has never seen the editor.</summary>
    [AvaloniaFact]
    public async Task An_empty_editor_becomes_a_game()
    {
        window.UpdateLayout();
        Look("home-empty");
        Click(All<Button>().Single(one => one.Name == "FirstGame"));
        await Until(() => window.FocusManager!.GetFocusedElement() is TextBox { Name: "NewName" }, "the box for the name");
        window.UpdateLayout();
        var choices = All<ItemsControl>().Single(list => list.Name == "Templates").GetVisualDescendants().OfType<Button>().ToList();
        Assert.Equal(Template.All.Count, choices.Count);
        Assert.Equal([1], Enumerable.Range(0, choices.Count).Where(at => choices[at].Classes.Contains("front")));
        // Another one can be looked at, and the name stays.
        shell.Home!.Name = "Başka";
        Click(choices[2]);
        Assert.Equal((Template.All[2], "Başka"), (shell.Home.Chosen, shell.Home.Name));
        Click(choices[1]);
        var asked = All<TextBox>().Single(one => one.Name == "NewName");
        asked.Focus();
        asked.SelectAll();
        window.UpdateLayout();
        Look("home-new");
        window.KeyTextInput("Fener");
        window.KeyPressQwerty(PhysicalKey.Enter, RawInputModifiers.None);
        await Until(() => shell.Panels is not null, "the project");
        Assert.Equal(Path.Combine(shelf.Home, "Fener"), shell.Folder);
        await Until(() => shelf.List() is [{ Cover: not null }], "the cover");
        window.UpdateLayout();
        await Until(() => Panel<ObjectsViewModel>(BuiltInPanels.Objects).Rows.Count == 3, "objects");
        await Task.Delay(300);
        window.UpdateLayout();
        Look("home-project");
        shell.Leave();
        ProjectShelf.Make(Template.All[2], "Son Vapur", shelf.Home);
        shelf.Opened(Path.Combine(place, "gone"), "Kayıp Oyun");
        shell.Home!.Refresh();
        window.UpdateLayout();
        Look("home");
        Assert.Equal(3, All<ItemsControl>().Single(list => list.Name == "Projects").GetVisualDescendants().OfType<Button>().Count(button => button.Classes.Contains("row")));
        var fener = shell.Home.Projects.Single(one => one.Name == "Fener");
        Assert.Equal(2, fener.Entry.Scenes);
        window.KeyPressQwerty(PhysicalKey.Tab, RawInputModifiers.None);
        shell.Home.Wanted = "vap";
        window.UpdateLayout();
        Assert.Equal("Son Vapur", Assert.Single(shell.Home.Shown).Name);
        shell.Home.Wanted = "yok böyle";
        window.UpdateLayout();
        Assert.True(shell.Home.IsNotFound);
        Assert.Contains(All<TextBlock>(), text => text.IsEffectivelyVisible && text.Text == Words.Get("Home.NotFound", "yok böyle"));
        shell.Home.Wanted = "";
        window.Width = 480;
        window.UpdateLayout();
        Look("home-phone");
        Assert.True(All<Button>().Single(one => one.Name == "OpenShared").IsEffectivelyVisible);
        window.Width = 1280;
        window.UpdateLayout();
        // It is opened and played with one button.
        fener = shell.Home.Projects.Single(one => one.Name == "Fener");
        fener.PlayCommand.Execute(null);
        await Until(() => shell.Panels is not null && Panel<GameViewModel>(BuiltInPanels.Game).State.Running, "the game");
    }

    /// <summary>A box tells later what was written in it. On a busy computer the next key is there before that.</summary>
    [AvaloniaFact]
    public async Task The_last_letters_are_kept_when_somebody_is_faster_than_the_box()
    {
        Assert.True(await shell.OpenAsync(ProjectShelf.Make(Template.All[0], "Fener", shelf.Home)));
        window.UpdateLayout();
        var script = Panel<ScriptViewModel>(BuiltInPanels.Script);
        await Until(() => script is { Rows.Count: > 0, IsSettled: true }, "the scene");
        TextBox Here() => (TextBox)window.FocusManager!.GetFocusedElement()!;
        string[] Lines() => [.. script.Rows.Where(row => row.Kind == Core.Script.PartKind.Line).Select(row => row.Text)];
        script.Begin(null);
        Here().Text = "Kapı çalındı.";
        Here().CaretIndex = Here().Text!.Length;
        Here().RaiseEvent(new KeyEventArgs { RoutedEvent = InputElement.KeyDownEvent, Key = Key.Enter });
        Assert.Equal(["Kapı çalındı.", ""], Lines()[^2..]);
        Here().Text = "Kimse yoktu.";
        // Now something else changes the scene.
        script.Begin(null);
        Assert.Equal(["Kapı çalındı.", "Kimse yoktu.", ""], Lines()[^3..]);
        Here().Text = "Yalnız rüzgâr.";
        script.Do("scene-new");
        await Until(() => script.IsSettled, "another scene");
        Assert.Contains(Directory.EnumerateFiles(shell.Folder!, "*.scene.json", SearchOption.AllDirectories), file =>
            File.ReadAllText(file) is var text && text.Contains("Kimse yoktu.", StringComparison.Ordinal) && text.Contains("Yalnız rüzgâr.", StringComparison.Ordinal));
    }

    /// <summary>A whole chapter without the mouse: scenes, people, a choice, and the ways between them.</summary>
    [AvaloniaFact]
    public async Task A_chapter_is_written_with_the_keyboard_alone()
    {
        var folder = ProjectShelf.Make(Template.All[0], "Fener", shelf.Home);
        Assert.True(await shell.OpenAsync(folder));
        window.UpdateLayout();
        var script = Panel<ScriptViewModel>(BuiltInPanels.Script);
        await Until(() => script.Rows.Count > 0, "the scene");
        void Press(PhysicalKey key, RawInputModifiers held = RawInputModifiers.None) => window.KeyPressQwerty(key, held);
        void Type(string text) => window.KeyTextInput(text);
        void Line(string text)
        {
            Press(PhysicalKey.Enter);
            Type(text);
        }
        async Task Choose(string text)
        {
            await Until(() => window.FocusManager!.GetFocusedElement() is TextBox box && box.FindAncestorOfType<PaletteView>() is not null, "the list");
            var list = Named<PaletteView>();
            Type(text);
            Press(PhysicalKey.Enter);
            // The next one may be there already.
            await Until(() => !All<PaletteView>().Contains(list), "no list");
        }
        TextBox Here() => (TextBox)window.FocusManager!.GetFocusedElement()!;

        // Who opens a project can write at once: into the name of a new scene.
        Press(PhysicalKey.N, RawInputModifiers.Control);
        await Until(() => window.FocusManager!.GetFocusedElement() is TextBox { SelectedText: "Yeni sahne" }, "the name");
        Type("Fırtına Gecesi");
        Line("Rüzgâr pencereleri zorluyor. Aşağıda dalgalar kayalara vuruyor.");
        // Somebody new speaks.
        Press(PhysicalKey.Enter);
        Type("/");
        await Choose("Nuri");
        Type("Fırtına yaklaşıyor evlat. Kırk yıldır bu feneri yakarım, ama bu gece lamba titriyor.");
        Line("Ne yapalım?");
        // An empty line has the next one of them.
        Press(PhysicalKey.Enter);
        Press(PhysicalKey.Tab);
        Type("Dışarıda biri var.");
        await Until(() => Panel<InspectorViewModel>(BuiltInPanels.Inspector).Components is [var first, ..] && first.Fields.Any(field => field.Text == "Dışarıda biri var."), "the new line in the inspector");
        Press(PhysicalKey.Enter);
        Type("/");
        await Choose("seçim");
        Type("Kuleye çık, lambaya bak");
        Press(PhysicalKey.Period, RawInputModifiers.Control);
        await Choose("nereye");
        await Choose("Lamba Odası");
        Line("Limana in, haber al");
        Assert.Equal("Limana in, haber al", Here().Text);
        window.UpdateLayout();
        Look("write");
        await Until(() => script.IsSettled, "rest");
        // Whoever loses a word has to say so here, and not when the files are read.
        Assert.Null(script.Notice);
        Assert.Equal("Limana in, haber al", Here().Text);
        // A line that has text asks with a slash after a space; within a word it is a letter.
        Press(PhysicalKey.ArrowUp);
        Press(PhysicalKey.ArrowUp);
        Press(PhysicalKey.ArrowUp);
        Press(PhysicalKey.End);
        Type("/");
        Assert.Equal("Dışarıda biri var./", Here().Text);
        Press(PhysicalKey.Backspace);
        Type(" ");
        Type("/");
        await Until(() => window.FocusManager!.GetFocusedElement() is TextBox box && box.FindAncestorOfType<PaletteView>() is not null, "the list");
        Press(PhysicalKey.Escape);
        await Until(() => Here().Text == "Dışarıda biri var. /", "the slash as it was written");
        Press(PhysicalKey.Backspace);
        Press(PhysicalKey.Backspace);
        Press(PhysicalKey.ArrowDown);
        Press(PhysicalKey.ArrowDown);
        Press(PhysicalKey.ArrowDown);
        Assert.Equal("Limana in, haber al", Here().Text);
        // Up over the lines, and one of them somewhere else.
        Press(PhysicalKey.ArrowUp);
        Press(PhysicalKey.ArrowUp);
        Press(PhysicalKey.ArrowUp);
        Assert.Equal("Dışarıda biri var.", Here().Text);
        Press(PhysicalKey.ArrowUp, RawInputModifiers.Control | RawInputModifiers.Shift);
        await Until(() => Here().Text == "Dışarıda biri var.", "the same line");
        Press(PhysicalKey.ArrowDown);
        Assert.Equal("Ne yapalım?", Here().Text);
        Press(PhysicalKey.A, RawInputModifiers.Control);
        Press(PhysicalKey.B, RawInputModifiers.Control);
        Assert.Equal("<b>Ne yapalım?</b>", Here().Text);
        Press(PhysicalKey.B, RawInputModifiers.Control);
        Assert.Equal("Ne yapalım?", Here().Text);
        // To where the first option leads, and on from there. The first key lets go of what is selected.
        Press(PhysicalKey.ArrowDown);
        Press(PhysicalKey.ArrowDown);
        Press(PhysicalKey.ArrowDown);
        Assert.Equal("Kuleye çık, lambaya bak", Here().Text);
        Press(PhysicalKey.Enter, RawInputModifiers.Control);
        await Until(() => script.Rows is [{ Text: "Lamba Odası" }, ..], "the other scene");
        Press(PhysicalKey.PageUp, RawInputModifiers.Control);
        await Until(() => script.Rows is [{ Text: "Fırtına Gecesi" }, ..] && script.IsSettled, "the scene before");
        Press(PhysicalKey.PageDown, RawInputModifiers.Control);
        await Until(() => script.Rows is [{ Text: "Lamba Odası" }, ..] && script.IsSettled, "the next scene");
        var texts = Directory.EnumerateFiles(folder, "*.scene.json", SearchOption.AllDirectories).Select(File.ReadAllText).ToList();
        var night = texts.Single(text => text.Contains("Fırtına Gecesi", StringComparison.Ordinal));
        foreach (var part in new[] { "Rüzgâr pencereleri", "Fırtına yaklaşıyor evlat", "Kuleye çık, lambaya bak", "Limana in, haber al" })
        {
            Assert.True(night.Contains(part, StringComparison.Ordinal), $"{part} is not in {night}");
        }
        Assert.Contains(texts, text => text.Contains("Lamba Odası", StringComparison.Ordinal));
        Assert.Single(Directory.EnumerateFiles(folder, "*.character.json", SearchOption.AllDirectories));

        Press(PhysicalKey.PageUp, RawInputModifiers.Control);
        await Until(() => script.Rows is [{ Text: "Fırtına Gecesi" }, ..], "the first scene again");
        window.UpdateLayout();
        script.Go(script.Rows[1], -1);
        Press(PhysicalKey.Period, RawInputModifiers.Control);
        await Until(() => All<PaletteView>().Any(), "the menu");
        await Task.Delay(100);
        window.UpdateLayout();
        Look("write-menu");
        Press(PhysicalKey.Escape);
        Assert.Equal("Rüzgâr pencereleri zorluyor. Aşağıda dalgalar kayalara vuruyor.", Here().Text);
        window.Width = 390;
        Dispatcher.UIThread.RunJobs();
        window.UpdateLayout();
        Click(Tab(BuiltInPanels.Script));
        window.UpdateLayout();
        // What can be done with a row lies below, and not on the words.
        var bar = Assert.Single(All<RowBar>());
        var line = All<TextBox>().First(one => one.Classes.Contains("story") && (one.Text ?? "").StartsWith("Fırtına yaklaşıyor", StringComparison.Ordinal));
        Click(line);
        Dispatcher.UIThread.RunJobs();
        window.UpdateLayout();
        Assert.True(bar.IsEffectivelyVisible);
        Assert.DoesNotContain(All<StackPanel>(), one => one.Classes.Contains("tools") && one.IsEffectivelyVisible);
        Look("write-phone");
        var rows = Panel<ScriptViewModel>(BuiltInPanels.Script).Rows.Count;
        Click(bar.GetVisualDescendants().OfType<Button>().Single(one => one.Classes.Contains("danger")));
        await Until(() => Panel<ScriptViewModel>(BuiltInPanels.Script).Rows.Count == rows - 1, "one row less");
        Assert.True(shell.UndoCommand.CanExecute(null));
    }

    [AvaloniaFact]
    public async Task A_story_is_drawn_with_the_mouse()
    {
        Assert.True(await shell.OpenAsync(ProjectShelf.Make(Template.All[0], "Fener", shelf.Home)));
        Assert.True(shell.Actions.Find("workspace-2").TryRun());
        window.UpdateLayout();
        var flow = Panel<FlowViewModel>(BuiltInPanels.Flow);
        await Until(() => flow.Map?.Cards.Count > 0 && flow.IsSettled, "the map");
        window.UpdateLayout();
        var canvas = Named<FlowCanvas>();
        Point On(double x, double y) => canvas.TranslatePoint(canvas.OnScreen(x, y), window)!.Value;
        void DragTo(Point from, Point to, RawInputModifiers held = RawInputModifiers.None)
        {
            window.MouseMove(from, held);
            window.MouseDown(from, MouseButton.Left, held);
            window.MouseMove((from + to) / 2, held);
            window.MouseMove(to, held);
            window.MouseUp(to, MouseButton.Left, held);
        }
        FlowCard Card(string title) => flow.Map!.Cards.Single(card => card.Title == title);
        async Task Name(string name)
        {
            await Until(() => window.FocusManager!.GetFocusedElement() is TextBox { SelectedText: "Yeni sahne" }, "the name");
            window.KeyTextInput(name);
            window.KeyPressQwerty(PhysicalKey.Enter, RawInputModifiers.None);
            await Until(() => flow.IsSettled && flow.Map!.Cards.Any(card => card.Title == name), name);
        }

        // A wire that is let go where nothing is makes a scene there.
        var first = flow.Map!.Cards[0];
        var (x, y) = first.Out(first.Ways.Count);
        DragTo(On(x, y), On(first.X + 330, first.Y - 80));
        await Name("Lamba Odası");
        Assert.Contains(flow.Map!.Wires, wire => wire.From.Id == first.Id && wire.To.Title == "Lamba Odası");
        // Twice on nothing makes one that nothing leads to.
        var there = On(first.X + 330, first.Y + 180);
        window.MouseDown(there, MouseButton.Left);
        window.MouseUp(there, MouseButton.Left);
        window.MouseDown(there, MouseButton.Left);
        window.MouseUp(there, MouseButton.Left);
        await Name("Liman");
        Assert.False(Card("Liman").IsReached);

        // A scene is moved, and that can be taken back.
        var was = (Card("Liman").X, Card("Liman").Y);
        DragTo(On(was.X + 60, was.Y + 40), On(was.X + 60, was.Y + 140));
        await Until(() => flow.IsSettled, "rest");
        Assert.InRange(Card("Liman").Y - was.Y, 94, 106);
        window.KeyPressQwerty(PhysicalKey.Z, RawInputModifiers.Control);
        await Until(() => flow.IsSettled && Card("Liman").Y == was.Y, "the old place");

        // One chapter is brought forward; the scenes of the other stay to be seen.
        await shell.Services!.Commands.DispatchAsync(new EngineCommand(new JsonObject { ["do"] = "add_chapter", ["title"] = "Deniz" }));
        var harbour = new EngineCommand(new JsonObject { ["do"] = "add_scene", ["title"] = "Ada", ["chapter"] = (await shell.Services.Project.OutlineAsync()).Chapters[^1].Id });
        await shell.Services.Commands.DispatchAsync(harbour);
        await Until(() => flow.IsSettled && flow.Map!.Cards.Any(card => card.Title == "Ada"), "another chapter");
        flow.Select(Card("Lamba Odası").Id);
        await flow.KeepAsync();
        await Until(() => flow.IsSettled && flow.Map!.Templates.Count == 1, "a template");
        flow.Show(Card("Ada").ChapterId);
        canvas.Fit();
        window.UpdateLayout();
        var free = On(Card("Ada").X - 30, Card("Ada").Y - 30);
        window.MouseDown(free, MouseButton.Right);
        window.MouseUp(free, MouseButton.Right);
        var offers = Assert.IsType<MenuFlyout>(FlyoutBase.GetAttachedFlyout(canvas));
        Assert.Contains(offers.Items.OfType<MenuItem>(), item => (string?)item.Header == Core.Words.Get("Flow.FromTemplate") && item.ItemCount == 1);
        Look("flow-chapter");
        offers.Hide();
        flow.Show(null);
        for (var back = 0; back < 3; back++)
        {
            await shell.UndoCommand.ExecuteAsync(null);
        }
        await Until(() => flow.IsSettled && flow.Map!.Cards.All(card => card.Title != "Ada"), "one chapter again");
        canvas.Fit();
        window.UpdateLayout();

        // From one scene to the other, over the wire that is there then, and away with it.
        var tower = Card("Lamba Odası");
        (x, y) = tower.Out(0);
        DragTo(On(x, y), On(Card("Liman").X + 100, Card("Liman").Y + 40));
        await Until(() => flow.IsSettled && Card("Liman").IsReached, "the way");
        window.UpdateLayout();
        Look("flow");
        (x, y) = Card("Lamba Odası").Out(0);
        DragTo(On(x, y), On(x + 200, y - 100));
        await Until(() => flow.IsSettled && !Card("Liman").IsReached, "no way");

        // All in a box, and the keyboard goes on from there.
        var all = flow.Map!.Bounds!;
        canvas.Fit();
        DragTo(On(all.X - 20, all.Y - 35), On(all.Right + 20, all.Bottom + 20), RawInputModifiers.Shift);
        Assert.Equal(flow.Map.Cards.Count, flow.Selected.Count);
        window.KeyPressQwerty(PhysicalKey.Escape, RawInputModifiers.None);
        Assert.Single(flow.Selected);
        flow.Select(first.Id);
        window.KeyPressQwerty(PhysicalKey.ArrowRight, RawInputModifiers.None);
        Assert.NotEqual(first.Id, flow.Current!.Id);
        window.KeyPressQwerty(PhysicalKey.Delete, RawInputModifiers.None);
        await Until(() => flow.IsSettled && flow.Map!.Cards.Count == 2, "one less");

        // The menu of a scene, and its name from there; then a color, which is in a menu inside of it.
        flow.Select(first.Id);
        window.UpdateLayout();
        var on = On(first.X + 50, first.Y + 60);
        window.MouseDown(on, MouseButton.Right);
        window.MouseUp(on, MouseButton.Right);
        var menu = Assert.IsType<MenuFlyout>(FlyoutBase.GetAttachedFlyout(canvas));
        Assert.True(menu.IsOpen);
        menu.Items.OfType<MenuItem>().Single(item => (string?)item.Header == "Yeniden adlandır").RaiseEvent(new Avalonia.Interactivity.RoutedEventArgs(MenuItem.ClickEvent));
        menu.Hide();
        await Until(() => window.FocusManager!.GetFocusedElement() is TextBox { SelectedText: "Başlangıç" }, "its name");
        // What is written goes into the box, and no key does anything to the canvas.
        window.KeyPressQwerty(PhysicalKey.Delete, RawInputModifiers.None);
        window.KeyTextInput("Açılış");
        window.KeyPressQwerty(PhysicalKey.Enter, RawInputModifiers.None);
        await Until(() => flow.IsSettled && flow.Map!.Cards.Any(card => card.Title == "Açılış"), "the new name");
        window.KeyPressQwerty(PhysicalKey.Enter, RawInputModifiers.None);
        Assert.Equal(BuiltInPanels.Script, shell.Desk.Now.Focus);

        // Two fingers make it larger, and what is between them stays there; one finger moves it.
        Assert.True(shell.Actions.Find("workspace-2").TryRun());
        window.UpdateLayout();
        canvas = Named<FlowCanvas>();
        var (zoom, middle) = (canvas.Zoom, On(first.X + 120, first.Y + 60));
        var (left, right) = (middle - new Point(40, 0), middle + new Point(40, 0));
        var (one, other) = (window.TouchBegin(left), window.TouchBegin(right));
        window.TouchMove(one, left - new Point(40, 0));
        window.TouchMove(other, right + new Point(40, 0));
        window.TouchEnd(one, left - new Point(40, 0));
        window.TouchEnd(other, right + new Point(40, 0));
        Assert.Equal(zoom * 2, canvas.Zoom, 3);
        Assert.True(Point.Distance(middle, On(first.X + 120, first.Y + 60)) < 1);
        var offset = canvas.OffsetY;
        var beside = On(first.X + 120, first.Y - 40);
        one = window.TouchBegin(beside);
        window.TouchMove(one, beside + new Point(0, 50));
        window.TouchEnd(one, beside + new Point(0, 50));
        Assert.True(flow.IsSettled);
        Assert.Equal(offset + 50, canvas.OffsetY, 3);
    }

    [AvaloniaFact]
    public async Task Files_are_dropped_into_the_project_and_from_there_everywhere()
    {
        Assert.True(await shell.OpenAsync(ProjectShelf.Make(Template.All.Single(one => one.Id == "novel"), "Fener", shelf.Home)));
        Assert.True(shell.Actions.Find("workspace-3").TryRun());
        window.UpdateLayout();
        var assets = Panel<AssetsViewModel>(BuiltInPanels.Assets);
        await Until(() => assets.IsSettled, "the assets");
        window.UpdateLayout();
        Look("assets-empty");

        // Pictures that can be told from each other, and more than fit on any screen.
        var outside = Directory.CreateDirectory(Path.Combine(place, "outside")).FullName;
        string Image(string name, int number)
        {
            var path = Path.Combine(outside, name);
            Directory.CreateDirectory(Path.GetDirectoryName(path)!);
            var pixels = new byte[64 * 48 * 4];
            for (var at = 0; at < pixels.Length; at += 4)
            {
                (pixels[at], pixels[at + 1], pixels[at + 2], pixels[at + 3]) = ((byte)(number * 37), (byte)(number / 7), (byte)(at / 48), 255);
            }
            Pictures.Save(path, 64, 48, pixels);
            return path;
        }
        var many = Enumerable.Range(1, 400).Select(number => Image($"yuruyus/{number}.png", number)).ToList();
        var bird = Image("Kuş.png", 5);
        async Task<DataTransfer> Files(params string[] paths)
        {
            var all = new DataTransfer();
            foreach (var path in paths)
            {
                IStorageItem item = Directory.Exists(path)
                    ? (await window.StorageProvider.TryGetFolderFromPathAsync(path))! : (await window.StorageProvider.TryGetFileFromPathAsync(path))!;
                all.Add(DataTransferItem.CreateFile(item));
            }
            return all;
        }
        void Drop(IDataTransfer what, Point at)
        {
            foreach (var step in new[] { Avalonia.Input.Raw.RawDragEventType.DragEnter, Avalonia.Input.Raw.RawDragEventType.DragOver, Avalonia.Input.Raw.RawDragEventType.Drop })
            {
                window.DragDrop(at, step, what, DragDropEffects.Copy | DragDropEffects.Move);
            }
        }
        var view = Named<AssetsView>();
        ListBoxItem Of(string name) => view.GetVisualDescendants().OfType<ListBoxItem>().Single(item => item.IsVisible && item.DataContext is AssetTile tile && tile.Name == name);
        async Task There(string name)
        {
            await Until(() => assets.IsSettled && assets.Tiles.Any(tile => tile.Name == name), name);
            window.UpdateLayout();
        }

        Drop(await Files(Path.Combine(outside, "yuruyus"), bird), Middle(view));
        await Until(() => !assets.IsBusy && assets.Tiles.Count > 0, "all of them");
        assets.Go("");
        await There("yuruyus");
        Click(Of("yuruyus"));
        window.KeyPressQwerty(PhysicalKey.Enter, RawInputModifiers.None);
        await There("400.png");
        Dispatcher.UIThread.RunJobs();
        window.UpdateLayout();
        // Only what is seen exists, and the keys go through all of them.
        Assert.InRange(view.GetVisualDescendants().OfType<ListBoxItem>().Count(), 4, 80);
        await Until(() => view.GetVisualDescendants().OfType<Image>().Count(image => image.Source is not null) > 3, "small pictures");
        Look("assets");
        window.KeyPressQwerty(PhysicalKey.Home, RawInputModifiers.None);
        Assert.Equal("1.png", assets.Current?.Name);
        window.KeyPressQwerty(PhysicalKey.ArrowRight, RawInputModifiers.None);
        Assert.Equal("2.png", assets.Current?.Name);
        window.KeyPressQwerty(PhysicalKey.End, RawInputModifiers.None);
        window.UpdateLayout();
        Assert.Equal("400.png", assets.Current?.Name);
        Assert.True(Of("400.png").IsFocused);
        Look("assets-end");
        window.KeyPressQwerty(PhysicalKey.Backspace, RawInputModifiers.None);
        Assert.Equal(("", "yuruyus"), (assets.Folder, assets.Current?.Name));

        // An image goes into a folder, onto the scene and into a value.
        assets.Go("images");
        await There("kus.png");
        AssetTile Tile(string name) => assets.Tiles.Single(tile => tile.Name == name);
        var stage = Named<SceneStage>();
        var scene = Panel<SceneViewModel>(BuiltInPanels.Scene);
        await Until(() => scene.Things.Count > 1, "the scene");
        var count = scene.Things.Count;
        Drop(Carried.Of([Tile("kus.png")]), stage.TranslatePoint(stage.Picture.TopLeft + new Point(stage.Picture.Width / 4, stage.Picture.Height / 4), window)!.Value);
        await Until(() => scene.Things.Count == count + 1 && scene.Selected is not null, "the bird");
        var area = scene.Selected!.Area;
        Assert.InRange(area.X + (area.Width / 2), scene.Game.Width * 0.24, scene.Game.Width * 0.26);
        await Until(() => assets.Tiles.Any(tile => tile is { Name: "kus.png", Count: 1 }), "its use");
        await Until(() => All<FieldView>().Any(view => view.Field.Takes() == "image"), "the value");
        window.UpdateLayout();
        FieldViewModel Value() => All<FieldView>().Select(one => one.Field).First(field => field.Takes() == "image");
        var other = Image("Balık.png", 90);
        Drop(await Files(other), Middle(All<FieldView>().First(one => one.Field == Value()).GetVisualDescendants().OfType<Button>().Last()));
        await Until(() => Value().Text == "asset:images/balik.png", "the other image");
        await There("balik.png");
        // The bird is used nowhere else any more; its tile is another one from then on.
        await Until(() => assets.IsSettled && Tile("kus.png").Count == 0 && Tile("balik.png").Count == 1, "what is used where");
        Look("assets-used");

        // Written where it stands, taken away and brought back.
        // A mouse that stays where it was opens the hint of what is there, and that lies above the bird.
        window.MouseMove(new Point(2, 2));
        await Until(() =>
        {
            view.GetVisualDescendants().OfType<ListBox>().Single().ScrollIntoView(Tile("kus.png"));
            window.UpdateLayout();
            return (window.InputHitTest(Middle(Of("kus.png"))) as Visual)?.FindAncestorOfType<ListBoxItem>(includeSelf: true) == Of("kus.png");
        }, "the bird where it is clicked");
        Click(Of("kus.png"));
        Assert.Equal("kus.png", assets.Current?.Name);
        window.KeyPressQwerty(PhysicalKey.F2, RawInputModifiers.None);
        await Until(() => window.FocusManager!.GetFocusedElement() is TextBox { Name: "Rename" }, "the box");
        window.KeyTextInput("serçe");
        Look("assets-name");
        window.KeyPressQwerty(PhysicalKey.Enter, RawInputModifiers.None);
        await There("serçe.png");
        Dispatcher.UIThread.RunJobs();
        Assert.Equal("serçe.png", assets.Current?.Name);
        window.KeyPressQwerty(PhysicalKey.Delete, RawInputModifiers.None);
        await Until(() => assets.Tiles.All(tile => tile.Name != "serçe.png"), "it is gone");
        window.KeyPressQwerty(PhysicalKey.Z, RawInputModifiers.Control);
        await There("serçe.png");

        // What is dropped where nothing wants it goes into the project all the same.
        Drop(await Files(Image("başka.png", 120)), Middle(Named<WorkspaceBar>()));
        await There("baska.png");
        Assert.Equal(Words.Get("Assets.Taken", 1), shell.Notice);

        var shape = view.GetVisualDescendants().OfType<Button>().Single(button => Avalonia.Automation.AutomationProperties.GetName(button) == Words.Get("Assets.AsList"));
        Click(shape);
        window.UpdateLayout();
        await Task.Delay(100);
        Look("assets-list");
        Click(shape);
    }

    /// <summary>What a program that reads the screen says for a control.</summary>
    private static string NameOf(Control control) => Avalonia.Automation.Peers.ControlAutomationPeer.CreatePeerForElement(control).GetName() ?? "";

    /// <summary>Nobody needs a mouse: Tab goes through every panel and comes out again, and everything on the way has a name.</summary>
    [AvaloniaFact]
    public async Task Every_panel_is_reached_and_left_with_the_keyboard()
    {
        await Open();
        var troubles = new List<string>();
        Control? At() => window.FocusManager?.GetFocusedElement() as Control;
        async Task Settle()
        {
            await Task.Delay(30);
            Dispatcher.UIThread.RunJobs();
            window.UpdateLayout();
        }
        foreach (var info in shell.Registry.All)
        {
            var panel = info.Id;
            shell.Arrange(desk => desk.Open(panel, shell.Room).ToggleFull(panel));
            await Settle();
            var ways = new List<List<Control>>();
            foreach (var (by, held) in new[] { ("Tab", RawInputModifiers.None), ("Shift+Tab", RawInputModifiers.Shift) })
            {
                var box = All<BoxView>().Single(one => one.IsEffectivelyVisible);
                box.Handle.Focus();
                var (seen, inside) = (new HashSet<Control>(), 0);
                ways.Add([]);
                var last = At();
                for (var turns = 0; turns < 400; turns++)
                {
                    window.KeyPressQwerty(PhysicalKey.Tab, held);
                    window.KeyReleaseQwerty(PhysicalKey.Tab, held);
                    var now = At();
                    if (now is null || now == last)
                    {
                        troubles.Add($"{panel} {by}: stuck at {last?.GetType().Name} “{(last is null ? "" : NameOf(last))}”");
                        break;
                    }
                    last = now;
                    if (!seen.Add(now))
                    {
                        break;
                    }
                    inside += box.IsVisualAncestorOf(now) ? 1 : 0;
                    if (box.IsVisualAncestorOf(now))
                    {
                        ways[^1].Add(now);
                    }
                    if (!now.IsEffectivelyVisible)
                    {
                        troubles.Add($"{panel} {by}: {now.GetType().Name} “{NameOf(now)}” is not seen");
                    }
                    if (string.IsNullOrWhiteSpace(NameOf(now)))
                    {
                        troubles.Add($"{panel} {by}: {now.GetType().Name} in {now.GetVisualAncestors().OfType<UserControl>().FirstOrDefault()?.GetType().Name} [{string.Join(' ', now.Classes)}] has no name");
                    }
                }
                if (!seen.Any(one => !box.IsVisualAncestorOf(one) && one != box))
                {
                    troubles.Add($"{panel} {by}: nobody comes out ({seen.Count} seen)");
                }
                if (inside == 0)
                {
                    troubles.Add($"{panel} {by}: nobody comes in");
                }
            }
            // Lists are entered at the selected row on one way and at the last one on the other; here is none.
            if (panel == BuiltInPanels.Inspector)
            {
                Assert.Equal(ways[0].Select(NameOf).Order(), ways[1].Select(NameOf).Order());
            }
            shell.Arrange(desk => desk.LeaveFull());
        }
        // F6 goes round through all that are seen, also out of the game, which takes the other keys.
        shell.Arrange(desk => desk.GoTo("scene"));
        await Settle();
        var first = shell.Desk.Now.Focus;
        var round = new List<string?>();
        do
        {
            window.KeyPressQwerty(PhysicalKey.F6, RawInputModifiers.None);
            await Settle();
            var now = shell.Desk.Now.Focus;
            round.Add(now);
            if (At()?.FindAncestorOfType<BoxView>(includeSelf: true)?.Front != now)
            {
                troubles.Add($"F6: {now} is not where the keys are");
            }
        }
        while (round[^1] != first && round.Count < 20);
        Assert.Equal(shell.Registry.All.Select(one => one.Id).Where(shell.Desk.IsSeen).Order(), round.Order());
        window.KeyPressQwerty(PhysicalKey.F6, RawInputModifiers.Shift);
        Assert.Equal(round.Count > 1 ? round[^2] : first, shell.Desk.Now.Focus);
        Assert.True(troubles.Count == 0, string.Join('\n', troubles.Distinct()));
    }

    [AvaloniaFact]
    public async Task Sounds_are_heard_and_mixed()
    {
        game.Sound("yağmur.wav", 30, 0.25);
        game.Sound("çok yüksek bir gök gürültüsü.wav", 2, 0.98);
        Assert.True(await shell.OpenAsync(game.Folder));
        shell.Services!.Selection.SelectScene(GameFolder.Scene);
        Assert.True(shell.Actions.Find("workspace-5").TryRun());
        window.UpdateLayout();
        var sounds = Panel<SoundsViewModel>(BuiltInPanels.Sounds);
        await Until(() => sounds is { IsSettled: true, Wave: not null }, "the sounds");
        sounds.Choose("asset:audio/yağmur.wav");
        await Until(() => sounds.Wave is { Seconds: 30 }, "what it looks like");
        await shell.Services.Commands.DispatchAsync(new Core.Commands.EngineCommand(new System.Text.Json.Nodes.JsonObject
        {
            ["do"] = "add_component",
            ["object"] = GameFolder.Object,
            ["component"] = System.Text.Json.Nodes.JsonNode.Parse("""{"type": "rowl.music", "data": {"track": "asset:audio/yağmur.wav", "gain": 0.8}}"""),
        }));
        await Until(() => sounds.IsSettled, "the music in the scene");
        window.UpdateLayout();
        var view = Named<SoundsView>();
        T In<T>(string name)
            where T : Control => view.GetVisualDescendants().OfType<T>().Single(one => Avalonia.Automation.AutomationProperties.GetName(one) == name);
        void Click(Visual on)
        {
            window.MouseDown(Middle(on), MouseButton.Left);
            window.MouseUp(Middle(on), MouseButton.Left);
        }

        // A click on the wave goes there, and its button ends it.
        var wave = view.GetVisualDescendants().OfType<WaveView>().Single();
        Click(wave);
        Assert.True(sounds.Room.IsPlaying);
        await Until(() => sounds.Room.Seconds > 15.05 && sounds.Room.File.Peak > 0.2, "the middle of it");
        Click(view.GetVisualDescendants().OfType<HearButton>().Single());
        Assert.False(sounds.Room.IsPlaying);
        Assert.InRange(wave.At, 0.5, 0.6);

        // The scene, as loud as the mixer says.
        Click(In<Button>(Words.Get("Sound.PlayScene")));
        await Until(() => sounds.Room.Of("music").Peak > 0.19 && sounds.Room.Of("all").Mean > 0.1, "the scene");
        await Task.Delay(100);
        Look("sounds");
        var fader = In<Slider>(Words.Get("Sound.Channel.music"));
        Assert.Equal(1, fader.Value);
        fader.Focus();
        window.KeyPress(Key.PageDown, RawInputModifiers.None, PhysicalKey.PageDown, null);
        Assert.Equal(0.9, fader.Value, 3);
        window.KeyRelease(Key.PageDown, RawInputModifiers.None, PhysicalKey.PageDown, null);
        await Until(() => sounds.IsSettled && sounds.Strips[0].Volume.IsOwn, "it is written");
        Assert.True(shell.UndoCommand.CanExecute(null));
        Click(In<ToggleButton>($"{Words.Get("Sound.Channel.music")}: {Words.Get("Sound.Mute")}"));
        await Until(() => sounds.Room.Of("music").Peak < 0.001, "nobody hears the music");
        Click(In<Button>(Words.Get("Sound.StopScene")));
        Assert.Null(sounds.Room.Scene);
        await Until(() => view.GetVisualDescendants().OfType<MeterView>().All(one => one.IsStill), "the bars fall down");

        // In a phone the files and the mixer take turns.
        (window.Width, window.Height) = (390, 780);
        window.UpdateLayout();
        Dispatcher.UIThread.RunJobs();
        window.UpdateLayout();
        view = Named<SoundsView>();
        Look("sounds-phone");
        Click(view.GetVisualDescendants().OfType<Button>().Single(one => one.Content is string text && text == Words.Get("Sound.Mixer")));
        window.UpdateLayout();
        Look("sounds-phone-mixer");
    }

    [AvaloniaFact]
    public async Task An_animation_is_made_on_the_timeline()
    {
        Assert.True(await shell.OpenAsync(ProjectShelf.Make(Template.All.Single(one => one.Id == "novel"), "Fener", shelf.Home)));
        Assert.True(shell.Actions.Find("workspace-6").TryRun());
        window.UpdateLayout();
        var motion = Panel<MotionViewModel>(BuiltInPanels.Motion);
        await Until(() => motion is { HasScene: true, IsSettled: true, Drawn: > 0 }, "the scene");
        var scene = await shell.Services!.Project.SceneAsync(shell.Services.Selection.Scene!);
        var who = scene.Objects.First(one => one.Components.Any(part => part.Type == "rowl.sprite"));
        shell.Services.Selection.SelectObject(who.Id);
        await Until(() => motion.IsSettled && motion.Groups.Any(one => one.Object == who.Id), "the object");
        MotionGroup Group() => motion.Groups.Single(one => one.Object == who.Id);
        motion.AddTrack(Group(), "x");
        await Until(() => motion.IsSettled && motion.Lane is not null, "a track");
        motion.AddTrack(Group(), "rotation");
        motion.Offers(motion.Groups[0]).Single(offer => offer.Name == Words.Get("Motion.Transition")).Run!();
        await Until(() => shell.Services.Selection.Object is { } added && added != who.Id, "what was added is selected");
        await Until(() => motion.IsSettled && Group().Lanes.Count >= 2 && motion.Groups[0].Lanes.Count > 0, "a transition");
        window.UpdateLayout();
        LaneView Row(Lane lane) => All<LaneView>().Single(one => one.Id == lane.Id);
        Lane Track() => Group().Lanes.First(lane => lane.Channel == "x");

        // The last key goes to the right, and one more comes where somebody clicks twice.
        var row = Row(Track());
        Point At(double time) => row.TranslatePoint(new Point(row.At(time), row.Bounds.Height / 2), window)!.Value;
        window.MouseDown(At(1), MouseButton.Left);
        Assert.Equal((Track().Id, 1), (motion.Lane, motion.Key));
        window.MouseMove(At(1.25));
        window.MouseMove(At(1.5));
        Assert.True(motion.IsHeld);
        window.MouseUp(At(1.5), MouseButton.Left);
        await Until(() => motion.IsSettled && Track().Keys[1].Time == 1.5, "it is written");
        Assert.Equal(1.5, motion.Time);
        // The row of what was selected before is gone now.
        window.UpdateLayout();
        row = Row(Track());
        foreach (var _ in new[] { 1, 2 })
        {
            window.MouseDown(At(0.7), MouseButton.Left);
            window.MouseUp(At(0.7), MouseButton.Left);
        }
        await Until(() => motion.IsSettled && Track().Keys.Count == 3, "a third key");
        Assert.Equal(0.7, Track().Keys[1].Time, 2);

        // Its value is written below, and the keyboard does the rest.
        window.UpdateLayout();
        var value = All<TextBox>().Single(box => Avalonia.Automation.AutomationProperties.GetName(box) == Words.Get("Schema.Animation.Tracks.Keys.Value"));
        value.Focus();
        value.Text = "-260";
        await Until(() => motion.IsSettled && Track().Keys[1].Value == -260, "its value");
        row = Row(Track());
        row.Focus();
        window.KeyPress(Key.Right, RawInputModifiers.Control, PhysicalKey.ArrowRight, null);
        await Until(() => motion.IsSettled && Track().Keys[1].Time > 0.71, "a little later");
        window.KeyPress(Key.Right, RawInputModifiers.None, PhysicalKey.ArrowRight, null);
        Assert.Equal(2, motion.Key);
        window.KeyPress(Key.Left, RawInputModifiers.None, PhysicalKey.ArrowLeft, null);
        motion.Bend(Curves.Bezier(0.2, 0.9, 0.3, 1.2));
        motion.Leave(keep: true);
        await Until(() => motion.IsSettled && motion.Easing!.StartsWith("bezier", StringComparison.Ordinal), "its curve");
        motion.GoTo(0.4);
        await Until(() => motion.IsSettled, "that moment");
        window.UpdateLayout();
        Look("motion");
        row.Focus();
        window.KeyPress(Key.Space, RawInputModifiers.None, PhysicalKey.Space, " ");
        Assert.True(motion.IsPlaying);
        var drawn = motion.Drawn;
        await Until(() => motion.Drawn > drawn + 3, "it moves");

        window.KeyPress(Key.Space, RawInputModifiers.None, PhysicalKey.Space, " ");
        Assert.False(motion.IsPlaying);
        window.KeyPress(Key.Delete, RawInputModifiers.None, PhysicalKey.Delete, null);
        await Until(() => motion.IsSettled && Track().Keys.Count == 2, "the key is gone");

        // Behind another panel nothing is drawn.
        Assert.True(shell.Actions.Find("workspace-1").TryRun());
        window.UpdateLayout();
        await Until(() => motion.IsSettled, "nothing more");
        drawn = motion.Drawn;
        motion.GoTo(1);
        await Until(() => motion.IsSettled, "nothing at all");
        Assert.Equal(drawn, motion.Drawn);
        Assert.True(shell.Actions.Find("workspace-6").TryRun());
        (window.Width, window.Height) = (390, 780);
        window.UpdateLayout();
        Dispatcher.UIThread.RunJobs();
        window.UpdateLayout();
        await Until(() => motion.IsSettled && motion.Drawn > drawn, "it is seen again");
        Look("motion-phone");
    }

    [AvaloniaFact]
    public async Task A_screen_of_the_player_is_changed_in_its_picture()
    {
        Assert.True(await shell.OpenAsync(ProjectShelf.Make(Template.All.Single(one => one.Id == "choice"), "Fener", shelf.Home)));
        Assert.True(shell.Actions.Find("workspace-7").TryRun());
        window.UpdateLayout();
        var screens = Panel<ScreensViewModel>(BuiltInPanels.Screens);
        await Until(() => screens is { IsSettled: true, Drawn: > 0 }, "the title");
        window.UpdateLayout();
        var view = Named<ScreensView>();
        Button Press(string word) => view.GetVisualDescendants().OfType<Button>().Single(one => one.Content is string text && text == Words.Get(word));
        Look("screens-ready");
        Click(Press("Screens.Take"));
        await Until(() => screens is { IsOwn: true, IsSettled: true }, "it is our own");
        window.UpdateLayout();
        Assert.False(Press("Screens.Take").IsEffectivelyVisible);

        // A button is chosen in the picture, and its values are beside it.
        var stage = Named<ScreenStage>();
        Point At(PlacedPart part, double x = 0.5, double y = 0.5)
        {
            var picture = Named<CopySceneView>();
            var scale = picture.Picture.Width / screens.Game.Width;
            return picture.TranslatePoint(new Point(picture.Picture.X + ((part.Area[0] + (part.Area[2] * x)) * scale), picture.Picture.Y + ((part.Area[1] + (part.Area[3] * y)) * scale)), window)!.Value;
        }
        var start = screens.Rows.First(row => row.Icon == "Bolt" && row.IsOn);
        PlacedPart Start() => screens.Areas.First(area => area.Part == start.Id);
        window.MouseDown(At(Start()), MouseButton.Left);
        window.MouseUp(At(Start()), MouseButton.Left);
        Assert.Equal(start.Id, screens.Selected?.Id);
        var inspector = Panel<InspectorViewModel>(BuiltInPanels.Inspector);
        await Until(() => inspector.IsSettled && inspector.Components.Any(one => one.Title == Words.Get("Part.Group.does")), "its values");
        window.UpdateLayout();
        Look("screens");

        // It is made wider at its edge, and then stands wherever it is dragged to.
        var wide = Start().Area[2];
        window.MouseDown(At(Start(), 1), MouseButton.Left);
        window.MouseMove(At(Start(), 1.2));
        window.MouseMove(At(Start(), 1.5));
        window.MouseUp(At(Start(), 1.5), MouseButton.Left);
        await Until(() => screens.IsSettled && Start().Area[2] > wide * 1.3, "it is wider");
        screens.Offers().Single(offer => offer.Name == Words.Get("Screens.Free")).Run!();
        await Until(() => screens.IsSettled && screens.CanMove, "it is free");
        var (from, to) = (At(Start()), At(Start(), 1.1, -1.5));
        var left = Start().Area[0];
        window.MouseDown(from, MouseButton.Left);
        window.MouseMove(from + new Point(6, 0));
        window.MouseMove(to);
        Assert.True(screens.IsHeld);
        window.MouseUp(to, MouseButton.Left);
        await Until(() => screens.IsSettled && Start().Area[0] > left + 50, "it is somewhere else");
        left = Start().Area[0];
        Assert.True(stage.IsFocused);
        window.KeyPress(Key.Right, RawInputModifiers.Shift, PhysicalKey.ArrowRight, null);
        window.KeyPress(Key.Right, RawInputModifiers.Shift, PhysicalKey.ArrowRight, null);
        await Until(() => screens.IsSettled && Start().Area[0] > left + 15, "a little further");
        Click(view.GetVisualDescendants().OfType<ToggleButton>().Single(one => one.Content is string text && text == Words.Get("Screens.Touched")));
        await Until(() => screens is { IsSettled: true, Touches: true }, "as if a player was there");
        window.UpdateLayout();
        Look("screens-touched");

        // Without a mouse there is the same menu.
        stage.Focus();
        window.KeyPress(Key.F10, RawInputModifiers.Shift, PhysicalKey.F10, null);
        var menu = Assert.IsType<MenuFlyout>(FlyoutBase.GetAttachedFlyout(stage));
        Assert.True(menu.IsOpen);
        Assert.Contains(menu.Items.OfType<MenuItem>(), item => (string?)item.Header == Words.Get("Screens.InRow"));
        menu.Hide();
        stage.Focus();

        // What is dragged and let go with Escape is where it was.
        left = Start().Area[0];
        window.MouseDown(At(Start()), MouseButton.Left);
        window.MouseMove(At(Start(), 0.7));
        window.MouseMove(At(Start(), 1.5));
        window.KeyPress(Key.Escape, RawInputModifiers.None, PhysicalKey.Escape, null);
        window.MouseUp(from, MouseButton.Left);
        await Until(() => screens.IsSettled && Start().Area[0] == left, "nothing happened");

        // The lines and their options.
        screens.Choose(screens.Entries.Single(one => one.Name == "talk"));
        await Until(() => screens.IsSettled && screens.Entry!.Name == "talk" && screens.Areas.Count > 0, "how lines look");
        window.UpdateLayout();
        Look("screens-talk");
        screens.Choose(screens.Entries.Single(one => one.Name == "saves"));
        await Until(() => screens.IsSettled && screens.Entry!.Name == "saves" && screens.Areas.Count > 0, "the saves");
        window.UpdateLayout();
        Look("screens-saves");

        (window.Width, window.Height) = (390, 780);
        window.UpdateLayout();
        Dispatcher.UIThread.RunJobs();
        window.UpdateLayout();
        await Until(() => screens.IsSettled, "in a phone");
        Look("screens-phone");
    }

    [AvaloniaFact]
    public async Task A_style_and_a_variable_are_made_with_the_mouse()
    {
        Assert.True(await shell.OpenAsync(ProjectShelf.Make(Template.All.Single(one => one.Id == "choice"), "Fener", shelf.Home)));
        Assert.True(shell.Actions.Find("workspace-7").TryRun());
        shell.Arrange(desk => desk.Open(BuiltInPanels.Styles, shell.Room));
        window.UpdateLayout();
        var styles = Panel<StylesViewModel>(BuiltInPanels.Styles);
        var scenes = Panel<ScenesViewModel>(BuiltInPanels.Scenes);
        await Until(() => scenes.Rows.Any(row => row.Icon == "Image"), "the scenes");
        scenes.Selected = scenes.Rows.First(row => row.Icon == "Image");
        styles.New()[1].Run!();
        await Until(() => styles is { IsSettled: true, Drawn: > 0 } && styles.IsWriting, "a style with a name to write");
        window.KeyTextInput("Mektup");
        window.KeyPress(Key.Enter, RawInputModifiers.None, PhysicalKey.Enter, null);
        await Until(() => styles.Selected?.Name == "Mektup" && styles.IsSettled, "its name");
        var inspector = Panel<InspectorViewModel>(BuiltInPanels.Inspector);
        await Until(() => inspector.IsSettled && inspector.Components.Count == 7, "its values");
        window.UpdateLayout();
        Look("styles");
        Click(Named<StylesView>().GetVisualDescendants().OfType<ToggleButton>().Single());
        await Until(() => styles is { Touches: true, IsSettled: true }, "somebody is at an option");
        (window.Width, window.Height) = (390, 780);
        window.UpdateLayout();
        Dispatcher.UIThread.RunJobs();
        window.UpdateLayout();
        await Until(() => styles.IsSettled, "in a phone");
        Look("styles-phone");

        (window.Width, window.Height) = (1280, 800);
        Assert.True(shell.Actions.Find("workspace-2").TryRun());
        shell.Arrange(desk => desk.Open(BuiltInPanels.Variables, shell.Room));
        window.UpdateLayout();
        var variables = Panel<VariablesViewModel>(BuiltInPanels.Variables);
        foreach (var (type, name, made) in new[] { ("Value.int", "Altın sayısı", "altin_sayisi"), ("Value.bool", "kapı açık", "kapi_acik") })
        {
            variables.New().Single(offer => offer.Name == Words.Get(type)).Run!();
            await Until(() => variables.IsWriting, "a name to write");
            window.KeyTextInput(name);
            window.KeyPress(Key.Enter, RawInputModifiers.None, PhysicalKey.Enter, null);
            await Until(() => variables.Selected?.Name == made, made);
        }
        await Until(() => inspector.IsSettled && inspector.Components.Count == 1, "its value");
        window.UpdateLayout();
        Look("variables");

        shell.Arrange(desk => desk.Open(BuiltInPanels.Achievements, shell.Room));
        window.UpdateLayout();
        var achievements = Panel<AchievementsViewModel>(BuiltInPanels.Achievements);
        achievements.New().Single().Run!();
        await Until(() => achievements.IsWriting, "a name to write");
        window.KeyTextInput("Kumbara");
        window.KeyPress(Key.Enter, RawInputModifiers.None, PhysicalKey.Enter, null);
        await Until(() => achievements.Selected?.Name == "Kumbara" && inspector.IsSettled && inspector.Components.Count == 2, "an achievement");
        window.UpdateLayout();
        Look("achievements");
    }

    [AvaloniaFact]
    public async Task A_game_is_translated_with_the_keyboard()
    {
        Assert.True(await shell.OpenAsync(ProjectShelf.Make(Template.All.Single(one => one.Id == "choice"), "Fener", shelf.Home)));
        Assert.True(shell.Actions.Find("workspace-8").TryRun());
        window.UpdateLayout();
        var desk = Panel<TranslationsViewModel>(BuiltInPanels.Translations);
        await Until(() => desk.IsSettled, "the languages");
        window.UpdateLayout();
        Look("translate-own");
        await desk.AddAsync("de", null);
        await Until(() => desk.IsSettled && desk.Language?.Language == "de" && desk.Lines.Count > 20, "the texts");
        window.UpdateLayout();
        var scene = Panel<SceneViewModel>(BuiltInPanels.Scene);
        var view = Named<TranslationsView>();
        var list = view.GetVisualDescendants().OfType<ListBox>().Single(one => one.Name == "Texts");
        var first = desk.Lines.First(line => line.Row.Kind == "line");
        list.ScrollIntoView(first);
        window.UpdateLayout();
        Click(list.ContainerFromItem(first)!);
        await Until(() => desk.Selected == first && scene.IsSettled && scene.Drawn > 0, "the line is seen in its scene");
        window.UpdateLayout();
        window.KeyPress(Key.Enter, RawInputModifiers.None, PhysicalKey.Enter, null);
        window.KeyTextInput("Guten Abend, {x}.");
        await Until(() => desk.IsSettled && first.Row is { State: "done", Wrong.Why: "unknown" }, "it is translated");
        var drawn = scene.Drawn;
        window.KeyPress(Key.Enter, RawInputModifiers.Control, PhysicalKey.Enter, null);
        await Until(() => desk.Selected is { } next && next != first, "the next one");
        window.UpdateLayout();
        window.KeyTextInput("Danke.");
        await Until(() => desk.IsSettled && desk.Selected!.Row.Text == "Danke." && scene.IsSettled && scene.Drawn > drawn, "the next one is translated");
        window.UpdateLayout();
        Look("translate");
        (window.Width, window.Height) = (390, 780);
        window.UpdateLayout();
        Dispatcher.UIThread.RunJobs();
        window.UpdateLayout();
        await Until(() => desk.IsSettled, "in a phone");
        Look("translate-phone");
    }

    [AvaloniaFact]
    public async Task A_place_to_click_is_drawn_and_dragged()
    {
        Assert.True(await shell.OpenAsync(ProjectShelf.Make(Template.All.Single(one => one.Id == "choice"), "Fener", shelf.Home)));
        window.UpdateLayout();
        var scene = Panel<SceneViewModel>(BuiltInPanels.Scene);
        await Until(() => scene.IsSettled && scene.Drawn > 0, "a picture");
        scene.New().Single(one => one.Icon == "Hotspot").Run!();
        await Until(() => scene.IsSettled && scene.Spots.Any() && scene.Selected is not null, "a place");
        window.UpdateLayout();
        var stage = Named<SceneStage>();
        var before = scene.Spots.Single();
        Point At(Spot spot) => stage.TranslatePoint(new Point(stage.Picture.X + (spot.X * stage.Picture.Width / 1920), stage.Picture.Y + (spot.Y * stage.Picture.Height / 1080)), window)!.Value;
        var from = At(before.Middle);
        window.MouseDown(from, MouseButton.Left);
        window.MouseMove(from + new Point(15, 10));
        window.MouseMove(from + new Point(40, 25));
        window.MouseUp(from + new Point(40, 25), MouseButton.Left);
        await Until(() => scene.IsSettled && scene.Spots.Single().Left > before.Left + 20, "it is dragged");
        window.UpdateLayout();
        Look("spots");
    }

    [AvaloniaFact]
    public async Task A_click_on_an_issue_goes_to_its_place()
    {
        Assert.True(await shell.OpenAsync(ProjectShelf.Make(Template.All.Single(one => one.Id == "choice"), "Fener", shelf.Home)));
        var issues = Panel<IssuesViewModel>(BuiltInPanels.Issues);
        await Until(() => issues.IsKnown, "the first look");
        shell.Arrange(desk => desk.Open(BuiltInPanels.Issues, shell.Room));
        window.UpdateLayout();
        Look("issues-none");
        Assert.False(Named<Button>("Mistakes").IsVisible);

        var outline = await shell.Services!.Project.OutlineAsync();
        Task Do(string command) => shell.Services.Commands.DispatchAsync(new Core.Commands.EngineCommand((System.Text.Json.Nodes.JsonObject)System.Text.Json.Nodes.JsonNode.Parse(command)!));
        await Do($$"""{"do": "add_scene", "title": "Ada", "chapter": "{{outline.Chapters[0].Id}}"}""");
        await Do("""{"do": "add_language", "language": "en"}""");
        await Do("""{"do": "write_script", "asset": "asset:scripts/fener.luau", "text": "local a = 1\nif a the\n"}""");
        var scene = await shell.Services.Project.SceneAsync(outline.Scenes[0].Id);
        await Do($$"""{"do": "add_component", "object": "{{scene.Objects[0].Id}}", "component": {"type": "rowl.script", "data": {"code": "rowl.yok()"} } }""");
        await Until(() => issues.Rows.Count >= 4 && shell.MistakeCount == 2, "the issues");
        window.UpdateLayout();
        Look("issues");
        Assert.True(Named<Button>("Mistakes").IsVisible);

        // With the mouse to the script, and with the button above back again.
        var list = Named<ListBox>("IssueList");
        var at = issues.Rows.ToList().FindIndex(one => one.Issue.File.EndsWith(".luau", StringComparison.Ordinal));
        Click(list.ContainerFromIndex(at)!);
        await Until(() => shell.Desk.Now.Focus == BuiltInPanels.Code, "the script");
        var code = Panel<CodeViewModel>(BuiltInPanels.Code);
        await Until(() => code is { IsSettled: true, Selected.Asset: "asset:scripts/fener.luau" }, "its text");
        window.UpdateLayout();
        Assert.Equal(issues.Rows[at].Issue.Line, All<TextEditor>().Single(one => one.IsEffectivelyVisible).TextArea.Caret.Line);
        Look("issues-script");
        Click(Named<Button>("Mistakes"));
        window.UpdateLayout();
        Assert.Equal(BuiltInPanels.Issues, shell.Desk.Now.Focus);

        // And with the keyboard to the translations.
        at = issues.Rows.ToList().FindIndex(one => one.Issue.Language == "en");
        list = Named<ListBox>("IssueList");
        list.SelectedIndex = at;
        window.UpdateLayout();
        list.ContainerFromIndex(at)!.Focus();
        window.KeyPress(Key.Enter, RawInputModifiers.None, PhysicalKey.Enter, null);
        await Until(() => shell.Desk.Now.Focus == BuiltInPanels.Translations && Panel<TranslationsViewModel>(BuiltInPanels.Translations).Language?.Language == "en", "the language");

        (window.Width, window.Height) = (390, 780);
        shell.Arrange(desk => desk.Open(BuiltInPanels.Issues, shell.Room));
        window.UpdateLayout();
        Dispatcher.UIThread.RunJobs();
        window.UpdateLayout();
        Look("issues-phone");
    }

    [AvaloniaFact]
    public async Task A_mod_is_made_of_a_game()
    {
        ProjectShelf.Make(Template.All.Single(one => one.Id == "empty"), "Fener", shelf.Home);
        shell.Home!.Refresh();
        window.UpdateLayout();
        var card = Assert.Single(shell.Home.Projects);
        card.MakeMod();
        await Until(() => window.FocusManager!.GetFocusedElement() is TextBox { Name: "NewName" }, "the box for the name");
        window.UpdateLayout();
        Look("mod-new");
        var author = All<TextBox>().Single(one => one.Name == "NewAuthor");
        Assert.True(author.IsEffectivelyVisible);
        author.Focus();
        window.KeyTextInput("Ada");
        window.KeyPressQwerty(PhysicalKey.Enter, RawInputModifiers.None);
        await Until(() => shell.Panels is not null, "the project");
        window.UpdateLayout();
        Click(All<Button>().Single(one => one.Name == "Export"));
        var model = Panel<ExportViewModel>(BuiltInPanels.Export);
        await Until(() => model is { Changes: not null, Targets.Count: 1, IsSettled: true }, "what differs");
        window.UpdateLayout();
        var view = Named<ExportView>();
        T Of<T>(string name)
            where T : Control => view.GetVisualDescendants().OfType<T>().Single(one => (one.Name ?? Avalonia.Automation.AutomationProperties.GetName(one)) == name);
        // There is no game around it, so nothing of that is asked.
        Assert.False(Of<Button>("ExportIcon").IsEffectivelyVisible);
        Assert.False(Of<ToggleButton>("ExportOnlyOwn").IsEffectivelyVisible);
        Look("mod-export");

        var about = Of<TextBox>("Oyuncuya ne diyor");
        about.Focus();
        window.KeyTextInput("Fener bu gece yanmıyor.");
        window.KeyPressQwerty(PhysicalKey.Enter, RawInputModifiers.None);
        await Until(() => model.Mod!.Texts[0].About == "Fener bu gece yanmıyor.", "what players read");
        Click(Of<ToggleButton>("ModUnfold"));
        window.UpdateLayout();
        Click(Of<ToggleButton>("ModPersistent"));
        await Until(() => model.Mod!.IsPersistent, "the permission");
        var scene = new EngineCommand(new JsonObject { ["do"] = "add_scene", ["title"] = "Karanlık" });
        await shell.Services!.Commands.DispatchAsync(scene);
        await model.SetVersionAsync("7");
        await Until(() => model.Changes is { Files.Count: > 0, HasSettings: true }, "the new scene");
        window.UpdateLayout();
        Assert.Contains(Of<StackPanel>("ModChanges").GetVisualDescendants().OfType<TextBlock>(), one => one.Text == Words.Get("Export.Mod.Settings"));
        Look("mod-changed");
        // It is further down than the window goes.
        Of<Button>("ExportStart").BringIntoView();
        window.UpdateLayout();
        Click(Of<Button>("ExportStart"));
        await Until(() => model.IsWarned || model.Made.Count > 0, "the first try");
        if (model.Made.Count == 0)
        {
            window.UpdateLayout();
            Click(Of<Button>("ExportStart"));
        }
        await Until(() => model.Made.Count == 1 && !model.IsBusy, "the file");
        Assert.EndsWith(".rowlmod", model.Made[0].Name, StringComparison.Ordinal);
        window.UpdateLayout();
        Look("mod-made");
    }

    [AvaloniaFact]
    public async Task A_game_is_made_for_players()
    {
        Players.Make(Path.Combine(place, "players"), installs: true);
        File.WriteAllText(Path.Combine(Directory.CreateDirectory(Path.Combine(place, "players", "web")).FullName, "index.html"), "{{engine}} {{game}}");
        Assert.True(await shell.OpenAsync(ProjectShelf.Make(Template.All.Single(one => one.Id == "empty"), "Fener", shelf.Home)));
        window.UpdateLayout();
        Click(All<Button>().Single(one => one.Name == "Export"));
        var model = Panel<ExportViewModel>(BuiltInPanels.Export);
        await Until(() => model.Targets.Count == 7 && model.IsSettled, "the systems");
        window.UpdateLayout();
        var view = Named<ExportView>();
        T Of<T>(string name)
            where T : Control => view.GetVisualDescendants().OfType<T>().Single(one => (one.Name ?? Avalonia.Automation.AutomationProperties.GetName(one)) == name);
        await Task.Delay(100);
        Look("export");

        // The version is written when the box is left.
        var version = view.GetVisualDescendants().OfType<TextBox>().Single(one => Avalonia.Automation.AutomationProperties.GetName(one) == "Sürüm");
        version.Focus();
        version.SelectAll();
        window.KeyTextInput("1.0.0");
        window.KeyPress(Key.Enter, RawInputModifiers.None, PhysicalKey.Enter, null);
        await Until(() => model.Version == "1.0.0", "the version");
        Click(view.GetVisualDescendants().OfType<Avalonia.Controls.Primitives.ToggleButton>().Single(one => Avalonia.Automation.AutomationProperties.GetName(one) == "Linux"));
        Assert.True(model.IsChosen(model.Targets.Single(one => one.Id == "linux")));
        Click(view.GetVisualDescendants().OfType<Avalonia.Controls.Primitives.ToggleButton>().Single(one => Avalonia.Automation.AutomationProperties.GetName(one) == "Web"));
        window.UpdateLayout();

        var start = Of<Button>("ExportStart");
        start.Focus();
        window.KeyPress(Key.Enter, RawInputModifiers.None, PhysicalKey.Enter, null);
        window.KeyRelease(Key.Enter, RawInputModifiers.None, PhysicalKey.Enter, null);
        await Until(() => model.Made.Count == 3 && !model.IsBusy, "the games");
        Assert.Contains(model.Made, one => one.Name == "Fener-1.0.0-linux.zip");
        window.UpdateLayout();
        // Only one of them can be tried in a browser.
        Assert.Single(view.GetVisualDescendants().OfType<Button>(), one => one is { Name: "ExportPlay", IsVisible: true });
        // The keyboard is where it was.
        Assert.True(start.IsFocused);
        await Task.Delay(100);
        Look("export-made");

        (window.Width, window.Height) = (390, 780);
        shell.Arrange(desk => desk.Open(BuiltInPanels.Export, shell.Room));
        window.UpdateLayout();
        Dispatcher.UIThread.RunJobs();
        window.UpdateLayout();
        Look("export-phone");
    }

    [AvaloniaFact]
    public async Task Back_closes_what_is_open_and_nothing_else()
    {
        (window.MinWidth, window.Width, window.Height) = (0, 360, 760);
        Assert.True(await shell.OpenAsync(ProjectShelf.Make(Template.All.Single(one => one.Id == "empty"), "Fener", shelf.Home)));
        window.UpdateLayout();
        bool Back()
        {
            var back = new Avalonia.Interactivity.RoutedEventArgs(TopLevel.BackRequestedEvent);
            window.RaiseEvent(back);
            Dispatcher.UIThread.RunJobs();
            return back.Handled;
        }
        var menu = new MenuFlyout { Items = { new MenuItem { Header = "Fener" } } };
        menu.ShowAt(Named<Button>("More"));
        window.UpdateLayout();
        Assert.True(menu.IsOpen);
        Assert.True(Back());
        Assert.False(menu.IsOpen);
        // Android sends the same press twice.
        foreach (var open in new Action[] { () => menu.ShowAt(Named<Button>("More")), () => Assert.True(shell.Actions.Find("palette").TryRun()) })
        {
            open();
            Dispatcher.UIThread.RunJobs();
            window.UpdateLayout();
            Assert.True(menu.IsOpen || All<PaletteView>().Any());
            window.KeyPress(Key.Escape, RawInputModifiers.None, PhysicalKey.Escape, null);
            Dispatcher.UIThread.RunJobs();
            Assert.False(menu.IsOpen || All<PaletteView>().Any());
            // It is held for a while.
            window.KeyPress(Key.Escape, RawInputModifiers.None, PhysicalKey.Escape, null);
            Assert.True(Back());
        }
        // Now the system may go to where the author came from.
        Assert.False(Back());
    }

    [AvaloniaFact]
    public async Task An_option_is_written_on_a_small_phone()
    {
        (window.MinWidth, window.Width, window.Height) = (0, 320, 640);
        Assert.True(await shell.OpenAsync(ProjectShelf.Make(Template.All.Single(one => one.Id == "empty"), "Fener", shelf.Home)));
        var script = Panel<ScriptViewModel>(BuiltInPanels.Script);
        await Until(() => script.Rows.Any(row => row.Kind == Core.Script.PartKind.Line), "the scene");
        window.UpdateLayout();
        script.AddChoice();
        await Until(() => script.IsSettled && window.FocusManager!.GetFocusedElement() is TextBox, "the option");
        window.UpdateLayout();
        // A phone sends letter after letter, and the editor writes meanwhile.
        foreach (var letter in "Seslen")
        {
            window.KeyTextInput(letter.ToString());
            await Task.Delay(30);
            window.UpdateLayout();
        }
        await Until(() => script.IsSettled, "it is written");
        Assert.Equal("Seslen", script.Rows.Single(row => row.Kind == Core.Script.PartKind.Option).Text);
        var box = Assert.IsType<TextBox>(window.FocusManager!.GetFocusedElement());
        Assert.True(box.Bounds.Width > 150, $"{box.Bounds.Width}");
        Look("script-small");

        // With the keyboard there is little room, and the text needs more and more of it.
        window.Height = 380;
        window.UpdateLayout();
        box.BringIntoView();
        window.UpdateLayout();
        foreach (var letter in " karanlığa doğru ve suyun öte yanından biri yanıt verene kadar bekle, ışık sönmeden önce orada olan kim ise")
        {
            window.KeyTextInput(letter.ToString());
            Dispatcher.UIThread.RunJobs();
            window.UpdateLayout();
            Assert.True(box.IsFocused, box.Text);
        }
        await Until(() => script.IsSettled, "all of it is written");
        Assert.EndsWith("kim ise", script.Rows.Single(row => row.Kind == Core.Script.PartKind.Option).Text);
        window.Height = 640;
        window.UpdateLayout();

        script.Offer(script.Rows.First(row => row.Kind == Core.Script.PartKind.Line));
        await Until(() => All<PaletteView>().Count() == 1, "what can be added");
        window.UpdateLayout();
        Look("insert-small");
        Assert.All(All<PaletteView>().Single().GetVisualDescendants().OfType<TextBlock>().Where(one => one.DataContext is PaletteItem item && one.Text == item.Name), one => Assert.True(one.Bounds.Width >= Math.Min(one.DesiredSize.Width, 60), one.Text));
    }

    [AvaloniaFact]
    public async Task The_game_is_played_in_the_editor()
    {
        Assert.True(await shell.OpenAsync(ProjectShelf.Make(Template.All.Single(one => one.Id == "choice"), "Fener", shelf.Home)));
        var outline = await shell.Services!.Project.OutlineAsync();
        shell.Services.Selection.SelectScene(outline.Project!.StartScene);
        await shell.Services.Commands.DispatchAsync(new Core.Commands.EngineCommand(new System.Text.Json.Nodes.JsonObject { ["do"] = "add_variable", ["name"] = "altin", ["type"] = "int" }));
        Assert.True(shell.Actions.Find("workspace-1").TryRun());
        var script = Panel<ScriptViewModel>(BuiltInPanels.Script);
        await Until(() => script.Rows.Any(row => row.Kind == Core.Script.PartKind.Option), "the scene");
        var first = script.Rows.First(one => one.Kind == Core.Script.PartKind.Line);
        script.Enter(first, first.Text.Length, first.Text.Length);
        script.Rows[script.Rows.IndexOf(first) + 1].Text = "Uzaktan bir ses geldi.";
        script.Rows[script.Rows.IndexOf(first) + 1].Leave();
        await Until(() => script.IsSettled, "the second line");
        window.UpdateLayout();
        var lines = script.Rows.Where(row => row.Kind == Core.Script.PartKind.Line).ToList();

        // A click beside a line marks it.
        var row = All<ScriptRowView>().Single(one => one.DataContext == lines[1]);
        var mark = row.GetVisualDescendants().OfType<Border>().Single(one => one.Classes.Contains("mark"));
        Click(mark);
        Assert.True(script.Stops(lines[1]));
        shell.Services.Selection.SelectLine(lines[0].Part.Key);

        window.KeyPress(Key.F5, RawInputModifiers.None, PhysicalKey.F5, null);
        var game = Panel<GameViewModel>(BuiltInPanels.Game);
        await Until(() => game.State.Running, "the game");
        window.UpdateLayout();
        var surface = Named<GameSurface>();
        await Until(() => Drawn() && surface.HasPicture, "its picture");
        await Until(() => Drawn() && game.Room.State.Line == lines[0].Part.Key, "the first line");
        await Until(() => surface.IsFocused, "the keys go to the game, although nobody clicked on it");
        Look("game");

        // The player clicks until the mark holds the game.
        for (var turn = 0; turn < 40 && game.State.Stopped is null; turn++)
        {
            Click(surface);
            await Task.Delay(100);
        }
        Assert.Equal(lines[1].Part.Key, game.State.Stopped);
        await Until(() => shell.Services.Selection.Line == lines[1].Part.Key, "the line is shown");
        await Until(() => surface.IsFocused, "the keys are still those of the player and write nothing into the story");
        shell.Arrange(desk => desk.ToggleFull(BuiltInPanels.Game));
        window.UpdateLayout();
        await Task.Delay(100);
        Drawn();
        Look("game-stopped");

        // What is written into the box of a variable is its value.
        var box = Named<GameView>().GetVisualDescendants().OfType<TextBox>().Single(one => Avalonia.Automation.AutomationProperties.GetName(one) == "altin");
        box.Focus();
        box.SelectAll();
        window.KeyTextInput("12");
        window.KeyPress(Key.Enter, RawInputModifiers.None, PhysicalKey.Enter, null);
        await Until(() => game.Variables.Single(one => one.Name == "altin").Text == "12", "the value");

        // The same key goes on; then the keyboard belongs to the game.
        window.KeyPress(Key.F5, RawInputModifiers.None, PhysicalKey.F5, null);
        await Until(() => !game.State.IsStill, "it goes on");
        surface.Focus();
        for (var turn = 0; turn < 60 && game.Options.Count == 0; turn++)
        {
            window.KeyPress(Key.Space, RawInputModifiers.None, PhysicalKey.Space, " ");
            window.KeyRelease(Key.Space, RawInputModifiers.None, PhysicalKey.Space, " ");
            await Task.Delay(100);
        }
        Assert.NotEmpty(game.Options);
        await Until(() => Drawn(), "drawn");
        Look("game-options");
        var next = script.Rows.First(one => one.Kind == Core.Script.PartKind.Option);
        Click(Named<GameView>().GetVisualDescendants().OfType<Button>().Single(one => Avalonia.Automation.AutomationProperties.GetName(one) == next.Text));
        await Until(() => game.State.Scene == next.Part.To, "the next scene");

        window.KeyPress(Key.Escape, RawInputModifiers.None, PhysicalKey.Escape, null);
        window.KeyPress(Key.F5, RawInputModifiers.Shift, PhysicalKey.F5, null);
        Assert.False(game.State.Running);
        await Until(() => Drawn() && !surface.HasPicture, "it is over");
        shell.Arrange(desk => desk.LeaveFull().GoTo("flow"));
        window.UpdateLayout();
        Look("game-over");

        // On a phone the game has the whole screen, and the button that leads back ends it.
        void Back() => window.RaiseEvent(new Avalonia.Interactivity.RoutedEventArgs(TopLevel.BackRequestedEvent));
        shell.Services.Selection.SelectScene(outline.Project!.StartScene);
        await Until(() => script.Rows.Any(one => one.Part.Key == lines[1].Part.Key), "the first scene");
        script.ToggleStop(script.Rows.First(one => one.Part.Key == lines[1].Part.Key));
        (window.Width, window.Height) = (390, 780);
        shell.Arrange(desk => desk.GoTo("write").FocusOn(BuiltInPanels.Inspector));
        window.UpdateLayout();
        Dispatcher.UIThread.RunJobs();
        window.UpdateLayout();
        Assert.Equal(BuiltInPanels.Inspector, shell.Desk.Now.Focus);
        Click(Named<Button>("Play"));
        await Until(() => game.State.Running, "the game on a phone");
        await Until(() => Drawn() && All<GameSurface>().Any(one => one.HasPicture), "its picture there");
        window.UpdateLayout();
        Assert.False(Named<ToolRow>("Tools").IsVisible);
        Assert.False(Named<PhoneBar>("Places").IsVisible);
        Assert.False(Named<BoxView>().Head.IsVisible);
        Look("game-phone");
        Back();
        await Until(() => !game.Room.IsOn, "no game");
        Dispatcher.UIThread.RunJobs();
        window.UpdateLayout();
        // The author is where they were, and next where the workspace is for.
        Assert.Equal(BuiltInPanels.Inspector, shell.Desk.Now.Focus);
        Assert.True(Named<ToolRow>("Tools").IsVisible && Named<PhoneBar>("Places").IsVisible && Named<BoxView>().Head.IsVisible);
        Back();
        Assert.Equal(BuiltInPanels.Script, shell.Desk.Now.Focus);
        shell.Actions.Find("palette").TryRun();
        Assert.Single(All<PaletteView>());
        Back();
        Assert.Empty(All<PaletteView>());
        // A project that is closed in the middle of a game does not take the buttons with it.
        Click(Named<Button>("Play"));
        await Until(() => !Named<ToolRow>("Tools").IsVisible, "the whole screen");
        shell.Leave();
        Dispatcher.UIThread.RunJobs();
        Assert.True(Named<ToolRow>("Tools").IsVisible);

        static bool Drawn()
        {
            AvaloniaHeadlessPlatform.ForceRenderTimerTick();
            Dispatcher.UIThread.RunJobs();
            return true;
        }
    }

    [AvaloniaFact]
    public async Task A_scene_goes_back_with_the_mouse()
    {
        Assert.True(await shell.OpenAsync(ProjectShelf.Make(Template.All.Single(one => one.Id == "choice"), "Fener", shelf.Home)));
        var outline = await shell.Services!.Project.OutlineAsync();
        var (scene, title) = (outline.Scenes[0].Id, outline.Scenes[0].Title);
        shell.Services.Selection.SelectScene(scene);

        // What others call saving asks for a name.
        window.KeyPress(Key.S, RawInputModifiers.Control, PhysicalKey.S, null);
        window.UpdateLayout();
        Dispatcher.UIThread.RunJobs();
        var name = Named<TextBox>("MomentName");
        Assert.True(name.IsKeyboardFocusWithin);
        window.KeyTextInput("Bölüm 1 bitti");
        window.KeyPress(Key.Enter, RawInputModifiers.None, PhysicalKey.Enter, null);
        var history = Panel<HistoryViewModel>(BuiltInPanels.History);
        await Until(() => history is { IsSettled: true, Rows.Count: > 0 } && history.Rows[0].IsNamed, "the name");
        Assert.False(name.IsVisible);

        Task Do(string command) => shell.Services.Commands.DispatchAsync(new Core.Commands.EngineCommand((System.Text.Json.Nodes.JsonObject)System.Text.Json.Nodes.JsonNode.Parse(command)!));
        var content = await shell.Services.Project.SceneAsync(scene);
        var talk = content.Objects.SelectMany(one => one.Components).First(one => one.Type == "rowl.dialogue").Id;
        await Do($$"""{"do": "set", "target": "{{talk}}", "path": "/data/lines/0/text", "value": "Bu akşam deniz çok sakin."}""");
        await Do($$"""{"do": "set", "target": "{{scene}}", "path": "/title", "value": "Liman"}""");
        await Do("""{"do": "add_variable", "name": "altin", "type": "int"}""");
        await Do("""{"do": "trial"}""");
        await Until(() => history is { IsSettled: true, IsTrying: true, Rows.Count: >= 5 }, "the changes");
        window.UpdateLayout();
        Look("history");
        var list = Named<ListBox>("MomentList");
        Click(list.ContainerFromIndex(history.Rows.ToList().FindIndex(one => one.IsNamed))!);
        await Until(() => history is { IsSettled: true, Open: not null } && Named<HistoryView>().GetVisualDescendants().OfType<Image>().Any(one => one is { IsVisible: true, Source: not null }), "what is different");
        window.UpdateLayout();
        Look("history-since");
        shell.Arrange(desk => desk.ToggleFull(BuiltInPanels.History));
        window.UpdateLayout();
        Look("history-wide");
        Click(Named<HistoryView>().GetVisualDescendants().OfType<Button>().First(one => Avalonia.Automation.AutomationProperties.GetName(one) == Words.Get("History.OnlyThis", "Liman")));
        await Until(() => history.Notice is not null, "the way back");
        outline = await shell.Services.Project.OutlineAsync();
        Assert.Equal(title, outline.Scenes.Single(one => one.Id == scene).Title);
        Assert.Contains(outline.Variables, one => one.Name == "altin");

        // Everything since the trial is dropped.
        Click(Named<Button>("DropTrial"));
        await Until(() => !history.IsTrying, "the end of the trial");
        Assert.Equal("Liman", (await shell.Services.Project.OutlineAsync()).Scenes.Single(one => one.Id == scene).Title);
        (window.Width, window.Height) = (390, 780);
        window.UpdateLayout();
        Dispatcher.UIThread.RunJobs();
        await Until(() => history.IsSettled, "in a phone");
        window.UpdateLayout();
        Look("history-phone");
    }

    [AvaloniaFact]
    public async Task What_the_editor_does_is_seen_in_the_log()
    {
        Assert.True(await shell.OpenAsync(ProjectShelf.Make(Template.All.Single(one => one.Id == "choice"), "Fener", shelf.Home)));
        shell.Arrange(desk => desk.GoTo("write").Open(BuiltInPanels.Log, shell.Room));
        window.UpdateLayout();
        var log = Panel<LogViewModel>(BuiltInPanels.Log);
        await Until(() => log.Rows.Any(row => row.Record.Kind == "project.open"), "the project");
        var title = new Core.Commands.EngineCommand(new System.Text.Json.Nodes.JsonObject { ["do"] = "add_scene", ["title"] = "Ada" });
        await shell.Services!.Commands.DispatchAsync(title);
        await Until(() => log.Rows.Any(row => row.Detail.Contains("add_scene", StringComparison.Ordinal)), "the change, without anybody asking");
        Rowl.Editor.Core.Services.Activity.Note("error", "editor.crash", ("message", "Deneme"));
        // The log is one for the whole program, and other tests have mistakes of their own.
        static bool IsOurs(LogRow row) => row.Record is { Kind: "editor.crash", Message: "Deneme" };
        await Until(() => log.Rows.Any(IsOurs), "the mistake");
        window.UpdateLayout();
        Look("log");
        // More may come at any time and move the lines, so only this one is left.
        log.Query = "Deneme";
        await Until(() => log.Rows.Count == 1 && IsOurs(log.Rows[0]), "what was searched for");
        window.UpdateLayout();
        Click(Named<ListBox>("LogList").ContainerFromIndex(0)!);
        window.UpdateLayout();
        Assert.Contains("message: Deneme", log.Copied(), StringComparison.Ordinal);
        Look("log-found");
        log.Query = "";
        log.Filter = LogFilter.Everything;
        window.UpdateLayout();
        Look("log-all");
        // However much there is, the newest is what is seen, until somebody scrolls back or chooses a line.
        log.Clear();
        for (var number = 0; number < 300; number++)
        {
            Rowl.Editor.Core.Services.Activity.Note("info", "editor.many", ("number", number));
        }
        await Until(() =>
        {
            window.UpdateLayout();
            return Named<ListBox>("LogList") is { Scroll: Avalonia.Controls.ScrollViewer view } && view.Extent.Height > 3000 && view.Offset.Y >= view.Extent.Height - view.Viewport.Height - 40;
        }, "the newest line is seen");
        Assert.False(Named<Button>("Mistakes").IsVisible, "what happened once is no mistake of the project");
        (window.Width, window.Height) = (390, 780);
        window.UpdateLayout();
        Dispatcher.UIThread.RunJobs();
        window.UpdateLayout();
        Look("log-phone");
    }

    [AvaloniaFact]
    public async Task A_script_is_made_of_blocks_with_the_keys_the_mouse_and_a_finger()
    {
        Assert.True(await shell.OpenAsync(ProjectShelf.Make(Template.All.Single(one => one.Id == "choice"), "Fener", shelf.Home)));
        var scene = Panel<ScenesViewModel>(BuiltInPanels.Scenes);
        await Until(() => scene.Rows.Count > 0, "the scenes");
        Task Do(string command) => shell.Services!.Commands.DispatchAsync(new Core.Commands.EngineCommand((System.Text.Json.Nodes.JsonObject)System.Text.Json.Nodes.JsonNode.Parse(command)!));
        await Do("""{"do": "add_variable", "name": "gold", "type": "int"}""");
        shell.Arrange(desk => desk.Open(BuiltInPanels.Code, shell.Room));
        window.UpdateLayout();
        var panel = Panel<CodeViewModel>(BuiltInPanels.Code);
        await Until(() => panel.IsSettled, "that there is none");
        await panel.AddAsync();
        await Until(() => panel is { IsSettled: true, Selected: not null } && panel.Blocks.Lines.Count > 0, "a script");
        void Settle()
        {
            Dispatcher.UIThread.RunJobs();
            window.UpdateLayout();
            Dispatcher.UIThread.RunJobs();
        }
        async Task Type(string text)
        {
            Settle();
            foreach (var letter in text)
            {
                window.KeyTextInput(letter.ToString());
            }
            await Until(() => panel.IsSettled, "what was written");
            Settle();
        }
        void Press(Key key, PhysicalKey there, RawInputModifiers with = RawInputModifiers.None)
        {
            window.KeyPress(key, with, there, null);
            Settle();
        }
        Settle();
        Look("blocks-new");
        var list = Named<ListBox>("Blocks");
        var blocks = panel.Blocks;
        string Seen() => string.Join('\n', blocks.Lines.Select(line => new string(' ', line.Row.Depth) + line.Row.Text));
        Control Row(string text) => list.ContainerFromIndex(blocks.Lines.ToList().FindIndex(line => line.Row.Text.StartsWith(text, StringComparison.Ordinal)))!;

        // Only with the keys: a block is put in, its variable chosen and its number written.
        list.ContainerFromIndex(blocks.Lines.ToList().FindIndex(line => line.Row.IsAdd))!.Focus();
        Press(Key.Enter, PhysicalKey.Enter);
        await Type("Değişken değiştir");
        Look("blocks-pick");
        Press(Key.Enter, PhysicalKey.Enter);
        await Until(() => blocks.Selected?.Row.Text.StartsWith("değişken seç…", StringComparison.Ordinal) == true, "the block");
        Settle();
        Assert.True((window.FocusManager!.GetFocusedElement() as Button)?.Classes.Contains("empty"), $"at {window.FocusManager!.GetFocusedElement()}");
        Press(Key.Enter, PhysicalKey.Enter);
        await Until(() => window.FocusManager!.GetFocusedElement() is TextBox, "what can be chosen");
        await Type("gold");
        Press(Key.Enter, PhysicalKey.Enter);
        await Until(() => blocks.Selected?.Row.Text == "gold artır: 1", "the variable");
        Settle();
        Press(Key.Tab, PhysicalKey.Tab);
        Press(Key.Tab, PhysicalKey.Tab);
        var box = Assert.IsType<TextBox>(window.FocusManager!.GetFocusedElement());
        box.SelectAll();
        // On the way there is nothing that is a number, and 1. is the same as 1.
        foreach (var letter in "-1.5")
        {
            await Type(letter.ToString());
        }
        Assert.Equal("-1.5", box.Text);
        box.SelectAll();
        await Type("25");
        Assert.Same(box, window.FocusManager!.GetFocusedElement());
        Assert.Contains("rowl.var_change(\"gold\", \"add\", 25)", panel.Code.Text, StringComparison.Ordinal);
        Press(Key.Escape, PhysicalKey.Escape);
        Assert.Same(Row("gold artır: 25"), window.FocusManager!.GetFocusedElement());

        // Tab leads through the parts and then out of the list.
        for (var step = 0; step < 6 && list.IsKeyboardFocusWithin; step++)
        {
            Press(Key.Tab, PhysicalKey.Tab);
        }
        Assert.False(list.IsKeyboardFocusWithin);

        // Many things in it, some within others, and a mistake.
        panel.ShowBlocks(false);
        panel.Code.Text = """
            -- Kapıdan ilk giriş
            function on_enter()
                if rowl.var_get("gold") >= 10 and not rowl.var_get("yok") then
                    rowl.var_change("gold", "add", -10)
                    rowl.play("asset:audio/kapi.ogg", {channel = "music", gain = 0.5})
                else
                    rowl.var_set("gold", rowl.var_get("gold") * 2 + 1)
                end
                for i = 1, 3 do
                    rowl.uc(i)
                end
            end

            """;
        panel.ShowBlocks(true);
        await Until(() => panel.IsSettled && panel.Code.Mistakes.Count == 2 && blocks.Lines.Count > 8, "the script");
        Settle();
        Look("blocks");

        // With the mouse: a block is dragged into another part.
        var from = Row("gold artır: -10");
        var to = Row("3 kez yap");
        Point Middle(Control one) => one.TranslatePoint(new Point(one.Bounds.Width - 60, one.Bounds.Height / 2), window)!.Value;
        window.MouseDown(Middle(from), MouseButton.Left);
        window.MouseMove(Middle(from) + new Point(0, 12), RawInputModifiers.LeftMouseButton);
        window.MouseMove(Middle(to), RawInputModifiers.LeftMouseButton);
        Settle();
        Look("blocks-drag");
        window.MouseUp(Middle(to), MouseButton.Left);
        await Until(() => panel.IsSettled, "the move");
        Settle();
        Assert.Contains("  3 kez yap".TrimStart(), Seen(), StringComparison.Ordinal);
        Assert.Contains("3 do\n        rowl.var_change(\"gold\", \"add\", -10)\n        rowl.uc(i)\n    end\n", panel.Code.Text, StringComparison.Ordinal);
        window.KeyPress(Key.Z, RawInputModifiers.Control, PhysicalKey.Z, null);
        await Until(() => panel.IsSettled && Seen().Contains("  gold artır: -10\n", StringComparison.Ordinal), "it back");

        // A click on what is wrong goes to its block.
        Settle();
        Click(Named<CodeView>().GetVisualDescendants().OfType<Button>().Last(one => one.Classes.Contains("row") && one.IsEffectivelyVisible));
        Settle();
        Assert.StartsWith("rowl.uc", blocks.Selected!.Row.Text, StringComparison.Ordinal);

        (window.Width, window.Height) = (390, 780);
        Settle();
        await Until(() => panel.IsSettled, "in a phone");
        Look("blocks-phone");
    }

    [AvaloniaFact]
    public async Task A_condition_is_put_together_in_the_story()
    {
        Assert.True(await shell.OpenAsync(ProjectShelf.Make(Template.All.Single(one => one.Id == "choice"), "Fener", shelf.Home)));
        var script = Panel<ScriptViewModel>(BuiltInPanels.Script);
        await Until(() => script.Rows.Any(one => one.Kind == PartKind.Option), "the options");
        await shell.Services!.Commands.DispatchAsync(new Core.Commands.EngineCommand((System.Text.Json.Nodes.JsonObject)System.Text.Json.Nodes.JsonNode.Parse("""{"do": "add_variable", "name": "gold", "type": "int"}""")!));
        var row = script.Rows.First(one => one.Kind == PartKind.Option);
        row.When = "gold >= 3";
        await Until(() => script.Rows.First(one => one.Kind == PartKind.Option).Part.When == "gold >= 3", "the condition");
        void Settle()
        {
            Dispatcher.UIThread.RunJobs();
            window.UpdateLayout();
            Dispatcher.UIThread.RunJobs();
        }
        ConditionBox Box() => All<ConditionBox>().First(one => one.IsEffectivelyVisible);
        await Until(() =>
        {
            Settle();
            return All<ConditionBox>().Any(one => one.IsEffectivelyVisible) && Box().GetVisualDescendants().OfType<Button>().Any(one => one.Classes.Contains("part") && one.IsEffectivelyVisible);
        }, "its blocks");
        Look("condition");
        var number = Box().GetVisualDescendants().OfType<TextBox>().Single(one => one.IsEffectivelyVisible);
        number.Focus();
        number.SelectAll();
        window.KeyTextInput("12");
        await Until(() => script.Rows.First(one => one.Kind == PartKind.Option).When == "gold >= 12", "what was written");
        Settle();
        Assert.True(number.IsFocused);

        // Whoever would rather write does so.
        Click(Box().GetVisualDescendants().OfType<Button>().Single(one => Avalonia.Automation.AutomationProperties.GetName(one) == Words.Get("Block.ShowCode")));
        Settle();
        var text = Assert.IsType<TextBox>(window.FocusManager!.GetFocusedElement());
        Assert.Equal("gold >= 12", text.Text);
        text.SelectAll();
        window.KeyTextInput("gold >");
        Settle();
        Assert.True(text.IsFocused);
        await Until(() => script.Rows.First(one => one.Kind == PartKind.Option).When == "gold >", "a mistake");
        Look("condition-text");
    }

    [AvaloniaFact]
    public async Task A_line_with_a_mistake_is_marked_in_a_script()
    {
        Assert.True(await shell.OpenAsync(ProjectShelf.Make(Template.All.Single(one => one.Id == "choice"), "Fener", shelf.Home)));
        var scene = Panel<ScenesViewModel>(BuiltInPanels.Scenes);
        await Until(() => scene.Rows.Count > 0, "the scenes");
        shell.Arrange(desk => desk.Open(BuiltInPanels.Code, shell.Room));
        window.UpdateLayout();
        var panel = Panel<CodeViewModel>(BuiltInPanels.Code);
        await Until(() => panel.IsSettled, "that there is none");
        window.UpdateLayout();
        Look("code-empty");
        panel.ShowBlocks(false);
        await panel.AddAsync();
        await Until(() => panel is { IsSettled: true, Selected: not null }, "a script");
        window.UpdateLayout();
        var view = Named<CodeView>();
        var text = view.GetVisualDescendants().OfType<TextEditor>().Single();
        void Press(Key key, PhysicalKey there, RawInputModifiers with = RawInputModifiers.None) => window.KeyPress(key, with, there, null);

        // In the empty line of the first function: its words are offered, and one is taken.
        text.TextArea.Focus();
        text.CaretOffset = text.Text.IndexOf("on_enter()", StringComparison.Ordinal) + "on_enter()".Length;
        Press(Key.Enter, PhysicalKey.Enter);
        Assert.Equal("    ", text.Document.GetText(text.Document.GetLineByOffset(text.CaretOffset)));
        foreach (var letter in "rowl.var")
        {
            window.KeyTextInput(letter.ToString());
        }
        window.UpdateLayout();
        Look("code-words");
        Press(Key.Down, PhysicalKey.ArrowDown);
        Press(Key.Tab, PhysicalKey.Tab);
        Assert.Contains("    rowl.var_set\n", text.Text, StringComparison.Ordinal);
        window.KeyTextInput("(\"yokki\", 1)");
        await Until(() => panel.IsSettled && panel.Code.Mistakes.Count == 1, "the mistake");
        window.UpdateLayout();
        var line = panel.Code.Mistakes[0].Line;
        Assert.Equal(text.Document.GetLineByOffset(text.CaretOffset).LineNumber, line);
        Look("code");

        // Its line is seen in another color than the others.
        var picture = window.CaptureRenderedFrame()!;
        Color Left(int number)
        {
            var area = text.TextArea.TextView;
            var top = area.GetVisualTopByDocumentLine(number) - area.ScrollOffset.Y + 8;
            return At(picture, area.TranslatePoint(new Point(1, top), window)!.Value);
        }
        Assert.NotEqual(Left(line), Left(line + 1));
        Assert.Equal(Left(line + 1), Left(line - 1));

        // A click on it goes there from anywhere.
        text.CaretOffset = 0;
        Click(view.GetVisualDescendants().OfType<Button>().Single(one => one.Classes.Contains("row") && one.IsEffectivelyVisible));
        Assert.Equal(line, text.TextArea.Caret.Line);
        Assert.True(text.TextArea.IsKeyboardFocusWithin);
        panel.PickBeginning();
        Dispatcher.UIThread.RunJobs();
        window.UpdateLayout();
        Look("code-insert");
        Press(Key.Escape, PhysicalKey.Escape);
        panel.Code.Insert("function on_exit()\n    \nend\n");
        Assert.EndsWith("    function on_exit()\n        ", text.Text[..text.CaretOffset], StringComparison.Ordinal);
        (window.Width, window.Height) = (390, 780);
        window.UpdateLayout();
        Dispatcher.UIThread.RunJobs();
        window.UpdateLayout();
        await Until(() => panel.IsSettled, "in a phone");
        Look("code-phone");
    }

    private static unsafe Color At(Avalonia.Media.Imaging.WriteableBitmap picture, Point place)
    {
        using var pixels = picture.Lock();
        var at = (byte*)pixels.Address + ((int)place.Y * pixels.RowBytes) + ((int)place.X * 4);
        return Color.FromRgb(at[0], at[1], at[2]);
    }

    /// <summary>The panel goes while its box for the name has the keyboard.</summary>
    [AvaloniaFact]
    public async Task Who_goes_away_while_a_name_is_written_keeps_it()
    {
        Assert.True(await shell.OpenAsync(ProjectShelf.Make(Template.All.Single(one => one.Id == "novel"), "Fener", shelf.Home)));
        Assert.True(shell.Actions.Find("workspace-4").TryRun());
        window.UpdateLayout();
        var cast = Panel<CharactersViewModel>(BuiltInPanels.Characters);
        await Until(() => cast.IsSettled, "the characters");
        await cast.AddCharacterAsync();
        await Until(() => window.FocusManager!.GetFocusedElement() is TextBox { Name: "Rename" }, "the box");
        window.KeyTextInput("Nuri");
        shell.Arrange(desk => desk.GoTo("write"));
        window.UpdateLayout();
        Assert.Contains(window.GetVisualDescendants().OfType<BoxView>(), one => one.Front == BuiltInPanels.Script);
        Assert.DoesNotContain(window.GetVisualDescendants().OfType<BoxView>(), one => one.Front == BuiltInPanels.Characters);
        await Until(() => cast.Characters.Any(one => one.Name == "Nuri"), "the name");
    }

    [AvaloniaFact]
    public async Task A_character_is_made_from_images()
    {
        Assert.True(await shell.OpenAsync(ProjectShelf.Make(Template.All.Single(one => one.Id == "novel"), "Fener", shelf.Home)));
        Assert.True(shell.Actions.Find("workspace-4").TryRun());
        window.UpdateLayout();
        var cast = Panel<CharactersViewModel>(BuiltInPanels.Characters);
        await Until(() => cast.IsSettled, "the characters");
        foreach (var known in cast.Characters.Select(one => one.Id).ToList())
        {
            cast.ChooseCharacter(known);
            cast.List = CastList.Characters;
            cast.Do("remove");
            await Until(() => cast.IsSettled && cast.Characters.All(one => one.Id != known), "only our own");
        }
        window.UpdateLayout();
        Look("cast-empty");

        var outside = Directory.CreateDirectory(Path.Combine(place, "outside")).FullName;
        async Task<DataTransfer> Drawn(params (string Name, Action<DrawingContext> Draw)[] images)
        {
            var all = new DataTransfer();
            foreach (var (name, draw) in images)
            {
                var path = Path.Combine(outside, name + ".png");
                using var bitmap = new Avalonia.Media.Imaging.RenderTargetBitmap(new PixelSize(300, 400));
                using (var context = bitmap.CreateDrawingContext())
                {
                    draw(context);
                }
                bitmap.Save(path, new Avalonia.Media.Imaging.PngBitmapEncoderOptions());
                all.Add(DataTransferItem.CreateFile((await window.StorageProvider.TryGetFileFromPathAsync(path))!));
            }
            return all;
        }
        void Drop(IDataTransfer what, Visual at)
        {
            foreach (var step in new[] { Avalonia.Input.Raw.RawDragEventType.DragEnter, Avalonia.Input.Raw.RawDragEventType.DragOver, Avalonia.Input.Raw.RawDragEventType.Drop })
            {
                window.DragDrop(Middle(at), step, what, DragDropEffects.Copy | DragDropEffects.Move);
            }
        }
        async Task Settled(Func<bool> reached, string what)
        {
            await Until(() => cast is { IsSettled: true, IsBusy: false } && reached(), what);
            Dispatcher.UIThread.RunJobs();
            window.UpdateLayout();
        }
        void Body(DrawingContext context)
        {
            context.DrawEllipse(Brushes.SteelBlue, null, new Point(150, 390), 110, 150);
            context.DrawEllipse(Brushes.PeachPuff, null, new Point(150, 150), 80, 95);
        }
        Action<DrawingContext> Face(double smile) => context =>
        {
            context.DrawEllipse(Brushes.Black, null, new Point(120, 140), 8, 12);
            context.DrawEllipse(Brushes.Black, null, new Point(180, 140), 8, 12);
            context.DrawGeometry(null, new Pen(Brushes.Firebrick, 6), Geometry.Parse(FormattableString.Invariant($"M115,195 Q150,{195 + smile} 185,195")));
        };
        void Hair(DrawingContext context) => context.DrawGeometry(Brushes.SaddleBrown, null, Geometry.Parse("M60,190 Q50,40 150,40 Q250,40 240,190 Q225,95 150,95 Q75,95 60,190Z"));

        var view = Named<CharactersView>();
        ListBox List(CastList which) => view.GetVisualDescendants().OfType<ListBox>().Single(list => list.Name == which.ToString());
        ListBoxItem Of(CastList which, string name) => List(which).GetVisualDescendants().OfType<ListBoxItem>().Single(item => item.IsVisible
            && item.DataContext switch { CastTile tile => tile.Name, LayerTile layer => layer.Name, _ => "" } == name);
        var stage = view.GetVisualDescendants().OfType<CastView>().Single(one => one.Name == "Stage");

        Drop(await Drawn(("Lale", Body)), view);
        await Settled(() => cast.Current?.Name == "Lale", "a character");
        Drop(await Drawn(("Yüz", Face(10)), ("Saç", Hair)), List(CastList.Layers));
        await Settled(() => cast.Layers.Count == 3, "its layers");
        Click(Of(CastList.Layers, "Yüz"));
        Assert.Equal(1, cast.Layer);
        Drop(await Drawn(("mutlu", Face(50)), ("üzgün", Face(-40)), ("şaşkın", Face(0))), List(CastList.Expressions));
        await Settled(() => cast.Expressions.Count == 4 && cast.Expression == "mutlu", "its expressions");
        await Until(() => stage.IsReady, "the pictures");
        Look("cast");

        // What is seen is what the game shows: another mouth on the same face.
        var inspector = Panel<InspectorViewModel>(BuiltInPanels.Inspector);
        await Until(() => inspector.Components is [{ Title: "mutlu · Yüz" }, ..], "its values");
        Click(Of(CastList.Expressions, "üzgün"));
        Assert.Equal("üzgün", cast.Expression);
        window.KeyPressQwerty(PhysicalKey.F2, RawInputModifiers.None);
        await Until(() => window.FocusManager!.GetFocusedElement() is TextBox { Name: "Rename" }, "the box");
        window.KeyTextInput("kırgın");
        Look("cast-name");
        window.KeyPressQwerty(PhysicalKey.Enter, RawInputModifiers.None);
        await Settled(() => cast.Expression == "kırgın" && cast.Expressions.Any(one => one.Name == "kırgın"), "the new name");
        Assert.True(Of(CastList.Expressions, "kırgın").IsFocused);

        // The keys take a layer behind another one, and the focus stays with it.
        Click(Of(CastList.Layers, "Saç"));
        window.KeyPressQwerty(PhysicalKey.ArrowDown, RawInputModifiers.Control | RawInputModifiers.Shift);
        await Settled(() => cast.Layers[1].Name == "Saç" && cast.Layer == 1, "the hair is behind the face");
        Assert.True(Of(CastList.Layers, "Saç").IsFocused);

        Click(view.GetVisualDescendants().OfType<Button>().Single(button => button.Content as string == Words.Get("Character.Speaking")));
        Assert.True(stage.Speaks);

        // As many expressions as anybody likes, and only those that are seen exist.
        cast.List = CastList.Expressions;
        var commands = new System.Text.Json.Nodes.JsonArray([.. Enumerable.Range(1, 500).Select(number => System.Text.Json.Nodes.JsonNode.Parse(
            $"{{\"do\": \"set\", \"target\": \"{cast.Current!.Id}\", \"path\": \"/expressions/ifade {number}\", \"value\": {{}}}}"))]);
        await shell.Services!.Commands.DispatchAsync(new Rowl.Editor.Core.Commands.EngineCommand(new System.Text.Json.Nodes.JsonObject { ["do"] = "many", ["label"] = "set", ["commands"] = commands }));
        await Settled(() => cast.Expressions.Count == 504, "all of them");
        Assert.InRange(List(CastList.Expressions).GetVisualDescendants().OfType<ListBoxItem>().Count(), 4, 80);
        await shell.UndoCommand.ExecuteAsync(null);
        await Settled(() => cast.Expressions.Count == 4, "the first ones");

        // On a phone the same is above each other.
        (window.MinWidth, window.Width) = (0, 390);
        window.Classes.Add("touch");
        window.UpdateLayout();
        shell.Services.Events.Publish(new PanelAsked(BuiltInPanels.Characters));
        window.UpdateLayout();
        await Task.Delay(100);
        Look("cast-phone");
        // The buttons are in one row, and the workspaces where the thumb is.
        Assert.InRange(Named<ToolRow>("Tools").Bounds.Height, 1, 60);
        Assert.False(Named<WorkspaceBar>().IsEffectivelyVisible);
        Assert.True(Named<PhoneBar>("Places").IsEffectivelyVisible);
        view = Named<CharactersView>();
        Assert.False(List(CastList.Layers).IsEffectivelyVisible);
        Click(view.GetVisualDescendants().OfType<Button>().Single(button => button.Content as string == Words.Get("Character.Layers")));
        window.UpdateLayout();
        Assert.True(List(CastList.Layers).IsEffectivelyVisible);
        Look("cast-phone-layers");
    }

    [AvaloniaFact]
    public async Task Trees_are_changed_with_mouse_fingers_and_keys()
    {
        Assert.True(await shell.OpenAsync(ProjectShelf.Make(Template.All.Single(one => one.Id == "novel"), "Fener", shelf.Home)));
        Assert.True(shell.Actions.Find("workspace-3").TryRun());
        window.UpdateLayout();
        var (scenes, objects) = (Panel<ScenesViewModel>(BuiltInPanels.Scenes), Panel<ObjectsViewModel>(BuiltInPanels.Objects));
        await Until(() => objects.Rows.Count == 3, "objects");
        window.UpdateLayout();
        string Names() => string.Join('|', objects.Rows.Select(row => new string('>', row.Depth) + row.Name));
        ListBoxItem Of(TreeViewModel tree, string id) => All<ListBoxItem>().Single(item => item.DataContext is TreeRow row && row.Id == id && tree.Rows.Contains(row));
        Point At(string id, double part) => Of(objects, id).TranslatePoint(new Point(90, Of(objects, id).Bounds.Height * part), window)!.Value;
        var (talk, keeper, back) = (objects.Rows[0], objects.Rows[1], objects.Rows[2]);
        async Task Becomes(string names)
        {
            await Until(() => Names() == names, $"{names}, and not {Names()}");
            window.UpdateLayout();
        }

        // Dragged with a mouse: behind the other one, on it, and nowhere with Escape.
        Drag(At(keeper.Id, 0.5), At(back.Id, 0.9));
        await Becomes($"{talk.Name}|{back.Name}|{keeper.Name}");
        Drag(At(keeper.Id, 0.5), At(back.Id, 0.1));
        await Becomes($"{talk.Name}|{keeper.Name}|{back.Name}");
        Drag(At(keeper.Id, 0.5), At(back.Id, 0.5));
        await Becomes($"{talk.Name}|{back.Name}|>{keeper.Name}");
        window.MouseDown(At(keeper.Id, 0.5), MouseButton.Left);
        window.MouseMove(At(talk.Id, 0.1), RawInputModifiers.LeftMouseButton);
        window.KeyPressQwerty(PhysicalKey.Escape, RawInputModifiers.None);
        window.MouseUp(At(talk.Id, 0.1), MouseButton.Left);
        Look("tree");
        // The keys close and open, and go to what it is in.
        Click(Of(objects, keeper.Id));
        Assert.Equal(keeper.Id, objects.Selected?.Id);
        window.KeyPressQwerty(PhysicalKey.ArrowLeft, RawInputModifiers.None);
        Assert.Equal(back.Id, objects.Selected?.Id);
        window.KeyPressQwerty(PhysicalKey.ArrowLeft, RawInputModifiers.None);
        await Becomes($"{talk.Name}|{back.Name}");
        Dispatcher.UIThread.RunJobs();
        window.KeyPressQwerty(PhysicalKey.ArrowRight, RawInputModifiers.None);
        await Becomes($"{talk.Name}|{back.Name}|>{keeper.Name}");

        // A finger that rests takes it, and one that goes on at once does not.
        var finger = window.TouchBegin(At(keeper.Id, 0.5));
        await Task.Delay(550);
        window.TouchMove(finger, At(back.Id, 0.4));
        window.TouchMove(finger, At(back.Id, 0.1));
        window.TouchEnd(finger, At(back.Id, 0.1));
        await Becomes($"{talk.Name}|{keeper.Name}|{back.Name}");
        finger = window.TouchBegin(At(keeper.Id, 0.5));
        window.TouchMove(finger, At(back.Id, 0.5));
        window.TouchMove(finger, At(back.Id, 0.9));
        window.TouchEnd(finger, At(back.Id, 0.9));
        await Task.Delay(100);
        Assert.Equal($"{talk.Name}|{keeper.Name}|{back.Name}", Names());

        // F2 writes the name where it stands; Escape keeps the old one.
        Click(Of(objects, keeper.Id));
        window.KeyPressQwerty(PhysicalKey.F2, RawInputModifiers.None);
        await Until(() => window.FocusManager!.GetFocusedElement() is TextBox { Name: "Rename" }, "the box");
        window.KeyTextInput("Bekçi 2");
        Look("tree-name");
        window.KeyPressQwerty(PhysicalKey.Enter, RawInputModifiers.None);
        await Becomes($"{talk.Name}|Bekçi 2|{back.Name}");
        Dispatcher.UIThread.RunJobs();
        window.KeyPressQwerty(PhysicalKey.F2, RawInputModifiers.None);
        window.KeyTextInput("Yanlış");
        window.KeyPressQwerty(PhysicalKey.Escape, RawInputModifiers.None);
        Assert.Equal($"{talk.Name}|Bekçi 2|{back.Name}", Names());
        // What is written is kept when somebody goes elsewhere.
        window.KeyPressQwerty(PhysicalKey.F2, RawInputModifiers.None);
        window.KeyTextInput("Bekçi 3");
        Click(Of(scenes, scenes.Rows[1].Id));
        await Until(() => Names().Contains("Bekçi 3", StringComparison.Ordinal), "the name");
        window.UpdateLayout();

        // The eye and the lock are in the row.
        Button Mark(string id, int at) => Of(objects, id).GetVisualDescendants().OfType<Button>().Where(button => button.Classes.Contains("mark")).ElementAt(at);
        Click(Mark(keeper.Id, 0));
        await Until(() => objects.Rows.Any(row => row.Id == keeper.Id && !row.IsOn), "hidden");
        window.UpdateLayout();
        Click(Mark(keeper.Id, 1));
        await Until(() => objects.Rows.Any(row => row.Id == keeper.Id && row.IsLocked), "locked");
        window.UpdateLayout();
        Look("tree-marks");

        // A scene goes into another chapter.
        scenes.New()[1].Run!();
        await Until(() => window.FocusManager!.GetFocusedElement() is TextBox { Name: "Rename" }, "a name for the chapter");
        window.KeyTextInput("Son");
        window.KeyPressQwerty(PhysicalKey.Enter, RawInputModifiers.None);
        await Until(() => scenes.Rows[^1].Name == "Son", "the chapter");
        window.UpdateLayout();
        var moved = scenes.Rows[1];
        Drag(Middle(Of(scenes, moved.Id)), Middle(Of(scenes, scenes.Rows[^1].Id)));
        await Until(() => scenes.Rows[^1].Id == moved.Id, "it is there");
        Assert.Null(scenes.Notice);
        Assert.Null(objects.Notice);
    }

    [AvaloniaFact]
    public async Task Every_kind_of_value_has_its_own_control()
    {
        Assert.True(await shell.OpenAsync(ProjectShelf.Make(Template.All.Single(one => one.Id == "novel"), "Fener", shelf.Home)));
        Assert.True(shell.Actions.Find("workspace-3").TryRun());
        window.Height = 1400;
        window.UpdateLayout();
        var (objects, inspector) = (Panel<ObjectsViewModel>(BuiltInPanels.Objects), Panel<InspectorViewModel>(BuiltInPanels.Inspector));
        await Until(() => objects.Rows.Count == 3, "objects");
        objects.Selected = objects.Rows[1];
        await Until(() => inspector.IsSettled && inspector.Components.Count > 2, "components");
        window.UpdateLayout();
        Look("inspector");
        T Of<T>(string name)
            where T : Control => All<T>().Single(control => Avalonia.Automation.AutomationProperties.GetName(control) == name && control.IsEffectivelyVisible);
        FieldViewModel Field(string name) => inspector.Components.SelectMany(component => component.Fields).First(field => field.Name == name);

        // Two numbers beside each other.
        var place = Field(Words.Get("Schema.Transform.Position"));
        var x = Of<TextBox>($"{place.Name} X");
        x.Focus();
        x.SelectAll();
        window.KeyTextInput("123");
        await Until(() => place.CanReset, "another place");
        Assert.Equal("123", place.Text);
        // A choice, in words.
        var fit = inspector.Components.SelectMany(component => component.Fields).First(field => field.Kind == FieldKind.Choice);
        var list = All<ComboBox>().First(box => box.IsEffectivelyVisible);
        list.SelectedItem = fit.Choices.First(one => one.Value != fit.Text);
        Assert.Equal(((FieldChoice)list.SelectedItem).Value, fit.Text);
        // A file is chosen from a list, and another image is seen then.
        PickList? asked = null;
        shell.Picking += picks => asked = picks;
        var image = inspector.Components.SelectMany(component => component.Fields).First(field => field.Kind == FieldKind.Pick);
        Click(All<Button>().First(button => button.IsEffectivelyVisible && Avalonia.Automation.AutomationProperties.GetName(button)?.StartsWith($"{image.Name}: ", StringComparison.Ordinal) == true
            && !button.Classes.Contains("small")));
        await Until(() => asked is not null, "the list");
        window.UpdateLayout();
        window.KeyPressQwerty(PhysicalKey.Escape, RawInputModifiers.None);
        window.UpdateLayout();

        // Closed, all fields of the component are away, also for somebody who cannot see.
        var part = inspector.Components[^1];
        Click(Of<Button>(part.Title));
        window.UpdateLayout();
        Assert.Empty(part.Fields);
        Click(Of<Button>(part.Title));
        // One more component, with a list in it.
        inspector.New().SelectMany(group => group.Inside!).Single(one => one.Name == Words.Get("Schema.Choice")).Run!();
        await Until(() => inspector.IsSettled && inspector.Components.Any(one => one.Title == Words.Get("Schema.Choice")), "the choice");
        window.UpdateLayout();
        var options = Field(Words.Get("Schema.Choice.Options"));
        Click(Of<Button>(Words.Get("Inspector.AddItem", options.Name)));
        await Until(() => options.Summary == "1", "an option");
        window.UpdateLayout();
        Look("inspector-list");
        // In a small panel the names are above.
        window.Width = 700;
        Dispatcher.UIThread.RunJobs();
        window.UpdateLayout();
        Look("inspector-small");
    }

    [AvaloniaFact]
    public async Task A_scene_is_seen_larger_and_several_are_selected()
    {
        Assert.True(await shell.OpenAsync(ProjectShelf.Make(Template.All.Single(one => one.Id == "novel"), "Fener", shelf.Home)));
        Assert.True(shell.Actions.Find("workspace-3").TryRun());
        window.UpdateLayout();
        shell.Arrange(desk => desk.Close(BuiltInPanels.Assets));
        var scene = Panel<SceneViewModel>(BuiltInPanels.Scene);
        await Until(() => scene.Things.Count == 3 && scene.IsSettled, "the picture");
        window.UpdateLayout();
        var (stage, view) = (Named<SceneStage>(), Named<CopySceneView>());
        var (back, keeper, box) = (scene.Things[0].Id, scene.Things[1].Id, scene.Things[2].Id);
        Point On(double x, double y) => stage.TranslatePoint(
            new Point(stage.Picture.X + (x * stage.Picture.Width / 1920), stage.Picture.Y + (y * stage.Picture.Width / 1920)), window)!.Value;
        async Task Rest()
        {
            await Until(() => scene.IsSettled, "rest");
            Assert.Null(scene.Notice);
            window.UpdateLayout();
        }
        void Press(Point at, RawInputModifiers held = RawInputModifiers.None)
        {
            window.MouseMove(at, held);
            window.MouseDown(at, MouseButton.Left, held);
            window.MouseUp(at, MouseButton.Left, held);
        }

        // Shift selects one more, and one less.
        Press(On(1440, 400));
        Assert.Equal([keeper], scene.Selection);
        var words = scene.Things[2].Middle;
        Press(On(words.X, words.Y), RawInputModifiers.Shift);
        Assert.Equal([keeper, box], scene.Selection);
        await Rest();
        Look("scene-several");
        // The list shows both.
        var objects = Panel<ObjectsViewModel>(BuiltInPanels.Objects);
        Assert.Equal(new[] { keeper, box }.Order(), objects.Rows.Where(row => row.IsChosen).Select(row => row.Id).Order());
        // They go together, and the background stays.
        var (left, top) = (scene.Chosen[0].Left, scene.Chosen[1].Left);
        window.MouseMove(On(1440, 400));
        window.MouseDown(On(1440, 400), MouseButton.Left);
        window.MouseMove(On(1300, 400), RawInputModifiers.Control);
        window.MouseMove(On(1240, 400), RawInputModifiers.Control);
        Assert.True(scene.IsHeld);
        window.MouseUp(On(1240, 400), MouseButton.Left);
        await Rest();
        Assert.Equal(left - 200, scene.Chosen[0].Left, 3.0);
        Assert.Equal(top - 200, scene.Chosen[1].Left, 3.0);
        Assert.Equal(0, scene.Things[0].Left, 0.01);
        // Only pressed, the one under the mouse is left.
        Press(On(1240, 400));
        Assert.Equal([keeper], scene.Selection);

        // A box from the empty sky around the keeper.
        window.KeyPressQwerty(PhysicalKey.Escape, RawInputModifiers.None);
        Assert.Empty(scene.Selection);
        var from = On(200, 100);
        window.MouseDown(from, MouseButton.Left);
        window.MouseMove(On(700, 300));
        window.MouseMove(On(1300, 500));
        window.CaptureRenderedFrame();
        window.MouseUp(On(1300, 500), MouseButton.Left);
        Assert.Equal([keeper], scene.Selection);

        // The wheel makes the picture larger where the mouse is, and grips are still where the object is.
        var whole = stage.Picture;
        var at = On(1240, 400);
        window.MouseMove(at);
        for (var step = 0; step < 6; step++)
        {
            window.MouseWheel(at, new Vector(0, 1));
        }
        window.UpdateLayout();
        Assert.Equal(whole.Width * Math.Pow(1.15, 6), stage.Picture.Width, 0.5);
        Assert.Equal(0, Point.Distance(at, On(1240, 400)), 0.01);
        await Rest();
        Look("scene-larger");
        Press(at);
        Assert.Equal([keeper], scene.Selection);
        // The middle button pulls the picture.
        var x = stage.Picture.X;
        window.MouseDown(at, MouseButton.Middle);
        window.MouseMove(at - new Point(50, 0));
        window.MouseMove(at - new Point(100, 0));
        window.MouseUp(at - new Point(100, 0), MouseButton.Middle);
        Assert.Equal(x - 100, stage.Picture.X, 0.01);
        Assert.True(shell.Actions.Find("fit").TryRun());
        Assert.Equal(whole, stage.Picture);
        Assert.True(shell.Actions.Find("larger").TryRun());
        Assert.Equal(whole.Width * 1.25, stage.Picture.Width, 0.5);
        Assert.True(shell.Actions.Find("fit").TryRun());

        // Two fingers beside the selected object make the picture larger, and nothing is changed.
        await Rest();
        var before = scene.Selected!.Corners;
        var (first, second) = (On(200, 200), On(500, 200));
        var (one, other) = (window.TouchBegin(first), window.TouchBegin(second));
        window.TouchMove(one, first - new Point(40, 0));
        window.TouchMove(other, second + new Point(40, 0));
        window.TouchEnd(one, first - new Point(40, 0));
        window.TouchEnd(other, second + new Point(40, 0));
        Assert.True(view.Lens.Zoom > 1.5, $"{view.Lens.Zoom}");
        // One finger looks around then.
        var y = stage.Picture.Y;
        var beside = On(300, 300);
        one = window.TouchBegin(beside);
        window.TouchMove(one, beside + new Point(0, 30));
        window.TouchMove(one, beside + new Point(0, 40));
        window.TouchEnd(one, beside + new Point(0, 40));
        Assert.Equal(y + 40, stage.Picture.Y, 0.01);
        Assert.Equal([keeper], scene.Selection);
        // Only touched, the sky is selected; and pulled again it still does not go away.
        one = window.TouchBegin(On(300, 300));
        window.TouchEnd(one, On(300, 300));
        Assert.Equal([back], scene.Selection);
        view.Lens.Fit();
        await Rest();
        Assert.Equal(before, scene.Things.Single(thing => thing.Id == keeper).Corners);
        // Without any key, one after the other.
        scene.Select(keeper);
        scene.IsSeveral = true;
        window.UpdateLayout();
        one = window.TouchBegin(On(words.X - 200, words.Y));
        window.TouchEnd(one, On(words.X - 200, words.Y));
        Assert.Equal([keeper, box], scene.Selection);

        // The same in the list: with a key held, and with the arrows.
        scene.Select(null);
        var list = window.GetVisualDescendants().OfType<TreePanel>().Single(panel => panel.DataContext == objects).GetVisualDescendants().OfType<ListBox>().Single();
        Point Row(string id)
        {
            window.UpdateLayout();
            var item = list.ContainerFromIndex(objects.Rows.ToList().FindIndex(row => row.Id == id))!;
            return item.TranslatePoint(new Point(60, item.Bounds.Height / 2), window)!.Value;
        }
        Press(Row(box));
        Press(Row(back), RawInputModifiers.Control);
        Assert.Equal([box, back], scene.Selection);
        Look("objects-several");
        Press(Row(back), RawInputModifiers.Control);
        Assert.Equal([box], scene.Selection);
        window.KeyPressQwerty(PhysicalKey.ArrowDown, RawInputModifiers.Shift);
        window.KeyPressQwerty(PhysicalKey.ArrowDown, RawInputModifiers.Shift);
        Assert.Equal([box, keeper, back], scene.Selection);
        window.KeyPressQwerty(PhysicalKey.ArrowUp, RawInputModifiers.Shift);
        Assert.Equal([box, keeper], scene.Selection);
        await Rest();
    }

    [AvaloniaFact]
    public async Task A_scene_is_changed_with_mouse_and_fingers()
    {
        Assert.True(await shell.OpenAsync(ProjectShelf.Make(Template.All.Single(one => one.Id == "novel"), "Fener", shelf.Home)));
        Assert.True(shell.Actions.Find("workspace-3").TryRun());
        window.UpdateLayout();
        // The picture needs the room.
        shell.Arrange(desk => desk.Close(BuiltInPanels.Assets));
        var scene = Panel<SceneViewModel>(BuiltInPanels.Scene);
        await Until(() => scene.Things.Count == 3 && scene.IsSettled, "the picture");
        window.UpdateLayout();
        var stage = Named<SceneStage>();
        // From the picture of the game to the window.
        Point On(double x, double y) => stage.TranslatePoint(
            new Point(stage.Picture.X + (x * stage.Picture.Width / 1920), stage.Picture.Y + (y * stage.Picture.Width / 1920)), window)!.Value;
        async Task Rest()
        {
            await Until(() => scene.IsSettled, "rest");
            Assert.Null(scene.Notice);
            window.UpdateLayout();
        }
        async Task DragTo(Point from, Point to, RawInputModifiers held = RawInputModifiers.None)
        {
            window.MouseMove(from, held);
            window.MouseDown(from, MouseButton.Left, held);
            window.MouseMove((from + to) / 2, held);
            window.MouseMove(to, held);
            Assert.True(scene.IsHeld);
            window.MouseUp(to, MouseButton.Left, held);
            await Rest();
        }
        void Press(Point at, MouseButton button = MouseButton.Left)
        {
            window.MouseDown(at, button);
            window.MouseUp(at, button);
        }
        var (back, keeper) = (scene.Things[0], scene.Things[1]);

        // The background is only selected, however far somebody pulls.
        var sky = On(300, 200);
        window.MouseDown(sky, MouseButton.Left);
        window.MouseMove(sky + new Point(60, 0));
        window.MouseUp(sky + new Point(60, 0), MouseButton.Left);
        Assert.Equal(back.Id, scene.Selected!.Id);
        await Rest();
        Assert.Equal(0, scene.Selected!.Left, 0.01);

        // The keeper goes with the mouse, at once.
        await DragTo(On(1440, 500), On(1040, 500), RawInputModifiers.Control);
        Assert.Equal(keeper.Id, scene.Selected!.Id);
        Assert.InRange(scene.Selected.Left - (keeper.Left - 400), -4, 4);
        Look("scene-moved");
        // Close to the middle of the picture it stops there exactly.
        await DragTo(On(1040, 500), On(965, 500));
        Assert.Equal(0, scene.Side);

        // A corner, and the one across from it does not move.
        var before = scene.Selected!;
        await DragTo(On(before.Left, before.Top), On(before.Left + 200, before.Top + 250), RawInputModifiers.Control);
        Assert.Equal(before.Right, scene.Selected!.Right, 1.5);
        Assert.Equal(before.Bottom, scene.Selected.Bottom, 1.5);
        Assert.InRange(scene.Selected.Left - before.Left, 180, 220);
        // Turned by its handle to the right.
        var turn = stage.TranslatePoint(stage.PlaceOf(scene.Selected, Grip.Turn), window)!.Value;
        var middle = On(scene.Selected.Middle.X, scene.Selected.Middle.Y);
        await DragTo(turn, middle + new Point(200, 0));
        Assert.Equal(90, (scene.Selected!.Corners[1] - scene.Selected.Corners[0]).Angle, 0.01);
        Look("scene-turned");
        window.KeyPressQwerty(PhysicalKey.Z, RawInputModifiers.Control);
        await Until(() => scene.IsSettled && Math.Abs((scene.Selected!.Corners[1] - scene.Selected.Corners[0]).Angle) < 0.01, "upright again");

        // Keys: a step, another object, nothing selected.
        var left = scene.Selected!.Left;
        window.KeyPressQwerty(PhysicalKey.ArrowRight, RawInputModifiers.Shift);
        await Rest();
        Assert.Equal(left + 10, scene.Selected!.Left, 0.01);
        window.KeyPressQwerty(PhysicalKey.Tab, RawInputModifiers.None);
        Assert.Equal(scene.Things[2].Id, scene.Selected!.Id);
        window.KeyPressQwerty(PhysicalKey.Escape, RawInputModifiers.None);
        Assert.Null(scene.Selected);
        window.KeyPressQwerty(PhysicalKey.PageDown, RawInputModifiers.None);
        await Rest();
        Assert.Equal(1, scene.Moment);

        // The menu has what is behind something else.
        Press(On(scene.Things[1].Middle.X, scene.Things[1].Middle.Y), MouseButton.Right);
        var menu = Assert.IsType<MenuFlyout>(FlyoutBase.GetAttachedFlyout(stage));
        Assert.True(menu.IsOpen);
        var under = menu.Items.OfType<MenuItem>().Single(item => (string?)item.Header == Words.Get("Scene.Under"));
        Assert.Contains(under.Items.OfType<MenuItem>(), item => (string?)item.Header == scene.NameOf(back.Id));
        menu.Hide();

        // One finger moves, two make it larger; what is between them goes with them.
        await Rest();
        scene.Select(keeper.Id);
        window.UpdateLayout();
        before = scene.Selected!;
        var at = On(before.Middle.X, before.Middle.Y);
        var one = window.TouchBegin(at);
        window.TouchMove(one, at + new Point(60, 0));
        window.TouchEnd(one, at + new Point(60, 0));
        await Rest();
        Assert.True(scene.Selected!.Left > before.Left + 60);
        before = scene.Selected;
        at = On(before.Middle.X, before.Middle.Y);
        one = window.TouchBegin(at - new Point(30, 0));
        var other = window.TouchBegin(at + new Point(30, 0));
        window.TouchMove(one, at - new Point(45, 0));
        window.TouchMove(other, at + new Point(45, 0));
        window.TouchEnd(one, at - new Point(45, 0));
        window.TouchEnd(other, at + new Point(45, 0));
        await Rest();
        Assert.Equal((before.Right - before.Left) * 1.5, scene.Selected!.Right - scene.Selected.Left, 2.0);
        Assert.Equal(before.Middle.X, scene.Selected.Middle.X, 2.0);
        await Task.Delay(600);
        await Rest();
        Look("scene");

        window.KeyPressQwerty(PhysicalKey.Delete, RawInputModifiers.None);
        await Until(() => scene.IsSettled && scene.Things.Count == 2, "one less");
        // Twice on the box leads to where its text is written.
        var words = On(scene.Things[^1].Middle.X, scene.Things[^1].Middle.Y);
        Press(words);
        await Rest();
        // Two presses of a hand are not as far apart as this one and the next.
        await Task.Delay(600);
        Press(words);
        Press(words);
        Assert.Equal(BuiltInPanels.Script, shell.Desk.Now.Focus);
    }

    [AvaloniaFact]
    public async Task Thousands_of_scenes_move_at_once()
    {
        const int Count = 2000;
        Assert.True(await shell.OpenAsync(game.Folder), shell.Notice);
        Assert.True(shell.Actions.Find("workspace-2").TryRun());
        window.UpdateLayout();
        var flow = Panel<FlowViewModel>(BuiltInPanels.Flow);
        await Until(() => flow.Map is not null, "the map");
        var commands = new System.Text.Json.Nodes.JsonArray();
        var random = new Random(3);
        string Id(int at) => $"0197a000-0000-7000-8000-{at:x12}";
        for (var at = 0; at < Count; at++)
        {
            commands.Add(new System.Text.Json.Nodes.JsonObject { ["do"] = "add_scene", ["id"] = Id(at), ["title"] = $"Sahne {at}" });
        }
        for (var at = 0; at < Count - 1; at++)
        {
            foreach (var to in new[] { at + 1, Math.Min(at + random.Next(2, 9), Count - 1) }.Distinct())
            {
                commands.Add(new System.Text.Json.Nodes.JsonObject { ["do"] = "link", ["from"] = Id(at), ["to"] = Id(to) });
            }
        }
        var making = Stopwatch.StartNew();
        await shell.Services!.Commands.DispatchAsync(new Core.Commands.EngineCommand(
            new System.Text.Json.Nodes.JsonObject { ["do"] = "many", ["label"] = "add_scene", ["commands"] = commands }));
        TestContext.Current.TestOutputHelper?.WriteLine($"made: {making.ElapsedMilliseconds} ms");
        await Until(() => flow.IsSettled && flow.Map!.Cards.Count > Count, "the scenes");
        TestContext.Current.TestOutputHelper?.WriteLine($"settled: {making.ElapsedMilliseconds} ms");
        var canvas = Named<FlowCanvas>();
        double Frames(string what)
        {
            const int Looks = 20;
            var watch = Stopwatch.StartNew();
            for (var look = 0; look < Looks; look++)
            {
                canvas.Look(canvas.OffsetX + 3, canvas.OffsetY + 2, canvas.Zoom);
                window.CaptureRenderedFrame()?.Dispose();
            }
            var one = watch.Elapsed.TotalMilliseconds / Looks;
            TestContext.Current.TestOutputHelper?.WriteLine($"{what}: {one:0.0} ms");
            return one;
        }
        canvas.Middle(0, 0, 1);
        var near = Frames("near");
        canvas.Middle(1500, 1500, 0.3);
        Frames("half");
        canvas.Fit();
        window.UpdateLayout();
        Look("flow-2000");
        var far = Frames("all");
        var place = flow.Map!.Cards[5];
        making.Restart();
        place.X += 50;
        flow.Place([place]);
        await Until(() => flow.IsSettled, "rest");
        TestContext.Current.TestOutputHelper?.WriteLine($"moved: {making.ElapsedMilliseconds} ms");
        // Whatever the machine is like: all of it does not take much longer than a few of them.
        Assert.True(far < near * 6, $"{near} ms became {far} ms");
    }

    [AvaloniaFact]
    public async Task A_long_scene_is_there_at_once()
    {
        Assert.True(await shell.OpenAsync(game.Folder), shell.Notice);
        window.UpdateLayout();
        var script = Panel<ScriptViewModel>(BuiltInPanels.Script);
        await Until(() => script.Rows.Count > 0, "the scene");
        TimeSpan Letter()
        {
            const int Letters = 20;
            var watch = Stopwatch.StartNew();
            for (var letter = 0; letter < Letters; letter++)
            {
                window.KeyTextInput("a");
                window.UpdateLayout();
            }
            return watch.Elapsed / Letters;
        }
        void Paste(int from, int count)
        {
            script.Begin(null, Core.Script.Teller.Nobody);
            script.Paste(script.Current!, 0, 0, string.Join('\n', Enumerable.Range(from, count).Select(number => $"Satır {number} burada duruyor.")));
        }
        // As many as are seen at once, so that only those that are not seen make the difference.
        Paste(1, 60);
        await Until(() => script.IsSettled && script.Rows.Count > 60, "a screen full of lines");
        window.UpdateLayout();
        Letter();
        var few = Letter();
        await Until(() => script.IsSettled, "rest before");
        Paste(61, 1940);
        var pasted = Stopwatch.StartNew();
        await Until(() => script.IsSettled && script.Rows.Count > 2000, "the lines");
        window.UpdateLayout();
        TestContext.Current.TestOutputHelper?.WriteLine($"settled after {pasted.ElapsedMilliseconds} ms");
        // Only what is seen is made.
        Assert.InRange(All<ScriptRowView>().Count(), 5, 80);
        Assert.Equal("Satır 2000 burada duruyor.", ((TextBox)window.FocusManager!.GetFocusedElement()!).Text);
        var many = Letter();
        await Until(() => script.IsSettled, "rest");
        TestContext.Current.TestOutputHelper?.WriteLine($"a letter: {few.TotalMilliseconds:0.0} ms in a short scene, {many.TotalMilliseconds:0.0} ms in one of 2000 lines");
        // Most of it is the window of the test, and how fast that is depends on the machine.
        Assert.True(many < few * 2, $"{few.TotalMilliseconds} ms became {many.TotalMilliseconds} ms");
        script.Enter(script.Rows[1], script.Rows[1].Text.Length, script.Rows[1].Text.Length);
        window.KeyTextInput("yukarıda");
        await Until(() => script.IsSettled, "rest again");
        Assert.Equal("yukarıda", script.Rows[2].Text);
    }

    [AvaloniaFact]
    public async Task Everything_is_found_with_the_keyboard()
    {
        await Open();
        window.KeyPressQwerty(PhysicalKey.K, RawInputModifiers.Control);
        await Until(() => window.FocusManager!.GetFocusedElement() is TextBox, "the box");
        window.UpdateLayout();
        Look("palette");
        window.KeyTextInput("merh");
        var list = (PaletteList)Named<PaletteView>().DataContext!;
        await Until(() => list.Items.Any(item => item.Icon == "Talk"), "the line");
        window.UpdateLayout();
        Look("palette-text");
        window.KeyPressQwerty(PhysicalKey.Escape, RawInputModifiers.None);
        Assert.Empty(All<PaletteView>());
        window.KeyPressQwerty(PhysicalKey.K, RawInputModifiers.Control);
        await Until(() => window.FocusManager!.GetFocusedElement() is TextBox { Text: null or "" } box && box.FindAncestorOfType<PaletteView>() is not null, "the box again");
        window.KeyTextInput("sorun");
        window.KeyPressQwerty(PhysicalKey.Enter, RawInputModifiers.None);
        window.UpdateLayout();
        Assert.Empty(All<PaletteView>());
        Assert.Equal(BuiltInPanels.Issues, shell.Desk.Now.Focus);
    }

    [AvaloniaFact]
    public async Task Other_keys_are_pressed_for_something()
    {
        await Open();
        try
        {
            window.KeyPressQwerty(PhysicalKey.Comma, RawInputModifiers.Control);
            window.UpdateLayout();
            var settings = (SettingsViewModel)Named<SettingsView>().DataContext!;
            settings.Page = settings.Pages.OfType<LanguagePage>().Single();
            window.UpdateLayout();
            Look("settings-language");
            settings.Page = settings.Pages.OfType<KeysPage>().Single();
            window.UpdateLayout();
            Look("settings-keys");
            var box = All<KeyBox>().Single(box => ((KeyRow)box.DataContext!).Action.Id == "full");
            box.BringIntoView();
            window.UpdateLayout();
            Click(box);
            window.KeyPressQwerty(PhysicalKey.F11, RawInputModifiers.None);
            Assert.Equal("F11", shell.Actions.KeysOf(shell.Actions.Find("full")));
            window.KeyPressQwerty(PhysicalKey.Escape, RawInputModifiers.None);
            window.UpdateLayout();
            Assert.Empty(All<SettingsView>());
            window.KeyPressQwerty(PhysicalKey.F, RawInputModifiers.Alt);
            Assert.Null(shell.Desk.Now.Full);
            window.KeyPressQwerty(PhysicalKey.F11, RawInputModifiers.None);
            Assert.NotNull(shell.Desk.Now.Full);
        }
        finally
        {
            App.Settings.Change(_ => new());
        }
    }

    [AvaloniaFact]
    public async Task Controls_speak_the_language_of_the_editor()
    {
        await Open();
        string? Said(string name) => window.TryFindResource(name, out var word) ? word as string : null;
        Assert.Equal("Kes", Said("StringTextFlyoutCutText"));
        Assert.Equal("Yapıştır", Said("StringTextFlyoutPasteText"));
        Assert.Equal("Buraya kaydır", Said("StringScrollBarScrollHere"));
    }

    [AvaloniaFact]
    public async Task Whoever_reads_from_the_right_sees_everything_the_other_way_round()
    {
        Words.Add("""{"Language.Code": "ar", "Language.Name": "العربية", "App.Open": "فتح مشروع", "Panel.Scenes": "المشاهد", "Panel.Inspector": "المفتش"}""");
        Words.Language = "ar";
        try
        {
            shell.Speak();
            var views = new PanelViewRegistry();
            BuiltInViews.AddTo(views, new AvaloniaEditHost());
            window.Content = new MainView(shell, views, new TestApp.TestPlatform(), App.Settings, App.Look, languages);
            await Open();
            Look("right-to-left");
            Assert.Equal(FlowDirection.LeftToRight, Named<CopySceneView>().FlowDirection);
            Assert.True(Middle(Tab(BuiltInPanels.Scenes)).X > Middle(Tab(BuiltInPanels.Inspector)).X);
            Drag(Middle(Tab(BuiltInPanels.Scenes)), In(0.999, 0.5));
            Assert.Equal(BuiltInPanels.Scenes, shell.Desk.Now.Tiles!.Panels.Last());
        }
        finally
        {
            Words.Remove("ar");
            Words.Language = "tr";
        }
    }

    [AvaloniaFact]
    public async Task A_workspace_is_made_named_and_removed()
    {
        await Open();
        Button Choice(string name) => Named<WorkspaceBar>().GetVisualDescendants().OfType<Button>().Single(button => Avalonia.Automation.AutomationProperties.GetName(button) == name);
        Click(Named<WorkspaceBar>().GetVisualDescendants().OfType<Button>().Last());
        window.UpdateLayout();
        Assert.Equal("own-1", shell.Desk.Current);
        Assert.Empty(All<BoxView>());
        var made = Choice("Alan 9");
        var menu = (MenuFlyout)made.ContextFlyout!;
        menu.ShowAt(made);
        ((MenuItem)menu.Items[0]!).RaiseEvent(new Avalonia.Interactivity.RoutedEventArgs(MenuItem.ClickEvent));
        menu.Hide();
        var naming = (Flyout)FlyoutBase.GetAttachedFlyout(made)!;
        await Until(() => naming.IsOpen, "the box for the name");
        ((TextBox)naming.Content!).Text = "Kayıt";
        // Nobody pressed Enter, and it still counts.
        Click(Choice("Yaz"));
        window.UpdateLayout();
        Click(Choice("Yaz"));
        window.UpdateLayout();
        Assert.NotNull(Choice("Kayıt"));
        Assert.Equal("write", shell.Desk.Current);
        Look("workspaces");
        shell.Arrange(desk => desk.RemoveWorkspace("own-1"));
        Assert.Equal(8, shell.Desk.Workspaces.Count);
    }

    private T Named<T>(string name)
        where T : Control => All<T>().Single(control => control.Name == name);

    /// <summary>Keeps a picture of the window for people to look at, if they asked for it.</summary>
    [AvaloniaFact]
    public async Task Two_authors_work_on_one_game()
    {
        (window.Width, window.Height) = (1280, 800);
        var common = Directory.CreateDirectory(Path.Combine(place, "ortak")).FullName;

        // The home screen asks where the project is.
        window.UpdateLayout();
        Click(All<Button>().Single(one => one.Name == "OpenShared"));
        var home = shell.Home!;
        await Until(() => window.FocusManager!.GetFocusedElement() is TextBox { Name: "ShareAddress" }, "the box for the address");
        window.KeyTextInput("https://github.com/ada/fener");
        window.UpdateLayout();
        Assert.True(home.NeedsSecret);
        All<Button>().Single(one => one.Name == "Join").BringIntoView();
        window.UpdateLayout();
        Look("share-home");
        window.Width = 390;
        window.UpdateLayout();
        Look("share-home-phone");
        // On a phone the top of the page is far away: what went wrong is said beside the button.
        home.Tell("Olmadı");
        await Until(() => All<TextBlock>().Single(one => one.Name == "JoinFailed") is { IsEffectivelyVisible: true, Text: "Olmadı" }, "what went wrong");
        window.UpdateLayout();
        var said = All<TextBlock>().Single(one => one.Name == "JoinFailed");
        Assert.InRange(said.TranslatePoint(default, window)!.Value.Y, 0, window.Height);
        Assert.False(All<WrapPanel>().Single(one => one.Name == "HomeNotice").IsVisible);
        Look("share-home-failed");
        window.Width = 1280;
        window.KeyPressQwerty(PhysicalKey.Escape, RawInputModifiers.None);
        Assert.False(home.IsJoining);

        // Ada's game has no common place yet.
        Assert.True(await shell.OpenAsync(ProjectShelf.Make(Template.All.Single(one => one.Id == "choice"), "Fener", shelf.Home)));
        window.UpdateLayout();
        Assert.True(shell.Actions.Find("share").TryRun());
        var model = Panel<ShareViewModel>(BuiltInPanels.Share);
        await Until(() => model.Room.IsKnown, "how it stands");
        window.UpdateLayout();
        var view = Named<ShareView>();
        T Of<T>(string name)
            where T : Control => view.GetVisualDescendants().OfType<T>().Single(one => one.Name == name);
        void See(string name)
        {
            Dispatcher.UIThread.RunJobs();
            window.UpdateLayout();
            Look(name);
        }
        void Press(Control what)
        {
            what.BringIntoView();
            Dispatcher.UIThread.RunJobs();
            window.UpdateLayout();
            Click(what);
            Dispatcher.UIThread.RunJobs();
            window.UpdateLayout();
        }
        Of<TextBox>("ShareAddress").Text = "https://gitlab.com/ada/fener";
        See("share-none");
        Of<TextBox>("ShareAddress").Text = common;
        Of<TextBox>("ShareWho").Text = "Can";
        See("share-none-folder");
        Press(Of<Button>("ShareConnect"));
        await Until(() => model.IsConnected && !model.Room.IsBusy && model.Room.Coming is not null, "connected");
        Press(Of<Button>("ShareSend"));
        await Until(() => !model.Room.IsBusy && model.Room.Last.Count == 1, "sent");
        See("share-connected");

        // Ada gets it elsewhere, changes it and sends.
        var other = Path.Combine(place, "ada");
        static async Task<JsonNode> Ended(Func<JsonObject, byte[]> ask, string kind, JsonObject order)
        {
            var state = JsonNode.Parse(ask(order))!;
            while ((bool?)state["running"] == true)
            {
                await Task.Delay(10);
                state = JsonNode.Parse(ask(new JsonObject { [kind] = "now" }))!;
            }
            Assert.Null(state["error"]);
            return state;
        }
        await Ended(order => Bridge.EngineProject.Get(order.ToJsonString()), "get", new JsonObject { ["get"] = "start", ["address"] = common, ["folder"] = other, ["who"] = "Ada" });
        using var ada = Bridge.EngineProject.Open(other);
        using var outline = System.Text.Json.JsonDocument.Parse(ada.Outline());
        var scenes = outline.RootElement.GetProperty("scenes").EnumerateArray().Select(one => one.GetProperty("id").GetString()!).ToList();
        void Rename(string scene, string title) => ada.Run(new JsonObject { ["do"] = "set", ["target"] = scene, ["path"] = "/title", ["value"] = title }.ToJsonString());
        Task<JsonNode> AdaSends(string note) => Ended(order => ada.Share(order.ToJsonString()), "share", new JsonObject { ["share"] = "send", ["who"] = "Ada", ["note"] = note });
        var picture = Path.Combine("assets", "images", "background-1.jpg");
        var drawn = File.ReadAllBytes(Path.Combine(other, "assets", "images", "background-3.jpg"));
        Rename(scenes[0], "Sisli liman");
        Rename(scenes[1], "Fenerin dibinde uzun bir bekleyiş");
        File.WriteAllBytes(Path.Combine(other, picture), drawn);
        await AdaSends("Limanı yeniden yazdım, kasabaya yeni resim koydum");

        await shell.Services!.Commands.DispatchAsync(new EngineCommand(new JsonObject { ["do"] = "set", ["target"] = scenes[0], ["path"] = "/title", ["value"] = "Akşam limanı" }));
        await shell.Services!.Commands.DispatchAsync(new EngineCommand(new JsonObject { ["do"] = "set", ["target"] = scenes[1], ["path"] = "/title", ["value"] = "Kulenin önü" }));
        File.Copy(Path.Combine(shell.Folder!, "assets", "images", "background-2.jpg"), Path.Combine(shell.Folder!, picture), overwrite: true);
        await Until(() => model.Room.Files > 0, "what waits");
        Press(Of<Button>("ShareLook"));
        await Until(() => !model.Room.IsBusy && model.Room.Coming is { Count: 1 }, "what Ada sent");
        See("share-coming");

        Press(Of<Button>("ShareSend"));
        await Until(() => !model.Room.IsBusy && model.Rows.Count == 3, "what both changed");
        Assert.False(Of<Button>("ShareContinue").IsEnabled);
        Assert.False(Of<Button>("ShareSend").IsEffectivelyVisible);
        See("share-conflicts");
        var cards = view.GetVisualDescendants().OfType<ToggleButton>().ToList();
        var titles = model.Rows.Select((row, at) => (row, at)).Where(one => one.row.Written is not null).Select(one => one.at).ToList();
        Press(cards.Where(one => one.Name == "ShareTheirs").ElementAt(titles[0]));
        Press(cards.Where(one => one.Name == "ShareOwn").ElementAt(titles[1]));
        var written = view.GetVisualDescendants().OfType<TextBox>().Where(one => one.Name == "ShareWritten").ElementAt(titles[1]);
        Dispatcher.UIThread.RunJobs();
        Assert.True(written.IsFocused);
        window.KeyTextInput("Kulenin dibi");
        Assert.Equal("Kulenin dibi", model.WrittenFor(model.Rows[titles[1]].Key));
        Assert.Equal(1, model.Left);
        See("share-conflicts-chosen");
        (window.Width, window.Height) = (390, 780);
        shell.Arrange(desk => desk.Open(BuiltInPanels.Share, shell.Room));
        window.UpdateLayout();
        Dispatcher.UIThread.RunJobs();
        view = Named<ShareView>();
        var scroll = view.GetVisualDescendants().OfType<ScrollViewer>().First();
        Of<Button>("ShareContinue").BringIntoView();
        See("share-phone-end");
        scroll.Offset = default;
        See("share-phone");
        Assert.True(scroll.Extent.Width <= scroll.Viewport.Width + 0.5, $"{scroll.Extent.Width} > {scroll.Viewport.Width}");
        Press(Of<Button>("ShareAllMine"));
        Press(Of<Button>("ShareContinue"));
        await Until(() => !model.Room.IsBusy && model.Room.Conflicts is null, "decided");
        See("share-phone-sent");

        Press(Of<ToggleButton>("ShareSettings"));
        Of<Button>("ShareLeave").BringIntoView();
        See("share-phone-settings");
        Press(Of<Button>("ShareLeave"));
        await Until(() => !model.IsConnected, "left");
        See("share-phone-left");
    }

    private void Look(string name)
    {
        if (Environment.GetEnvironmentVariable("ROWL_PICTURES") is { Length: > 0 } folder)
        {
            Directory.CreateDirectory(folder);
            window.CaptureRenderedFrame()!.Save(Path.Combine(folder, $"{name}.png"), new Avalonia.Media.Imaging.PngBitmapEncoderOptions());
        }
    }

    /// <summary>A character has no color at first; whoever chooses one wants to see it.</summary>
    [AvaloniaFact]
    public void A_color_that_is_chosen_where_there_was_none_is_seen()
    {
        var box = new ColorBox { Label = "Renk", Color = new Rgba(0, 0, 0, 0) };
        var window = new Window { Content = box };
        window.Show();
        box.GetVisualDescendants().OfType<TextBox>().Single().Text = "#F6D98E";
        Dispatcher.UIThread.RunJobs();
        Assert.Equal(new Rgba(0xf6, 0xd9, 0x8e, 1), box.Color);
        window.Close();
    }

    /// <summary>It hung in the air when the lesson went on and brought other panels.</summary>
    [AvaloniaFact]
    public void The_colors_do_not_stay_where_their_field_was()
    {
        var box = new ColorBox { Label = "Renk", Width = 200, Height = 40, VerticalAlignment = VerticalAlignment.Top };
        var window = new Window { Content = box, Width = 600, Height = 600 };
        window.Show();
        var swatch = box.GetVisualDescendants().OfType<Button>().Single();
        void Open()
        {
            swatch.Flyout!.ShowAt(swatch);
            Dispatcher.UIThread.RunJobs();
            Assert.True(swatch.Flyout.IsOpen);
        }
        Open();
        window.KeyPress(Key.Escape, RawInputModifiers.None, PhysicalKey.Escape, null);
        Assert.False(swatch.Flyout!.IsOpen);
        Open();
        box.Color = new Rgba(1, 0, 0, 1);
        window.UpdateLayout();
        Assert.True(swatch.Flyout.IsOpen);
        box.Margin = new Thickness(0, 120, 0, 0);
        window.UpdateLayout();
        Assert.False(swatch.Flyout.IsOpen);
        Open();
        window.Content = null;
        Assert.False(swatch.Flyout.IsOpen);
        window.Close();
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
        settings.Page = settings.Pages.OfType<UpdatePage>().Single();
        window.UpdateLayout();
        Look("settings-update");
        // Nobody packed this one.
        Assert.False(All<SettingsView>().Single().GetVisualDescendants().OfType<Button>().Single(one => one.Name == "Update").IsVisible);
        settings.Page = settings.Pages.OfType<ColorsPage>().Single();
        window.UpdateLayout();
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

    [AvaloniaFact]
    public async Task The_licenses_are_read_in_the_settings()
    {
        await Open();
        var settings = await OpenSettings();
        var page = settings.Pages.OfType<LicensesPage>().Single();
        settings.Page = page;
        window.UpdateLayout();
        await Until(() => page.Lines.Count == 20_000, "the licenses");
        window.UpdateLayout();
        Look("settings-licenses");
        var list = All<ListBox>().Single(one => one.Name == "LicenseLines");
        // Only what is seen is made, or thousands of lines would take long.
        Assert.InRange(list.GetVisualDescendants().OfType<ListBoxItem>().Count(), 5, 60);
        Assert.False(page.IsMissing);
        window.KeyPressQwerty(PhysicalKey.Escape, RawInputModifiers.None);
    }

    private async Task<SettingsViewModel> OpenSettings()
    {
        Click(Named<Button>(shell.Panels is null ? "HomeSettings" : "Settings"));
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

    [AvaloniaFact]
    public async Task The_guide_helps_where_the_author_is()
    {
        void Settle()
        {
            Dispatcher.UIThread.RunJobs();
            window.UpdateLayout();
            Dispatcher.UIThread.RunJobs();
        }
        // Without a project there are no panels; it stands in front, and goes with Escape.
        window.KeyPressQwerty(PhysicalKey.F1, RawInputModifiers.None);
        Settle();
        Assert.Single(All<GuideDialog>());
        Look("guide-home");
        window.KeyPressQwerty(PhysicalKey.Escape, RawInputModifiers.None);
        Settle();
        Assert.Empty(All<GuideDialog>());

        await Open();
        Click(Tab(BuiltInPanels.Objects));
        Settle();
        window.KeyPressQwerty(PhysicalKey.F1, RawInputModifiers.None);
        Settle();
        var guide = Panel<GuidePanelViewModel>(BuiltInPanels.Guide).Guide;
        Assert.Equal("stage", guide.Page.Id);
        Look("guide-beside");

        // Another panel, another page. The same key while it is in front changes nothing.
        window.KeyPressQwerty(PhysicalKey.F1, RawInputModifiers.None);
        Settle();
        Assert.Equal("stage", guide.Page.Id);

        // A link in the middle of a sentence is a button.
        var link = All<Button>().First(one => one.Classes.Contains("link"));
        link.BringIntoView();
        Settle();
        Look("guide-link");
        Click(link);
        Settle();
        Assert.NotEqual("stage", guide.Page.Id);
        Click(Named<Button>("GuideBack"));
        Settle();
        Assert.Equal("stage", guide.Page.Id);

        shell.Arrange(desk => desk.GoTo("write"));
        shell.Arrange(desk => desk.Open(BuiltInPanels.Guide, shell.Room));
        shell.Actions.Find("full").TryRun();
        Settle();
        foreach (var id in new[] { "write", "sound", "variables", "ref-tags", "ref-components", "mod-plugin" })
        {
            Assert.True(guide.Go(id));
            Settle();
            Look($"guide-{id}");
        }
        var search = Named<TextBox>("GuideSearch");
        Click(search);
        window.KeyTextInput("zar");
        Settle();
        Look("guide-found");
        Assert.NotEmpty(guide.Found!);
        window.KeyTextInput(" at");
        Settle();
        window.KeyPressQwerty(PhysicalKey.Enter, RawInputModifiers.None);
        Settle();
        Assert.Equal(("scripts", ""), (guide.Page.Id, search.Text));
        // It is at the heading, not at the top.
        Assert.True(Named<ScrollViewer>("GuidePage").Offset.Y > 100);

        (window.MinWidth, window.Width) = (0, 360);
        window.Classes.Add("touch");
        Settle();
        shell.Arrange(desk => desk.Open(BuiltInPanels.Guide, shell.Room));
        guide.Go("play");
        Settle();
        Look("guide-phone");
        Named<ScrollViewer>("GuidePage").Offset = new Vector(0, 520);
        Settle();
        Look("guide-phone-table");
        Click(Named<Avalonia.Controls.Primitives.ToggleButton>("GuideContents"));
        Settle();
        Look("guide-phone-contents");
        Assert.False(Named<ScrollViewer>("GuidePage").IsVisible);
        Click(All<Button>().Single(one => Avalonia.Automation.AutomationProperties.GetName(one) == "Karakterler" && one.Classes.Contains("row")));
        Settle();
        Assert.Equal("characters", guide.Page.Id);
        Assert.True(Named<ScrollViewer>("GuidePage").IsVisible);
        Assert.All(All<GuideView>().Single().GetVisualDescendants().OfType<TextBlock>().Where(one => one.IsEffectivelyVisible), one => Assert.True(one.TranslatePoint(new Point(one.Bounds.Width, 0), window)!.Value.X <= 361, one.Text));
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
