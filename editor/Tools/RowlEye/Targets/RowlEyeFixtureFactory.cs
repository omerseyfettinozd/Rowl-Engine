using System;
using System.IO;
using Avalonia;
using Avalonia.Controls;
using RowlEngine.Editor.ViewModels;
using RowlEngine.Editor.Views;
using RowlEngine.Editor.Views.Dialogs;
using RowlEngine.Editor.Views.Panels;

namespace RowlEngine.Editor.Tools.RowlEye.Targets;

/// <summary>
/// Factory producing deterministic view, viewmodel, and layout fixtures for any RowlEyeTarget,
/// including State Variants (e.g. Empty, Populated, Selected, SearchActive).
/// </summary>
public static class RowlEyeFixtureFactory
{
    public static (Window Window, object? ViewModel, Size Size) Create(
        RowlEyeTarget target,
        string theme = "Dark",
        string variant = "Default")
    {
        return target switch
        {
            RowlEyeTarget.SettingsDialog => CreateSettingsDialog(theme, variant),
            RowlEyeTarget.MainWindow => CreateMainWindow(theme, variant),
            RowlEyeTarget.NodeGraph => CreateIsolatedNodeGraph(theme, variant),
            RowlEyeTarget.Hierarchy => CreateIsolatedHierarchy(theme, variant),
            RowlEyeTarget.Inspector => CreateIsolatedInspector(theme, variant),
            RowlEyeTarget.AssetBrowser => CreateIsolatedAssetBrowser(theme, variant),
            RowlEyeTarget.LivePreview => CreateIsolatedLivePreview(theme, variant),
            _ => throw new ArgumentOutOfRangeException(nameof(target), target, null)
        };
    }

    private static (Window, object?, Size) CreateSettingsDialog(string theme, string variant)
    {
        var win = new SettingsDialog();
        ApplyTheme(win, theme);
        return (win, win.DataContext, new Size(860, 620));
    }

