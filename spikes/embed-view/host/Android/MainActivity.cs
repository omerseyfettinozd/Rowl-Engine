using Android.App;
using Android.Content.PM;
using Android.Runtime;
using Android.Views;
using Avalonia;
using Avalonia.Android;

namespace K24;

[Activity(Name = "com.rowl.k24embed.MainActivity", Label = "K24 Embed View", MainLauncher = true,
    Theme = "@style/Theme.AppCompat.NoActionBar",
    ConfigurationChanges = ConfigChanges.Orientation | ConfigChanges.ScreenSize | ConfigChanges.UiMode | ConfigChanges.Keyboard | ConfigChanges.KeyboardHidden)]
public class MainActivity : AvaloniaMainActivity
{
    protected override void OnCreate(Android.OS.Bundle? state)
    {
        base.OnCreate(state);
        // Ölçüm sürerken ekran sönmesin
        Window!.AddFlags(WindowManagerFlags.KeepScreenOn);
        // rotate=1: yalnız BU etkinliği yatay→dikey çevir (sistem döndürme ayarına dokunmaz).
        if (Config.Get("rotate") == "1")
        {
            var handler = new Android.OS.Handler(Android.OS.Looper.MainLooper!);
            handler.PostDelayed(() =>
            {
                RequestedOrientation = ScreenOrientation.Landscape;
                Config.Report?.Invoke("K24_ROTATE landscape");
            }, 3000);
            handler.PostDelayed(() =>
            {
                RequestedOrientation = ScreenOrientation.Portrait;
                Config.Report?.Invoke("K24_ROTATE portrait");
            }, 6000);
        }
    }

    protected override void OnPause()
    {
        Config.Report?.Invoke("K24_LIFECYCLE pause");
        base.OnPause();
    }

    protected override void OnResume()
    {
        base.OnResume();
        Config.Report?.Invoke("K24_LIFECYCLE resume");
    }
}

[Application]
public class AndroidApp(IntPtr handle, JniHandleOwnership transfer) : AvaloniaAndroidApplication<App>(handle, transfer)
{
    protected override AppBuilder CustomizeAppBuilder(AppBuilder builder)
    {
        // Ayarlar `setprop debug.k24.<ad>` ile verilir (K41 ile aynı desen)
        Config.Provider = name =>
        {
            using var process = Java.Lang.Runtime.GetRuntime()!.Exec(new[] { "getprop", "debug.k24." + name })!;
            using var reader = new StreamReader(process.InputStream!);
            return reader.ReadToEnd().Trim();
        };
        Config.Report = line => Android.Util.Log.Info("k24", line);
        // backend=gl|vulkan: wgpu ortamdan okur (WGPU_BACKEND); yerel ortama libc setenv ile yazılır.
        var backend = Config.Provider("backend");
        if (!string.IsNullOrEmpty(backend))
        {
            setenv("WGPU_BACKEND", backend, 1);
            Config.Report($"K24_BACKEND {backend}");
        }
        Config.NativeViewFactory = (w, h) => new NativeSceneView(w, h);
        Config.SnapshotDir = Android.App.Application.Context.GetExternalFilesDir(null)?.AbsolutePath;
        return base.CustomizeAppBuilder(builder).WithInterFont();
    }

    [System.Runtime.InteropServices.DllImport("libc")]
    private static extern int setenv(string name, string value, int overwrite);
}
