// SPDX-License-Identifier: FSL-1.1-MIT
using CommunityToolkit.Mvvm.ComponentModel;
using Rowl.Bridge;
using Rowl.Editor.Core.Models;
using Rowl.Editor.Core.Panels;

namespace Rowl.Editor.Core.ViewModels;

/// <summary>Something that can be chosen from the list.</summary>
/// <param name="Detail">What kind of thing it is, or where.</param>
public sealed record PaletteItem(string Icon, string Name, string Detail, string Keys, Action Run)
{
    /// <summary>An image that is seen instead of the icon: its file.</summary>
    public string? Picture { get; init; }
}

/// <summary>A list to choose from and a box that makes it shorter.</summary>
public abstract partial class PickList : ObservableObject
{
    /// <summary>What is chosen here.</summary>
    public abstract string Hint { get; }

    [ObservableProperty]
    public partial string Query { get; set; } = "";

    [ObservableProperty]
    public partial IReadOnlyList<PaletteItem> Items { get; protected set; } = [];

    [ObservableProperty]
    public partial PaletteItem? Selected { get; set; }

    /// <summary>The next or the one before; after the last comes the first.</summary>
    public void Step(int by)
    {
        if (Items.Count > 0)
        {
            var at = Selected is null ? -1 : Items.ToList().IndexOf(Selected);
            // Whole pages end at the first and the last.
            Selected = Items[Math.Abs(by) > 1 ? Math.Clamp(at + by, 0, Items.Count - 1) : (at + by + Items.Count) % Items.Count];
        }
    }

    /// <summary>Nothing was chosen after all.</summary>
    public virtual void Leave()
    {
    }

    partial void OnQueryChanged(string value) => Find(value);

    protected abstract void Find(string query);
}

/// <summary>A few things of which one is chosen.</summary>
public sealed class ChoiceList : PickList
{
    private readonly Func<string, IEnumerable<PaletteItem>> find;
    private readonly Action none;

    public ChoiceList(string hint, Func<string, IEnumerable<PaletteItem>> find, Action none)
    {
        (Hint, this.find, this.none) = (hint, find, none);
        Find("");
    }

    public override string Hint { get; }

    public override void Leave() => none();

    protected override void Find(string query)
    {
        Items = [.. find(query)];
        Selected = Items.Count > 0 ? Items[0] : null;
    }
}

/// <summary>
/// One box to find everything: what can be done, panels, scenes, and every text of the project. Nothing
/// has to be remembered but its keys.
/// </summary>
public sealed class PaletteList : PickList
{
    private const int MostTexts = 40;
    private readonly ShellViewModel shell;
    private readonly List<PaletteItem> known = [];
    private int turn;
    private IReadOnlyList<PaletteItem> texts = [];

    public override string Hint { get; } = Words.Get("Palette.Hint");

    public PaletteList(ShellViewModel shell)
    {
        this.shell = shell;
        foreach (var panel in shell.Services is null ? [] : shell.Registry.All)
        {
            known.Add(new PaletteItem(panel.Icon, Words.Get(panel.TitleKey), Words.Get("Palette.Panel"), "",
                () => shell.Arrange(desk => desk.Open(panel.Id, shell.Room))));
        }
        // The projects are only asked for as long as none is open: then this is what somebody looks for.
        foreach (var project in shell.Services is null && shell.Home is { } home ? home.Projects.Where(one => one.IsThere) : [])
        {
            known.Add(new PaletteItem("Folder", project.Name, Words.Get("Palette.Project"), "", () => project.OpenCommand.Execute(null)));
        }
        known.AddRange(shell.Actions.All.Where(action => action.Id != "palette" && action.CanRun()).Select(action =>
            new PaletteItem("Bolt", action.Name, Words.Get("Palette.Action"), shell.Actions.KeysOf(action), () => action.TryRun())));
        Loading = AddScenes();
        Fill();
    }

    /// <summary>Done when the scenes are on the list too.</summary>
    internal Task Loading { get; }

