using Avalonia.Controls;
using Avalonia.Threading;
using Avalonia.VisualTree;
using RowlEngine.Editor.Services;
using RowlEngine.Editor.Tools.RowlEye;
using RowlEngine.Editor.ViewModels;
using RowlEngine.Editor.ViewModels.Components;
using RowlEngine.Editor.ViewModels.Inspector;
using RowlEngine.Editor.Views;
using RowlEngine.Editor.Views.Panels;
using RowlEngine.Editor.Views.Panels.Inspector;

namespace RowlEngine.Editor.Tests;

/// <summary>
/// Faz 10 D2 kilidi: yazar dilindeki Denetçi ana pencerede görünür, eski ayrıntılı düzenleyici
/// "Gelişmiş ayarlar" altında katlıdır, parçalı seçim ViewModel'e yazar, seçim kalkınca boş durum açılır.
/// </summary>
[Collection("StaticRootSequential")]
public sealed class SceneInspectorViewTests : IDisposable
{
    private readonly string _previousRoot;
    private readonly string _root;
    private readonly MainWindowViewModel _vm;

    public SceneInspectorViewTests()
    {
        RowlEyeHeadlessRuntime.EnsureInitialized();
        _previousRoot = MainWindowViewModel.ProjectRoot;
        string parent = Path.Combine(Path.GetTempPath(), "RowlSceneView_" + Guid.NewGuid().ToString("N"));
        Directory.CreateDirectory(parent);
        var created = ProjectFactory.CreateNewProject("SceneView", parent);
        if (!created.Success || created.Info == null)
            throw new Exception("ProjectFactory.CreateNewProject failed: " + created.Error);
        _root = created.Info.Path;
        _vm = Dispatcher.UIThread.Invoke(() => new MainWindowViewModel(_root, connectEngine: false));
    }

    public void Dispose()
    {
        try { Dispatcher.UIThread.Invoke(() => _vm.Dispose()); } catch (Exception) { }
        try { Directory.Delete(Path.GetDirectoryName(_root)!, recursive: true); } catch (Exception) { }
        try
        {
            if (string.Equals(MainWindowViewModel.ProjectRoot, _root, StringComparison.Ordinal))
                MainWindowViewModel.ProjectRoot = _previousRoot;
        }
        catch (Exception) { }
        UndoRedoService.Instance.Clear();
    }

    [Fact]
    public void SceneInspector_IsShown_AdvancedCollapsed_SegmentWritesViewModel_EmptyStateOnDeselect()
    {
        Dispatcher.UIThread.Invoke(() =>
        {
            var window = new MainWindow(_vm) { Width = 1440, Height = 900 };
            window.Show();
            try
            {
                var node = _vm.Nodes.First(n => n.AllComponents.Any(c => c is RowlEngine.Editor.ViewModels.Components.CharacterComponentViewModel));
                _vm.SelectedNode = node;
                Dispatcher.UIThread.RunJobs();
                // Unity gibi: karakter kartı karakter nesnesi seçilince görünür.
                var characterObject = node.Objects.First(o => o.Components.Any(c => c is RowlEngine.Editor.ViewModels.Components.CharacterComponentViewModel));
                _vm.HierarchyViewModel.SelectObject(characterObject);
                Dispatcher.UIThread.RunJobs();

                var scene = window.GetVisualDescendants().OfType<SceneInspectorView>().Single();
                Assert.True(scene.IsEffectivelyVisible);
                Assert.Equal(InspectorMode.Single, _vm.InspectorScene.Mode);

                var advanced = window.GetVisualDescendants().OfType<Expander>().Single(e => e.Name == "AdvancedInspectorExpander");
                Assert.False(advanced.IsExpanded);

                var left = scene.GetVisualDescendants().OfType<RadioButton>()
                    .Single(r => r.GroupName == "Placement" && r.Content is string text && text == RowlEngine.Editor.Services.Strings.EditorStrings.T("Inspector.Scene.PlacementLeft"));
                Assert.True(left.IsEffectivelyVisible);
                left.IsChecked = true;
                Dispatcher.UIThread.RunJobs();
                Assert.Equal(StagePlacement.Left, _vm.InspectorScene.Placement);

                _vm.SelectedNodes.Clear();
                _vm.SelectedNode = null;
                Dispatcher.UIThread.RunJobs();
                Assert.Equal(InspectorMode.Empty, _vm.InspectorScene.Mode);
                Assert.False(advanced.IsEffectivelyVisible);
            }
            finally
            {
                window.Close();
            }
        });
    }

