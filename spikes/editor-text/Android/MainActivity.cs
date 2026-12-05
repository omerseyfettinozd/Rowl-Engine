using Android.App;
using Android.Content.PM;
using Android.Runtime;
using Avalonia;
using Avalonia.Android;

namespace K41;

[Activity(Name = "com.rowl.k41text.MainActivity", Label = "K41 Metin", MainLauncher = true,
    Theme = "@style/Theme.AppCompat.NoActionBar",
    ConfigurationChanges = ConfigChanges.Orientation | ConfigChanges.ScreenSize | ConfigChanges.UiMode | ConfigChanges.Keyboard | ConfigChanges.KeyboardHidden)]
public class MainActivity : AvaloniaMainActivity
{
    protected override void OnCreate(Android.OS.Bundle? state)
    {
        base.OnCreate(state);
        // Ölçüm sürerken ekran sönmesin (telefon ayarı değiştirilmez).
        Window!.AddFlags(Android.Views.WindowManagerFlags.KeepScreenOn);
    }
}

[Application]
public class AndroidApp(IntPtr handle, JniHandleOwnership transfer) : AvaloniaAndroidApplication<App>(handle, transfer)
{
    protected override AppBuilder CustomizeAppBuilder(AppBuilder builder)
    {
        // Ayarlar `setprop debug.k41.<ad>` ile verilir (PR #25 ile aynı).
        Config.Provider = name =>
        {
            using var process = Java.Lang.Runtime.GetRuntime()!.Exec(new[] { "getprop", "debug.k41." + name })!;
            using var reader = new StreamReader(process.InputStream!);
            return reader.ReadToEnd().Trim();
        };
        Config.Report = line => Android.Util.Log.Info("k41", "K41_REPORT " + line);
        App.NativeFactory = text => new NativeEditText(text);
        return base.CustomizeAppBuilder(builder).WithInterFont();
    }
}
