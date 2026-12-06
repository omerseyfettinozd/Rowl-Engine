// K3 köprü denemesi, Android girişi: Avalonia yok, düz Activity.
// Sahne asset'ini FilesDir'e kopyalar, Runner'ı arka planda çalıştırır; her satır logcat'e
// ("k3" etiketi, "K3 " önekiyle) ve ekrandaki TextView'e gider. Bitince "K3_DONE <kod>".
using Android.Content.PM;
using Android.Graphics;
using Android.OS;
using Android.Util;
using Android.Views;
using BridgeBench;

namespace K3Bridge;

// Sabit Java adı: scripts/android.sh "am start -n com.rowl.k3bridge/.MainActivity" kullanır.
[Activity(Name = "com.rowl.k3bridge.MainActivity", Label = "K3 Bridge", MainLauncher = true, Exported = true,
    // Döndürmede yeniden oluşturulmasın: ölçüm iki kez başlamasın.
    ConfigurationChanges = ConfigChanges.Orientation | ConfigChanges.ScreenSize | ConfigChanges.KeyboardHidden)]
public class MainActivity : Activity
{
    private const string Tag = "k3";
    private static int s_started;
    private TextView? _text;

    protected override void OnCreate(Bundle? savedInstanceState)
    {
        base.OnCreate(savedInstanceState);
        _text = new TextView(this) { TextSize = 10 };
        _text.SetTypeface(Typeface.Monospace, TypefaceStyle.Normal);
        _text.SetTextIsSelectable(true);
        var scroll = new ScrollView(this);
        scroll.AddView(_text);
        SetContentView(scroll);
        // Ölçüm sürerken ekran kapanıp odak kaybolmasın.
        Window?.AddFlags(WindowManagerFlags.KeepScreenOn);

        // Aynı süreçte etkinlik yeniden yaratılırsa ikinci koşu başlatma.
        if (Interlocked.Exchange(ref s_started, 1) != 0)
        {
            Emit("(koşu zaten başlatıldı)");
            return;
        }

        var scenePath = CopyAsset("scene.json");
        Task.Run(() =>
        {
            int code;
            try
            {
                var n = int.TryParse(GetProp("debug.k3.n"), out var v) && v > 0 ? v : 1_000_000;
                var only = GetProp("debug.k3.only");
                Emit($"# cihaz: {Build.Manufacturer} {Build.Model}, Android {Build.VERSION.Release} (API {(int)Build.VERSION.SdkInt}), {System.Runtime.InteropServices.RuntimeInformation.FrameworkDescription}");
                Emit($"# debug.k3.n={n} debug.k3.only={(string.IsNullOrEmpty(only) ? "(hepsi)" : only)}");
                code = Runner.Run(scenePath, n, string.IsNullOrEmpty(only) ? null : only, Emit);
            }
            catch (Exception e)
            {
                Emit($"HATA: {e.GetType().Name}: {e.Message}");
                foreach (var l in (e.StackTrace ?? "").Split('\n')) Emit("  " + l.TrimEnd());
                code = 2;
            }
            Log.Info(Tag, $"K3_DONE {code}");
            RunOnUiThread(() => _text?.Append($"K3_DONE {code}\n"));
        });
    }

    /// Satırı logcat'e ve ekrana yaz (her iş parçacığından çağrılabilir).
    private void Emit(string line)
    {
        Log.Info(Tag, "K3 " + line);
        RunOnUiThread(() => _text?.Append(line + "\n"));
    }

    /// APK asset'ini FilesDir'e kopyalar; Rust tarafı düz dosya yolu ister.
    private string CopyAsset(string name)
    {
        var dest = System.IO.Path.Combine(FilesDir!.AbsolutePath, name);
        using (var src = Assets!.Open(name))
        using (var dst = File.Create(dest))
        {
            src.CopyTo(dst);
        }
        return dest;
    }

    /// Sistem özelliği: önce android.os.SystemProperties.get (gizli API, yansıma ile);
    /// erişilemezse `getprop` komutu. Yoksa boş dizgi.
    private static string GetProp(string name)
    {
        try
        {
            using var cls = Java.Lang.Class.ForName("android.os.SystemProperties");
            using var get = cls.GetMethod("get", Java.Lang.Class.FromType(typeof(Java.Lang.String)));
            using var arg = new Java.Lang.String(name);
            using var r = get.Invoke(null, arg);
            return r?.ToString()?.Trim() ?? "";
        }
        catch (Exception e)
        {
            Log.Warn(Tag, $"SystemProperties erişilemedi ({e.GetType().Name}); getprop deneniyor");
        }
        try
        {
            using var p = Java.Lang.Runtime.GetRuntime()!.Exec(["getprop", name]);
            using var reader = new StreamReader(p!.InputStream);
            var value = reader.ReadToEnd().Trim();
            p.WaitFor();
            return value;
        }
        catch (Exception e)
        {
            Log.Warn(Tag, $"getprop başarısız: {e.Message}");
            return "";
        }
    }
}
