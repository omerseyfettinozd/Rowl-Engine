using System;
using System.Runtime.InteropServices;
using System.Text;
using Rowl.Embed.Generated;

namespace K24;

/// <summary>
/// NativeMethods sarmalayıcı; hata durumunda rowl_last_error ile detayı çekip BridgeException fırlatır.
/// </summary>
internal static unsafe class Bridge
{
    /// <summary>
    /// Rust tarafında yakalanan son hata iletisini (UTF-8) okur.
    /// </summary>
    public static string GetLastError()
    {
        var buf = new byte[512];
        nuint len = 0;
        unsafe
        {
            fixed (byte* p = buf)
            {
                var status = NativeMethods.rowl_last_error(p, (nuint)buf.Length, &len);
                if (status != RowlStatus.Ok || len == 0) return "(hata iletisi okunamadı)";
                return Encoding.UTF8.GetString(buf, 0, (int)len);
            }
        }
    }

    /// <summary>
    /// Durum kontrolü; hata varsa istisna fırlatır.
    /// </summary>
    public static void Check(RowlStatus status, string context)
    {
        if (status != RowlStatus.Ok)
        {
            var msg = GetLastError();
            throw new BridgeException(status, $"{context}: {msg}");
        }
    }

    /// <summary>
    /// Sahne oluşturur.
    /// </summary>
    public static nuint CreateView(uint width, uint height)
    {
        nuint handle = 0;
        unsafe
        {
            Check(NativeMethods.rowl_view_create(width, height, &handle), "rowl_view_create");
        }
        return handle;
    }

    /// <summary>
    /// Sahne boyutunu değiştirir.
    /// </summary>
    public static void ResizeView(nuint handle, uint width, uint height)
    {
        Check(NativeMethods.rowl_view_resize(handle, width, height), "rowl_view_resize");
    }

    /// <summary>
    /// Sahne alanını ayarlar (örn. "marker_x").
    /// </summary>
    public static void SetField(nuint handle, string key, float value)
    {
        var keyBytes = Encoding.UTF8.GetBytes(key);
        unsafe
        {
            fixed (byte* p = keyBytes)
            {
                Check(NativeMethods.rowl_view_set_field(handle, p, (nuint)keyBytes.Length, value), $"rowl_view_set_field({key})");
            }
        }
    }

    /// <summary>
    /// Sahneyi çizer ve piksel verisini dst'ye kopyalar.
    /// </summary>
    public static RowlFrameTimings RenderCopy(nuint handle, float tSeconds, byte* dst, nuint dstStride, nuint dstCap)
    {
        RowlFrameTimings timings = default;
        unsafe
        {
            Check(NativeMethods.rowl_view_render_copy(handle, tSeconds, dst, dstStride, dstCap, &timings), "rowl_view_render_copy");
        }
        return timings;
    }

    /// <summary>
    /// Adaptör bilgisi (backend, isim, sürücü).
    /// </summary>
    public static string GetAdapterInfo()
    {
        var buf = new byte[512];
        nuint len = 0;
        unsafe
        {
            fixed (byte* p = buf)
            {
                Check(NativeMethods.rowl_view_adapter_info(p, (nuint)buf.Length, &len), "rowl_view_adapter_info");
                return Encoding.UTF8.GetString(buf, 0, (int)len);
            }
        }
    }

    /// <summary>Tek kare yakalama (rowl_view_snapshot), RGBA8.</summary>
    public static byte[] Snapshot(nuint handle, uint width, uint height)
    {
        var buf = new byte[width * height * 4];
        unsafe
        {
            fixed (byte* p = buf)
            {
                Check(NativeMethods.rowl_view_snapshot(handle, 0f, p, (nuint)(width * 4), (nuint)buf.Length), "rowl_view_snapshot");
            }
        }
        return buf;
    }

    /// <summary>
    /// Sahneyi yok eder.
    /// </summary>
    public static void DestroyView(nuint handle)
    {
        Check(NativeMethods.rowl_view_destroy(handle), "rowl_view_destroy");
    }
}

/// <summary>
/// Köprü hatası için istisna türü.
/// </summary>
internal sealed class BridgeException : Exception
{
    public RowlStatus Status { get; }

    public BridgeException(RowlStatus status, string message) : base(message)
    {
        Status = status;
    }
}
