// SPDX-License-Identifier: FSL-1.1-MIT
using System.Diagnostics;
using System.Text.Json;
using Avalonia.Controls;
using Avalonia.Controls.ApplicationLifetimes;
using Avalonia.VisualTree;
using Rowl.Editor.Core.ViewModels;
using Rowl.Editor.UI;
using Rowl.Editor.UI.Panels;

namespace Rowl.Editor.Desktop;

/// <summary>
/// Measures the editor by itself (gate C): writes a letter into the first line of a dialogue a hundred
/// times and looks how long it takes until the frame with the new picture. Everything is taken back.
/// </summary>
internal static class Trial
{
    private const int Changes = 100;
    private static readonly TimeSpan Longest = TimeSpan.FromSeconds(10);

    public static async Task RunAsync(EditorApp app, bool opened, string file)
    {
        if (app.ApplicationLifetime is not IClassicDesktopStyleApplicationLifetime lifetime)
        {
            return;
        }
        try
        {
            if (!opened)
            {
                throw new InvalidOperationException(app.Shell.Notice);
            }
            await File.WriteAllTextAsync(file, await MeasureAsync(app.Shell, lifetime.MainWindow!));
            lifetime.Shutdown();
        }
        catch (Exception error) when (error is InvalidOperationException or TimeoutException)
        {
            await Console.Error.WriteLineAsync(error.Message);
            lifetime.Shutdown(1);
        }
    }

    private static async Task<string> MeasureAsync(ShellViewModel shell, Window window)
    {
        _ = shell.Panels!.Get(BuiltInPanels.Scenes);
        var objects = (ObjectsViewModel)shell.Panels.Get(BuiltInPanels.Objects);
        var inspector = (InspectorViewModel)shell.Panels.Get(BuiltInPanels.Inspector);
        var scene = (SceneViewModel)shell.Panels.Get(BuiltInPanels.Scene);
        FieldViewModel? line = null;
        await Until(() => objects.Rows.Count > 0 && scene.Drawn > 0, "the first picture");
        foreach (var item in objects.Rows.ToList())
        {
            objects.Selected = item;
            await Task.Delay(200);
            // The first line may be in a list that is closed.
            while (inspector.Components.SelectMany(component => component.Fields).FirstOrDefault(field => field is { IsHeading: true, IsOpen: false }) is { } closed)
            {
                closed.Toggle();
            }
            line = inspector.Components.SelectMany(component => component.Fields)
                .FirstOrDefault(field => field is { Kind: FieldKind.LongText });
            if (line is not null)
            {
                break;
            }
        }
        if (line is null)
        {
            throw new InvalidOperationException("There is no dialogue in the first scene.");
        }
        await Task.Delay(500);
        var view = window.GetVisualDescendants().OfType<ISceneView>().First();
        var before = line.Text;
        var times = new List<double>();
        for (var number = 0; number < Changes; number++)
        {
            var done = new TaskCompletionSource(TaskCreationOptions.RunContinuationsAsynchronously);
            // The first frame after the picture came draws it; the one after that finds it drawn.
            void Shown() => window.RequestAnimationFrame(_ => done.TrySetResult());
            view.Shown += Shown;
            var start = Stopwatch.GetTimestamp();
            line.Text = $"{before} {number}";
            await done.Task.WaitAsync(Longest);
            times.Add(Stopwatch.GetElapsedTime(start).TotalMilliseconds);
            view.Shown -= Shown;
            await Task.Delay(20);
        }
        var drawn = scene.Drawn;
        await Task.Delay(1000);
        var idle = scene.Drawn - drawn;
        line.Leave();
        while (shell.UndoCommand.CanExecute(null))
        {
            await shell.UndoCommand.ExecuteAsync(null);
            await Task.Delay(20);
        }
        times.Sort();
        using var text = new MemoryStream();
        using (var json = new Utf8JsonWriter(text, new JsonWriterOptions { Indented = true }))
        {
            json.WriteStartObject();
            json.WriteNumber("changes", times.Count);
            json.WriteNumber("change_to_picture_ms_middle", Math.Round(times[times.Count / 2], 1));
            json.WriteNumber("change_to_picture_ms_p99", Math.Round(times[^2], 1));
            json.WriteNumber("change_to_picture_ms_most", Math.Round(times[^1], 1));
            json.WriteNumber("pictures_while_idle", idle);
            json.WriteNumber("memory_mb", Environment.WorkingSet / 1_000_000);
            json.WriteEndObject();
        }
        return System.Text.Encoding.UTF8.GetString(text.ToArray());
    }

    private static async Task Until(Func<bool> reached, string what)
    {
        for (var watch = Stopwatch.StartNew(); !reached(); await Task.Delay(10))
        {
            if (watch.Elapsed > Longest)
            {
                throw new TimeoutException($"never happened: {what}");
            }
        }
    }
}
