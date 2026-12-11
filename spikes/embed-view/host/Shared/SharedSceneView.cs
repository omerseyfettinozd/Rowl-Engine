using System;
using System.Diagnostics;
using System.Threading.Tasks;
using Avalonia;
using Avalonia.Controls;
using Avalonia.Platform;
using Avalonia.Rendering.Composition;
using Rowl.Embed.Generated;

namespace K24;

/// <summary>
/// K24 shared kipi (masaüstü Linux): wgpu dışa aktarılan Vulkan belleğine çizer, Avalonia aynı belleği
/// ICompositionGpuInterop ile içe alıp CompositionDrawingSurface olarak gösterir. Readback/kopya yok.
/// Eşitleme (deneme): Rust GPU'nun bitmesini CPU'da bekler, sonra UpdateAsync (semafor yok).
/// </summary>
public sealed class SharedSceneView : Control, ISceneView
{
    private readonly uint _width, _height;
    private nuint _handle;
    private CompositionDrawingSurface? _surface;
    private CompositionSurfaceVisual? _visual;
    private ICompositionImportedGpuImage? _image;
    private long _pendingSetTs;
    private float _markerX = 0.5f;
    private bool _running;
    private readonly long _t0 = Stopwatch.GetTimestamp();

    public SharedSceneView(uint width, uint height)
    {
        _width = width;
        _height = height;
    }

    public byte[] Snapshot() => Bridge.Snapshot(_handle, PixelWidth, PixelHeight);

    public string Mode => "shared";
    public uint PixelWidth => _width;
    public uint PixelHeight => _height;
    public Action<FrameSample>? OnFrame { get; set; }
    public Action<double>? OnLatency { get; set; }
    public Action<double>? OnLatencyVsync { get; set; }

    /// <summary>Kurulum bilgisi (UUID eşleşmesi vb.); Bench raporuna eklenir.</summary>
    public static string? SetupInfo { get; private set; }

    public void SetMarker(float x)
    {
        _markerX = Math.Clamp(x, 0f, 1f);
        if (_pendingSetTs == 0) _pendingSetTs = Stopwatch.GetTimestamp();
        if (_handle != 0) Bridge.SetField(_handle, "marker_x", _markerX);
    }

    protected override Size MeasureOverride(Size availableSize)
    {
        var scale = TopLevel.GetTopLevel(this)?.RenderScaling ?? 1.0;
        return new Size(_width / scale, _height / scale);
    }

    protected override async void OnAttachedToVisualTree(VisualTreeAttachmentEventArgs e)
    {
        base.OnAttachedToVisualTree(e);
        try
        {
            await StartAsync();
        }
        catch (Exception ex)
        {
            SetupInfo = "hata: " + ex.Message;
            Config.Report?.Invoke($"K24_SHARED_ERROR {ex}");
            Console.Error.WriteLine(ex);
        }
    }

    protected override void OnDetachedFromVisualTree(VisualTreeAttachmentEventArgs e)
    {
        _running = false;
        _image?.DisposeAsync();
        _surface?.Dispose();
        if (_handle != 0) { Bridge.DestroyView(_handle); _handle = 0; }
        base.OnDetachedFromVisualTree(e);
    }

    private async Task StartAsync()
    {
        var selfVisual = ElementComposition.GetElementVisual(this)!;
        var compositor = selfVisual.Compositor;
        var interop = await compositor.TryGetCompositionGpuInterop()
            ?? throw new InvalidOperationException("GPU paylaşımı yok (TryGetCompositionGpuInterop null)");
        if (!interop.SupportedImageHandleTypes.Contains(KnownPlatformGraphicsExternalImageHandleTypes.VulkanOpaquePosixFileDescriptor))
            throw new InvalidOperationException("VulkanOpaquePosixFileDescriptor desteklenmiyor: " + string.Join(",", interop.SupportedImageHandleTypes));

        var (h, fd, memSize, vkUuid) = CreateNative(_width, _height);
        _handle = h;
        Bridge.SetField(_handle, "marker_x", _markerX);
        var avUuid = interop.DeviceUuid;
        var same = avUuid is not null && avUuid.AsSpan().SequenceEqual(vkUuid);
        SetupInfo = $"vk_uuid={Convert.ToHexString(vkUuid)} avalonia_uuid={(avUuid is null ? "yok" : Convert.ToHexString(avUuid))} same_gpu={same} mem={memSize}";
        Config.Report?.Invoke("K24_SHARED " + SetupInfo);
        if (!same) throw new InvalidOperationException("Avalonia ve wgpu farklı GPU'da: " + SetupInfo);

        _image = interop.ImportImage(
            new PlatformHandle((IntPtr)fd, KnownPlatformGraphicsExternalImageHandleTypes.VulkanOpaquePosixFileDescriptor),
            new PlatformGraphicsExternalImageProperties
            {
                Width = (int)_width,
                Height = (int)_height,
                Format = PlatformGraphicsExternalImageFormat.R8G8B8A8UNorm,
                MemorySize = memSize,
                MemoryOffset = 0,
                TopLeftOrigin = true,
            });
        await _image.ImportCompleted;

        _surface = compositor.CreateDrawingSurface();
        _visual = compositor.CreateSurfaceVisual();
        var scale = TopLevel.GetTopLevel(this)?.RenderScaling ?? 1.0;
        _visual.Size = new Vector(_width / scale, _height / scale);
        _visual.Surface = _surface;
        ElementComposition.SetElementChildVisual(this, _visual);

        _running = true;
        _ = Loop(compositor);
    }

    private static unsafe (nuint handle, int fd, ulong memSize, byte[] uuid) CreateNative(uint w, uint h)
    {
        nuint handle = 0;
        RowlSharedImage img = default;
        Bridge.Check(NativeMethods.rowl_view_create_shared(w, h, &handle, &img), "rowl_view_create_shared");
        var uuid = new byte[16];
        for (var i = 0; i < 16; i++) uuid[i] = img.device_uuid[i];
        return (handle, img.fd, img.memory_size, uuid);
    }

    private static unsafe RowlFrameTimings RenderNative(nuint handle, float t)
    {
        RowlFrameTimings timings = default;
        Bridge.Check(NativeMethods.rowl_view_render_shared(handle, t, &timings), "rowl_view_render_shared");
        return timings;
    }

    private async Task Loop(Compositor compositor)
    {
        var top = TopLevel.GetTopLevel(this)!;
        while (_running && _handle != 0)
        {
            var rafTs = Stopwatch.GetTimestamp();
            var pending = _pendingSetTs;
            _pendingSetTs = 0;
            var t = RenderNative(_handle, (float)((rafTs - _t0) / (double)Stopwatch.Frequency));
            var update = _surface!.UpdateAsync(_image!);
            var csMs = (Stopwatch.GetTimestamp() - rafTs) * 1000.0 / Stopwatch.Frequency;
            OnFrame?.Invoke(new FrameSample(rafTs, t.render_ms, t.readback_ms, csMs));
            await update;
            // UpdateAsync, derleyici yeni içeriği kullandığında (o kareyi çizdiğinde) tamamlanır →
            // copy kipindeki "Rendered" ile aynı aşama. (Ek bir commit beklemek fazladan bir kare ekliyordu.)
            if (pending != 0)
                OnLatency?.Invoke((Stopwatch.GetTimestamp() - pending) * 1000.0 / Stopwatch.Frequency);
            // Sonraki kareyi vsync'e hizala
            var tcs = new TaskCompletionSource();
            top.RequestAnimationFrame(_ => tcs.TrySetResult());
            await tcs.Task;
        }
    }
}
