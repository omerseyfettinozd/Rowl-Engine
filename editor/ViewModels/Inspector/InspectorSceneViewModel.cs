using System;
using System.Collections.Generic;
using System.Collections.ObjectModel;
using System.Collections.Specialized;
using System.IO;
using System.Linq;
using Avalonia.Media.Imaging;
using CommunityToolkit.Mvvm.Input;
using RowlEngine.Editor.Services;
using RowlEngine.Editor.Services.Strings;
using RowlEngine.Editor.ViewModels.Components;

namespace RowlEngine.Editor.ViewModels.Inspector;

// Denetçi modu.
public enum InspectorMode { Empty, Single, Multi }
// Karakter sahne konumu.
public enum StagePlacement { Left, Center, Right }
// Metin hızı.
public enum TextPace { Slow, Normal, Fast, Instant }
// Arka plan yerleşimi.
public enum BackgroundFit { Fill, Fit }
// Geçiş süresi.
public enum TransitionLength { Short, Medium, Long }
// Kamera hareketi.
public enum CameraMove { Still, In, Out }
// Kamera sarsıntısı.
public enum CameraShake { None, Light, Strong }

/// <summary>Denetçi yazar dili uyarlayıcı katmanı (yalnız ViewModel).</summary>
public sealed partial class InspectorSceneViewModel : ViewModelBase, IDisposable
{
    private readonly MainWindowViewModel _main;
    private NodeViewModel? _currentNode;
    private NodeViewModel? _lastEdited;
    // Yalnız seçeneklerin hedef aldığı düğümler dinlenir (başlık değişince satır tazelenir).
    private readonly HashSet<NodeViewModel> _targetWatch = new();
    private bool _disposed;

    // Önbellekli bölüm referansları.
    private DialogueComponentViewModel? _dialogue;
    private CharacterComponentViewModel? _character;
    private BackgroundComponentViewModel? _background;
    private ChoiceComponentViewModel? _choice;
    private AudioComponentViewModel? _audio;
    private TransitionComponentViewModel? _transition;
    private CameraComponentViewModel? _camera;
    private ChoiceComponentViewModel? _choiceSubscribed;
    private List<ChapterChoice>? _chapterChoices;
    private List<MusicChoice>? _musicChoices;
    // Hiyerarşi bağlantısı: seçili nesne Denetçi'nin kapsamını belirler (Unity gibi).
    private HierarchyViewModel? _hierarchy;

    public InspectorSceneViewModel(MainWindowViewModel main)
    {
        _main = main ?? throw new ArgumentNullException(nameof(main));
        ChoiceRows = new ObservableCollection<ChoiceRowViewModel>();
        _main.PropertyChanged += OnMainPropertyChanged;
        _main.SelectedNodes.CollectionChanged += OnSelectedNodesChanged;
        _main.Nodes.CollectionChanged += OnMainNodesChanged;
        // Bölüm listesi değişirse özetler tazelenir.
        if (_main.Chapters?.Definitions is INotifyCollectionChanged dcc)
            dcc.CollectionChanged += OnChaptersChanged;
        _currentNode = ResolveSingle();
        SubscribeNode(_currentNode);
        if (_main.HierarchyViewModel is { } h)
        {
            _hierarchy = h;
            h.PropertyChanged += OnHierarchyPropertyChanged;
        }
        FindSections();
        RebuildChoiceRows();
        if (Mode == InspectorMode.Single && _currentNode is not null)
            _lastEdited = _currentNode;
    }

    // Tekil seçim düğümü (çokluda null).
    private NodeViewModel? ResolveSingle()
    {
        if (_main.SelectedNodes.Count > 1) return null;
        return _main.SelectedNode;
    }

    public void Dispose()
    {
        if (_disposed) return;
        _disposed = true;
        _main.PropertyChanged -= OnMainPropertyChanged;
        _main.SelectedNodes.CollectionChanged -= OnSelectedNodesChanged;
        _main.Nodes.CollectionChanged -= OnMainNodesChanged;
        if (_main.Chapters?.Definitions is INotifyCollectionChanged dcc)
            dcc.CollectionChanged -= OnChaptersChanged;
        UnsubscribeNode(_currentNode);
        if (_hierarchy is not null)
            _hierarchy.PropertyChanged -= OnHierarchyPropertyChanged;
        _hierarchy = null;
        DetachRows();
        if (_choiceSubscribed is not null)
            _choiceSubscribed.Options.CollectionChanged -= OnChoiceOptionsChanged;
        _choiceSubscribed = null;
        GC.SuppressFinalize(this);
    }

    // ── Seçim izleme ──

    private void OnMainPropertyChanged(object? s, System.ComponentModel.PropertyChangedEventArgs e)
    {
        if (_disposed) return;
        if (e.PropertyName == nameof(MainWindowViewModel.SelectedNode))
            HandleSelectionChanged();
    }

    /// <summary>
    /// Hiyerarşi ana pencereden sonra kurulur; ana pencere onu buraya bağlar.
    /// Seçili nesne değişince Denetçi o nesnenin bileşenlerini gösterir.
    /// </summary>
    public void AttachHierarchy(HierarchyViewModel? hierarchy)
    {
        if (_disposed || ReferenceEquals(_hierarchy, hierarchy)) return;
        if (_hierarchy is not null)
            _hierarchy.PropertyChanged -= OnHierarchyPropertyChanged;
        _hierarchy = hierarchy;
        if (_hierarchy is not null)
            _hierarchy.PropertyChanged += OnHierarchyPropertyChanged;
        FindSections();
        RebuildChoiceRows();
        RefreshAll();
    }

    private void OnHierarchyPropertyChanged(object? s, System.ComponentModel.PropertyChangedEventArgs e)
    {
        if (_disposed || e.PropertyName != nameof(HierarchyViewModel.SelectedObject)) return;
        FindSections();
        RebuildChoiceRows();
        RefreshAll();
    }

    private void OnSelectedNodesChanged(object? s, NotifyCollectionChangedEventArgs e) => HandleSelectionChanged();
    // Düğüm listesi değişimi (2000 düğümlük toplu yüklemede her ekleme): yalnız ucuz işler.
    private void OnMainNodesChanged(object? s, NotifyCollectionChangedEventArgs e)
    {
        if (_disposed) return;
        if (ChoiceRows.Count > 0)
        {
            foreach (var row in ChoiceRows) row.Refresh();
            WatchTargets();
        }
        OnPropertyChanged(nameof(TargetOptions));
        OnPropertyChanged(nameof(ChapterSummaries));
        OnPropertyChanged(nameof(LastEdited));
    }

    private void OnChaptersChanged(object? s, NotifyCollectionChangedEventArgs e) => RefreshAll();

    private void HandleSelectionChanged()
    {
        if (_disposed) return;
        var next = ResolveSingle();
        if (!ReferenceEquals(_currentNode, next))
        {
            UnsubscribeNode(_currentNode);
            _currentNode = next;
            SubscribeNode(_currentNode);
            FindSections();
            RebuildChoiceRows();
        }
        if (Mode == InspectorMode.Single && _currentNode is not null)
            _lastEdited = _currentNode;
        RefreshAll();
    }

