using System.Diagnostics;
using System.Runtime.InteropServices;
using Android.Runtime;
using Android.Views;
using Avalonia;
using Avalonia.Android;
using Avalonia.Controls;
using Avalonia.Layout;
using Avalonia.Platform;
using Rowl.Embed.Generated;

namespace K24;

/// <summary>
/// K24 native kipi: wgpu, Avalonia'nın NativeControlHost'u içindeki bir Android SurfaceView'e
/// doğrudan çizer ve sunar (readback/kopya yok). Kare döngüsü Choreographer (vsync) geri çağrısı.
/// Yüzey arabelleği SetFixedSize ile istenen piksel boyutunda; denetim boyutu piksel/ölçek DIP
/// (copy kipiyle aynı: 1 arabellek pikseli = 1 aygıt pikseli).
/// </summary>
public sealed class NativeSceneView : NativeControlHost, ISceneView
{
    [DllImport("android")] private static extern IntPtr ANativeWindow_fromSurface(IntPtr env, IntPtr surface);
    [DllImport("android")] private static extern void ANativeWindow_release(IntPtr window);

    private readonly uint _width, _height;
    private SurfaceView? _surfaceView;
    private SurfaceCallback? _callback;
    private FrameCallback? _frameCallback;
    private nuint _handle;
    private bool _running;
    private long _pendingSetTs;        // set_field zamanı; henüz çizilmedi
    private long _presentedSetTs;      // değişikliği içeren kare sunuldu; vsync bekleniyor
    private float _markerX = 0.5f;
    private bool _markerDirty;
    private readonly long _t0 = Stopwatch.GetTimestamp();
    private static int s_nextId;
    private static readonly HashSet<SurfaceView?> s_sceneSurfaces = new();
    private readonly int _id = ++s_nextId;
    private int _surfW, _surfH, _createdCount;

    public NativeSceneView(uint width, uint height)
    {
        _width = width;
        _height = height;
    }

    public byte[] Snapshot() => Bridge.Snapshot(_handle, PixelWidth, PixelHeight);

    public string Mode => "native";
    public uint PixelWidth => _width;
    public uint PixelHeight => _height;
    public Action<FrameSample>? OnFrame { get; set; }
    public Action<double>? OnLatency { get; set; }
    public Action<double>? OnLatencyVsync { get; set; }

    public void SetMarker(float x)
    {
        _markerX = Math.Clamp(x, 0f, 1f);
        if (_pendingSetTs == 0) _pendingSetTs = Stopwatch.GetTimestamp();
        if (_handle != 0) Bridge.SetField(_handle, "marker_x", _markerX);
        else _markerDirty = true;
    }

    private TopLevel? _topLevel;

    protected override void OnAttachedToVisualTree(VisualTreeAttachmentEventArgs e)
    {
        HorizontalAlignment = HorizontalAlignment.Left;
        VerticalAlignment = VerticalAlignment.Top;
        // Eklenme anında RenderScaling henüz 1 olabiliyor (Honor'da ölçüldü: 3,5 yerine 1 →
        // yüzey 3,5 kat büyük çıkıp SurfaceFlinger kırpıp geriyordu). Boyut ölçümde hesaplanır,
        // ölçek değişince yeniden ölçülür.
        _topLevel = TopLevel.GetTopLevel(this);
        if (_topLevel is not null) _topLevel.ScalingChanged += OnScalingChanged;
        base.OnAttachedToVisualTree(e);
    }

    protected override void OnDetachedFromVisualTree(VisualTreeAttachmentEventArgs e)
    {
        if (_topLevel is not null) _topLevel.ScalingChanged -= OnScalingChanged;
        _topLevel = null;
        base.OnDetachedFromVisualTree(e);
    }

    private void OnScalingChanged(object? sender, EventArgs e) => InvalidateMeasure();

    protected override Size MeasureOverride(Size availableSize)
    {
        var scale = _topLevel?.RenderScaling ?? 1.0;
        return new Size(_width / scale, _height / scale);
    }

    protected override IPlatformHandle CreateNativeControlCore(IPlatformHandle parent)
    {
        var parentView = (parent as AndroidViewControlHandle)?.View;
        var context = parentView?.Context ?? Android.App.Application.Context;
        _surfaceView = new SurfaceView(context);
        lock (s_sceneSurfaces) s_sceneSurfaces.Add(_surfaceView);
        if (Config.Get("zfix") == "1" && parentView is not null)
            RaiseAvaloniaSurface(parentView);
        _surfaceView.Holder!.SetFixedSize((int)_width, (int)_height);
        _callback = new SurfaceCallback(this);
        _surfaceView.Holder.AddCallback(_callback);
        return new AndroidViewControlHandle(_surfaceView);
    }

    /// <summary>
    /// Avalonia Android kendi içeriğini ayrı bir SurfaceView'e çizer; bizim SurfaceView'imiz de
    /// pencerenin altında aynı z'de (-2) durur ve aralarındaki sıra tanımsız → editör öğeleri sahnenin
    /// altında kalıyordu. Çözüm denemesi: Avalonia'nın yüzeyini "media overlay" (z=-1, bizimkinin üstü,
    /// pencerenin altı) ve saydam yap; sahne bölgesinde Avalonia arka planı boş olduğundan sahne görünür.
    /// </summary>
    private void RaiseAvaloniaSurface(View start)
    {
        // AvaloniaView'i bul (start ya da ataları), içindeki SurfaceView'leri yükselt.
        View? v = start;
        while (v is not null)
        {
            if (v is ViewGroup g && Raise(g)) return;
            v = v.Parent as View;
        }

        bool Raise(ViewGroup g)
        {
            var found = false;
            for (var i = 0; i < g.ChildCount; i++)
            {
                var c = g.GetChildAt(i);
                // Sahne yüzeyleri (bu ve diğer NativeSceneView'ler) atlanır; yalnız Avalonia'nınki yükselir.
                bool isScene; lock (s_sceneSurfaces) isScene = s_sceneSurfaces.Contains(c as SurfaceView);
                if (c is SurfaceView sv && !isScene)
                {
                    sv.SetZOrderMediaOverlay(true);
                    sv.Holder?.SetFormat(Android.Graphics.Format.Translucent);
                    Config.Report?.Invoke($"K24_ZFIX {sv.GetType().Name}");
                    found = true;
                }
                else if (c is ViewGroup cg && Raise(cg)) found = true;
            }
            return found;
        }
    }

