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