    private void WatchTargets()
    {
        var wanted = new HashSet<NodeViewModel>();
        foreach (var row in ChoiceRows)
            if (row.Option.TargetNodeId != 0 && _main.Nodes.FirstOrDefault(n => n.Id == row.Option.TargetNodeId) is { } t)
                wanted.Add(t);
        foreach (var n in _targetWatch.Where(n => !wanted.Contains(n)).ToList())
        {
            n.PropertyChanged -= OnTargetNodeChanged;
            _targetWatch.Remove(n);
        }
        foreach (var n in wanted)
            if (_targetWatch.Add(n))
                n.PropertyChanged += OnTargetNodeChanged;
    }

    private void OnTargetNodeChanged(object? s, System.ComponentModel.PropertyChangedEventArgs e)
    {
        if (_disposed || e.PropertyName != nameof(NodeViewModel.Title)) return;
        foreach (var row in ChoiceRows) row.Refresh();
    }

    // ── Düğüm / nesne izleme ──

    private void SubscribeNode(NodeViewModel? node)
    {
        if (node is null) return;
        node.PropertyChanged += OnCurrentNodeChanged;
        node.Objects.CollectionChanged += OnObjectsChanged;
        foreach (var o in node.Objects) SubscribeObject(o);
    }

    private void UnsubscribeNode(NodeViewModel? node)
    {
        if (node is null) return;
        node.PropertyChanged -= OnCurrentNodeChanged;
        node.Objects.CollectionChanged -= OnObjectsChanged;
        foreach (var o in node.Objects) UnsubscribeObject(o);
    }

    private void SubscribeObject(FrameObjectViewModel obj)
    {
        obj.PropertyChanged += OnFrameObjectChanged;
        obj.Components.CollectionChanged += OnComponentsChanged;
        foreach (var c in obj.Components)
            c.PropertyChanged += OnComponentChanged;
    }

    private void UnsubscribeObject(FrameObjectViewModel obj)
    {
        obj.PropertyChanged -= OnFrameObjectChanged;
        obj.Components.CollectionChanged -= OnComponentsChanged;
        foreach (var c in obj.Components)
            c.PropertyChanged -= OnComponentChanged;
    }

    private void OnCurrentNodeChanged(object? s, System.ComponentModel.PropertyChangedEventArgs e)
    {
        // Tuvalde sürükleme (X/Y), seçim çerçevesi gibi değişimler Denetçi'yi ilgilendirmez.
        if (e.PropertyName is nameof(NodeViewModel.Title))
            OnPropertyChanged(nameof(Title));
        else if (e.PropertyName is nameof(NodeViewModel.ChapterId) or nameof(NodeViewModel.ColorTag))
        {
            OnPropertyChanged(nameof(ChapterLabel));
            OnPropertyChanged(nameof(MultiChapter));
            OnPropertyChanged(nameof(MultiColorTag));
            OnPropertyChanged(nameof(MultiChapterChoice));
            OnPropertyChanged(nameof(MultiColorTagChoice));
            OnPropertyChanged(nameof(ChapterSummaries));
        }
    }

    private void OnFrameObjectChanged(object? s, System.ComponentModel.PropertyChangedEventArgs e)
    {
        if (_disposed) return;
        FindSections();
        RebuildChoiceRows();
        RefreshAll();
    }

    private void OnObjectsChanged(object? s, NotifyCollectionChangedEventArgs e)
    {
        if (_disposed) return;
        if (e.OldItems is not null)
            foreach (FrameObjectViewModel o in e.OldItems) UnsubscribeObject(o);
        if (e.NewItems is not null)
            foreach (FrameObjectViewModel o in e.NewItems) SubscribeObject(o);
        FindSections();
        RebuildChoiceRows();
        RefreshAll();
    }

    private void OnComponentsChanged(object? s, NotifyCollectionChangedEventArgs e)
    {
        if (_disposed) return;
        if (e.OldItems is not null)
            foreach (NodeComponentViewModel c in e.OldItems) c.PropertyChanged -= OnComponentChanged;
        if (e.NewItems is not null)
            foreach (NodeComponentViewModel c in e.NewItems) c.PropertyChanged += OnComponentChanged;
        FindSections();
        RebuildChoiceRows();
        RefreshAll();
    }

    private void OnComponentChanged(object? s, System.ComponentModel.PropertyChangedEventArgs e) => RefreshAll();
    private void OnChoiceOptionsChanged(object? s, NotifyCollectionChangedEventArgs e)
    {
        RebuildChoiceRows();
        RefreshAll();
    }

    // Bölüm referanslarını yeniden bul.
    private void FindSections()
    {
        if (_choiceSubscribed is not null)
        {
            _choiceSubscribed.Options.CollectionChanged -= OnChoiceOptionsChanged;
            _choiceSubscribed = null;
        }
        if (_currentNode is null)
        {
            _dialogue = null; _character = null; _background = null; _choice = null;
            _audio = null; _transition = null; _camera = null;
            return;
        }
        // Kök neden: bölümler düğümün tüm nesnelerinden "türün ilki" diye seçiliyordu; hiyerarşide
        // hangi nesne seçilirse seçilsin Denetçi aynı bileşeni gösteriyordu. Nesne seçiliyse yalnız
        // onun bileşenleri; seçim yoksa düğümün tamamı (sahne özeti).
        var scope = ScopeObject;
        IEnumerable<NodeComponentViewModel> all = scope is not null
            ? scope.Components
            : _currentNode.AllComponents;
        _dialogue = all.OfType<DialogueComponentViewModel>().FirstOrDefault();
        _character = all.OfType<CharacterComponentViewModel>().FirstOrDefault();
        _background = all.OfType<BackgroundComponentViewModel>().FirstOrDefault();
        _choice = all.OfType<ChoiceComponentViewModel>().FirstOrDefault();
        _audio = all.OfType<AudioComponentViewModel>().FirstOrDefault();
        _transition = all.OfType<TransitionComponentViewModel>().FirstOrDefault();
        _camera = all.OfType<CameraComponentViewModel>().FirstOrDefault();
        if (_choice is not null)
        {
            _choiceSubscribed = _choice;
            _choice.Options.CollectionChanged += OnChoiceOptionsChanged;
        }
    }

    private void RebuildChoiceRows()
    {
        DetachRows();
        ChoiceRows.Clear();
        if (_choice is not null)
        {
            foreach (var opt in _choice.Options)
                ChoiceRows.Add(new ChoiceRowViewModel(_main, opt));
        }
        WatchTargets();
    }

    private void DetachRows()
    {
        foreach (var row in ChoiceRows) row.Detach();
        foreach (var n in _targetWatch) n.PropertyChanged -= OnTargetNodeChanged;
        _targetWatch.Clear();
    }

