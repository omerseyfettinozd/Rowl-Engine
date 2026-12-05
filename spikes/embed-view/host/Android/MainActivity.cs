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
        Config.NativeViewFactory = (w, h) => new NativeSceneView(w, h);
        return base.CustomizeAppBuilder(builder).WithInterFont();
    }
}
