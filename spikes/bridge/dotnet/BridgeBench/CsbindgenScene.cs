// Aday (a): csbindgen'in ürettiği NativeMethods.g.cs üstüne ince güvenli sarmalayıcı.
// Üretilen yüzey ham işaretçi (byte*, nuint*) ister → sarmalayıcının tamamı unsafe.
using System.Buffers;
using System.Runtime.CompilerServices;
using System.Runtime.InteropServices;
using System.Text;
using Rowl.Bridge.Generated;

namespace BridgeBench;

public sealed unsafe class CsbindgenScene : IBridgeScene
{
    private nuint _handle;
    public string Name => "a-csbindgen";

    private CsbindgenScene(nuint h) => _handle = h;

    public static CsbindgenScene Open(string path)
    {
        var p = Utf8Arg.Encode(path, stackalloc byte[512]);
        nuint h;
        fixed (byte* pp = p)
            Check(NativeMethods.rowl_scene_open(pp, (nuint)p.Length, &h));
        return new CsbindgenScene(h);
    }

    public ulong Noop(ulong x) => NativeMethods.rowl_noop(x);

    public void SetField(ulong objectId, string component, string field, string json)
    {
        var c = Utf8Arg.Encode(component, stackalloc byte[128]);
        var f = Utf8Arg.Encode(field, stackalloc byte[128]);
        var j = Utf8Arg.Encode(json, stackalloc byte[256]);
        fixed (byte* pc = c) fixed (byte* pf = f) fixed (byte* pj = j)
            Check(NativeMethods.rowl_component_set_field(_handle, objectId,
                pc, (nuint)c.Length, pf, (nuint)f.Length, pj, (nuint)j.Length));
    }

    public string GetField(ulong objectId, string component, string field)
    {
        var c = Utf8Arg.Encode(component, stackalloc byte[128]);
        var f = Utf8Arg.Encode(field, stackalloc byte[128]);
        Span<byte> buf = stackalloc byte[256];
        nuint len;
        RowlStatus st;
        fixed (byte* pc = c) fixed (byte* pf = f) fixed (byte* pb = buf)
            st = NativeMethods.rowl_component_get_field(_handle, objectId,
                pc, (nuint)c.Length, pf, (nuint)f.Length, pb, (nuint)buf.Length, &len);
        if (st == RowlStatus.Ok) return Encoding.UTF8.GetString(buf[..(int)len]);
        if (st != RowlStatus.BufferTooSmall) Check(st);
        // Tampon küçük: gereken boyutla bir kez daha.
        var big = ArrayPool<byte>.Shared.Rent((int)len);
        try
        {
            fixed (byte* pc = c) fixed (byte* pf = f) fixed (byte* pb = big)
                Check(NativeMethods.rowl_component_get_field(_handle, objectId,
                    pc, (nuint)c.Length, pf, (nuint)f.Length, pb, (nuint)big.Length, &len));
            return Encoding.UTF8.GetString(big, 0, (int)len);
        }
        finally { ArrayPool<byte>.Shared.Return(big); }
    }

    public IDisposable Subscribe(Action<FieldChange> handler)
    {
        // Sahiplik: GCHandle C# tarafında; abonelik bitince elle Free edilmeli.
        var gch = GCHandle.Alloc(handler);
        var id = NativeMethods.rowl_subscribe(_handle, &OnChanged, (void*)GCHandle.ToIntPtr(gch));
        if (id == 0) { gch.Free(); Check(RowlStatus.InvalidHandle); }
        return new Subscription(this, id, gch);
    }

    [UnmanagedCallersOnly(CallConvs = [typeof(CallConvCdecl)])]
    private static void OnChanged(void* ud, ulong obj, byte* c, nuint cl, byte* f, nuint fl, byte* j, nuint jl)
    {
        try
        {
            var h = (Action<FieldChange>)GCHandle.FromIntPtr((IntPtr)ud).Target!;
            h(new FieldChange(obj, Encoding.UTF8.GetString(c, (int)cl),
                Encoding.UTF8.GetString(f, (int)fl), Encoding.UTF8.GetString(j, (int)jl)));
        }
        catch { /* yönetilen istisna sınırı geçemez */ }
    }

    private sealed class Subscription(CsbindgenScene s, ulong id, GCHandle gch) : IDisposable
    {
        public void Dispose()
        {
            if (!gch.IsAllocated) return;
            NativeMethods.rowl_unsubscribe(s._handle, id);
            gch.Free();
        }
    }

    private static void Check(RowlStatus st)
    {
        if (st == RowlStatus.Ok) return;
        Span<byte> buf = stackalloc byte[512];
        nuint len;
        fixed (byte* pb = buf) NativeMethods.rowl_last_error(pb, (nuint)buf.Length, &len);
        throw new BridgeException((int)st, Encoding.UTF8.GetString(buf[..(int)Math.Min(len, (nuint)buf.Length)]));
    }

    public void Dispose()
    {
        // Sahiplik: kapatmayı unutmak sızıntı; çift kapatma InvalidHandle döner (çökme yok).
        if (_handle != 0) { NativeMethods.rowl_scene_close(_handle); _handle = 0; }
    }
}