    protected override void DestroyNativeControlCore(IPlatformHandle control)
    {
        StopAndDestroy();
        if (_surfaceView is { } sv && _callback is { } cb) sv.Holder?.RemoveCallback(cb);
        lock (s_sceneSurfaces) s_sceneSurfaces.Remove(_surfaceView);
        _surfaceView = null;
        base.DestroyNativeControlCore(control);
    }

    private void OnSurfaceCreated(ISurfaceHolder holder)
    {
        var window = ANativeWindow_fromSurface(JNIEnv.Handle, holder.Surface!.Handle);
        if (window == IntPtr.Zero) throw new InvalidOperationException("ANativeWindow_fromSurface boş döndü");
        try
        {
            nuint h = 0;
            unsafe
            {
                // Rust kendi referansını alır (acquire) ve destroy'da bırakır.
                Bridge.Check(NativeMethods.rowl_view_create_android_surface((void*)window, _width, _height, &h),
                    "rowl_view_create_android_surface");
            }
            _handle = h;
            _createdCount++;
            _surfW = (int)_width; _surfH = (int)_height;
            Config.Report?.Invoke($"K24_SURFACE_CREATED id={_id} n={_createdCount}");
        }
        finally
        {
            ANativeWindow_release(window); // fromSurface'in verdiği referans
        }
        if (_markerDirty) { Bridge.SetField(_handle, "marker_x", _markerX); _markerDirty = false; }
        _running = true;
        _frameCallback ??= new FrameCallback(this);
        Choreographer.Instance!.PostFrameCallback(_frameCallback);
    }

    private void OnSurfaceChanged(int width, int height)
    {
        _surfW = width; _surfH = height;
        Config.Report?.Invoke($"K24_SURFACE_CHANGED id={_id} {width}x{height}");
        if (_handle != 0 && width > 0 && height > 0)
            Bridge.Check(NativeMethods.rowl_view_surface_resize(_handle, (uint)width, (uint)height), "rowl_view_surface_resize");
    }

    private void StopAndDestroy()
    {
        if (_handle != 0) Config.Report?.Invoke($"K24_SURFACE_DESTROYED id={_id}");
        _running = false;
        if (_frameCallback is { } fc) Choreographer.Instance!.RemoveFrameCallback(fc);
        if (_handle != 0)
        {
            Bridge.DestroyView(_handle);
            _handle = 0;
        }
    }

    private void DoFrame()
    {
        if (!_running || _handle == 0) return;
        var rafTs = Stopwatch.GetTimestamp();

        // Önceki karede sunulan değişiklik: bu vsync geri çağrısı = sunumdan sonraki ilk vsync.
        if (_presentedSetTs != 0)
        {
            OnLatencyVsync?.Invoke((rafTs - _presentedSetTs) * 1000.0 / Stopwatch.Frequency);
            _presentedSetTs = 0;
        }

        var pending = _pendingSetTs;
        _pendingSetTs = 0;
        var t = (float)((rafTs - _t0) / (double)Stopwatch.Frequency);
        RowlFrameTimings timings = default;
        unsafe
        {
            Bridge.Check(NativeMethods.rowl_view_render_present(_handle, t, &timings), "rowl_view_render_present");
        }
        var done = Stopwatch.GetTimestamp();
        var csMs = (done - rafTs) * 1000.0 / Stopwatch.Frequency;

        // Gecikme (copy ile aynı aşama): set_field → değişikliği içeren kare sisteme teslim edildi
        // (present döndü; SurfaceFlinger sonraki vsync'te gösterir). Ekrana tarama değil, alt sınır.
        if (pending != 0)
        {
            OnLatency?.Invoke((done - pending) * 1000.0 / Stopwatch.Frequency);
            _presentedSetTs = pending;
        }

        OnFrame?.Invoke(new FrameSample(rafTs, timings.render_ms, timings.readback_ms, csMs));
        if (timings.frame_index % 120 == 0)
            Config.Report?.Invoke($"K24_ALIVE id={_id} frame={timings.frame_index} surface={_surfW}x{_surfH} created={_createdCount}");
        if (_running && _frameCallback is { } fc) Choreographer.Instance!.PostFrameCallback(fc);
    }

    private sealed class FrameCallback(NativeSceneView owner) : Java.Lang.Object, Choreographer.IFrameCallback
    {
        public void DoFrame(long frameTimeNanos) => owner.DoFrame();
    }

    private sealed class SurfaceCallback(NativeSceneView owner) : Java.Lang.Object, ISurfaceHolderCallback
    {
        public void SurfaceCreated(ISurfaceHolder holder) => owner.OnSurfaceCreated(holder);
        public void SurfaceChanged(ISurfaceHolder holder, Android.Graphics.Format format, int width, int height) => owner.OnSurfaceChanged(width, height);
        public void SurfaceDestroyed(ISurfaceHolder holder) => owner.StopAndDestroy();
    }
}