    // Tüm türetilmiş özellikleri duyur.
    private void RefreshAll()
    {
        OnPropertyChanged(nameof(Mode));
        OnPropertyChanged(nameof(Node));
        OnPropertyChanged(nameof(Title)); OnPropertyChanged(nameof(ChapterLabel));
        OnPropertyChanged(nameof(Dialogue)); OnPropertyChanged(nameof(Character));
        OnPropertyChanged(nameof(Background)); OnPropertyChanged(nameof(Choice));
        OnPropertyChanged(nameof(Audio)); OnPropertyChanged(nameof(Transition));
        OnPropertyChanged(nameof(Camera));
        OnPropertyChanged(nameof(HasDialogue)); OnPropertyChanged(nameof(HasCharacter));
        OnPropertyChanged(nameof(HasBackground)); OnPropertyChanged(nameof(HasChoice));
        OnPropertyChanged(nameof(HasAudio)); OnPropertyChanged(nameof(HasTransition));
        OnPropertyChanged(nameof(HasCamera));
        OnPropertyChanged(nameof(SpeakerName)); OnPropertyChanged(nameof(Portrait));
        OnPropertyChanged(nameof(Expressions)); OnPropertyChanged(nameof(SelectedExpression)); OnPropertyChanged(nameof(HasExpressions));
        OnPropertyChanged(nameof(Placement)); OnPropertyChanged(nameof(Line));
        OnPropertyChanged(nameof(Pace)); OnPropertyChanged(nameof(AutoAdvance));
        OnPropertyChanged(nameof(BackgroundImage)); OnPropertyChanged(nameof(BackgroundLabel));
        OnPropertyChanged(nameof(Fit)); OnPropertyChanged(nameof(BackgroundVisibility));
        OnPropertyChanged(nameof(ChoiceRows)); OnPropertyChanged(nameof(TargetOptions));
        OnPropertyChanged(nameof(MusicLabel)); OnPropertyChanged(nameof(HasMusic));
        OnPropertyChanged(nameof(EffectLabel)); OnPropertyChanged(nameof(HasEffect));
        OnPropertyChanged(nameof(Volume)); OnPropertyChanged(nameof(IsMusicPlaying));
        OnPropertyChanged(nameof(TransitionChoices)); OnPropertyChanged(nameof(TransitionKind));
        OnPropertyChanged(nameof(Length)); OnPropertyChanged(nameof(CameraMove));
        OnPropertyChanged(nameof(CameraShake));
        OnPropertyChanged(nameof(SelectedCount)); OnPropertyChanged(nameof(SelectionSummary));
        OnPropertyChanged(nameof(MultiChapter)); OnPropertyChanged(nameof(MultiColorTag));
        RefreshChapterChoices(); OnPropertyChanged(nameof(MultiChapterChoice));
        OnPropertyChanged(nameof(MultiColorTagChoice));
        OnPropertyChanged(nameof(HasMultiTransition)); OnPropertyChanged(nameof(MultiTransitionHint));
        OnPropertyChanged(nameof(MultiTransitionKind));
        RefreshMusicChoices(); OnPropertyChanged(nameof(MultiMusicChoice));
        OnPropertyChanged(nameof(HasMultiAudio)); OnPropertyChanged(nameof(MultiMusicHint));
        OnPropertyChanged(nameof(ChapterSummaries)); OnPropertyChanged(nameof(LastEdited));
        OnPropertyChanged(nameof(ScopeObject)); OnPropertyChanged(nameof(IsObjectScoped));
        OnPropertyChanged(nameof(ScopeObjectName));
        OnPropertyChanged(nameof(ShowSpeakerSection)); OnPropertyChanged(nameof(ShowSpeakerBlock));
        OnPropertyChanged(nameof(ShowAddDialogue)); OnPropertyChanged(nameof(ShowAddCharacter));
        OnPropertyChanged(nameof(ShowLineSection)); OnPropertyChanged(nameof(ShowVisualSection));
        OnPropertyChanged(nameof(ShowChoiceSection)); OnPropertyChanged(nameof(ShowAudioSection));
        OnPropertyChanged(nameof(ShowTransitionSection)); OnPropertyChanged(nameof(ShowAddTransition));
        OnPropertyChanged(nameof(ShowAddCamera)); OnPropertyChanged(nameof(ShowNoSectionsHint));
        OnPropertyChanged(nameof(IsSceneView)); OnPropertyChanged(nameof(SceneSummary));
        OnPropertyChanged(nameof(SceneObjects)); OnPropertyChanged(nameof(HasSceneObjects));
        OnPropertyChanged(nameof(SceneSpeaker)); OnPropertyChanged(nameof(HasSceneSpeaker));
        OnPropertyChanged(nameof(SceneLine)); OnPropertyChanged(nameof(HasSceneLine));
        OnPropertyChanged(nameof(SceneSettings)); OnPropertyChanged(nameof(HasSceneSettings));
        OnPropertyChanged(nameof(ScopeObjectTitle)); OnPropertyChanged(nameof(ScopeObjectSummary));
        OnPropertyChanged(nameof(ScopeObjectActive)); OnPropertyChanged(nameof(SpeakerComponent));
    }

    // ── Durum ──

    public InspectorMode Mode =>
        _main.SelectedNodes.Count > 1 ? InspectorMode.Multi :
        _main.SelectedNode is not null ? InspectorMode.Single : InspectorMode.Empty;

    public NodeViewModel? Node => Mode == InspectorMode.Single ? _main.SelectedNode : null;

    // ── Hiyerarşi kapsamı ──

    /// <summary>Hiyerarşide seçili ve bu düğüme ait nesne; yoksa null (sahnenin tamamı).</summary>
    public FrameObjectViewModel? ScopeObject
    {
        get
        {
            var obj = _hierarchy?.SelectedObject;
            return obj is not null && _currentNode is not null && _currentNode.Objects.Contains(obj)
                ? obj
                : null;
        }
    }

    public bool IsObjectScoped => ScopeObject is not null;
    public string ScopeObjectName => ScopeObject?.Name ?? string.Empty;

    // Nesne seçiliyken yalnız o nesnenin sahip olduğu bölümler görünür; "ekle" satırları gizlenir.
    // Unity gibi: bileşen kartları yalnız nesne seçiliyken görünür; sahne görünümünde nesne
    // listesi, seçimler ve sahne ayarları özeti vardır.
    public bool ShowSpeakerSection => IsObjectScoped && (HasDialogue || HasCharacter);
    public bool ShowSpeakerBlock => HasDialogue || (IsObjectScoped && HasCharacter);
    public bool ShowAddDialogue => !HasDialogue && !IsObjectScoped;
    public bool ShowAddCharacter => !HasCharacter && !IsObjectScoped;
    public bool ShowLineSection => IsObjectScoped && HasDialogue;
    public bool ShowVisualSection => IsObjectScoped && HasBackground;
    public bool ShowChoiceSection => !IsObjectScoped || HasChoice;
    public bool ShowAudioSection => IsObjectScoped && HasAudio;
    public bool ShowTransitionSection => IsObjectScoped && (HasTransition || HasCamera);
    public bool ShowAddTransition => !HasTransition && !IsObjectScoped;
    public bool ShowAddCamera => !HasCamera && !IsObjectScoped;
    public bool ShowNoSectionsHint => IsObjectScoped &&
        !(HasDialogue || HasCharacter || HasBackground || HasChoice || HasAudio || HasTransition || HasCamera);

    public bool IsSceneView => !IsObjectScoped;

    // ── Sahne görünümü ──

    /// <summary>"Ana Bölüm · 3 nesne · 2 seçim".</summary>
    public string SceneSummary
    {
        get
        {
            var node = Node;
            if (node is null) return string.Empty;
            var parts = new List<string> { ChapterLabel };
            parts.Add(string.Format(EditorStrings.T("Inspector.Scene.ObjectCount", "{0} nesne", "{0} objects"), node.Objects.Count));
            int choices = node.ChoiceOptions.Count;
            if (choices > 0)
                parts.Add(string.Format(EditorStrings.T("Inspector.Scene.ChoiceCount", "{0} seçim", "{0} choices"), choices));
            return string.Join(" · ", parts);
        }
    }

