// SPDX-License-Identifier: FSL-1.1-MIT
using Android.App;
using Android.Content.PM;
using Android.Runtime;
using Android.Views;
using Avalonia;
using Avalonia.Android;
using Avalonia.Styling;
using Rowl.Editor.Core.Services;
using Rowl.Editor.Core.ViewModels;
using Rowl.Editor.UI;
using Rowl.Editor.UI.Panels;

namespace Rowl.Editor.Android;

/// <summary>The window. No change of the phone may restart it, or the author would lose their place.</summary>
[Activity(Name = "com.rowl.editor.MainActivity", Label = "Rowl", MainLauncher = true, Exported = true,
    LaunchMode = LaunchMode.SingleTask, Theme = "@style/Theme.AppCompat.DayNight.NoActionBar",
    WindowSoftInputMode = SoftInput.AdjustResize,
    ConfigurationChanges = ConfigChanges.ColorMode | ConfigChanges.Density | ConfigChanges.FontScale
        | ConfigChanges.Keyboard | ConfigChanges.KeyboardHidden | ConfigChanges.LayoutDirection
        | ConfigChanges.Locale | ConfigChanges.Navigation | ConfigChanges.Orientation
        | ConfigChanges.ScreenLayout | ConfigChanges.ScreenSize | ConfigChanges.SmallestScreenSize
        | ConfigChanges.Touchscreen | ConfigChanges.UiMode)]
public sealed class MainActivity : AvaloniaMainActivity
{
    private static ShellViewModel? Shell => (Avalonia.Application.Current as EditorApp)?.Shell;

    /// <summary>Only the first window opens a project by itself.</summary>
    private static bool started;

    protected override async void OnStart()
    {
        base.OnStart();
        if (Shell is { Folder: not null } shell)
        {
            Rowl.Editor.Core.Services.Activity.Note("info", "app.resume");
            await shell.ReturnAsync();
        }
        else if (!started && Shell is { } empty && DeviceProjects.Last is { } last)
        {
            started = true;
            await empty.OpenAsync(last);
        }
    }

    /// <summary>
    /// The system may end the program after this without another word. A project that ended it by itself
    /// is not remembered, or it would do so again at every start.
    /// </summary>
    protected override void OnStop()
    {
        Shell?.SaveLayout();
        (Avalonia.Application.Current as EditorApp)?.Settings.Save();
        DeviceProjects.Last = Shell?.Folder;
        Rowl.Editor.Core.Services.Activity.Note("info", "app.suspend");
        base.OnStop();
    }

}

[Application]
public sealed class EditorProcess(IntPtr handle, JniHandleOwnership transfer)
    : AvaloniaAndroidApplication<EditorApp>(handle, transfer)
{
    protected override AppBuilder CreateAppBuilder() =>
        AppBuilder.Configure(() => new EditorApp(new AndroidPlatform())).UseAndroid();
}

internal sealed class AndroidPlatform : IPlatform
{
    public ILongTextHost LongText { get; } = new EditTextHost();

    public ITextStore Layouts { get; } = new TextFile(Path.Combine(DeviceProjects.Private, "layout.json"));

    public ITextStore Settings { get; } = new TextFile(Path.Combine(DeviceProjects.Private, "settings.json"));

    public string Own => DeviceProjects.Private;

    public string Players => OwnPlayers.Folder;

    public Task PreparePlayersAsync() => OwnPlayers.PrepareAsync();

    public Stream? Notices()
    {
        try
        {
            return global::Android.App.Application.Context.Assets?.Open("NOTICES.txt");
        }
        catch (Java.IO.IOException)
        {
            return null;
        }
    }

    public LanguageFolder Languages { get; } = new(Path.Combine(DeviceProjects.Private, "languages"));

    public bool IsTouch => true;

    public IProjectPicker Projects { get; } = new DeviceProjects();

    public IEnumerable<IStyle> Styles => [];
}
