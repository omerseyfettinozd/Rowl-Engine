using Avalonia;

_ = K24.App.Started;
AppBuilder.Configure<K24.App>()
    .UsePlatformDetect()
    .WithInterFont()
    .StartWithClassicDesktopLifetime(args);
