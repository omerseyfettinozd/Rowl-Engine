// SPDX-License-Identifier: FSL-1.1-MIT
using System.Collections.ObjectModel;
using CommunityToolkit.Mvvm.ComponentModel;
using Rowl.Bridge;
using Rowl.Editor.Core.Models;
using Rowl.Editor.Core.Panels;
using Rowl.Editor.Core.Services;

namespace Rowl.Editor.Core.ViewModels;

/// <summary>A panel where the keys do something of its own.</summary>
public interface IDoes
{
    /// <param name="what">The id of an action, such as <c>duplicate</c>.</param>
    bool Can(string what);

    void Do(string what);
}

/// <summary>Another panel is wanted; what it shows is selected already.</summary>
public sealed record PanelAsked(string Panel);

/// <summary>A panel that listens until it is closed.</summary>
public abstract class PanelViewModel(IEditorServices services) : ObservableObject, IPanelViewModel
{
    private readonly List<IDisposable> listening = [];
    /// <summary>Nobody sees it any more.</summary>
    protected bool IsClosed { get; private set; }

    protected IEditorServices Services { get; } = services;

    public void Dispose()
    {
        IsClosed = true;
        listening.ForEach(one => one.Dispose());
        listening.Clear();
        GC.SuppressFinalize(this);
    }

    protected void On<T>(Action<T> listener)
        where T : notnull => listening.Add(Services.Events.Subscribe(listener));

    /// <summary>
    /// Asks the project and shows the answer. Whatever is not there any more is shown as nothing: it was
    /// taken away while this asked. After every other mistake the panel stays as it is.
    /// </summary>
    protected async void Show<T>(Func<IProject, Task<T>> ask, Action<T?> show)
        where T : class
    {
        T? answer = null;
        try
        {
            answer = await ask(Services.Project);
        }
        catch (BridgeException error) when (error.Code == BridgeError.NotFound)
        {
        }
        catch (Exception error) when (error is BridgeException or ObjectDisposedException)
        {
            // The panel for issues tells what is wrong, and a new start of the engine shows everything anew.
            return;
        }
        if (!IsClosed)
        {
            show(answer);
        }
    }
}

/// <summary>Turns mistakes of the engine into words for authors.</summary>
public static class Mistakes
{
    public static string InWords(BridgeException error) => error.Code switch
    {
        BridgeError.Refused or BridgeError.InvalidJson => Words.Get("Error.Refused"),
        BridgeError.Changed => Words.Get("Error.Changed"),
        BridgeError.NotFound => Words.Get("Error.NotFound"),
        BridgeError.File => Words.Get("Error.File"),
        BridgeError.Panic => Words.Get("App.EngineRestarted"),
        _ => Words.Get("Error.Other", error.Message),
    };
}

/// <summary>Everything that is not right in the project; looked for when the author pauses.</summary>
public sealed partial class IssuesViewModel : PanelViewModel
{
    private static readonly TimeSpan Pause = TimeSpan.FromMilliseconds(300);
    private int changes;

    [ObservableProperty]
    public partial IReadOnlyList<Issue> Issues { get; private set; } = [];

    [ObservableProperty]
    public partial bool IsEmpty { get; private set; } = true;

    public IssuesViewModel(IEditorServices services)
        : base(services)
    {
        On<ProjectChanged>(_ => Later());
        Reload();
    }

    private async void Later()
    {
        var change = ++changes;
        await Task.Delay(Pause);
        if (change == changes)
        {
            Reload();
        }
    }

    private void Reload() => Show(project => project.IssuesAsync(), issues =>
    {
        Issues = issues ?? [];
        IsEmpty = Issues.Count == 0;
    });
}

public sealed record ObjectRow(string Id, string Name, bool Active, int Depth);

/// <summary>The scenes of the project and the objects of the one that is selected.</summary>
public sealed partial class ScenesViewModel : PanelViewModel
{
    private bool loading;

    [ObservableProperty]
    public partial SceneEntry? SelectedScene { get; set; }

    [ObservableProperty]
    public partial ObjectRow? SelectedObject { get; set; }

    public ScenesViewModel(IEditorServices services)
        : base(services)
    {
        On<ProjectChanged>(what =>
        {
            // Most changes are inside of components, and there may be thousands of scenes.
            if (what.Id is not { } id || Scenes.Any(scene => scene.Id == id) || Objects.Any(row => row.Id == id))
            {
                Reload();
            }
        });
        On<SelectionChanged>(_ => Follow());
        Reload();
    }

    public ObservableCollection<SceneEntry> Scenes { get; } = [];

    public ObservableCollection<ObjectRow> Objects { get; } = [];

    partial void OnSelectedSceneChanged(SceneEntry? value)
    {
        if (!loading)
        {
            Services.Selection.SelectScene(value?.Id);
        }
    }

    partial void OnSelectedObjectChanged(ObjectRow? value)
    {
        if (!loading)
        {
            Services.Selection.SelectObject(value?.Id);
        }
    }

    private void Reload() => Show(project => project.OutlineAsync(), outline =>
    {
        Fill(Scenes, outline?.Scenes ?? []);
        if (Services.Selection.Scene is not { } scene || Scenes.All(entry => entry.Id != scene))
        {
            var start = Scenes.FirstOrDefault(entry => entry.Id == outline?.Project?.StartScene);
            Services.Selection.SelectScene((start ?? Scenes.FirstOrDefault())?.Id);
        }
        Follow();
    });

