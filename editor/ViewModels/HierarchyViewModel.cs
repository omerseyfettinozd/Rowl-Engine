using System;
using System.Collections.ObjectModel;
using System.Collections.Specialized;
using System.ComponentModel;
using System.Linq;
using CommunityToolkit.Mvvm.ComponentModel;
using CommunityToolkit.Mvvm.Input;
using RowlEngine.Editor.Services;
using RowlEngine.Editor.ViewModels.Components;

namespace RowlEngine.Editor.ViewModels
{
    /// <summary>
    /// ViewModel for the Hierarchy panel.
    /// In Unity, the Hierarchy panel displays all GameObjects in the scene.
    /// Here, it displays all GameObjects (FrameObjects) in the currently selected Node (Frame).
    /// </summary>
    public partial class HierarchyViewModel : ObservableObject
    {
        public MainWindowViewModel MainViewModel { get; }
        private NodeViewModel? _observedNode;
        private ObservableCollection<FrameObjectViewModel>? _observedObjects;

        public HierarchyViewModel(MainWindowViewModel main)
        {
            MainViewModel = main;
            main.PropertyChanged += OnMainViewModelPropertyChanged;
        }

        // Selected GameObject (drives the Inspector)

        public ObservableCollection<FrameObjectViewModel> SelectedObjects { get; } = new();

        /// <summary>
        /// The GameObject currently selected in the Hierarchy.
        /// The Inspector displays this GameObject's properties and components.
        /// </summary>
        [ObservableProperty]
        private FrameObjectViewModel? _selectedObject;

        partial void OnSelectedObjectChanged(FrameObjectViewModel? value)
        {
            MainViewModel.InspectorViewModel?.NotifySelectedObjectChanged();
        }

        public void SelectObject(FrameObjectViewModel obj, bool addToSelection = false)
        {
            if (CurrentNode == null) return;
            EditorSelectionCoordinator.SelectObject(
                obj,
                addToSelection,
                CurrentNode.Objects,
                SelectedObjects,
                p => SelectedObject = p);
        }

        public void ClearObjectSelection()
        {
            EditorSelectionCoordinator.ClearObjectSelection(SelectedObjects, p => SelectedObject = p);
        }

        // Current Node Info (displayed at top of Hierarchy)

        public NodeViewModel? CurrentNode => MainViewModel.SelectedNode;
        public string CurrentNodeTitle => CurrentNode?.Title ?? "No Node Selected";
        public string CurrentNodeId => CurrentNode != null ? $"Node #{CurrentNode.Id}" : "—";
        public bool HasCurrentNode => CurrentNode != null;
        public bool HasObjects => CurrentNode?.Objects.Count > 0;
        public bool IsCurrentNodeEmpty => HasCurrentNode && !HasObjects;

        /// <summary>
        /// Unity kromu: hiyerarşi arama filtresi (nesne adı, büyük/küçük
        /// harf duyarsız). Seçimi temizlemez; yalnızca listeyi daraltır.
        /// </summary>
        [ObservableProperty]
        private string _hierarchyFilterText = string.Empty;

        /// <summary>
        /// Filtrelenmiş nesne listesi: aynı referanslar (klon yok).
        /// Boş filtre = tam liste. Ad değişimleri listeyi tetiklemez
        /// (ekleme/silme ve düğüm değişimi tetikler).
        /// </summary>
        public ObservableCollection<FrameObjectViewModel> FilteredObjects { get; } = new();

        partial void OnHierarchyFilterTextChanged(string value) => RebuildFilteredObjects();

        private void RebuildFilteredObjects()
        {
            FilteredObjects.Clear();
            var objects = CurrentNode?.Objects;
            if (objects is null) return;
            string filter = HierarchyFilterText.Trim();
            foreach (var obj in objects)
            {
                if (filter.Length == 0 ||
                    obj.Name.Contains(filter, StringComparison.OrdinalIgnoreCase))
                    FilteredObjects.Add(obj);
            }
        }