    /// <summary>Sahnedeki nesneler: tıklanınca hiyerarşide seçilir (Denetçi o nesneye geçer).</summary>
    public IReadOnlyList<SceneObjectRow> SceneObjects =>
        Node is null
            ? Array.Empty<SceneObjectRow>()
            : Node.Objects.Select(o => new SceneObjectRow(o, SelectObject)).ToList();

    public bool HasSceneObjects => Node is not null && Node.Objects.Count > 0;

    /// <summary>"Ne oluyor?" önizlemesi: düğümün ilk diyaloğunun konuşanı.</summary>
    public string SceneSpeaker => string.IsNullOrWhiteSpace(_dialogue?.Speaker) ? string.Empty : _dialogue!.Speaker + ": ";
    public bool HasSceneSpeaker => SceneSpeaker.Length > 0;
    /// <summary>"Ne oluyor?" önizlemesi: ilk diyaloğun metni.</summary>
    public string SceneLine => _dialogue?.DialogueText ?? string.Empty;
    public bool HasSceneLine => _dialogue is not null;

    /// <summary>Önizlemeye tıklamak diyalog nesnesini açar.</summary>
    [RelayCommand]
    private void OpenDialogue()
    {
        if (_dialogue is not null) SelectObject(OwnerOf(_dialogue));
    }

    /// <summary>Sahne ayarları özeti (müzik, geçiş, kamera); satıra tıklamak o nesneyi seçer.</summary>
    public IReadOnlyList<SceneSettingRow> SceneSettings
    {
        get
        {
            var rows = new List<SceneSettingRow>();
            if (_audio is not null)
                rows.Add(new SceneSettingRow(EditorStrings.T("Inspector.Scene.SettingMusic", "Müzik", "Music"),
                    HasMusic ? MusicLabel : EditorStrings.T("Inspector.Scene.SettingNone", "Yok", "None"),
                    OwnerOf(_audio), SelectObject));
            if (_transition is not null)
            {
                string kind = TransitionChoices.FirstOrDefault(c => c.Kind == TransitionKind)?.Label ?? TransitionKind;
                string len = EditorStrings.T("Inspector.Scene.Duration" + Length);
                rows.Add(new SceneSettingRow(EditorStrings.T("Inspector.Scene.SettingTransition", "Geçiş", "Transition"),
                    kind + " · " + len, OwnerOf(_transition), SelectObject));
            }
            if (_camera is not null)
                rows.Add(new SceneSettingRow(EditorStrings.T("Inspector.Scene.SettingCamera", "Kamera", "Camera"),
                    EditorStrings.T("Inspector.Scene.Camera" + CameraMove) + " · " + EditorStrings.T("Inspector.Scene.Shake" + CameraShake),
                    OwnerOf(_camera), SelectObject));
            return rows;
        }
    }

    public bool HasSceneSettings => _audio is not null || _transition is not null || _camera is not null;

    private FrameObjectViewModel? OwnerOf(NodeComponentViewModel component) =>
        _currentNode?.Objects.FirstOrDefault(o => o.Components.Contains(component));

    private void SelectObject(FrameObjectViewModel? obj)
    {
        if (obj is null || _hierarchy is null) return;
        _hierarchy.SelectObject(obj);
    }

    // ── Nesne görünümü başlığı ──

    /// <summary>Seçili nesnenin adı (iki yönlü).</summary>
    public string ScopeObjectTitle
    {
        get => ScopeObject?.Name ?? string.Empty;
        set { var o = ScopeObject; if (o is not null && !string.IsNullOrWhiteSpace(value)) o.Name = value; }
    }

    /// <summary>"Karakter · 1 bileşen".</summary>
    public string ScopeObjectSummary
    {
        get
        {
            var o = ScopeObject;
            if (o is null) return string.Empty;
            string kind = o.Components.FirstOrDefault()?.DisplayName
                ?? EditorStrings.T("Inspector.Scene.EmptyObject", "Boş nesne", "Empty object");
            return kind + " · " + string.Format(
                EditorStrings.T("Inspector.Scene.ComponentCount", "{0} bileşen", "{0} components"), o.Components.Count);
        }
    }

    /// <summary>Nesne etkin mi (iki yönlü).</summary>
    public bool ScopeObjectActive
    {
        get => ScopeObject?.IsActive ?? false;
        set { var o = ScopeObject; if (o is not null) o.IsActive = value; }
    }

    /// <summary>Konuşan kartının bileşeni: diyalog, yoksa karakter (kart başlığındaki etkin kutusu).</summary>
    public NodeComponentViewModel? SpeakerComponent => (NodeComponentViewModel?)_dialogue ?? _character;

    /// <summary>Kart menüsü: bu türdeki bileşeni seçili nesneden kaldırır.</summary>
    [RelayCommand]
    private void RemoveComponent(string? kind)
    {
        NodeComponentViewModel? target = kind?.ToLowerInvariant() switch
        {
            "speaker" => SpeakerComponent,
            "dialogue" => _dialogue,
            "character" => _character,
            "background" => _background,
            "choice" => _choice,
            "audio" => _audio,
            "transition" => _transition,
            "camera" => _camera,
            _ => null,
        };
        var owner = target is null ? null : OwnerOf(target);
        if (target is null || owner is null) return;
        owner.RemoveComponent(target);
        _main.ScheduleSave();
        FindSections();
        RebuildChoiceRows();
        RefreshAll();
    }

    /// <summary>Nesne seçimini bırakıp sahnenin tamamını gösterir.</summary>
    [RelayCommand]
    private void ShowWholeScene() => _hierarchy?.ClearObjectSelection();

    public string Title
    {
        get => Node?.Title ?? string.Empty;
        set { var n = Node; if (n is not null) n.Title = value; }
    }

    // ── Bileşen referansları ──

    /// <summary>Başlığın altındaki soluk bölüm satırı (bölümsüz düğüm → varsayılan bölüm adı).</summary>
    public string ChapterLabel => Node is null ? string.Empty : ChapterTitle(Node.ChapterId);

    private string ChapterTitle(string? chapterId)
    {
        if (string.IsNullOrEmpty(chapterId))
            return ChapterStorageService.DefaultChapterDisplayTitle;
        var def = _main.Chapters.Definitions.FirstOrDefault(c => string.Equals(c.Id, chapterId, StringComparison.Ordinal));
        return def is null ? chapterId : (!string.IsNullOrEmpty(def.Title) ? def.Title : def.Id);
    }

    public DialogueComponentViewModel? Dialogue => _dialogue;
    public CharacterComponentViewModel? Character => _character;
    public BackgroundComponentViewModel? Background => _background;
    public ChoiceComponentViewModel? Choice => _choice;
    public AudioComponentViewModel? Audio => _audio;
    public TransitionComponentViewModel? Transition => _transition;
    public CameraComponentViewModel? Camera => _camera;

    public bool HasDialogue => _dialogue is not null;
    public bool HasCharacter => _character is not null;
    public bool HasBackground => _background is not null;
    public bool HasChoice => _choice is not null;
    public bool HasAudio => _audio is not null;
    public bool HasTransition => _transition is not null;
    public bool HasCamera => _camera is not null;

    // ── Kim konuşuyor ──

    public string SpeakerName
    {
        get => Dialogue?.Speaker ?? string.Empty;
        set { if (Dialogue is not null) Dialogue.Speaker = value; }
    }

