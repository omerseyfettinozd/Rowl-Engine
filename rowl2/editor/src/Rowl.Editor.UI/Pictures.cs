// SPDX-License-Identifier: FSL-1.1-MIT
using System.Runtime.InteropServices;
using Avalonia;
using Avalonia.Media.Imaging;
using Avalonia.Platform;

namespace Rowl.Editor.UI;

/// <summary>Pictures in files.</summary>
public static class Pictures
{
    /// <summary>Writes RGBA pixels as a PNG.</summary>
    public static void Save(string path, int width, int height, byte[] pixels)
    {
        var held = GCHandle.Alloc(pixels, GCHandleType.Pinned);
        try
        {
            using var picture = new Bitmap(
                PixelFormat.Rgba8888, AlphaFormat.Opaque, held.AddrOfPinnedObject(), new PixelSize(width, height), new Vector(96, 96), width * 4);
            using var file = File.Create(path);
            picture.Save(file, PngBitmapEncoderOptions.Default);
        }
        finally
        {
            held.Free();
        }
    }

    /// <summary>Reads one; null if there is none, or it is broken.</summary>
    public static Bitmap? Load(string? path)
    {
        try
        {
            return path is null ? null : new Bitmap(path);
        }
        catch (Exception error) when (error is IOException or UnauthorizedAccessException or ArgumentException or InvalidOperationException)
        {
            return null;
        }
    }
}