    private static (Window, object?, Size) CreateMainWindow(string theme, string variant)
    {
        var vm = CreateSealedMainViewModel();
        var win = new MainWindow(vm) { Width = 1920, Height = 1080 };
        ApplyTheme(win, theme);
        // Faz 8: elle görsel denetim için panel aç (ör. ROWL_EYE_PANELS=Store,Log); golden koşusunda boş kalır.
        string? panels = Environment.GetEnvironmentVariable("ROWL_EYE_PANELS");
        if (!string.IsNullOrWhiteSpace(panels))
        {
            foreach (string panel in panels.Split(',', StringSplitOptions.RemoveEmptyEntries | StringSplitOptions.TrimEntries))
                vm.ShowPanel(panel);
        }
        // Faz 8: işlem kartı / arayüz ölçeği elle denetimi (ROWL_EYE_OPERATION_FAIL=metin, ROWL_EYE_UI_SCALE=1.3).
        string? failure = Environment.GetEnvironmentVariable("ROWL_EYE_OPERATION_FAIL");
        if (!string.IsNullOrWhiteSpace(failure))
            vm.OperationStatus.Fail(OperationKind.Export, failure);
        if (double.TryParse(Environment.GetEnvironmentVariable("ROWL_EYE_UI_SCALE"),
                System.Globalization.NumberStyles.Float, System.Globalization.CultureInfo.InvariantCulture, out double uiScale))
            RowlEngine.Editor.Services.EditorUiScale.Apply(uiScale);
        // İki dil elle denetimi (ROWL_EYE_LANG=en | tr); golden koşusu dokunmaz.
        string? eyeLang = Environment.GetEnvironmentVariable("ROWL_EYE_LANG");
        if (!string.IsNullOrWhiteSpace(eyeLang))
            RowlEngine.Editor.Services.Strings.EditorStrings.Instance.SetLanguage(eyeLang);
        // Faz 10: Denetçi kipleri elle denetim (ROWL_EYE_SELECT=none | multi); golden koşusu dokunmaz.
        switch (Environment.GetEnvironmentVariable("ROWL_EYE_SELECT"))
        {
            case "none":
                vm.SelectedNodes.Clear();
                vm.SelectedNode = null;
                break;
            case "multi":
                vm.SelectedNodes.Clear();
                foreach (var n in vm.Nodes) { n.IsSelected = true; vm.SelectedNodes.Add(n); }
                break;
        }
        // Düğüm kartı seçim satırları elle denetimi (ROWL_EYE_CHOICES=1): ilk düğüme 3 seçim; ilki ikinci
        // düğüme bağlı (dolu boncuk), diğerleri bağlantısız (içi boş). İkinci düğüme fazladan gelen bağlantı
        // giriş rozetini gösterir. Golden koşusu dokunmaz.
        if (Environment.GetEnvironmentVariable("ROWL_EYE_CHOICES") == "1" && vm.Nodes.Count > 1)
        {
            var src = vm.Nodes[0];
            var dst = vm.Nodes[1];
            var choice = src.CreateObject("Seçim").AddComponent<RowlEngine.Editor.ViewModels.Components.ChoiceComponentViewModel>();
            choice.Options.Clear();
            var routed = new RowlEngine.Editor.ViewModels.Components.ChoiceOptionViewModel { Text = "Kuleye çık, lambaya bak", TargetNodeId = dst.Id };
            choice.Options.Add(routed);
            choice.Options.Add(new RowlEngine.Editor.ViewModels.Components.ChoiceOptionViewModel { Text = "Limana in, haber al" });
            choice.Options.Add(new RowlEngine.Editor.ViewModels.Components.ChoiceOptionViewModel { Text = "Feneri söndür ve bekle" });
            vm.Connections.Add(new ConnectionViewModel(src, dst, routed.OptionId));
        }
        // Denetçi nesne görünümü elle denetimi (ROWL_EYE_SELECT_OBJECT=<sıra>): seçili düğümün o nesnesi seçilir.
        if (int.TryParse(Environment.GetEnvironmentVariable("ROWL_EYE_SELECT_OBJECT"), out int objIndex)
            && vm.SelectedNode is { } selNode && objIndex >= 0 && objIndex < selNode.Objects.Count)
        {
            vm.HierarchyViewModel.SelectObject(selNode.Objects[objIndex]);
        }
        // Faz 9 F1: Sorunlar paneli örnek satırları (ROWL_EYE_ISSUES=1): düğümlü hata, varlıklı uyarı, hedefsiz uyarı.
        if (Environment.GetEnvironmentVariable("ROWL_EYE_ISSUES") == "1")
        {
            vm.ProjectIssuesViewModel.SetIssues(new[]
            {
                new RowlEngine.Editor.Services.ProjectValidationIssue(true, "Düğüm #101 seçeneği 'Git' silinmiş bir düğüme bağlı (hedef 140).", NodeId: 101),
                new RowlEngine.Editor.Services.ProjectValidationIssue(false, "Kullanılmayan varlık: images/old_bg.png", AssetPath: "images/old_bg.png"),
                new RowlEngine.Editor.Services.ProjectValidationIssue(false, "Disk taraması tamamlanamadı; bazı varlıklar denetlenmedi."),
            });
            vm.ShowPanel("ProjectIssues");
        }
        // Faz 8 B: kurtarma + içe aktarma kartları örnek durumda (ROWL_EYE_CARDS=1); golden koşusu dokunmaz.
        if (Environment.GetEnvironmentVariable("ROWL_EYE_CARDS") == "1")
        {
            vm.RecoveryOffer = new RecoveryOfferViewModel(
                new RowlEngine.Editor.Services.RestoreOffer("journal",
                    "{\"format_version\":5,\"nodes\":[{\"title\":\"Başlangıç\"},{\"title\":\"Koridor\"},{\"title\":\"Final\"}]}", 5, 3),
                "Unexpected end of JSON (satır 1, konum 11)", () => true, () => { });
            vm.AssetImport.IsRunning = true;
            vm.AssetImport.Total = 12;
            vm.AssetImport.Completed = 5;
            vm.AssetImport.CurrentFile = "koridor_gece.png";
            vm.AssetImport.PendingConflict = new RowlEngine.Editor.Services.ImportConflict("/tmp/koridor_gece.png", "images/koridor_gece.png");
        }
        return (win, vm, new Size(1920, 1080));
    }