    public Bitmap? Portrait => Character?.SpriteBitmap;

    public IReadOnlyList<string> Expressions
    {
        get
        {
            // Tür değişse de derlensin diye gevşek okuma.
            if (Character?.ExpressionNames is not System.Collections.IEnumerable en)
                return Array.Empty<string>();
            if (en is IReadOnlyList<string> ro) return ro;
            var list = new List<string>();
            foreach (var o in en) if (o is string s) list.Add(s);
            return list;
        }
    }

    public bool HasExpressions => Expressions.Count > 0;

    public string? SelectedExpression
    {
        get => Character?.SelectedExpressionName;
        set { if (Character is not null) Character.SelectedExpressionName = value; }
    }

    public StagePlacement Placement
    {
        get
        {
            var c = Character;
            if (c is null) return StagePlacement.Center;
            double cx = c.X + c.Width / 2.0;
            if (cx < 640) return StagePlacement.Left;
            if (cx > 1280) return StagePlacement.Right;
            return StagePlacement.Center;
        }
        set
        {
            var c = Character;
            if (c is null) return;
            double center = value == StagePlacement.Left ? 480 : value == StagePlacement.Right ? 1440 : 960;
            c.X = center - c.Width / 2.0;
            c.Position = value == StagePlacement.Left ? "Left" : value == StagePlacement.Right ? "Right" : "Center";
        }
    }

    // ── Ne diyor ──

    public string Line
    {
        get => Dialogue?.DialogueText ?? string.Empty;
        set { if (Dialogue is not null) Dialogue.DialogueText = value; }
    }

    public TextPace Pace
    {
        get
        {
            var d = Dialogue;
            if (d is null) return TextPace.Normal;
            if (!d.TypewriterEnabled) return TextPace.Instant;
            if (d.TextSpeed >= 45) return TextPace.Slow;
            if (d.TextSpeed <= 20) return TextPace.Fast;
            return TextPace.Normal;
        }
        set
        {
            var d = Dialogue;
            if (d is null) return;
            if (value == TextPace.Instant) { d.TypewriterEnabled = false; return; }
            d.TypewriterEnabled = true;
            d.TextSpeed = value == TextPace.Slow ? 60 : value == TextPace.Fast ? 15 : 30;
        }
    }

    public bool AutoAdvance
    {
        get => Dialogue?.AutoAdvance ?? false;
        set { if (Dialogue is not null) Dialogue.AutoAdvance = value; }
    }

    // ── Sahne görünümü ──

    public Bitmap? BackgroundImage => Background?.TextureBitmap;

    public string BackgroundLabel => GetFileLabel(Background?.Texture);

    private static string GetFileLabel(string? path)
    {
        if (string.IsNullOrWhiteSpace(path)) return string.Empty;
        string name;
        try { name = Path.GetFileNameWithoutExtension(path); }
        catch { return string.Empty; }
        if (string.IsNullOrEmpty(name)) return string.Empty;
        if (name.Length >= 24 && name.All(c => (c >= '0' && c <= '9') || (c >= 'a' && c <= 'f') || (c >= 'A' && c <= 'F')))
            return EditorStrings.T("Inspector.Scene.ImportedImage");
        return name;
    }

    public BackgroundFit Fit
    {
        get
        {
            var b = Background;
            if (b is null) return BackgroundFit.Fill;
            if (b.X == 0 && b.Y == 0 && b.Width == 1920 && b.Height == 1080)
                return BackgroundFit.Fill;
            return BackgroundFit.Fit;
        }
        set
        {
            var b = Background;
            if (b is null) return;
            if (value == BackgroundFit.Fill)
            {
                b.X = 0; b.Y = 0; b.Width = 1920; b.Height = 1080;
                return;
            }
            var bmp = b.TextureBitmap;
            if (bmp is null) { b.X = 0; b.Y = 0; b.Width = 1920; b.Height = 1080; return; }
            double bw = bmp.PixelSize.Width, bh = bmp.PixelSize.Height;
            if (bw <= 0 || bh <= 0) { b.X = 0; b.Y = 0; b.Width = 1920; b.Height = 1080; return; }
            double scale = Math.Min(1920.0 / bw, 1080.0 / bh);
            double w = bw * scale, h = bh * scale;
            b.Width = w; b.Height = h;
            b.X = (1920 - w) / 2.0; b.Y = (1080 - h) / 2.0;
        }
    }

    public double BackgroundVisibility
    {
        get => Background?.Opacity ?? 1.0;
        set { if (Background is not null) Background.Opacity = Math.Clamp(value, 0, 1); }
    }

    // ── Seçimler ──

    public ObservableCollection<ChoiceRowViewModel> ChoiceRows { get; }

    public IReadOnlyList<NodeViewModel> TargetOptions =>
        _main.Nodes.Where(n => n != Node).OrderBy(n => n.Title, StringComparer.Ordinal).ToList();

    public void SetTarget(ChoiceRowViewModel row, NodeViewModel target)
    {
        if (row is null || target is null) return;
        row.Option.TargetNodeId = target.Id;
    }

    [RelayCommand]
    private void AddChoice()
    {
        var c = Choice;
        string text = EditorStrings.T("Inspector.Choices.NewChoice");
        if (c is null)
        {
            AddSection("choice");
            c = Choice;
            if (c is null) return;
            // Yeni bileşen varsayılan bir seçenekle gelir: ikinci bir satır eklemek yerine onu adlandır.
            if (c.Options.Count > 0)
            {
                c.Options[0].Text = text;
                return;
            }
        }
        c.Options.Add(new ChoiceOptionViewModel { Text = text });
    }

    // ── Ses ──

    public string MusicLabel => GetFileLabel(Audio?.BgmTrack);
    public bool HasMusic => !string.IsNullOrWhiteSpace(Audio?.BgmTrack);
    public string EffectLabel => GetFileLabel(Audio?.SfxTrack);
    public bool HasEffect => !string.IsNullOrWhiteSpace(Audio?.SfxTrack);

    public double Volume
    {
        get => (double)(Audio?.Volume ?? 0f);
        set { if (Audio is not null) Audio.Volume = (float)value; }
    }

    public bool IsMusicPlaying => Audio?.IsPreviewingBgm ?? false;

    [RelayCommand]
    private void ToggleMusicPreview()
    {
        Audio?.ToggleBgmPreview();
        OnPropertyChanged(nameof(IsMusicPlaying));
    }

    // ── Geçiş ve kamera ──

    /// <summary>Geçiş kartları: motor türü + yerelleştirilmiş ad (XAML bağlanabilsin diye kayıt).</summary>
    public IReadOnlyList<TransitionChoice> TransitionChoices { get; } = new[]
    {
        new TransitionChoice("fade_black", "Inspector.Transition.Fade"),
        new TransitionChoice("crossfade", "Inspector.Transition.Crossfade"),
        new TransitionChoice("wipe_left", "Inspector.Transition.Wipe"),
        new TransitionChoice("fade_white", "Inspector.Transition.FadeWhite"),
    };

    public string TransitionKind
    {
        get => Transition?.Kind ?? string.Empty;
        set { if (Transition is not null) Transition.Kind = value; }
    }

