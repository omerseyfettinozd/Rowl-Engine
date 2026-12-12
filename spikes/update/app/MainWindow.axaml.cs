using Avalonia.Controls;
using Avalonia.Interactivity;
using Avalonia.Threading;

namespace UpdateSpike;

public partial class MainWindow : Window
{
    public MainWindow()
    {
        InitializeComponent();
        var meta = MetaHolder.Current;
        if (meta is not null)
        {
            VersionText.Text = $"Sürüm: {meta.VersionText} ({meta.AppId})";
            ChannelText.Text = $"Kanal: {meta.Channel} · Kurulu: {(meta.IsInstalledGuess ? "evet" : "hayır (Velopack dışı çalışma)")}";
            FeedText.Text = $"Kaynak: {meta.Feed ?? "ayarlı değil (ROWL_UPDATE_FEED / --feed)"}";
            ConfigText.Text = $"Ayarlar: {meta.ConfigDir}";
        }
        StatusText.Text = "Hazır. Güncelle düğmesi önce denetler, sonra indirip uygular.";
        UpdateButton.Click += OnUpdateClicked;
    }

    private async void OnUpdateClicked(object? sender, RoutedEventArgs e)
    {
        var meta = MetaHolder.Current;
        if (meta is null) return;
        UpdateButton.IsEnabled = false;
        try
        {
            StatusText.Text = "Güncelleme denetleniyor…";
            var mgr = meta.CreateManager();
            if (!mgr.IsInstalled)
            {
                StatusText.Text = "Bu çalışma Velopack kurulumu değil (paketlenmemiş çalışıyor); güncelleme yapılamaz.";
                return;
            }

            var info = await mgr.CheckForUpdatesAsync();
            if (info is null)
            {
                StatusText.Text = $"Güncel sürüm kullanılıyor ({meta.VersionText}).";
                return;
            }

            StatusText.Text = $"Sürüm {info.TargetFullRelease.Version} bulundu, indiriliyor…";
            await mgr.DownloadUpdatesAsync(info, p =>
                Dispatcher.UIThread.Post(() => Progress.Value = p));

            StatusText.Text = "Uygulanıyor; uygulama yeniden başlayacak…";
            // Exits this process, applies the update and relaunches the new
            // version. Unlike the headless --update mode (ApplyUpdatesAndExit),
            // the GUI path restarts, per the spike brief.
            mgr.ApplyUpdatesAndRestart(info.TargetFullRelease);
        }
        catch (Exception ex)
        {
            StatusText.Text = $"Hata: {ex.Message}";
        }
        finally
        {
            UpdateButton.IsEnabled = true;
        }
    }
}
