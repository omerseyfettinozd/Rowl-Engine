// SPDX-License-Identifier: FSL-1.1-MIT
using System.Diagnostics;
using System.Reflection;
using System.Runtime.Loader;
using System.Text.RegularExpressions;
using Avalonia;
using Avalonia.Controls;
using Avalonia.Media;
using Avalonia.Threading;
using Rowl.Editor.Core;
using Rowl.Editor.Core.Panels;
using Rowl.Editor.Core.Services;
using Rowl.Editor.Core.ViewModels;
using Rowl.Editor.UI.Panels;
using Activity = Rowl.Editor.Core.Services.Activity;

namespace Rowl.Editor.UI.Plugins;

/// <summary>Runs the plugins. Whatever one of them does wrong ends that plugin and not the editor.</summary>
internal sealed partial class PluginRoom(PluginList list, string keeps)
{
    private readonly HashSet<string> failed = [];

    public PluginList List { get; } = list;

    public List<PluginCommand> Commands { get; } = [];

    /// <summary>One of them does nothing any more.</summary>
    public event Action<string>? Failed;

    /// <summary>Something for people to read.</summary>
    public event Action<string>? Told;

    /// <summary>Begins those that are wanted, before anybody asks which panels there are.</summary>
    public void Start(IPanelRegistry panels, PanelViewRegistry views)
    {
        var all = List.Begin();
        if (all.Count == 0)
        {
            return;
        }
        Dispatcher.UIThread.UnhandledException += (_, what) =>
        {
            if (Guilty(what.Exception) is { } id)
            {
                what.Handled = true;
                Fail(id, what.Exception);
            }
        };
        var running = new List<string>();
        foreach (var entry in all)
        {
            var id = entry.About.Id;
            // One of those before may have left something running.
            List.Starts([.. running, id]);
            var host = new Host(this, entry, Path.Combine(keeps, id));
            try
            {
                Begin(entry).Start(host);
                host.Commit(panels, views);
                running.Add(id);
                List.Began(id);
                Activity.Note("info", "editor.plugin", ("id", id), ("version", entry.About.Version), ("what", "began"));
            }
            catch (Exception error) when (error is not OutOfMemoryException)
            {
                Fail(id, error);
            }
        }
        List.Starts(running);
    }

    private static IEditorPlugin Begin(PluginEntry entry)
    {
        var assembly = new Context(entry.About.Id, Path.Combine(entry.Folder, entry.About.File)).Main;
        var classes = assembly.GetExportedTypes().Where(one => one is { IsAbstract: false, IsClass: true } && typeof(IEditorPlugin).IsAssignableFrom(one));
        var wanted = entry.About.Class is { } name ? classes.Where(one => one.FullName == name || one.Name == name) : classes;
        return wanted.ToList() is [var one] ? (IEditorPlugin)Activator.CreateInstance(one)! : throw new PluginException("class", entry.About.Class ?? nameof(IEditorPlugin));
    }

    /// <summary>The plugin whose code this came out of; null if it was the editor itself.</summary>
    private static string? Guilty(Exception error)
    {
        for (var one = error; one is not null; one = one.InnerException)
        {
            foreach (var frame in new StackTrace(one).GetFrames())
            {
                if (frame.GetMethod()?.Module.Assembly is { } assembly && AssemblyLoadContext.GetLoadContext(assembly) is Context { Id: var id })
                {
                    return id;
                }
            }
        }
        return null;
    }

    private void Fail(string id, Exception error)
    {
        while (error is TargetInvocationException { InnerException: { } inner })
        {
            error = inner;
        }
        Activity.Note("error", "editor.plugin", ("id", id), ("message", error.Message), ("type", error.GetType().Name), ("trace", error.StackTrace));
        if (!failed.Add(id))
        {
            return;
        }
        List.Fail(id, error is PluginException known ? known.InWords : $"{error.GetType().Name}: {error.Message}");
        Failed?.Invoke(id);
        Tell(Words.Get("Settings.Plugins.Stopped", TitleOf(id)));
    }

    /// <summary>It may be said before there is a window, or by another thread.</summary>
    private void Tell(string text) => Dispatcher.UIThread.Post(() => Told?.Invoke(text));

    private string TitleOf(string id) => List.All.FirstOrDefault(one => one.About.Id == id)?.About.Title ?? id;

