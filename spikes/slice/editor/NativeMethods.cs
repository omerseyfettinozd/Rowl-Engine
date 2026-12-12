using System.Runtime.InteropServices;

namespace SliceEditor.Native;

/// <summary>
/// libslice_ffi.so için kaynak üretilen P/Invoke bildirimleri (LibraryImport).
/// Kitaplık adı "slice_ffi" olarak bırakılır; asıl yol, SliceBridge içindeki
/// DllImportResolver ile SLICE_FFI_LIB ortam değişkeninden ya da
/// ../target/release altından çözülür.
/// </summary>
internal static unsafe partial class NativeMethods
{
    [LibraryImport("slice_ffi", EntryPoint = "slice_open", StringMarshalling = StringMarshalling.Utf8)]
    internal static partial nint slice_open(string gameDir, string saveDir);

    [LibraryImport("slice_ffi", EntryPoint = "slice_close")]
    internal static partial int slice_close(nint handle);

    [LibraryImport("slice_ffi", EntryPoint = "slice_advance")]
    internal static partial int slice_advance(nint handle);

    [LibraryImport("slice_ffi", EntryPoint = "slice_choose", StringMarshalling = StringMarshalling.Utf8)]
    internal static partial int slice_choose(nint handle, string optionId);

    [LibraryImport("slice_ffi", EntryPoint = "slice_frame_json")]
    internal static partial int slice_frame_json(nint handle, byte[]? outBuf, nuint cap);

    [LibraryImport("slice_ffi", EntryPoint = "slice_set_line_text", StringMarshalling = StringMarshalling.Utf8)]
    internal static partial int slice_set_line_text(nint handle, string lineId, string text);

    [LibraryImport("slice_ffi", EntryPoint = "slice_last_error")]
    internal static partial int slice_last_error(byte[]? outBuf, nuint cap);
}
