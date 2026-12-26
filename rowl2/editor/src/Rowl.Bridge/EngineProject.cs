// SPDX-License-Identifier: FSL-1.1-MIT
using System.Collections.Concurrent;
using System.Runtime.CompilerServices;
using System.Runtime.InteropServices;
using System.Text;
using System.Text.Json;

namespace Rowl.Bridge;

/// <summary>What happened in a project.</summary>
public enum EngineEventKind
{
    /// <summary>A value of the thing with this id was changed, or its change was taken back or done again.</summary>
    Changed = 1,

    /// <summary>More than one value was changed, by a command or by other programs.</summary>
    Refreshed = 2,
}

/// <param name="Id">Empty for <see cref="EngineEventKind.Refreshed"/>.</param>
public readonly record struct EngineEvent(EngineEventKind Kind, string Id);

/// <summary>
/// An open project of the engine. Answers are JSON in UTF-8. Every member may be called from any
/// thread; the calls wait for each other.
/// </summary>
public sealed unsafe class EngineProject : IDisposable
{
    private readonly ulong handle;
    private int closed;

    private EngineProject(ulong handle) => this.handle = handle;

    public static EngineProject Open(string folder)
    {
        Engine.NeedVersion();
        var path = Encoding.UTF8.GetBytes(folder);
        ulong handle = 0;
        fixed (byte* start = path)
        {
            Engine.Check(NativeMethods.rowl_project_open(start, (nuint)path.Length, &handle));
        }
        return new EngineProject(handle);
    }

    /// <summary>
    /// Makes a project of the old engine into one of this one, in a folder that is empty. The other one
    /// stays as it is.
    /// </summary>
    /// <returns>What could not be taken over.</returns>
    public static IReadOnlyList<string> Convert(string from, string to)
    {
        Engine.NeedVersion();
        var (source, target) = (Encoding.UTF8.GetBytes(from), Encoding.UTF8.GetBytes(to));
        fixed (byte* first = source, second = target)
        {
            Engine.Check(NativeMethods.rowl_project_convert(first, (nuint)source.Length, second, (nuint)target.Length));
        }
        using var report = JsonDocument.Parse(Engine.Read(NativeMethods.rowl_answer));
        return [.. report.RootElement.EnumerateArray().Select(line => line.GetString()!)];
    }

    /// <summary>
    /// Begins a mod of a game in a folder that is empty. The game stays as it is.
    /// </summary>
    /// <param name="from">The folder of the game, or its <c>.rowlpkg</c> file.</param>
    /// <param name="about">Such as <c>{"id": "ada.night", "name": "Night", "language": "en", "author": "Ada"}</c>.</param>
    /// <returns>Why it cannot be done, such as <c>not_allowed</c>, and that in English; null when it was.</returns>
    public static (string Code, string Text)? BeginMod(string from, string to, string about)
    {
        Engine.NeedVersion();
        var (source, target, words) = (Encoding.UTF8.GetBytes(from), Encoding.UTF8.GetBytes(to), Encoding.UTF8.GetBytes(about));
        fixed (byte* first = source, second = target, third = words)
        {
            Engine.Check(NativeMethods.rowl_mod_begin(first, (nuint)source.Length, second, (nuint)target.Length, third, (nuint)words.Length));
        }
        using var answer = JsonDocument.Parse(Engine.Read(NativeMethods.rowl_answer));
        return answer.RootElement.GetProperty("error").GetString() is { } code ? (code, answer.RootElement.GetProperty("text").GetString() ?? "") : null;
    }

    /// <summary>
    /// Does what an author wants, such as <c>{"do": "add_scene", "title": "Garden"}</c>. The answer has the
    /// ids of what is new in <c>made</c>.
    /// </summary>
    public byte[] Run(string command)
    {
        var json = Given(command);
        fixed (byte* start = json)
        {
            Engine.Check(NativeMethods.rowl_run(handle, start, (nuint)Encoding.UTF8.GetByteCount(command)));
        }
        return Engine.Read(NativeMethods.rowl_answer);
    }

    /// <summary>Asks something, such as <c>{"ask": "outline"}</c>.</summary>
    public byte[] Ask(string question)
    {
        var json = Given(question);
        fixed (byte* start = json)
        {
            Engine.Check(NativeMethods.rowl_ask(handle, start, (nuint)Encoding.UTF8.GetByteCount(question)));
        }
        return Engine.Read(NativeMethods.rowl_answer);
    }

    /// <summary>
    /// Plays something, or tells how loud it is, such as <c>{"hear": "now"}</c>. It does not wait for the
    /// other calls, except for a scene.
    /// </summary>
    public byte[] Hear(string wanted)
    {
        var json = Given(wanted);
        fixed (byte* start = json)
        {
            Engine.Check(NativeMethods.rowl_hear(handle, start, (nuint)Encoding.UTF8.GetByteCount(wanted)));
        }
        return Engine.Read(NativeMethods.rowl_answer);
    }