    public TransitionLength Length
    {
        get
        {
            var t = Transition;
            if (t is null) return TransitionLength.Medium;
            double d = t.Duration;
            double ds = Math.Abs(d - 0.5), dm = Math.Abs(d - 1.0), dl = Math.Abs(d - 2.0);
            if (ds <= dm && ds <= dl) return TransitionLength.Short;
            if (dm <= dl) return TransitionLength.Medium;
            return TransitionLength.Long;
        }
        set
        {
            if (Transition is null) return;
            Transition.Duration = value == TransitionLength.Short ? 0.5 : value == TransitionLength.Long ? 2.0 : 1.0;
        }
    }

    public CameraMove CameraMove
    {
        get
        {
            var c = Camera;
            if (c is null) return CameraMove.Still;
            if (Math.Abs(c.Zoom - 1.2) <= 0.05) return CameraMove.In;
            if (Math.Abs(c.Zoom - 0.85) <= 0.05) return CameraMove.Out;
            return CameraMove.Still;
        }
        set
        {
            if (Camera is null) return;
            Camera.Zoom = value == CameraMove.In ? 1.2 : value == CameraMove.Out ? 0.85 : 1.0;
        }
    }

    public CameraShake CameraShake
    {
        get
        {
            var p = Camera?.ShakePreset;
            if (string.Equals(p, "None", StringComparison.Ordinal)) return CameraShake.None;
            if (string.Equals(p, "Earthquake", StringComparison.Ordinal)) return CameraShake.Strong;
            return CameraShake.Light;
        }
        set
        {
            if (Camera is null) return;
            Camera.ShakePreset = value == CameraShake.None ? "None" : value == CameraShake.Strong ? "Earthquake" : "Subtle";
        }
    }

    // ── Bölüm ekleme ──

    // Yeni nesne hiyerarşide seçilir (diyalog/arka plan/karakter/ses yolu zaten böyle).
    private void SelectCreated(FrameObjectViewModel obj)
    {
        if (_hierarchy is not null) _hierarchy.SelectedObject = obj;
    }

    [RelayCommand]
    private void AddSection(string? kind)
    {
        if (string.IsNullOrWhiteSpace(kind)) return;
        var node = Node;
        if (node is null) return;
        string k = kind.ToLowerInvariant();
        if (k == "background" || k == "character" || k == "dialogue" || k == "audio")
        {
            _main.HierarchyViewModel?.CreateObjectCommand.Execute(k);
        }
        else if (k == "choice")
        {
            var obj = node.CreateObject(RowlEngine.Editor.Services.Strings.EditorStrings.T("Object.Default.Choice"));
            obj.AddComponent<ChoiceComponentViewModel>();
            SelectCreated(obj);
            _main.ScheduleSave();
        }
        else if (k == "transition")
        {
            var obj = node.CreateObject(RowlEngine.Editor.Services.Strings.EditorStrings.T("Object.Default.Transition"));
            obj.AddComponent<TransitionComponentViewModel>();
            SelectCreated(obj);
            _main.ScheduleSave();
        }
        else if (k == "camera")
        {
            var obj = node.CreateObject(RowlEngine.Editor.Services.Strings.EditorStrings.T("Object.Default.Camera"));
            obj.AddComponent<CameraComponentViewModel>();
            SelectCreated(obj);
            _main.ScheduleSave();
        }
        else return;
        FindSections();
        RebuildChoiceRows();
        RefreshAll();
    }

    // ── Çoklu seçim ──

    public int SelectedCount => _main.SelectedNodes.Count;

    public string SelectionSummary
    {
        get
        {
            var nodes = _main.SelectedNodes;
            if (nodes.Count == 0) return string.Empty;
            var titles = nodes.Select(n => n.Title).ToList();
            if (titles.Count <= 3) return string.Join(", ", titles);
            string more = EditorStrings.T("Inspector.Multi.AndMore");
            string formatted;
            try { formatted = string.Format(more, titles.Count - 3); }
            catch { formatted = more; }
            return string.Join(", ", titles.Take(3)) + " " + formatted;
        }
    }

    public string? MultiChapter
    {
        get
        {
            var sel = _main.SelectedNodes;
            if (sel.Count == 0) return null;
            string first = sel[0].ChapterId;
            for (int i = 1; i < sel.Count; i++)
                if (!string.Equals(sel[i].ChapterId, first, StringComparison.Ordinal))
                    return null;
            return first;
        }
        set
        {
            var sel = _main.SelectedNodes.ToList();
            if (sel.Count == 0) return;
            string after = value ?? string.Empty;
            var before = sel.ToDictionary(n => n, n => n.ChapterId);
            if (before.Values.All(v => string.Equals(v, after, StringComparison.Ordinal))) return;
            foreach (var n in sel) n.ChapterId = after;
            UndoRedoService.Instance.RecordAction(new BulkStringAction<NodeViewModel>(
                before, after, (n, v) => n.ChapterId = v, "Chapter", OnBulkChapterApplied));
            OnBulkChapterApplied();
        }
    }

    // Bölüm ataması değişti: tuval bölüm süzgeci, kayıt ve Denetçi tazelenir.
    private void OnBulkChapterApplied()
    {
        _main.Subgraphs.SetAvailableChapters(
            _main.Chapters.EffectiveChapters(_main.Nodes.Select(n => n.ChapterId)));
        _main.ScheduleSave();
        RefreshAll();
    }

    /// <summary>
    /// Çoklu seçim bölüm listesi: bölümsüz + tanımlı bölümler (ortak değer tanımsızsa o da).
    /// Yalnız içerik değişince yenilenir: öğe kaynağı değişen açılır kutu seçimi sıfırlayıp geri yazar.
    /// </summary>
    public IReadOnlyList<ChapterChoice> ChapterChoices => _chapterChoices ??= BuildChapterChoices();

    private void RefreshChapterChoices()
    {
        var next = BuildChapterChoices();
        if (_chapterChoices is not null && next.SequenceEqual(_chapterChoices)) return;
        _chapterChoices = next;
        OnPropertyChanged(nameof(ChapterChoices));
    }

    private List<ChapterChoice> BuildChapterChoices()
    {
        var list = new List<ChapterChoice> { new(string.Empty, EditorStrings.T("Inspector.Scene.NoChapter")) };
        foreach (var def in _main.Chapters.Definitions
                     .OrderBy(c => c.Order)
                     .ThenBy(c => c.Id, StringComparer.Ordinal))
            list.Add(new ChapterChoice(def.Id, !string.IsNullOrEmpty(def.Title) ? def.Title : def.Id));
        string? common = MultiChapter;
        if (!string.IsNullOrEmpty(common) && !list.Any(c => string.Equals(c.Id, common, StringComparison.Ordinal)))
            list.Add(new ChapterChoice(common, common));
        return list;
    }

    /// <summary>Ortak bölüm (karışıksa null: açılır kutu "Farklı" gösterir).</summary>
    public ChapterChoice? MultiChapterChoice
    {
        get
        {
            string? common = MultiChapter;
            if (common is null) return null;
            return ChapterChoices.FirstOrDefault(c => string.Equals(c.Id, common, StringComparison.Ordinal));
        }
        set { if (value is not null) MultiChapter = value.Id; }
    }

    /// <summary>Renk etiketi seçenekleri: yok + palet.</summary>
    public IReadOnlyList<Services.Search.ColorTagOption> ColorTagChoices { get; } =
        Services.Search.NodeColorTags.AssignmentOptions;

