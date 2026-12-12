using System;
using System.Collections.Generic;
using Avalonia.Controls;

namespace EditorDockSpike.Panels;

/// <summary>Panelin ilk açılışta duracağı bölge. Kullanıcı sonra istediği yere taşır.</summary>
public enum DockSlot { Left, Center, Right, Bottom }

/// <summary>
/// Bir panelin tüm tanımı. Dock katmanı yalnız bunu görür; hiçbir panelin adını bilmez.
/// <paramref name="Id"/> kayıtlı düzende saklanır (çevrilmez), <paramref name="Title"/> görünen addır.
/// </summary>
public sealed record PanelDescriptor(string Id, string Title, string Icon, Func<Control> CreateView, DockSlot Slot);

/// <summary>Panel kayıt defteri. Yeni panel = <see cref="Register"/> ile tek satır.</summary>
public sealed class PanelRegistry
{
    private readonly List<PanelDescriptor> _ordered = new();
    private readonly Dictionary<string, PanelDescriptor> _byId = new(StringComparer.Ordinal);

    public IReadOnlyList<PanelDescriptor> All => _ordered;

    public PanelRegistry Register(PanelDescriptor panel)
    {
        if (!_byId.TryAdd(panel.Id, panel))
            throw new InvalidOperationException($"Panel kimliği iki kez kaydedildi: {panel.Id}");
        _ordered.Add(panel);
        return this;
    }

    public bool TryGet(string? id, out PanelDescriptor panel)
    {
        if (id is not null && _byId.TryGetValue(id, out var p)) { panel = p; return true; }
        panel = null!;
        return false;
    }
}
