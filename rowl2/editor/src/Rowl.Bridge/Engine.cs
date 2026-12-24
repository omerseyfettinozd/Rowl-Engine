// SPDX-License-Identifier: FSL-1.1-MIT
using System.Text;

namespace Rowl.Bridge;

/// <summary>What concerns the engine as a whole.</summary>
public static unsafe class Engine
{
    /// <summary>The version of the C interface this code was written for.</summary>
    private const uint AbiVersion = 3;

    private static readonly Lazy<bool> Fits = new(() => NativeMethods.rowl_abi_version() == AbiVersion);

    internal delegate RowlStatus Answer(byte* buffer, nuint size, nuint* needed);

    /// <summary>
    /// Closes every project. After <see cref="BridgeError.Panic"/> this makes the engine work again;
    /// projects have to be opened anew.
    /// </summary>
    public static void Shutdown() => Check(NativeMethods.rowl_shutdown());

    /// <summary>Lets the engine break down, to see that the editor survives it.</summary>
    public static void BreakDown() => Check(NativeMethods.rowl_debug_panic());

    /// <summary>
    /// Begins to keep what the engine and the editor do: in files of a folder, or only in memory when it is
    /// empty. What was begun before ends with this, so that is also how a program ends.
    /// </summary>
    public static void Watch(string folder, string build)
    {
        NeedVersion();
        var (place, version) = (Encoding.UTF8.GetBytes(folder), Encoding.UTF8.GetBytes(build));
        fixed (byte* first = place, second = version)
        {
            Check(NativeMethods.rowl_watch(first, (nuint)place.Length, second, (nuint)version.Length));
        }
    }

    /// <summary>Adds something that the editor did, such as <c>{"level": "info", "kind": "editor.panel"}</c>.</summary>
    public static void Note(string note)
    {
        var json = Encoding.UTF8.GetBytes(note);
        fixed (byte* start = json)
        {
            Check(NativeMethods.rowl_note(start, (nuint)json.Length));
        }
    }

    /// <summary>What was done after the record with this number: <c>last</c>, <c>records</c> and <c>folder</c>.</summary>
    public static byte[] Watched(ulong after)
    {
        Check(NativeMethods.rowl_watched(after));
        return Read(NativeMethods.rowl_answer);
    }

    internal static void NeedVersion()
    {
        if (!Fits.Value)
        {
            throw new InvalidOperationException("The engine library does not fit this editor.");
        }
    }

    internal static void Check(RowlStatus status)
    {
        if (status == RowlStatus.Ok)
        {
            return;
        }
        // On the same thread and before anything else, so these are the words to this mistake.
        var text = Encoding.UTF8.GetString(Read(NativeMethods.rowl_last_error, out _));
        throw new BridgeException((BridgeError)(int)status, text);
    }

    /// <summary>Asks for an answer, with more room as long as the engine wants more.</summary>
    internal static byte[] Read(Answer ask, out RowlStatus status)
    {
        var buffer = new byte[4096];
        while (true)
        {
            nuint needed = 0;
            fixed (byte* start = buffer)
            {
                status = ask(start, (nuint)buffer.Length, &needed);
            }
            if (status == RowlStatus.BufferTooSmall && needed > (nuint)buffer.Length)
            {
                buffer = new byte[checked((int)needed)];
                continue;
            }
            return status == RowlStatus.Ok ? buffer[..(int)needed] : [];
        }
    }

    internal static byte[] Read(Answer ask)
    {
        var bytes = Read(ask, out var status);
        Check(status);
        return bytes;
    }
}
