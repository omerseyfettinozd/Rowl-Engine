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
                Take(picture);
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

/// <summary>Small pictures that were made already. They are made beside the interface, a few at a time.</summary>
internal static class Thumbs
{
    private const int Width = 224;
    private const int Most = 800;

    private sealed record Made(Bitmap? Picture, DateTime Time, long Size, long Turn);

    private static readonly ConcurrentDictionary<string, Made> All = new();
    private static readonly SemaphoreSlim Workers = new(Math.Clamp(Environment.ProcessorCount / 2, 1, 4));
    private static long turns;

    public static Bitmap? Known(string? file) => file is not null && All.TryGetValue(file, out var made) ? made.Picture : null;

    /// <param name="isWanted">Somebody who scrolls fast does not need most of them.</param>
    public static async Task<Bitmap?> LoadAsync(string file, Func<bool> isWanted)
    {
        await Workers.WaitAsync();
        try
        {
            return isWanted() ? await Task.Run(() => Load(file)) : null;
        }
        finally
        {
            Workers.Release();
        }
    }

    [SuppressMessage("Design", "CA1031", Justification = "Whatever is wrong with a file, it only has no picture.")]
    private static Bitmap? Load(string file)
    {
        var about = new FileInfo(file);
        if (!about.Exists)
        {
            All.TryRemove(file, out _);
            return null;
        }
        var (time, size) = (about.LastWriteTimeUtc, about.Length);
        if (All.TryGetValue(file, out var made) && made.Time == time && made.Size == size)
        {
            All[file] = made with { Turn = Interlocked.Increment(ref turns) };
            return made.Picture;
        }
        Bitmap? picture = null;
        try
        {
            using var stream = about.OpenRead();
            picture = Bitmap.DecodeToWidth(stream, Width, BitmapInterpolationMode.MediumQuality);
        }
        catch (Exception)
        {
        }
        All[file] = new Made(picture, time, size, Interlocked.Increment(ref turns));
        if (All.Count > Most)
        {
            // Those that are still seen somewhere stay alive there.
            foreach (var old in All.OrderBy(one => one.Value.Turn).Take(Most / 4).ToList())
            {
                All.TryRemove(old.Key, out _);
            }
        }
        return picture;
    }
}