    /// <summary>Ortak renk etiketi (karışık ya da palet dışıysa null).</summary>
    public Services.Search.ColorTagOption? MultiColorTagChoice
    {
        get
        {
            string? common = MultiColorTag;
            if (common is null) return null;
            return ColorTagChoices.FirstOrDefault(o => string.Equals(o.Value, common, StringComparison.Ordinal));
        }
        set { if (value is not null) MultiColorTag = value.Value; }
    }

    // Seçili sahnelerdeki geçiş bileşenleri (her düğümde ilki).
    private List<TransitionComponentViewModel> SelectedTransitions()
    {
        var list = new List<TransitionComponentViewModel>();
        foreach (var n in _main.SelectedNodes)
        {
            var t = n.AllComponents.OfType<TransitionComponentViewModel>().FirstOrDefault();
            if (t is not null) list.Add(t);
        }
        return list;
    }

    public bool HasMultiTransition => SelectedTransitions().Count > 0;

    /// <summary>"3/5 sahnede geçiş var" — toplu geçiş yalnız geçişi olan sahnelere uygulanır.</summary>
    public string MultiTransitionHint
    {
        get
        {
            int have = SelectedTransitions().Count;
            string fmt = EditorStrings.T("Inspector.Scene.MultiTransitionCount");
            try { return string.Format(fmt, have, SelectedCount); }
            catch { return fmt; }
        }
    }

    /// <summary>Ortak geçiş türü (karışıksa null).</summary>
    public string? MultiTransitionKind
    {
        get
        {
            var ts = SelectedTransitions();
            if (ts.Count == 0) return null;
            string first = ts[0].Kind;
            for (int i = 1; i < ts.Count; i++)
                if (!string.Equals(ts[i].Kind, first, StringComparison.Ordinal))
                    return null;
            return first;
        }
        set
        {
            if (string.IsNullOrEmpty(value)) return;
            var ts = SelectedTransitions();
            if (ts.Count == 0) return;
            var before = ts.ToDictionary(t => t, t => t.Kind);
            if (before.Values.All(v => string.Equals(v, value, StringComparison.Ordinal))) return;
            foreach (var t in ts) t.Kind = value;
            UndoRedoService.Instance.RecordAction(new BulkStringAction<TransitionComponentViewModel>(
                before, value, (t, v) => t.Kind = v, "Transition", OnBulkApplied));
            OnBulkApplied();
        }
    }

    private void OnBulkApplied()
    {
        _main.ScheduleSave();
        RefreshAll();
    }

    // Seçili sahnelerdeki ses bileşenleri (her düğümde ilki).
    private List<AudioComponentViewModel> SelectedAudios()
    {
        var list = new List<AudioComponentViewModel>();
        foreach (var n in _main.SelectedNodes)
        {
            var a = n.AllComponents.OfType<AudioComponentViewModel>().FirstOrDefault();
            if (a is not null) list.Add(a);
        }
        return list;
    }

    public bool HasMultiAudio => SelectedAudios().Count > 0;

    /// <summary>"3/5 sahnede ses var" — toplu müzik yalnız sesi olan sahnelere uygulanır.</summary>
    public string MultiMusicHint
    {
        get
        {
            int have = SelectedAudios().Count;
            string fmt = EditorStrings.T("Inspector.Scene.MultiMusicCount");
            try { return string.Format(fmt, have, SelectedCount); }
            catch { return fmt; }
        }
    }

    /// <summary>Ortak müzik (boş = müzik yok; karışıksa null).</summary>
    public string? MultiMusic
    {
        get
        {
            var auds = SelectedAudios();
            if (auds.Count == 0) return null;
            string first = auds[0].BgmTrack ?? string.Empty;
            for (int i = 1; i < auds.Count; i++)
                if (!string.Equals(auds[i].BgmTrack ?? string.Empty, first, StringComparison.Ordinal))
                    return null;
            return first;
        }
        set
        {
            if (value is null) return;
            var auds = SelectedAudios();
            if (auds.Count == 0) return;
            var before = auds.ToDictionary(a => a, a => a.BgmTrack ?? string.Empty);
            if (before.Values.All(v => string.Equals(v, value, StringComparison.Ordinal))) return;
            foreach (var a in auds) a.BgmTrack = value;
            UndoRedoService.Instance.RecordAction(new BulkStringAction<AudioComponentViewModel>(
                before, value, (a, v) => a.BgmTrack = v, "Music", OnBulkApplied));
            OnBulkApplied();
        }
    }

    /// <summary>
    /// Toplu müzik listesi: müzik yok + projedeki Assets/audio dosyaları (içe aktarmanın
    /// yazdığı biçim: yalnız dosya adı) + listede olmayan ortak değer. Yalnız içerik
    /// değişince yenilenir (açılır kutu seçimi geri yazmasın; bkz. ChapterChoices).
    /// </summary>
    public IReadOnlyList<MusicChoice> MusicChoices => _musicChoices ??= BuildMusicChoices();

    private void RefreshMusicChoices()
    {
        var next = BuildMusicChoices();
        if (_musicChoices is not null && next.SequenceEqual(_musicChoices)) return;
        _musicChoices = next;
        OnPropertyChanged(nameof(MusicChoices));
    }

    private List<MusicChoice> BuildMusicChoices()
    {
        var list = new List<MusicChoice> { new(string.Empty, EditorStrings.T("Inspector.Scene.MusicNone")) };
        try
        {
            string folder = Path.Combine(MainWindowViewModel.AssetsPath, "audio");
            if (Directory.Exists(folder))
            {
                foreach (var file in Directory.EnumerateFiles(folder)
                             .Select(Path.GetFileName)
                             .OfType<string>()
                             .Where(MediaFormatCatalog.IsSupportedAudioExtension)
                             .OrderBy(f => f, StringComparer.OrdinalIgnoreCase))
                    list.Add(new MusicChoice(file, file));
            }
        }
        catch (IOException) { }
        catch (UnauthorizedAccessException) { }
        string? common = MultiMusic;
        if (!string.IsNullOrEmpty(common) && !list.Any(c => string.Equals(c.Track, common, StringComparison.Ordinal)))
            list.Add(new MusicChoice(common, common));
        return list;
    }

    /// <summary>Ortak müzik seçeneği (karışıksa null: açılır kutu "Farklı" gösterir).</summary>
    public MusicChoice? MultiMusicChoice
    {
        get
        {
            string? common = MultiMusic;
            if (common is null) return null;
            return MusicChoices.FirstOrDefault(c => string.Equals(c.Track, common, StringComparison.Ordinal));
        }
        set { if (value is not null) MultiMusic = value.Track; }
    }

    public string? MultiColorTag
    {
        get
        {
            var sel = _main.SelectedNodes;
            if (sel.Count == 0) return null;
            string first = sel[0].ColorTag;
            for (int i = 1; i < sel.Count; i++)
                if (!string.Equals(sel[i].ColorTag, first, StringComparison.Ordinal))
                    return null;
            return first;
        }
        set
        {
            var sel = _main.SelectedNodes.ToList();
            if (sel.Count == 0) return;
            string after = value ?? string.Empty;
            var before = sel.ToDictionary(n => n, n => n.ColorTag);
            if (before.Values.All(v => string.Equals(v, after, StringComparison.Ordinal))) return;
            foreach (var n in sel) n.ColorTag = after;
            UndoRedoService.Instance.RecordAction(new BulkStringAction<NodeViewModel>(
                before, after, (n, v) => n.ColorTag = v, "ColorTag", OnBulkApplied));
            OnBulkApplied();
        }
    }