        // Create Object Menu

        [ObservableProperty]
        private bool _isCreateObjectMenuOpen;

        [RelayCommand]
        public void ToggleCreateObjectMenu()
        {
            IsCreateObjectMenuOpen = !IsCreateObjectMenuOpen;
        }

        [RelayCommand]
        public void CreateObject(string typeKey)
        {
            if (CurrentNode == null) return;

            FrameObjectViewModel newObj;

            switch (typeKey?.ToLowerInvariant())
            {
                case "background":
                    newObj = CurrentNode.CreateObject(RowlEngine.Editor.Services.Strings.EditorStrings.T("Object.Default.Background"));
                    newObj.AddComponent<BackgroundComponentViewModel>();
                    break;
                case "character":
                    newObj = CurrentNode.CreateObject(RowlEngine.Editor.Services.Strings.EditorStrings.T("Object.Default.Character"));
                    newObj.AddComponent<CharacterComponentViewModel>();
                    break;
                case "dialogue":
                    newObj = CurrentNode.CreateObject(RowlEngine.Editor.Services.Strings.EditorStrings.T("Object.Default.Dialogue"));
                    newObj.AddComponent<DialogueComponentViewModel>();
                    break;
                case "audio":
                    newObj = CurrentNode.CreateObject(RowlEngine.Editor.Services.Strings.EditorStrings.T("Object.Default.Audio"));
                    newObj.AddComponent<AudioComponentViewModel>();
                    break;
                case "choice":
                    newObj = CurrentNode.CreateObject(RowlEngine.Editor.Services.Strings.EditorStrings.T("Object.Default.Choice"));
                    newObj.AddComponent<ChoiceComponentViewModel>();
                    break;
                case "transition":
                    newObj = CurrentNode.CreateObject(RowlEngine.Editor.Services.Strings.EditorStrings.T("Object.Default.Transition"));
                    newObj.AddComponent<TransitionComponentViewModel>();
                    break;
                case "camera":
                    newObj = CurrentNode.CreateObject(RowlEngine.Editor.Services.Strings.EditorStrings.T("Object.Default.Camera"));
                    newObj.AddComponent<CameraComponentViewModel>();
                    break;
                default:
                    newObj = CurrentNode.CreateObject(RowlEngine.Editor.Services.Strings.EditorStrings.T("Object.Default.Empty"));
                    break;
            }

            SelectedObject = newObj;
            IsCreateObjectMenuOpen = false;
            MainViewModel.AppendLog(string.Format(RowlEngine.Editor.Services.Strings.EditorStrings.T("Hierarchy.Log.Created"), newObj.Name, CurrentNode.Id));
            MainViewModel.ScheduleSave();
        }

        /// <summary>Hiyerarşi satırındaki göz: nesneyi etkin/devre dışı yapar (geri alınabilir).</summary>
        [RelayCommand]
        public void ToggleObjectActive(FrameObjectViewModel? obj)
        {
            var target = obj ?? SelectedObject;
            if (target == null) return;
            target.IsActive = !target.IsActive;
            UndoRedoService.Instance.RecordAction(new ObjectToggleAction(new[] { target }));
            MainViewModel.ScheduleSave();
        }

        /// <summary>Satır içi yeniden adlandırmayı başlatır (F2 / menü).</summary>
        [RelayCommand]
        public void BeginRenameObject(FrameObjectViewModel? obj)
        {
            var target = obj ?? SelectedObject;
            if (target == null) return;
            foreach (var other in CurrentNode?.Objects ?? Enumerable.Empty<FrameObjectViewModel>())
                if (!ReferenceEquals(other, target)) other.IsRenaming = false;
            target.IsRenaming = true;
        }

