using System;
using System.Collections.ObjectModel;
using CommunityToolkit.Mvvm.ComponentModel;
using CommunityToolkit.Mvvm.Input;
using RowlEngine.Editor.Services;

namespace RowlEngine.Editor.ViewModels;

public sealed partial class SaveSlotEntry : ObservableObject
{
    public int Index { get; }
    [ObservableProperty] private bool _isOccupied;
    public string Label => $"Slot {Index + 1}";
    public string State => IsOccupied ? RowlEngine.Editor.Services.Strings.EditorStrings.T("Slot.State.Occupied") : RowlEngine.Editor.Services.Strings.EditorStrings.T("Slot.State.Empty");
    public SaveSlotEntry(int index, bool isOccupied) { Index = index; IsOccupied = isOccupied; }
}

/// <summary>Project-local runtime save slots exposed by the embedded player.</summary>
public sealed partial class SaveSlotsViewModel : ViewModelBase
{
    private readonly MainWindowViewModel _main;
    public ObservableCollection<SaveSlotEntry> Slots { get; } = new();
    public SaveSlotsViewModel(MainWindowViewModel main) { _main = main; Refresh(); }

    public void Refresh()
    {
        Slots.Clear();
        // Canonical slot indexes are 0..99; never query beyond MaxSaveSlotIndex.
        var count = Math.Clamp(_main.ProjectRuntimeSettings.SaveSlotCount, 1,
            ProjectRuntimeSettings.MaxSaveSlotCount);
        for (int index = 0; index < count; index++)
            Slots.Add(new SaveSlotEntry(index, _main.EngineHost.HasSaveSlot(index)));
    }

    [RelayCommand]
    private void Save(SaveSlotEntry? slot)
    {
        if (slot is null) return;
        if (_main.EngineHost.SaveGameSlot(slot.Index)) { _main.AppendLog(string.Format(RowlEngine.Editor.Services.Strings.EditorStrings.T("Slot.Log.Saved"), slot.Index + 1)); Refresh(); }
        else { _main.AppendLog(SaveSlotFailureMessages.WithReason($"Oyun slotu {slot.Index + 1} kaydedilemedi", _main.EngineHost.LastResultCode) + "."); _main.CheckEngineDiagnostics(); }
    }

    [RelayCommand]
    private void Load(SaveSlotEntry? slot)
    {
        if (slot is null || !slot.IsOccupied) return;
        if (_main.EngineHost.LoadGameSlot(slot.Index)) { _main.SyncEditorToRuntimeNode(); _main.BacklogViewModel.Refresh(); _main.AppendLog(string.Format(RowlEngine.Editor.Services.Strings.EditorStrings.T("Slot.Log.Loaded"), slot.Index + 1)); }
        else { _main.AppendLog(SaveSlotFailureMessages.WithReason(string.Format(RowlEngine.Editor.Services.Strings.EditorStrings.T("Slot.Log.LoadFailed"), slot.Index + 1), _main.EngineHost.LastResultCode) + RowlEngine.Editor.Services.Strings.EditorStrings.T("Slot.Log.SceneKept")); _main.CheckEngineDiagnostics(); }
    }

    [RelayCommand]
    private async System.Threading.Tasks.Task DeleteAsync(SaveSlotEntry? slot)
    {
        if (slot is null || !slot.IsOccupied || !await _main.ConfirmDeleteSaveSlotAsync(slot.Index)) return;
        if (_main.EngineHost.DeleteSaveSlot(slot.Index)) { _main.AppendLog(string.Format(RowlEngine.Editor.Services.Strings.EditorStrings.T("Slot.Log.Deleted"), slot.Index + 1)); Refresh(); }
        else { _main.AppendLog(string.Format(RowlEngine.Editor.Services.Strings.EditorStrings.T("Slot.Log.DeleteFailed"), slot.Index + 1)); _main.CheckEngineDiagnostics(); }
    }
}
