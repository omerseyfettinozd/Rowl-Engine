using Android.App;
using Android.Runtime;
using Android.Content.PM;
using Android.OS;
using Avalonia;
using Avalonia.Android;

namespace K41;

[Activity(Name = "com.rowl.k41avalonia.MainActivity", Label = "K41 Avalonia", MainLauncher = true,
    Theme = "@style/Theme.AppCompat.NoActionBar",
    ConfigurationChanges = ConfigChanges.Orientation | ConfigChanges.ScreenSize | ConfigChanges.UiMode | ConfigChanges.Keyboard | ConfigChanges.KeyboardHidden)]
#if AVALONIA12
public class MainActivity : AvaloniaMainActivity;

[Application]
public class AndroidApp(IntPtr handle, JniHandleOwnership transfer) : AvaloniaAndroidApplication<App>(handle, transfer)
#else
public class MainActivity : AvaloniaMainActivity<App>
#endif
{
    protected override AppBuilder CustomizeAppBuilder(AppBuilder builder)
    {
        // Ayarlar `setprop debug.k41.<ad>` ile verilir (egui tarafıyla aynı).
        Config.Provider = name =>
        {
            using var process = Java.Lang.Runtime.GetRuntime()!.Exec(new[] { "getprop", "debug.k41." + name })!;
            using var reader = new StreamReader(process.InputStream!);
            return reader.ReadToEnd().Trim();
        };
        Config.Report = line => Android.Util.Log.Info("k41", "K41_REPORT " + line);
        return base.CustomizeAppBuilder(builder).WithInterFont();
    }
}