    [Fact]
    public void MultiSelection_BulkChapterCombo_FocusedEdit_IsOneUndoStep()
    {
        Dispatcher.UIThread.Invoke(() =>
        {
            var window = new MainWindow(_vm) { Width = 1440, Height = 900 };
            window.Show();
            try
            {
                _vm.Chapters.LoadDefinitions(new[] { new ChapterDefinition("ch1", "Varış", 0, string.Empty, null) });
                var a = new NodeViewModel(9001, "A", 0, 0, bare: true);
                var b = new NodeViewModel(9002, "B", 0, 0, bare: true);
                _vm.Nodes.Add(a);
                _vm.Nodes.Add(b);
                string beforeA = a.ChapterId, beforeB = b.ChapterId;
                _vm.SelectedNode = a;
                _vm.SelectedNodes.Clear();
                _vm.SelectedNodes.Add(a);
                _vm.SelectedNodes.Add(b);
                Dispatcher.UIThread.RunJobs();
                Assert.Equal(InspectorMode.Multi, _vm.InspectorScene.Mode);

                var scene = window.GetVisualDescendants().OfType<SceneInspectorView>().Single();
                var box = scene.GetVisualDescendants().OfType<ComboBox>().Single(c => c.Name == "MultiChapterBox");
                Assert.True(box.IsEffectivelyVisible);
                Assert.True(scene.GetVisualDescendants().OfType<ComboBox>().Single(c => c.Name == "MultiColorBox").IsEffectivelyVisible);

                UndoRedoService.Instance.Clear();
                // Odaklı düzenleme: Denetçi kaydedicisi birincil düğümü ayrıca kaydetmemeli.
                box.Focus();
                Dispatcher.UIThread.RunJobs();
                box.SelectedItem = _vm.InspectorScene.ChapterChoices.Single(c => c.Id == "ch1");
                Dispatcher.UIThread.RunJobs();
                Assert.Equal("ch1", a.ChapterId);
                Assert.Equal("ch1", b.ChapterId);
                scene.GetVisualDescendants().OfType<Button>().First().Focus();
                Dispatcher.UIThread.RunJobs();

                UndoRedoService.Instance.Undo();
                Dispatcher.UIThread.RunJobs();
                Assert.Equal(beforeA, a.ChapterId);
                Assert.Equal(beforeB, b.ChapterId);
                Assert.False(UndoRedoService.Instance.CanUndo);
            }
            finally
            {
                window.Close();
            }
        });
    }

