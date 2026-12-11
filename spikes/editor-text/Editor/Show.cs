using Avalonia;
using Avalonia.Controls;
using Avalonia.Input;
using Avalonia.Input.Platform;

namespace K41;

/// `K41_SHOW` / debug.k41.show: `focus` imleci koyar (gerçek klavye denemesi için),
/// `ops` seçme / kopyala / yapıştır / geri al / emoji silme akışını uygulama içi tuş olaylarıyla sınar.
public static class Show
{
    public static async Task Run(ITextView view, string what)
    {
        await Task.Delay(500);
        if (what == "focus") await view.Place(8);
        if (what == "ops") { await Task.Delay(2500); await Ops(view); }
    }

    private static void Say(string line)
    {
        Console.WriteLine("K41_OPS " + line);
        Config.Report?.Invoke("OPS " + line);
    }

    private static async Task Ops(ITextView view)
    {
        var clipboard = TopLevel.GetTopLevel(view.Root)!.Clipboard!;
        // Kullanıcının panosu geri konur.
        string? saved = null;
        try { saved = await clipboard.TryGetTextAsync().WaitAsync(TimeSpan.FromSeconds(2)); }
        catch (Exception e) { Say("pano okunamadı: " + e.Message); }
        try
        {
            InputElement target = view.Root;
            async Task Press(Key key, KeyModifiers mods = KeyModifiers.None)
            {
                target.RaiseEvent(new KeyEventArgs { RoutedEvent = InputElement.KeyDownEvent, Source = target, Key = key, KeyModifiers = mods });
                await Task.Delay(700);
            }
            // İlk diyalog satırı: "[1] Işığı söndür, ...". Konum belge içinde.
            var start = view.Text.IndexOf("Işığı", StringComparison.Ordinal);
            target = await view.Place(start);
            for (var i = 0; i < 5; i++) await Press(Key.Right, KeyModifiers.Shift);
            await clipboard.SetTextAsync("-");
            await Press(Key.C, KeyModifiers.Control);
            var copied = await clipboard.TryGetTextAsync();
            Say($"seç+kopyala: pano='{copied}' {(copied == "Işığı" ? "TAMAM" : "HATA")}");

            var original = view.Text;
            target = await view.Place(start);
            await Press(Key.V, KeyModifiers.Control);
            var pasted = view.Text;
            Say($"yapıştır: +{pasted.Length - original.Length} {(pasted == original.Insert(start, "Işığı") ? "TAMAM" : "HATA")}");
            await Press(Key.Z, KeyModifiers.Control);
            Say($"geri al: {(view.Text == original ? "TAMAM" : "HATA")}");
            await Press(Key.Y, KeyModifiers.Control);
            Say($"yinele: {(view.Text == pasted ? "TAMAM" : "HATA")}");
            await Press(Key.Z, KeyModifiers.Control);

            const string family = "👨‍👩‍👧";
            var emoji = view.Text.IndexOf(family, StringComparison.Ordinal);
            target = await view.Place(emoji + family.Length);
            var before = view.Text.Length;
            await Press(Key.Back);
            Say($"aile emojisi tek geri silme: -{before - view.Text.Length} birim (tamamı {family.Length})");
            await Press(Key.Z, KeyModifiers.Control);

            // Satır sonundan aşağıya seçim: satırlar arası seçim var mı?
            target = await view.Place(start);
            await Press(Key.Down, KeyModifiers.Shift);
            await Press(Key.Down, KeyModifiers.Shift);
            await clipboard.SetTextAsync("-");
            await Press(Key.C, KeyModifiers.Control);
            copied = await clipboard.TryGetTextAsync();
            Say($"iki satır aşağı seçim: kopyalanan {copied?.Length} karakter, satır sonu {(copied?.Contains('\n') == true ? "var" : "yok")}");
        }
        catch (Exception e) { Say("HATA " + e.Message); }
        finally { if (saved is not null) await clipboard.SetTextAsync(saved); }
        Say("bitti");
    }
}