    protected override void Find(string query)
    {
        texts = [];
        Fill();
        _ = Search(query, ++turn);
    }

    private async Task AddScenes()
    {
        if (shell.Services is not { } services)
        {
            return;
        }
        try
        {
            var outline = await services.Project.OutlineAsync();
            var chapters = outline.Chapters.ToDictionary(chapter => chapter.Id, chapter => chapter.Title);
            known.InsertRange(0, outline.Scenes.Select(scene => new PaletteItem(
                "Image", scene.Title, chapters.GetValueOrDefault(scene.Chapter) ?? "", "", () => Go(scene.Id, null))));
            Fill();
        }
        catch (Exception error) when (error is BridgeException or ObjectDisposedException)
        {
            // The rest of the list is still useful.
        }
    }

    /// <summary>Looks for texts when nobody wrote anything for a moment.</summary>
    private async Task Search(string text, int own)
    {
        if (shell.Services is not { } services || text.Trim().Length < 2)
        {
            return;
        }
        await Task.Delay(TimeSpan.FromMilliseconds(120));
        if (own != turn)
        {
            return;
        }
        try
        {
            var answer = await services.Project.SearchAsync(text, MostTexts);
            if (own == turn)
            {
                texts = [.. answer.Found.Where(place => place.Scene is not null && !place.At.EndsWith("/title", StringComparison.Ordinal)).Select(place => new PaletteItem(
                    place.Line is null ? "Talk" : "Code", Around(place.Text, text), place.File, "", () => _ = Show(place)))];
                Fill();
            }
        }
        catch (Exception error) when (error is BridgeException or ObjectDisposedException)
        {
            // It is only a list.
        }
    }

    /// <summary>Whatever has all the words, those first where one begins the name.</summary>
    private void Fill()
    {
        var words = Words.Fold(Query).Split(' ', StringSplitOptions.RemoveEmptyEntries);
        var fitting = known.Select(item => (Item: item, Name: Words.Fold(item.Name)))
            .Where(one => words.All(word => one.Name.Contains(word, StringComparison.Ordinal)))
            .OrderBy(one => words.Length == 0 || one.Name.StartsWith(words[0], StringComparison.Ordinal) ? 0
                : one.Name.Contains(' ' + words[0], StringComparison.Ordinal) ? 1 : 2)
            .Select(one => one.Item);
        var before = Selected;
        Items = [.. fitting, .. texts];
        // Texts that come later do not take away what somebody has gone to.
        Selected = before is not null && Items.Contains(before) && texts.Count > 0 ? before : Items.Count > 0 ? Items[0] : null;
    }

    private void Go(string? scene, string? item)
    {
        if (scene is not null && shell.Services is { } services)
        {
            services.Selection.SelectScene(scene);
            if (item is not null)
            {
                services.Selection.SelectObject(item);
            }
            shell.Arrange(desk => desk.Open(item is null ? BuiltInPanels.Scene : BuiltInPanels.Inspector, shell.Room));
        }
    }

    /// <summary>Goes to the object that has a text, whichever part of it that is.</summary>
    private async Task Show(Place place)
    {
        if (place.Scene is null || shell.Services is not { } services)
        {
            return;
        }
        try
        {
            var scene = await services.Project.SceneAsync(place.Scene);
            Go(place.Scene, scene.Objects.FirstOrDefault(item => item.Id == place.About || item.Components.Any(part => part.Id == place.About))?.Id);
        }
        catch (Exception error) when (error is BridgeException or ObjectDisposedException)
        {
            // It was taken away meanwhile.
        }
    }

    /// <summary>The part of a long text where the word is.</summary>
    private static string Around(string text, string word)
    {
        const int Before = 30;
        var line = text.ReplaceLineEndings(" ");
        var at = line.IndexOf(word.Trim(), StringComparison.CurrentCultureIgnoreCase);
        return at > Before + 10 ? "…" + line[(at - Before)..] : line;
    }
}
