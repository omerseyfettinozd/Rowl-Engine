// SPDX-License-Identifier: FSL-1.1-MIT
using System.Collections.Concurrent;
using System.Diagnostics.CodeAnalysis;
using Avalonia;
using Avalonia.Automation;
using Avalonia.Automation.Peers;
using Avalonia.Controls;
using Avalonia.Layout;
using Avalonia.Media;
using Avalonia.Media.Imaging;
using Rowl.Editor.UI.Theme;

namespace Rowl.Editor.UI.Panels;

/// <summary>A small picture of an image file. Until it is there, and if there is none, an icon is seen.</summary>
internal sealed class Thumb : Panel
{
    private readonly Icon icon;
    private readonly Image image = new() { Stretch = Stretch.Uniform };
    private int turn;

    public Thumb(string? file, string kind, double size = 16)
    {
        icon = new Icon { Kind = kind, Size = size, Opacity = 0.6, HorizontalAlignment = HorizontalAlignment.Center, VerticalAlignment = VerticalAlignment.Center };
        ClipToBounds = true;
        AutomationProperties.SetAccessibilityView(this, AccessibilityView.Raw);
        Children.AddRange([icon, image]);
        File = file;
    }

    public string? File
    {
        get;
        set
        {
            field = value;
            Take(Thumbs.Known(value));
            Refresh();
        }
    }

    /// <summary>Looks whether the file is another one now.</summary>
    public async void Refresh()
    {
        var own = ++turn;
        if (File is { } file)
        {
            var picture = await Thumbs.LoadAsync(file, () => own == turn);
            if (own == turn)
            {
                Take(picture?.Bitmap);
            }
        }
    }

    protected override void OnDetachedFromVisualTree(VisualTreeAttachmentEventArgs e)
    {
        base.OnDetachedFromVisualTree(e);
        // Nobody waits for it any more.
        turn++;
    }

    protected override void OnAttachedToVisualTree(VisualTreeAttachmentEventArgs e)
    {
        base.OnAttachedToVisualTree(e);
        if (image.Source is null)
        {
            Refresh();
        }
    }

    private void Take(Bitmap? picture)
    {
        image.Source = picture;
        icon.IsVisible = picture is null;
    }
}

/// <param name="Size">How large the image itself is, in pixels.</param>
internal sealed record Picture(Bitmap Bitmap, PixelSize Size);

/// <summary>Pictures that were made already. They are made beside the interface, a few at a time.</summary>
internal static class Thumbs
{
    public const int Small = 224;

    /// <summary>As much as all of them may take together, in pixels.</summary>
    private const long Most = 40_000_000;

    private sealed record Made(Picture? Picture, DateTime Time, long Length, long Turn)
    {
        public long Pixels => Picture is null ? 1 : (long)Picture.Bitmap.PixelSize.Width * Picture.Bitmap.PixelSize.Height;
    }

    private static readonly ConcurrentDictionary<(string File, int Width), Made> All = new();
    private static readonly SemaphoreSlim Workers = new(Math.Clamp(Environment.ProcessorCount / 2, 1, 4));
    private static long turns;

    public static Bitmap? Known(string? file) => file is not null && All.TryGetValue((file, Small), out var made) ? made.Picture?.Bitmap : null;

    /// <param name="isWanted">Somebody who scrolls fast does not need most of them.</param>
    /// <param name="width">Larger images are made as small as this.</param>
    public static async Task<Picture?> LoadAsync(string file, Func<bool> isWanted, int width = Small)
    {
        await Workers.WaitAsync();
        try
        {
            return isWanted() ? await Task.Run(() => Load(file, width)) : null;
        }
        finally
        {
            Workers.Release();
        }
    }

    [SuppressMessage("Design", "CA1031", Justification = "Whatever is wrong with a file, it only has no picture.")]
    private static Picture? Load(string file, int width)
    {
        var key = (file, width);
        var (time, length) = (default(DateTime), 0L);
        try
        {
            var about = new FileInfo(file);
            (time, length) = (about.LastWriteTimeUtc, about.Length);
        }
        catch (Exception)
        {
            // It is not there, or was taken away right now.
            All.TryRemove(key, out _);
            return null;
        }
        if (All.TryGetValue(key, out var made) && made.Time == time && made.Length == length)
        {
            All[key] = made with { Turn = Interlocked.Increment(ref turns) };
            return made.Picture;
        }
        Picture? picture = null;
        try
        {
            picture = Read(file, width);
        }
        catch (Exception)
        {
        }
        All[key] = new Made(picture, time, length, Interlocked.Increment(ref turns));
        var all = All.Sum(one => one.Value.Pixels);
        foreach (var old in all > Most ? All.OrderBy(one => one.Value.Turn).ToList() : [])
        {
            // Those that are still seen somewhere stay alive there.
            if (all <= Most * 3 / 4 || old.Key == key)
            {
                break;
            }
            all -= old.Value.Pixels;
            All.TryRemove(old.Key, out _);
        }
        return picture;
    }

    private static Picture Read(string file, int width)
    {
        var whole = new Bitmap(file);
        var size = whole.PixelSize;
        if (size.Width <= width)
        {
            return new Picture(whole, size);
        }
        using (whole)
        {
            var height = Math.Max(1, (int)((long)size.Height * width / size.Width));
            return new Picture(whole.CreateScaledBitmap(new PixelSize(width, height), BitmapInterpolationMode.MediumQuality), size);
        }
    }
}