    private void Follow()
    {
        var scene = Services.Selection.Scene;
        Quietly(() => SelectedScene = Scenes.FirstOrDefault(entry => entry.Id == scene));
        if (scene is null)
        {
            Fill(Objects, []);
            return;
        }
        Show(project => project.SceneAsync(scene), content =>
        {
            // Another one may have been selected since.
            if (scene == Services.Selection.Scene)
            {
                Fill(Objects, Tree(content?.Objects ?? []));
                Quietly(() => SelectedObject = Objects.FirstOrDefault(row => row.Id == Services.Selection.Object));
            }
        });
    }

    /// <summary>Changes only what is different, so that the list does not jump.</summary>
    private void Fill<T>(ObservableCollection<T> list, IReadOnlyList<T> rows) => Quietly(() =>
    {
        for (var at = 0; at < rows.Count; at++)
        {
            if (at == list.Count)
            {
                list.Add(rows[at]);
            }
            else if (!Equals(list[at], rows[at]))
            {
                list[at] = rows[at];
            }
        }
        while (list.Count > rows.Count)
        {
            list.RemoveAt(list.Count - 1);
        }
    });

    private void Quietly(Action work)
    {
        var before = loading;
        loading = true;
        work();
        loading = before;
    }

    private static List<ObjectRow> Tree(IReadOnlyList<SceneObject> objects)
    {
        var rows = new List<ObjectRow>();
        var known = objects.Select(item => item.Id).ToHashSet();
        var children = objects.ToLookup(item => item.Parent is { } parent && known.Contains(parent) ? parent : "");
        void Add(string parent, int depth)
        {
            foreach (var item in children[parent])
            {
                rows.Add(new ObjectRow(item.Id, item.Name, item.Active, depth));
                Add(item.Id, depth + 1);
            }
        }
        Add("", 0);
        // Those that are their own ancestors would never be seen otherwise.
        var seen = rows.Select(row => row.Id).ToHashSet();
        rows.AddRange(objects.Where(item => !seen.Contains(item.Id))
            .Select(item => new ObjectRow(item.Id, item.Name, item.Active, 0)));
        return rows;
    }
}

/// <summary>
/// The picture of the selected scene. It is drawn when something has changed and not otherwise; what
/// changes while it is drawn is drawn once afterwards, however much it was.
/// </summary>
public sealed partial class SceneViewModel : PanelViewModel
{
    private const int LongestSide = 4096;
    private byte[] pixels = [];
    private (int Width, int Height) size;
    private bool drawing;
    private bool old;

    [ObservableProperty]
    public partial string? Notice { get; private set; } = Words.Get("Scene.Empty");

    public SceneViewModel(IEditorServices services)
        : base(services)
    {
        var scene = services.Selection.Scene;
        On<ProjectChanged>(_ => Redraw());
        On<SelectionChanged>(selection =>
        {
            if (selection.Scene != scene)
            {
                scene = selection.Scene;
                Redraw();
            }
        });
        Show(project => project.OutlineAsync(), outline =>
        {
            if (outline?.Project?.Resolution is [> 0, > 0] shape)
            {
                Shape = (double)shape[0] / shape[1];
                OnPropertyChanged(nameof(Shape));
            }
        });
    }

    /// <summary>How much wider than high the game is.</summary>
    public double Shape { get; private set; } = 16.0 / 9;

    /// <summary>How many pictures were drawn.</summary>
    public int Drawn { get; private set; }

    /// <summary>
    /// A new picture: its size and its pixels, as <see cref="IProject.DrawAsync"/> gives them. They may be
    /// used only until the listener returns; nothing at all when there is no picture.
    /// </summary>
    public event Action<int, int, ReadOnlyMemory<byte>>? PictureReady;

    /// <summary>Tells how many pixels there is room for.</summary>
    public void Resize(int width, int height)
    {
        var wanted = (Math.Clamp(width, 0, LongestSide), Math.Clamp(height, 0, LongestSide));
        if (wanted != size)
        {
            size = wanted;
            Redraw();
        }
    }

    private async void Redraw()
    {
        old = true;
        if (drawing)
        {
            return;
        }
        drawing = true;
        while (old)
        {
            old = false;
            await Draw();
        }
        drawing = false;
    }

    private async Task Draw()
    {
        var (width, height) = size;
        if (Services.Selection.Scene is not { } scene)
        {
            Notice = Words.Get("Scene.Empty");
            PictureReady?.Invoke(0, 0, default);
            return;
        }
        if (width == 0 || height == 0)
        {
            return;
        }
        var bytes = width * height * 4;
        if (pixels.Length < bytes)
        {
            pixels = new byte[bytes];
        }
        try
        {
            var problems = await Services.Project.DrawAsync(scene, width, height, pixels.AsMemory(0, bytes));
            if (IsClosed)
            {
                return;
            }
            Notice = problems.Count == 0 ? null : string.Join('\n', problems);
        }
        catch (BridgeException error)
        {
            Notice = Mistakes.InWords(error);
            return;
        }
        catch (ObjectDisposedException)
        {
            return;
        }
        Drawn++;
        PictureReady?.Invoke(width, height, pixels.AsMemory(0, bytes));
    }
}