    [Fact]
    public void MultiSelection_BulkMusicCombo_FocusedEdit_IsOneUndoStep()
    {
        Dispatcher.UIThread.Invoke(() =>
        {
            var window = new MainWindow(_vm) { Width = 1440, Height = 900 };
            window.Show();
            try
            {
                string audioDir = Path.Combine(MainWindowViewModel.AssetsPath, "audio");
                Directory.CreateDirectory(audioDir);
                File.WriteAllBytes(Path.Combine(audioDir, "tema.ogg"), new byte[] { 1 });
                var a = new NodeViewModel(9101, "A", 0, 0, bare: true);
                var b = new NodeViewModel(9102, "B", 0, 0, bare: true);
                var aa = a.CreateObject("Audio").AddComponent<AudioComponentViewModel>();
                var ab = b.CreateObject("Audio").AddComponent<AudioComponentViewModel>();
                _vm.Nodes.Add(a);
                _vm.Nodes.Add(b);
                _vm.SelectedNode = a;
                _vm.SelectedNodes.Clear();
                _vm.SelectedNodes.Add(a);
                _vm.SelectedNodes.Add(b);
                Dispatcher.UIThread.RunJobs();

                var scene = window.GetVisualDescendants().OfType<SceneInspectorView>().Single();
                var box = scene.GetVisualDescendants().OfType<ComboBox>().Single(c => c.Name == "MultiMusicBox");
                Assert.True(box.IsEffectivelyVisible);

                UndoRedoService.Instance.Clear();
                box.Focus();
                Dispatcher.UIThread.RunJobs();
                box.SelectedItem = _vm.InspectorScene.MusicChoices.Single(m => m.Track == "tema.ogg");
                Dispatcher.UIThread.RunJobs();
                Assert.Equal("tema.ogg", aa.BgmTrack);
                Assert.Equal("tema.ogg", ab.BgmTrack);
                scene.GetVisualDescendants().OfType<Button>().First().Focus();
                Dispatcher.UIThread.RunJobs();

                UndoRedoService.Instance.Undo();
                Dispatcher.UIThread.RunJobs();
                Assert.True(string.IsNullOrEmpty(aa.BgmTrack));
                Assert.True(string.IsNullOrEmpty(ab.BgmTrack));
                Assert.False(UndoRedoService.Instance.CanUndo);
            }
            finally
            {
                window.Close();
            }
        });
    }

    [Fact]
    public void SelectingAnotherScene_ScrollsInspectorBackToTop()
    {
        Dispatcher.UIThread.Invoke(() =>
        {
            var window = new MainWindow(_vm) { Width = 1440, Height = 560 };
            window.Show();
            try
            {
                var first = _vm.Nodes.First();
                // Düğüm görünümü kısa: kaydırılabilsin diye ilk düğüme uzun bir seçim listesi eklenir.
                var longChoice = first.CreateObject("Seçim").AddComponent<RowlEngine.Editor.ViewModels.Components.ChoiceComponentViewModel>();
                for (int i = 0; i < 16; i++)
                    longChoice.Options.Add(new RowlEngine.Editor.ViewModels.Components.ChoiceOptionViewModel { Text = "Seçenek " + i });
                var second = new NodeViewModel(9201, "B", 400, 0, bare: true);
                second.CreateObject("Dialogue").AddComponent<DialogueComponentViewModel>();
                // Seçili geçiş kartı: ListBox seçili öğeyi görünür yapmak için dış kaydırmayı
                // aşağı çekiyordu (gerçek ekranda açılışta Denetçi ortadan başlıyordu).
                second.CreateObject("Transition").AddComponent<TransitionComponentViewModel>().Kind = "fade_black";
                _vm.Nodes.Add(second);
                _vm.SelectedNode = first;
                Dispatcher.UIThread.RunJobs();

                var inspector = window.GetVisualDescendants().OfType<NodeInspectorView>().Single();
                var scroll = inspector.FindControl<ScrollViewer>("InspectorScroll")
                    ?? throw new Exception("InspectorScroll not found");
                Assert.True(scroll.Extent.Height > scroll.Viewport.Height + 200,
                    $"test kurgusu: Denetçi kaydırılamıyor (extent {scroll.Extent.Height}, viewport {scroll.Viewport.Height})");
                scroll.Offset = new Avalonia.Vector(0, 200);
                Dispatcher.UIThread.RunJobs();
                Assert.Equal(200, scroll.Offset.Y, 1);

                _vm.SelectedNode = second;
                Dispatcher.UIThread.RunJobs();
                Assert.Equal(0, scroll.Offset.Y, 1);
            }
            finally
            {
                window.Close();
            }
        });
    }
}