        /// <summary>Yeniden adlandırmayı bitirir; boş ad eski adı korur.</summary>
        public void CommitRename(FrameObjectViewModel obj, string? newName)
        {
            obj.IsRenaming = false;
            string name = (newName ?? string.Empty).Trim();
            if (name.Length == 0 || name == obj.Name) return;
            obj.Name = name;
            MainViewModel.ScheduleSave();
        }

        [RelayCommand]
        public void DeleteObject(FrameObjectViewModel? obj)
        {
            var target = obj ?? SelectedObject;
            if (CurrentNode == null || target == null) return;

            string name = target.Name;
            CurrentNode.RemoveObject(target);

            if (SelectedObject == target)
            {
                // Unity gibi: silinen seçimin yerine başka nesne seçilmez (Denetçi düğüme döner).
                SelectedObject = null;
            }

            MainViewModel.AppendLog(string.Format(RowlEngine.Editor.Services.Strings.EditorStrings.T("Hierarchy.Log.Deleted"), name, CurrentNode.Id));
            MainViewModel.ScheduleSave();
        }

        [RelayCommand]
        public void DuplicateObject(FrameObjectViewModel? obj)
        {
            var target = obj ?? SelectedObject;
            if (CurrentNode == null || target == null) return;

            var copy = CurrentNode.DuplicateObject(target);
            SelectedObject = copy;

            MainViewModel.AppendLog(string.Format(RowlEngine.Editor.Services.Strings.EditorStrings.T("Hierarchy.Log.Duplicated"), target.Name, CurrentNode.Id));
            MainViewModel.ScheduleSave();
        }

        [RelayCommand]
        public void MoveObjectUp(FrameObjectViewModel? obj)
        {
            var target = obj ?? SelectedObject;
            if (CurrentNode == null || target == null) return;
            CurrentNode.MoveObjectUp(target);
            MainViewModel.ScheduleSave();
        }

        [RelayCommand]
        public void MoveObjectDown(FrameObjectViewModel? obj)
        {
            var target = obj ?? SelectedObject;
            if (CurrentNode == null || target == null) return;
            CurrentNode.MoveObjectDown(target);
            MainViewModel.ScheduleSave();
        }

        [RelayCommand]
        public void BatchDeleteSelectedObjects()
        {
            if (CurrentNode == null) return;
            var targets = SelectedObjects.Count > 0 ? SelectedObjects.ToList() : (SelectedObject != null ? new System.Collections.Generic.List<FrameObjectViewModel> { SelectedObject } : new System.Collections.Generic.List<FrameObjectViewModel>());
            if (targets.Count == 0) return;

            var removedWithIndex = targets
                .Select(obj => (Obj: obj, Index: CurrentNode.Objects.IndexOf(obj)))
                .Where(pair => pair.Index >= 0)
                .ToList();
            int count = EditorBatchOperationService.BatchDeleteObjects(targets, CurrentNode);
            if (count > 0)
            {
                UndoRedoService.Instance.RecordAction(new ObjectDeleteAction(CurrentNode, removedWithIndex));
            }
            SelectedObjects.Clear();
            SelectedObject = null;
            MainViewModel.AppendLog(string.Format(RowlEngine.Editor.Services.Strings.EditorStrings.T("Hierarchy.Log.BatchDeleted"), count, CurrentNode.Id));
            MainViewModel.ScheduleSave();
        }

        [RelayCommand]
        public void BatchDuplicateSelectedObjects()
        {
            if (CurrentNode == null) return;
            var targets = SelectedObjects.Count > 0 ? SelectedObjects.ToList() : (SelectedObject != null ? new System.Collections.Generic.List<FrameObjectViewModel> { SelectedObject } : new System.Collections.Generic.List<FrameObjectViewModel>());
            if (targets.Count == 0) return;

            var copies = EditorBatchOperationService.BatchDuplicateObjects(targets, CurrentNode);
            if (copies.Count > 0)
            {
                UndoRedoService.Instance.RecordAction(new ObjectDuplicateAction(CurrentNode,
                    copies.Select(copy => (Obj: copy, Index: CurrentNode.Objects.IndexOf(copy)))));
            }
            SelectedObjects.Clear();
            foreach (var copy in copies) SelectedObjects.Add(copy);
            SelectedObject = copies.LastOrDefault();
            MainViewModel.AppendLog(string.Format(RowlEngine.Editor.Services.Strings.EditorStrings.T("Hierarchy.Log.BatchDuplicated"), copies.Count, CurrentNode.Id));
            MainViewModel.ScheduleSave();
        }

