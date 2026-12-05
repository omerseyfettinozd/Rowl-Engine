using System;
using Avalonia;
using Avalonia.Controls;
using Avalonia.Media;
using Avalonia.Media.Imaging;
using Avalonia.Platform;
using Avalonia.Rendering.Composition;
using Avalonia.Threading;
using Rowl.Embed.Generated;
using K24;

namespace K24;

/// <summary>
/// RenderCopy zamanlamaları için public wrapper (RowlFrameTimings internal olduğu için).
/// </summary>
public readonly struct FrameTimings
{
    public readonly double RenderMs;
    public readonly double ReadbackMs;
    public readonly double TotalMs;
    public readonly ulong FrameIndex;

    public FrameTimings(double renderMs, double readbackMs, double totalMs, ulong frameIndex)
    {
        RenderMs = renderMs;
        ReadbackMs = readbackMs;
        TotalMs = totalMs;
        FrameIndex = frameIndex;
    }

    internal static FrameTimings FromInternal(RowlFrameTimings t) => new(t.render_ms, t.readback_ms, t.total_ms, t.frame_index);
}

/// <summary>
/// Avalonia Control: wgpu sahnesini WriteableBitmap üzerine kopyalayıp çizer.
/// Her karede RequestAnimationFrame → rowl_view_render_copy → Lock/kopya/InvalidateVisual → Render.
/// </summary>
public sealed class CopySceneView : Control
{
    private readonly uint _width;
    private readonly uint _height;
    private readonly nuint _handle;
    private WriteableBitmap? _bitmap;
    private ulong _frameIndex = 0;
    private double _lastFrameTime = 0;
    private double _markerX = 0.5;
    private FrameTimings _lastTimings;

    public CopySceneView(uint width, uint height)
    {
        _width = width;
        _height = height;
        _handle = Bridge.CreateView(width, height);
        
        // Bitmap boyutu = istenen piksel boyutu (RenderScaling'e bağlı değil; manuel ölçekleme)
        // WriteableBitmap ctor: new WriteableBitmap(PixelSize, Vector dpi, PixelFormat?, AlphaFormat?)
        _bitmap = new WriteableBitmap(
            new PixelSize((int)width, (int)height),
            new Vector(96, 96),
            PixelFormat.Rgba8888,
            AlphaFormat.Premul
        );
    }

    /// <summary>
    /// Marker X konumunu ayarlar (0..1). Rust tarafına iletir.
    /// </summary>
    public void SetMarker(float x)
    {
        _markerX = Math.Clamp(x, 0f, 1f);
        Bridge.SetField(_handle, "marker_x", (float)_markerX);
    }

    /// <summary>
    /// Son RenderCopy zamanlamaları (Bench.cs kullanır).
    /// </summary>
    public FrameTimings LastTimings => _lastTimings;

    protected override void OnAttachedToVisualTree(VisualTreeAttachmentEventArgs e)
    {
        base.OnAttachedToVisualTree(e);
        StartAnimation();
    }

    protected override void OnDetachedFromVisualTree(VisualTreeAttachmentEventArgs e)
    {
        base.OnDetachedFromVisualTree(e);
        Bridge.DestroyView(_handle);
    }

    private void StartAnimation()
    {
        var topLevel = TopLevel.GetTopLevel(this);
        if (topLevel is null) return;

        unsafe void Frame(TimeSpan timestamp)
        {
            var t = timestamp.TotalSeconds;
            var dt = _lastFrameTime > 0 ? t - _lastFrameTime : 0;
            _lastFrameTime = t;

            // Marker animasyonu (test için otomatik; Bench.cs manuel değiştirir)
            if (!Dispatcher.UIThread.CheckAccess())
            {
                Dispatcher.UIThread.Post(() => Frame(timestamp));
                return;
            }

            // Render + copy
            if (_bitmap is not null)
            {
                using var fb = _bitmap.Lock();
                var internalTimings = Bridge.RenderCopy(
                    _handle,
                    (float)t,
                    (byte*)fb.Address,
                    (nuint)fb.RowBytes,
                    (nuint)(fb.RowBytes * _height)
                );
                _lastTimings = FrameTimings.FromInternal(internalTimings);
                _frameIndex = _lastTimings.FrameIndex;
            }

            InvalidateVisual();
            topLevel.RequestAnimationFrame(Frame);
        }

        topLevel.RequestAnimationFrame(Frame);
    }

    public override void Render(DrawingContext context)
    {
        if (_bitmap is not null)
        {
            context.DrawImage(_bitmap, new Rect(0, 0, _width, _height));
        }
    }

    /// Bench.cs için: son kare indeksi
    public ulong FrameIndex => _frameIndex;
}