    /// <summary>
    /// Plays the game: <c>{"play": "start", "size": [1280, 720]}</c>. The answer is how it stands after
    /// that, as JSON. It never waits for the other calls.
    /// </summary>
    public byte[] Play(string order)
    {
        var json = Given(order);
        fixed (byte* start = json)
        {
            Engine.Check(NativeMethods.rowl_play(handle, start, (nuint)Encoding.UTF8.GetByteCount(order)));
        }
        return Engine.Read(NativeMethods.rowl_answer);
    }

    /// <summary>
    /// Makes a game that players get: <c>{"export": "start", "for": "linux"}</c>. The answer is how that
    /// stands, as JSON; it does not wait for the end.
    /// </summary>
    public byte[] Export(string order)
    {
        var json = Given(order);
        fixed (byte* start = json)
        {
            Engine.Check(NativeMethods.rowl_export(handle, start, (nuint)Encoding.UTF8.GetByteCount(order)));
        }
        return Engine.Read(NativeMethods.rowl_answer);
    }

    /// <summary>
    /// Works on the project with others: <c>{"share": "about"}</c>. The answer is how that stands, as
    /// JSON; what goes over a network is not waited for.
    /// </summary>
    public byte[] Share(string order)
    {
        var json = Given(order);
        fixed (byte* start = json)
        {
            Engine.Check(NativeMethods.rowl_share(handle, start, (nuint)Encoding.UTF8.GetByteCount(order)));
        }
        return Engine.Read(NativeMethods.rowl_answer);
    }

    /// <summary>
    /// Brings a project here that others share: <c>{"get": "start", "address": "…", "folder": "…"}</c>.
    /// The answer is how that stands, as JSON; it does not wait for the end.
    /// </summary>
    public static byte[] Get(string order)
    {
        Engine.NeedVersion();
        var json = Given(order);
        fixed (byte* start = json)
        {
            Engine.Check(NativeMethods.rowl_get(start, (nuint)Encoding.UTF8.GetByteCount(order)));
        }
        return Engine.Read(NativeMethods.rowl_answer);
    }

    /// <summary>Takes the newest picture of the game that is played.</summary>
    /// <param name="number">That of the last picture that was taken; it becomes that of this one.</param>
    /// <param name="pixels">Four bytes for each pixel, row by row; another array if this one is too small.</param>
    /// <returns>Whether there was a newer one.</returns>
    public bool Frame(ref ulong number, ref byte[] pixels, out int width, out int height)
    {
        ArgumentNullException.ThrowIfNull(pixels);
        var about = stackalloc ulong[3];
        while (true)
        {
            nuint needed = 0;
            RowlStatus status;
            fixed (byte* target = pixels)
            {
                status = NativeMethods.rowl_play_frame(handle, number, about, target, (nuint)pixels.Length, &needed);
            }
            if (status == RowlStatus.BufferTooSmall && needed > (nuint)pixels.Length)
            {
                pixels = new byte[checked((int)needed)];
                continue;
            }
            if (status == RowlStatus.Nothing)
            {
                (width, height) = (0, 0);
                return false;
            }
            Engine.Check(status);
            (number, width, height) = (about[0], (int)about[1], (int)about[2]);
            return true;
        }
    }

    /// <summary>The project with its chapters and scenes.</summary>
    public byte[] Outline() => Ask("""{"ask": "outline"}""");

    /// <summary>Everything that is not right.</summary>
    public byte[] Problems() => Ask("""{"ask": "problems"}""");

    /// <summary>The objects of a scene.</summary>
    public byte[] Scene(string id) => Ask($$"""{"ask": "scene", "id": {{Text(id)}}}""");

    /// <summary>A component with its data and the description of its fields.</summary>
    public byte[] Component(string id) => Ask($$"""{"ask": "component", "id": {{Text(id)}}}""");

    /// <summary>Changes one value and writes its file.</summary>
    /// <param name="id">What the path starts at.</param>
    /// <param name="path">Such as <c>/data/lines/0/text</c>.</param>
    /// <param name="value">JSON, or null to take the value away.</param>
    /// <param name="join">One step with the change before, if that was the same value.</param>
    public void Set(string id, string path, string? value, bool join)
    {
        var place = $"\"target\": {Text(id)}, \"path\": {Text(path)}";
        Run(value is null
            ? $$"""{"do": "unset", {{place}}}"""
            : $$"""{"do": "set", {{place}}, "join": {{(join ? "true" : "false")}}, "value": {{value}}}""");
    }