        [RelayCommand]
        public void BatchToggleActiveSelectedObjects()
        {
            var targets = SelectedObjects.Count > 0 ? SelectedObjects.ToList() : (SelectedObject != null ? new System.Collections.Generic.List<FrameObjectViewModel> { SelectedObject } : new System.Collections.Generic.List<FrameObjectViewModel>());
            if (targets.Count == 0) return;

            int count = EditorBatchOperationService.BatchToggleActiveObjects(targets);
            if (count > 0)
            {
                UndoRedoService.Instance.RecordAction(new ObjectToggleAction(targets));
            }
            MainViewModel.AppendLog(string.Format(RowlEngine.Editor.Services.Strings.EditorStrings.T("Hierarchy.Log.BatchToggled"), count));
            MainViewModel.ScheduleSave();
        }

        // Event Handling

        private void OnMainViewModelPropertyChanged(object? sender, PropertyChangedEventArgs e)
        {
            if (e.PropertyName == nameof(MainWindowViewModel.SelectedNode))
            {
                IsCreateObjectMenuOpen = false;
                SelectedObjects.Clear();

                UnsubscribeCurrentNode();

                _observedNode = CurrentNode;
                if (_observedNode != null)
                {
                    _observedNode.PropertyChanged += OnCurrentNodePropertyChanged;
                    _observedObjects = _observedNode.Objects;
                    _observedObjects.CollectionChanged += OnCurrentNodeObjectsChanged;
                }

                OnPropertyChanged(nameof(CurrentNode));
                OnPropertyChanged(nameof(CurrentNodeTitle));
                OnPropertyChanged(nameof(CurrentNodeId));
                OnPropertyChanged(nameof(HasCurrentNode));
                OnPropertyChanged(nameof(HasObjects));
                OnPropertyChanged(nameof(IsCurrentNodeEmpty));

                RebuildFilteredObjects();

                // Unity gibi: düğüm (sahne) değişince nesne seçili gelmez; Denetçi sahnenin
                // tamamını gösterir, hiyerarşide nesneye tıklanınca yalnız o nesneye daralır.
                SelectedObject = null;
            }
        }

        private void OnCurrentNodePropertyChanged(object? sender, PropertyChangedEventArgs e)
        {
            if (e.PropertyName == nameof(NodeViewModel.Title))
            {
                OnPropertyChanged(nameof(CurrentNodeTitle));
            }
            else if (e.PropertyName == nameof(NodeViewModel.Id))
            {
                OnPropertyChanged(nameof(CurrentNodeId));
            }
            else if (e.PropertyName == nameof(NodeViewModel.Objects))
            {
                OnPropertyChanged(nameof(HasObjects));
                OnPropertyChanged(nameof(IsCurrentNodeEmpty));
            }
        }

        private void OnCurrentNodeObjectsChanged(object? sender, NotifyCollectionChangedEventArgs e)
        {
            OnPropertyChanged(nameof(HasObjects));
            OnPropertyChanged(nameof(IsCurrentNodeEmpty));
            RebuildFilteredObjects();
        }

        private void UnsubscribeCurrentNode()
        {
            if (_observedNode != null)
            {
                _observedNode.PropertyChanged -= OnCurrentNodePropertyChanged;
            }

            if (_observedObjects != null)
            {
                _observedObjects.CollectionChanged -= OnCurrentNodeObjectsChanged;
                _observedObjects = null;
            }
        }
    }
}