    [RelayCommand]
    private void DuplicateSelected() => _main.DuplicateSelectedNodes();

    [RelayCommand]
    private void DeleteSelected() => _main.DeleteSelectedNodes();

    // ── Seçim yok ──

    public IReadOnlyList<ChapterSummary> ChapterSummaries
    {
        get
        {
            var list = new List<ChapterSummary>();
            foreach (var g in _main.Nodes.GroupBy(n => n.ChapterId ?? string.Empty))
            {
                string title;
                if (string.IsNullOrEmpty(g.Key))
                    title = ChapterStorageService.DefaultChapterDisplayTitle;
                else
                {
                    var def = _main.Chapters.Definitions.FirstOrDefault(c => string.Equals(c.Id, g.Key, StringComparison.Ordinal));
                    if (def is null) title = g.Key;
                    else title = !string.IsNullOrEmpty(def.Title) ? def.Title : def.Id;
                }
                list.Add(new ChapterSummary(title, g.Count()));
            }
            list.Sort((a, b) => string.Compare(a.Title, b.Title, StringComparison.Ordinal));
            return list;
        }
    }

    public NodeViewModel? LastEdited =>
        _lastEdited is not null && _main.Nodes.Contains(_lastEdited) ? _lastEdited : null;

    [RelayCommand]
    private void Continue()
    {
        var n = LastEdited;
        if (n is null) return;
        _main.SelectedNode = n;
        _main.Search.JumpTo(n);
    }

    [RelayCommand]
    private void NewScene() => _main.AddNode();

    // Tek geri alımlı toplu yazma.
    private sealed class BulkStringAction<T> : Services.IUndoAction where T : notnull
    {
        private readonly Dictionary<T, string> _before;
        private readonly string _after;
        private readonly Action<T, string> _apply;
        private readonly string _label;
        private readonly Action? _applied;
        public BulkStringAction(Dictionary<T, string> before, string after, Action<T, string> apply, string label, Action? applied = null)
        {
            _before = before; _after = after; _apply = apply; _label = label; _applied = applied;
        }
        public string Description => _label;
        public void Undo() { foreach (var kv in _before) _apply(kv.Key, kv.Value); _applied?.Invoke(); }
        public void Redo() { foreach (var kv in _before) _apply(kv.Key, _after); _applied?.Invoke(); }
    }
}

/// <summary>Seçim satırı: metin + hedef düğüm.</summary>
public sealed partial class ChoiceRowViewModel : ViewModelBase
{
    private readonly MainWindowViewModel _main;
    public ChoiceOptionViewModel Option { get; }

    public ChoiceRowViewModel(MainWindowViewModel main, ChoiceOptionViewModel option)
    {
        _main = main;
        Option = option;
        Option.PropertyChanged += OnOptionChanged;
    }

    private void OnOptionChanged(object? s, System.ComponentModel.PropertyChangedEventArgs e)
    {
            if (e.PropertyName == nameof(ChoiceOptionViewModel.Text) || string.IsNullOrEmpty(e.PropertyName))
                OnPropertyChanged(nameof(Text));
            if (e.PropertyName == nameof(ChoiceOptionViewModel.TargetNodeId) || string.IsNullOrEmpty(e.PropertyName))
            {
                OnPropertyChanged(nameof(TargetTitle));
                OnPropertyChanged(nameof(HasTarget));
                OnPropertyChanged(nameof(IsTargetMissing));
            }
    }

    /// <summary>Düğüm listesi ya da hedef başlığı değişti.</summary>
    public void Refresh()
    {
        OnPropertyChanged(nameof(TargetTitle));
        OnPropertyChanged(nameof(HasTarget));
        OnPropertyChanged(nameof(IsTargetMissing));
    }

    public void Detach() => Option.PropertyChanged -= OnOptionChanged;

    public string Text
    {
        get => Option.Text ?? string.Empty;
        set => Option.Text = value;
    }

    public string TargetTitle
    {
        get
        {
            ulong id = Option.TargetNodeId;
            if (id == 0) return string.Empty;
            return _main.Nodes.FirstOrDefault(n => n.Id == id)?.Title ?? string.Empty;
        }
    }

    public bool HasTarget
    {
        get
        {
            ulong id = Option.TargetNodeId;
            if (id == 0) return false;
            return _main.Nodes.Any(n => n.Id == id);
        }
    }

    public bool IsTargetMissing
    {
        get
        {
            ulong id = Option.TargetNodeId;
            if (id == 0) return false;
            return !_main.Nodes.Any(n => n.Id == id);
        }
    }

    [RelayCommand]
    private void GoToTarget()
    {
        ulong id = Option.TargetNodeId;
        if (id == 0) return;
        var node = _main.Nodes.FirstOrDefault(n => n.Id == id);
        if (node is null) return;
        _main.Search.JumpTo(node);
    }
}

/// <summary>Çoklu seçim bölüm seçeneği (boş kimlik = bölümsüz).</summary>
public sealed record ChapterChoice(string Id, string Label);

/// <summary>Toplu müzik seçeneği (boş parça = müzik yok).</summary>
public sealed record MusicChoice(string Track, string Label);

/// <summary>Seçim yok durumunda bölüm satırı.</summary>
public sealed record ChapterSummary(string Title, int Count);

/// <summary>Geçiş kartı: motorun tür adı ve yerelleştirilmiş görünen ad.</summary>
public sealed record TransitionChoice(string Kind, string Key)
{
    public string Label => EditorStrings.T(Key);
}

/// <summary>Sahne görünümünde bir nesne satırı.</summary>
public sealed class SceneObjectRow
{
    private readonly Action<FrameObjectViewModel?> _select;

    public SceneObjectRow(FrameObjectViewModel obj, Action<FrameObjectViewModel?> select)
    {
        Object = obj;
        _select = select;
        SelectCommand = new RelayCommand(() => _select(Object));
    }

    public FrameObjectViewModel Object { get; }
    public string Name => Object.Name;

    /// <summary>"Arka plan · fener_gece" gibi kısa özet: bileşen adları.</summary>
    public string Summary => Object.Components.Count == 0
        ? EditorStrings.T("Inspector.Scene.EmptyObject", "Boş nesne", "Empty object")
        : string.Join(" · ", Object.Components.Select(c => c.DisplayName));

    public Bitmap? Thumbnail =>
        Object.Components.OfType<BackgroundComponentViewModel>().FirstOrDefault()?.TextureBitmap
        ?? Object.Components.OfType<CharacterComponentViewModel>().FirstOrDefault()?.SpriteBitmap;

    public bool HasThumbnail => Thumbnail is not null;
    public bool IsInactive => !Object.IsActive;
    public IRelayCommand SelectCommand { get; }
}

/// <summary>Sahne ayarları özet satırı (müzik, geçiş, kamera).</summary>
public sealed class SceneSettingRow
{
    public SceneSettingRow(string label, string value, FrameObjectViewModel? owner, Action<FrameObjectViewModel?> select)
    {
        Label = label;
        Value = value;
        SelectCommand = new RelayCommand(() => select(owner));
    }

    public string Label { get; }
    public string Value { get; }
    public IRelayCommand SelectCommand { get; }
}