    public void Undo() => Run("""{"do": "undo"}""");

    public void Redo() => Run("""{"do": "redo"}""");

    /// <summary>How many steps can be taken back, and how many done again.</summary>
    public (int Undo, int Redo) Steps()
    {
        using var steps = JsonDocument.Parse(Ask("""{"ask": "steps"}"""));
        return (steps.RootElement.GetProperty("undo").GetInt32(), steps.RootElement.GetProperty("redo").GetInt32());
    }

    private static string Text(string text) => $"\"{JsonEncodedText.Encode(text)}\"";

    /// <summary>Nothing at all has no address, and that is not allowed.</summary>
    private static byte[] Given(string text) => text.Length == 0 ? new byte[1] : Encoding.UTF8.GetBytes(text);

    /// <summary>Looks for changes of other programs.</summary>
    public bool Refresh()
    {
        byte changed = 0;
        Engine.Check(NativeMethods.rowl_refresh(handle, &changed));
        return changed != 0;
    }

    /// <summary>
    /// Draws what the player would show, such as <c>{"scene": id, "line": id}</c>: row by row from the
    /// top, four bytes for each pixel (red, green, blue, and how solid it is). Without a line it is the
    /// beginning of the scene; values in <c>set</c> are other ones only in this picture.
    /// </summary>
    public void Snapshot(string view, int width, int height, Span<byte> pixels)
    {
        var asked = Given(view);
        nuint needed = 0;
        fixed (byte* start = asked, target = pixels)
        {
            Engine.Check(NativeMethods.rowl_view_snapshot(
                handle, start, (nuint)Encoding.UTF8.GetByteCount(view), (uint)Math.Max(width, 0), (uint)Math.Max(height, 0),
                target, (nuint)pixels.Length, &needed));
        }
    }

    /// <summary>
    /// What there is to know about the last picture, whoever asked for that one: <c>problems</c> are texts
    /// about what could not be shown, <c>objects</c> where each object is, from back to front.
    /// </summary>
    public byte[] SnapshotAbout() =>
        Engine.Read((buffer, size, needed) => NativeMethods.rowl_view_about(handle, buffer, size, needed));

    /// <summary>
    /// Tells a listener what happens, on the thread that did it. After the answer has been disposed of
    /// the listener is not called any more, not even by another thread.
    /// </summary>
    public IDisposable Subscribe(Action<EngineEvent> listener)
    {
        ArgumentNullException.ThrowIfNull(listener);
        return new Subscription(handle, listener);
    }

    /// <summary>Closes the project; its listeners are not called any more.</summary>
    public void Dispose()
    {
        if (Interlocked.Exchange(ref closed, 1) == 0)
        {
            // Broken down or shut down: it is closed already.
            _ = NativeMethods.rowl_project_close(handle);
        }
    }

    [UnmanagedCallersOnly(CallConvs = [typeof(CallConvCdecl)])]
    private static void Told(nuint userData, int kind, byte* id, nuint length)
    {
        // Nothing may be thrown into the engine.
        try
        {
            if (Listeners.TryGetValue(userData, out var listener))
            {
                var text = Encoding.UTF8.GetString(id, (int)length);
                listener(new EngineEvent((EngineEventKind)kind, text));
            }
        }
        catch (Exception error)
        {
            try
            {
                ListenerFailed?.Invoke(error);
            }
            catch (Exception)
            {
                // Who hears about mistakes made one; there is nobody left to tell.
            }
        }
    }

    /// <summary>A listener threw something; the engine never hears about it.</summary>
    public static event Action<Exception>? ListenerFailed;

    /// <summary>
    /// Everybody who listens. The engine knows only the numbers, so a call that comes too late finds
    /// nobody, whatever happened in between.
    /// </summary>
    private static readonly ConcurrentDictionary<nuint, Action<EngineEvent>> Listeners = new();

    private static long lastListener;

    private sealed class Subscription : IDisposable
    {
        private readonly ulong project;
        private readonly ulong number;
        private readonly nuint listener;
        private int over;

        public Subscription(ulong project, Action<EngineEvent> target)
        {
            this.project = project;
            listener = (nuint)Interlocked.Increment(ref lastListener);
            Listeners[listener] = target;
            ulong given = 0;
            try
            {
                Engine.Check(NativeMethods.rowl_subscribe(
                    project, &Told, listener, &given));
            }
            catch
            {
                Listeners.TryRemove(listener, out _);
                throw;
            }
            number = given;
        }

        public void Dispose()
        {
            if (Interlocked.Exchange(ref over, 1) != 0)
            {
                return;
            }
            // This waits for a call that is still running; a closed project has none.
            _ = NativeMethods.rowl_unsubscribe(project, number);
            Listeners.TryRemove(listener, out _);
        }
    }
}
