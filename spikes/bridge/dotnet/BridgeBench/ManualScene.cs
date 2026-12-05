// Aday (b): cbindgen başlığına (ffi/include/rowl_bridge.h) bakılarak ELLE yazılmış P/Invoke.
// LibraryImport (kaynak üretici) + SafeHandle + Span: unsafe yalnız işlev işaretçisi alınan tek satırda.
using System.Buffers;
using System.Runtime.CompilerServices;
using System.Runtime.InteropServices;
using System.Text;

namespace BridgeBench;

internal enum Status : int
{
    Ok = 0, NotFound = 1, InvalidJson = 2, ObjectNotFound = 3, FieldNotFound = 4,
    InvalidHandle = 5, InvalidUtf8 = 6, BufferTooSmall = 7, Panic = 8, InvalidArgument = 9,
}

/// Sahne tutamağı: GC/Dispose kapatır, çift kapatma ve kapanmış tutamakla çağrı imkânsız.
internal sealed class SceneSafeHandle() : SafeHandle(0, ownsHandle: true)
{
    public override bool IsInvalid => handle == 0;
    protected override bool ReleaseHandle() => ManualNative.rowl_scene_close((nuint)handle) == Status.Ok;
}

internal static partial class ManualNative
{
    private const string Lib = "rowl_bridge";

    [LibraryImport(Lib)][UnmanagedCallConv(CallConvs = [typeof(CallConvCdecl)])]
    internal static partial ulong rowl_noop(ulong x);

    [LibraryImport(Lib)][UnmanagedCallConv(CallConvs = [typeof(CallConvCdecl)])]
    internal static partial Status rowl_scene_open(ReadOnlySpan<byte> path, nuint pathLen, out SceneSafeHandle handle);

    [LibraryImport(Lib)][UnmanagedCallConv(CallConvs = [typeof(CallConvCdecl)])]
    internal static partial Status rowl_scene_close(nuint handle);

    [LibraryImport(Lib)][UnmanagedCallConv(CallConvs = [typeof(CallConvCdecl)])]
    internal static partial Status rowl_component_set_field(SceneSafeHandle h, ulong objectId,
        ReadOnlySpan<byte> component, nuint componentLen, ReadOnlySpan<byte> field, nuint fieldLen,
        ReadOnlySpan<byte> json, nuint jsonLen);

    [LibraryImport(Lib)][UnmanagedCallConv(CallConvs = [typeof(CallConvCdecl)])]
    internal static partial Status rowl_component_get_field(SceneSafeHandle h, ulong objectId,
        ReadOnlySpan<byte> component, nuint componentLen, ReadOnlySpan<byte> field, nuint fieldLen,
        ref byte buf, nuint cap, out nuint outLen);

    [LibraryImport(Lib)][UnmanagedCallConv(CallConvs = [typeof(CallConvCdecl)])]
    internal static partial Status rowl_last_error(ref byte buf, nuint cap, out nuint outLen);

    [LibraryImport(Lib)][UnmanagedCallConv(CallConvs = [typeof(CallConvCdecl)])]
    internal static partial ulong rowl_subscribe(SceneSafeHandle h, nint callback, nint userData);

    [LibraryImport(Lib)][UnmanagedCallConv(CallConvs = [typeof(CallConvCdecl)])]
    internal static partial Status rowl_unsubscribe(SceneSafeHandle h, ulong subscription);
}

public sealed class ManualScene : IBridgeScene
{
    private readonly SceneSafeHandle _h;
    public string Name => "b-cbindgen+elle";

    private ManualScene(SceneSafeHandle h) => _h = h;

    public static ManualScene Open(string path)
    {
        var p = Utf8Arg.Encode(path, stackalloc byte[512]);
        Check(ManualNative.rowl_scene_open(p, (nuint)p.Length, out var h));
        return new ManualScene(h);
    }

    public ulong Noop(ulong x) => ManualNative.rowl_noop(x);

    public void SetField(ulong objectId, string component, string field, string json)
    {
        var c = Utf8Arg.Encode(component, stackalloc byte[128]);
        var f = Utf8Arg.Encode(field, stackalloc byte[128]);
        var j = Utf8Arg.Encode(json, stackalloc byte[256]);
        Check(ManualNative.rowl_component_set_field(_h, objectId, c, (nuint)c.Length, f, (nuint)f.Length, j, (nuint)j.Length));
    }

    public string GetField(ulong objectId, string component, string field)
    {
        var c = Utf8Arg.Encode(component, stackalloc byte[128]);
        var f = Utf8Arg.Encode(field, stackalloc byte[128]);
        Span<byte> buf = stackalloc byte[256];
        var st = ManualNative.rowl_component_get_field(_h, objectId, c, (nuint)c.Length, f, (nuint)f.Length,
            ref MemoryMarshal.GetReference(buf), (nuint)buf.Length, out var len);
        if (st == Status.Ok) return Encoding.UTF8.GetString(buf[..(int)len]);
        if (st != Status.BufferTooSmall) Check(st);
        var big = ArrayPool<byte>.Shared.Rent((int)len);
        try
        {
            Check(ManualNative.rowl_component_get_field(_h, objectId, c, (nuint)c.Length, f, (nuint)f.Length,
                ref big[0], (nuint)big.Length, out len));
            return Encoding.UTF8.GetString(big, 0, (int)len);
        }
        finally { ArrayPool<byte>.Shared.Return(big); }
    }

    public IDisposable Subscribe(Action<FieldChange> handler)
    {
        var gch = GCHandle.Alloc(handler);
        nint fn;
        unsafe { fn = (nint)(delegate* unmanaged[Cdecl]<nint, ulong, nint, nuint, nint, nuint, nint, nuint, void>)&OnChanged; }
        var id = ManualNative.rowl_subscribe(_h, fn, GCHandle.ToIntPtr(gch));
        if (id == 0) { gch.Free(); Check(Status.InvalidHandle); }
        return new Subscription(_h, id, gch);
    }

    [UnmanagedCallersOnly(CallConvs = [typeof(CallConvCdecl)])]
    private static void OnChanged(nint ud, ulong obj, nint c, nuint cl, nint f, nuint fl, nint j, nuint jl)
    {
        try
        {
            var h = (Action<FieldChange>)GCHandle.FromIntPtr(ud).Target!;
            h(new FieldChange(obj, Marshal.PtrToStringUTF8(c, (int)cl),
                Marshal.PtrToStringUTF8(f, (int)fl), Marshal.PtrToStringUTF8(j, (int)jl)));
        }
        catch { /* yönetilen istisna sınırı geçemez */ }
    }

    private sealed class Subscription(SceneSafeHandle h, ulong id, GCHandle gch) : IDisposable
    {
        public void Dispose()
        {
            if (!gch.IsAllocated) return;
            if (!h.IsClosed) ManualNative.rowl_unsubscribe(h, id);
            gch.Free();
        }
    }

    private static void Check(Status st)
    {
        if (st == Status.Ok) return;
        Span<byte> buf = stackalloc byte[512];
        ManualNative.rowl_last_error(ref MemoryMarshal.GetReference(buf), (nuint)buf.Length, out var len);
        throw new BridgeException((int)st, Encoding.UTF8.GetString(buf[..(int)Math.Min(len, (nuint)buf.Length)]));
    }

    public void Dispose() => _h.Dispose();
}