    /// <summary>What a plugin calls something; it may not know the language, or make a mistake.</summary>
    private string Ask(string id, Func<string> name)
    {
        try
        {
            return name() is { Length: > 0 } text ? text : TitleOf(id);
        }
        catch (Exception error) when (error is not OutOfMemoryException)
        {
            Activity.Note(error);
            return TitleOf(id);
        }
    }

    /// <summary>One command that did not work is no reason to end the others.</summary>
    private async Task RunAsync(string id, Func<IEditorServices, Task> run, IEditorServices services)
    {
        try
        {
            await run(services);
        }
        catch (Exception error) when (error is not OutOfMemoryException)
        {
            Activity.Note("error", "editor.plugin", ("id", id), ("message", error.Message), ("type", error.GetType().Name), ("trace", error.StackTrace));
            Tell($"{TitleOf(id)}: {error.Message}");
        }
    }

    [GeneratedRegex(@"^[a-z0-9][a-z0-9_-]{0,63}\z")]
    private static partial Regex IdShape();

    /// <summary>The libraries of one plugin. What the editor has is that of the editor, or they would not understand each other.</summary>
    private sealed class Context : AssemblyLoadContext
    {
        private static readonly HashSet<string> Shared = [.. (AppContext.GetData("TRUSTED_PLATFORM_ASSEMBLIES") as string ?? "")
            .Split(Path.PathSeparator).Select(Path.GetFileNameWithoutExtension).OfType<string>()];

        private readonly AssemblyDependencyResolver resolver;

        public Context(string id, string file)
            : base(id)
        {
            Id = id;
            resolver = new AssemblyDependencyResolver(file);
            Main = Read(file);
        }

        public string Id { get; }

        public Assembly Main { get; }

        protected override Assembly? Load(AssemblyName assemblyName) =>
            assemblyName.Name is { } name && !Shared.Contains(name) && resolver.ResolveAssemblyToPath(assemblyName) is { } file ? Read(file) : null;

        protected override nint LoadUnmanagedDll(string unmanagedDllName) =>
            resolver.ResolveUnmanagedDllToPath(unmanagedDllName) is { } file ? LoadUnmanagedDllFromPath(file) : 0;

        /// <summary>A file that is only read can be replaced while the editor runs, also on Windows.</summary>
        private Assembly Read(string file)
        {
            using var code = new MemoryStream(File.ReadAllBytes(file));
            var lines = Path.ChangeExtension(file, ".pdb");
            using var symbols = File.Exists(lines) ? new MemoryStream(File.ReadAllBytes(lines)) : null;
            try
            {
                return LoadFromStream(code, symbols);
            }
            catch (BadImageFormatException) when (symbols is not null)
            {
                // They only say in which line something went wrong, and may be of another build.
                code.Position = 0;
                return LoadFromStream(code);
            }
        }
    }

    private sealed class Host(PluginRoom room, PluginEntry entry, string keeps) : IPluginHost
    {
        private readonly List<(string Id, Func<string> Title, string Icon, Func<IEditorServices, Control> Make)> panels = [];
        private readonly List<PluginCommand> commands = [];
        private bool isDone;

        private string Plugin => entry.About.Id;

        public string Folder => entry.Folder;

        public string Keeps => Directory.CreateDirectory(keeps).FullName;

        public void AddPanel(string id, Func<string> title, string icon, Func<IEditorServices, Control> make)
        {
            ArgumentNullException.ThrowIfNull(title);
            ArgumentNullException.ThrowIfNull(make);
            panels.Add((Named(id, panels.Select(one => one.Id)), title, icon, make));
        }

        public void AddCommand(string id, Func<string> name, string keys, Func<IEditorServices, Task> run)
        {
            ArgumentNullException.ThrowIfNull(name);
            ArgumentNullException.ThrowIfNull(run);
            commands.Add(new(
                Named(id, commands.Select(one => one.Id)), () => room.Ask(Plugin, name), keys ?? "",
                services => _ = room.RunAsync(Plugin, run, services), () => !room.failed.Contains(Plugin)));
        }

        public void Tell(string text) => room.Tell($"{room.TitleOf(Plugin)}: {text}");

