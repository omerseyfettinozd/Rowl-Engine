using System.Runtime.InteropServices;
using System.Text;
using SliceEditor.Native;

namespace SliceEditor;

/// <summary>Köprü hatası; ileti slice_last_error ile doldurulur.</summary>
internal sealed class SliceFfiException : Exception
{
    public SliceFfiException(string message) : base(message) { }
}

/// <summary>
/// libslice_ffi.so sarmalayıcısı. Tutamağın tek sahibi bu nesnedir;
/// Dispose bir kez slice_close çağırır. Tamponlar iki aşamalı protokolle
/// okunur: önce boyut sorulur (NULL/0), sonra tam boyutlu tampona yazılır.
/// </summary>
internal sealed class SliceBridge : IDisposable
{
    private static bool _resolverRegistered;
    private nint _handle;
    private int _closed;

    public SliceBridge(string gameDir, string saveDir)
    {
        RegisterResolver();
        _handle = NativeMethods.slice_open(gameDir, saveDir);
        if (_handle == 0)
        {
            throw new SliceFfiException($"slice_open başarısız: {LastError()}");
        }
    }

    /// <summary>
    /// SLICE_FFI_LIB (dosya ya da dizin) öncelikli; sonra çalıştırılabilir
    /// çevresi ve çalışma dizininden yukarı yürünerek target/release aranır;
    /// bulunamazsa işletim sistemi varsayılan aramasına düşülür.
    /// </summary>
    public static void RegisterResolver()
    {
        if (_resolverRegistered) return;
        _resolverRegistered = true;
        NativeLibrary.SetDllImportResolver(
            typeof(NativeMethods).Assembly,
            static (name, assembly, _) =>
            {
                var candidates = new List<string>();
                var env = Environment.GetEnvironmentVariable("SLICE_FFI_LIB");
                if (!string.IsNullOrWhiteSpace(env))
                {
                    candidates.Add(env);
                    candidates.Add(Path.Combine(env, "libslice_ffi.so"));
                }
                candidates.Add(Path.Combine(AppContext.BaseDirectory, "libslice_ffi.so"));
                candidates.Add(Path.Combine(Directory.GetCurrentDirectory(), "target", "release", "libslice_ffi.so"));
                candidates.Add(Path.Combine(Directory.GetCurrentDirectory(), "..", "target", "release", "libslice_ffi.so"));
                for (var dir = new DirectoryInfo(AppContext.BaseDirectory); dir is not null; dir = dir.Parent)
                {
                    candidates.Add(Path.Combine(dir.FullName, "target", "release", "libslice_ffi.so"));
                }

                foreach (var candidate in candidates)
                {
                    string full;
                    try { full = Path.GetFullPath(candidate); }
                    catch { continue; }
                    if (File.Exists(full) && NativeLibrary.TryLoad(full, out var lib))
                    {
                        return lib;
                    }
                }
                return NativeLibrary.Load(name);
            });
    }

    public string FrameJson()
    {
        for (var attempt = 0; attempt < 4; attempt++)
        {
            var required = NativeMethods.slice_frame_json(_handle, null, 0);
            if (required < 0)
            {
                throw new SliceFfiException($"slice_frame_json: {LastError()}");
            }
            if (required == 0) return "{}";
            var buf = new byte[required];
            var got = NativeMethods.slice_frame_json(_handle, buf, (nuint)required);
            if (got < 0)
            {
                throw new SliceFfiException($"slice_frame_json: {LastError()}");
            }
            if (got <= required)
            {
                return Encoding.UTF8.GetString(buf, 0, got);
            }
            // Kare iki çağrı arasında büyüdü (UI tek iş parçacığı; yine de
            // büyütülmüş tamponla yeniden dene).
        }
        throw new SliceFfiException("slice_frame_json: kare sürekli büyüyor");
    }

    public void Advance() => Check(NativeMethods.slice_advance(_handle), "slice_advance");

    public void Choose(string optionId) => Check(NativeMethods.slice_choose(_handle, optionId), "slice_choose");

    public void SetLineText(string lineId, string text) =>
        Check(NativeMethods.slice_set_line_text(_handle, lineId, text), "slice_set_line_text");

    public static string LastError()
    {
        var required = NativeMethods.slice_last_error(null, 0);
        if (required <= 0) return "(hata iletisi yok)";
        var buf = new byte[required];
        var got = NativeMethods.slice_last_error(buf, (nuint)required);
        if (got <= 0) return "(hata iletisi okunamadı)";
        return Encoding.UTF8.GetString(buf, 0, Math.Min(got, required));
    }

    private static void Check(int rc, string op)
    {
        if (rc != 0)
        {
            throw new SliceFfiException($"{op}: {LastError()}");
        }
    }

    public void Dispose()
    {
        if (Interlocked.Exchange(ref _closed, 1) == 0 && _handle != 0)
        {
            NativeMethods.slice_close(_handle);
            _handle = 0;
        }
    }
}
