using System.Runtime.InteropServices;
using System.Text;
using Avalonia;
using Avalonia.Controls;
using Avalonia.Media;
using Avalonia.Media.Imaging;
using Avalonia.Platform;

namespace K41;

/// Rust cdylib (`native/`) C arayüzü.
internal static unsafe partial class Native
{
    [LibraryImport("k41_native")] public static partial IntPtr k41_scene_new(uint width, uint height);
    [LibraryImport("k41_native", StringMarshalling = StringMarshalling.Utf8)]
    public static partial int k41_scene_render(IntPtr scene, string json, byte* output, nuint len, nuint stride);
    [LibraryImport("k41_native")] public static partial void k41_scene_free(IntPtr scene);
    [LibraryImport("k41_native")] public static partial void k41_last_error(byte* buf, nuint len);

    public static string LastError()
    {
        var buf = new byte[512];
        fixed (byte* p = buf) k41_last_error(p, (nuint)buf.Length);
        return Encoding.UTF8.GetString(buf, 0, Math.Max(0, Array.IndexOf(buf, (byte)0)));
    }
}

public sealed class SceneException(string message) : Exception(message);

/// Sahne görünümü: wgpu ekran dışına çizer, kare `WriteableBitmap`e kopyalanır (K24).
public sealed class SceneView : UserControl, IDisposable
{
    const int W = 1280, H = 720;
    private readonly Doc _doc;
    private readonly Image _image = new() { Stretch = Stretch.Uniform };
    // İki bit eşlem sırayla kullanılır: kaynak değişince Image yeniden çizilir.
    private readonly WriteableBitmap[] _bitmaps = new WriteableBitmap[2];
    private int _next;
    private IntPtr _scene;
    /// Son kare için köprü süresi (çizim + geri okuma + kopya).
    public double LastRenderMs { get; private set; }

    public SceneView(Doc doc)
    {
        _doc = doc;
        Avalonia.Automation.AutomationProperties.SetName(_image, "Sahne görünümü");
        try
        {
            for (var i = 0; i < 2; i++)
                _bitmaps[i] = new WriteableBitmap(new PixelSize(W, H), new Vector(96, 96), PixelFormat.Bgra8888, AlphaFormat.Premul);
            _scene = Native.k41_scene_new(W, H);
            if (_scene == IntPtr.Zero) throw new SceneException(Native.LastError());
            Content = _image;
            Render();
        }
        catch (Exception e) when (e is SceneException or DllNotFoundException)
        {
            Log.Event("rowl.bridge", "ffi.error", ("error", e.Message));
            Content = new TextBlock { Text = "Sahne açılamadı: " + e.Message, TextWrapping = TextWrapping.Wrap };
        }
        doc.SelectionChanged += Render;
        doc.FieldChanged += (_, _) => Render();
    }

    private bool _dirty;

    protected override void OnAttachedToVisualTree(VisualTreeAttachmentEventArgs e)
    {
        base.OnAttachedToVisualTree(e);
        if (_dirty) Render();
    }

    public unsafe void Render()
    {
        if (_scene == IntPtr.Zero) return;
        // Görünmeyen sahne çizilmez (egui de yalnız gösterilen paneli çizer).
        if (Parent is not null && TopLevel.GetTopLevel(this) is null)
        {
            _dirty = true;
            return;
        }
        _dirty = false;
        var started = System.Diagnostics.Stopwatch.GetTimestamp();
        var bitmap = _bitmaps[_next];
        _next ^= 1;
        using (var fb = bitmap.Lock())
        {
            var rc = Native.k41_scene_render(_scene, _doc.Current.Values.ToJsonString(), (byte*)fb.Address,
                (nuint)(fb.RowBytes * H), (nuint)fb.RowBytes);
            if (rc != 0) throw new SceneException(Native.LastError());
        }
        _image.Source = bitmap;
        LastRenderMs = System.Diagnostics.Stopwatch.GetElapsedTime(started).TotalMilliseconds;
    }

    public void Dispose()
    {
        if (_scene != IntPtr.Zero) Native.k41_scene_free(_scene);
        _scene = IntPtr.Zero;
    }
}