        private string Named(string id, IEnumerable<string> others)
        {
            if (isDone)
            {
                throw new InvalidOperationException("Panels and commands are added in Start.");
            }
            var name = $"{Plugin}.{id}";
            return IdShape().IsMatch(id ?? "") && !others.Contains(name) ? name : throw new ArgumentException($"“{id}” is used already or has other letters than a-z, 0-9, _ and -.", nameof(id));
        }

        /// <summary>All of it or nothing: half a plugin helps nobody.</summary>
        public void Commit(IPanelRegistry registry, PanelViewRegistry views)
        {
            isDone = true;
            foreach (var (id, title, icon, make) in panels)
            {
                registry.Add(new Descriptor(id, icon ?? "", () => room.Ask(Plugin, title)));
                views.Add(id, model => new PluginPanel(room, Plugin, (PluginPanelModel)model, make));
            }
            room.Commands.AddRange(commands);
        }
    }

    private sealed class Descriptor(string id, string icon, Func<string> title) : IPanelDescriptor
    {
        public string Id => id;

        public string TitleKey => id;

        public string Title => title();

        public string Icon { get; } = Theme.Icon.Has(icon) ? icon : "Puzzle";

        public IPanelViewModel CreateViewModel(IEditorServices services) => new PluginPanelModel(services);
    }

    /// <summary>Ends what the plugin made together with the project.</summary>
    private sealed class PluginPanelModel(IEditorServices services) : PanelViewModel(services)
    {
        public new IEditorServices Services => base.Services;

        public Action? Ends { get; set; }

        public override void Dispose()
        {
            base.Dispose();
            Ends?.Invoke();
            Ends = null;
        }
    }

    /// <summary>What a plugin draws, or why there is nothing any more.</summary>
    private sealed class PluginPanel : ContentControl
    {
        private readonly PluginRoom room;
        private readonly string plugin;
        private IDisposable? made;

        public PluginPanel(PluginRoom room, string plugin, PluginPanelModel model, Func<IEditorServices, Control> make)
        {
            (this.room, this.plugin) = (room, plugin);
            HorizontalContentAlignment = Avalonia.Layout.HorizontalAlignment.Stretch;
            VerticalContentAlignment = Avalonia.Layout.VerticalAlignment.Stretch;
            if (room.failed.Contains(plugin))
            {
                Show();
                return;
            }
            room.Failed += OnFailed;
            model.Ends = End;
            try
            {
                var control = make(model.Services) ?? throw new InvalidOperationException("The panel is null.");
                made = control as IDisposable;
                Content = control;
            }
            catch (Exception error) when (error is not OutOfMemoryException)
            {
                room.Fail(plugin, error);
                Show();
            }
        }

        protected override Type StyleKeyOverride => typeof(ContentControl);

        protected override Size MeasureOverride(Size availableSize) => Try(() => base.MeasureOverride(availableSize));

        protected override Size ArrangeOverride(Size finalSize) => Try(() => base.ArrangeOverride(finalSize));

        /// <summary>The panels beside it are still to be measured.</summary>
        private Size Try(Func<Size> work)
        {
            try
            {
                return work();
            }
            catch (Exception error) when (error is not OutOfMemoryException)
            {
                room.Fail(plugin, error);
                return default;
            }
        }

        private void OnFailed(string id)
        {
            if (id == plugin)
            {
                // It may be what is measured or drawn right now.
                Dispatcher.UIThread.Post(Show);
            }
        }

        private void End()
        {
            room.Failed -= OnFailed;
            var one = made;
            made = null;
            try
            {
                one?.Dispose();
            }
            catch (Exception error) when (error is not OutOfMemoryException)
            {
                room.Fail(plugin, error);
            }
        }

        private void Show()
        {
            End();
            Content = new ScrollViewer
            {
                Content = new StackPanel
                {
                    Margin = new(16),
                    Spacing = 6,
                    Children =
                    {
                        new TextBlock { Text = Words.Get("Settings.Plugins.Stopped", room.TitleOf(plugin)), TextWrapping = TextWrapping.Wrap },
                        new TextBlock { Text = room.List.All.FirstOrDefault(one => one.About.Id == plugin)?.Error, Classes = { "quiet" }, TextWrapping = TextWrapping.Wrap },
                    },
                },
            };
            // What is inside was never measured to the end, so it does not tell that it has changed.
            InvalidateMeasure();
        }
    }
}