    private static (Window, object?, Size) CreateIsolatedNodeGraph(string theme, string variant)
    {
        var vm = CreateSealedMainViewModel();

        if (string.Equals(variant, "Empty", StringComparison.OrdinalIgnoreCase))
        {
            vm.Nodes?.Clear();
        }
        else if (string.Equals(variant, "Selected", StringComparison.OrdinalIgnoreCase) && vm.Nodes?.Count > 0)
        {
            vm.SelectedNode = vm.Nodes[0];
        }

        var control = new NodeGraphView { DataContext = vm };
        var win = RowlEyeIsolationHost.WrapInWindow(control, new Size(1920, 1080), theme);
        return (win, vm, new Size(1920, 1080));
    }

    private static (Window, object?, Size) CreateIsolatedHierarchy(string theme, string variant)
    {
        var vm = CreateSealedMainViewModel();
        var control = new NodeHierarchyView { DataContext = vm };
        var win = RowlEyeIsolationHost.WrapInWindow(control, new Size(400, 1080), theme);
        return (win, vm.HierarchyViewModel, new Size(400, 1080));
    }

    private static (Window, object?, Size) CreateIsolatedInspector(string theme, string variant)
    {
        var vm = CreateSealedMainViewModel();
        if (string.Equals(variant, "Selected", StringComparison.OrdinalIgnoreCase) && vm.Nodes?.Count > 0)
        {
            vm.SelectedNode = vm.Nodes[0];
        }

        var control = new NodeInspectorView { DataContext = vm };
        var win = RowlEyeIsolationHost.WrapInWindow(control, new Size(420, 1080), theme);
        return (win, vm, new Size(420, 1080));
    }

    private static (Window, object?, Size) CreateIsolatedAssetBrowser(string theme, string variant)
    {
        var vm = CreateSealedMainViewModel();

        if (string.Equals(variant, "SearchActive", StringComparison.OrdinalIgnoreCase))
        {
            vm.AssetBrowserViewModel.SearchText = "Texture";
        }

        var control = new ProjectAssetsView { DataContext = vm.AssetBrowserViewModel };
        var win = RowlEyeIsolationHost.WrapInWindow(control, new Size(1280, 720), theme);
        return (win, vm.AssetBrowserViewModel, new Size(1280, 720));
    }

    private static (Window, object?, Size) CreateIsolatedLivePreview(string theme, string variant)
    {
        var vm = CreateSealedMainViewModel();
        var control = new LivePreviewControl { DataContext = vm };
        var win = RowlEyeIsolationHost.WrapInWindow(control, new Size(960, 540), theme);
        return (win, vm, new Size(960, 540));
    }

    private static MainWindowViewModel CreateSealedMainViewModel()
    {
        string sourceAssets = MainWindowViewModel.AssetsPath;
        string tempProject = Path.Combine(Path.GetTempPath(), $"RowlEye_Fixture_{Guid.NewGuid():N}");
        if (Directory.Exists(sourceAssets))
        {
            CopyDirectory(sourceAssets, Path.Combine(tempProject, "Assets"));
        }
        else
        {
            Directory.CreateDirectory(tempProject);
        }

        return new MainWindowViewModel(tempProject, connectEngine: false);
    }

    private static void ApplyTheme(Window win, string theme)
    {
        if (string.Equals(theme, "Light", StringComparison.OrdinalIgnoreCase))
            win.RequestedThemeVariant = Avalonia.Styling.ThemeVariant.Light;
        else
            win.RequestedThemeVariant = Avalonia.Styling.ThemeVariant.Dark;
    }

    private static void CopyDirectory(string sourceDir, string targetDir)
    {
        Directory.CreateDirectory(targetDir);
        foreach (string file in Directory.GetFiles(sourceDir))
            File.Copy(file, Path.Combine(targetDir, Path.GetFileName(file)), overwrite: true);
        foreach (string subDirectory in Directory.GetDirectories(sourceDir))
            CopyDirectory(subDirectory, Path.Combine(targetDir, Path.GetFileName(subDirectory)));
    }
}
