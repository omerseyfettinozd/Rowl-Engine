using System;
using System.Collections.Generic;
using Avalonia.Controls;
using Avalonia.Controls.Presenters;
using Avalonia.VisualTree;

namespace EditorDockSpike.Docking;

/// <summary>
/// Optional per-panel-id view cache, enabled with --view-cache. The Tool data
/// template in MainWindow asks this cache for the view of a panel instead of
/// calling the panel factory on every realization, so a tab move (or a layout
/// reload) re-parents the very same Control instance instead of rebuilding the
/// whole subtree (TreeView, inspector form, node graph state).
///
/// A cached control can only be returned once it has no parent. Detaching
/// mirrors Dock.Controls.Recycling.ControlRecycling.TryDetachFromParent
/// (Dock 11.3.11.22): remove from a Panel, clear a ContentPresenter /
/// ContentControl / Decorator. If the current parent type is not one of those
/// (or the control stays attached), the cache falls back to a fresh factory
/// view and counts a fallback instead of throwing on the second parent.
/// When disabled, GetOrCreate is a plain factory call: identical to the
/// pre-existing behaviour, which is what makes the A/B measurement meaningful.
/// </summary>
public sealed class PanelViewCache
{
    private readonly Dictionary<string, Control> _byPanelId = new(StringComparer.Ordinal);

    public PanelViewCache(bool enabled) => Enabled = enabled;

    public bool Enabled { get; }

    /// <summary>Cache hits: a previously built Control instance was returned.</summary>
    public int Hits { get; private set; }

    /// <summary>Cache misses while enabled: factory ran and the result was stored.</summary>
    public int Misses { get; private set; }

    /// <summary>Cached instance could not be detached; a fresh uncached view was returned instead.</summary>
    public int Fallbacks { get; private set; }

    public int CachedViews => _byPanelId.Count;

    public Control GetOrCreate(string panelId, Func<Control> create)
    {
        if (!Enabled) return create();

        if (_byPanelId.TryGetValue(panelId, out var cached))
        {
            if (TryDetachFromParent(cached))
            {
                Hits++;
                return cached;
            }
            Fallbacks++;
            return create();
        }

        Misses++;
        var created = create();
        _byPanelId[panelId] = created;
        return created;
    }

    private static bool TryDetachFromParent(Control control)
    {
        object? parent = (object?)control.Parent ?? control.GetVisualParent();
        if (parent is null) return true;

        bool detached = parent switch
        {
            Panel panel => panel.Children.Remove(control),
            ContentPresenter presenter when presenter.Child == control => DetachFromPresenter(presenter),
            ContentControl contentControl when contentControl.Content == control => DetachFromContentControl(contentControl),
            Decorator decorator when decorator.Child == control => DetachFromDecorator(decorator),
            _ => false,
        };
        return detached && control.GetVisualParent() is null;
    }

    private static bool DetachFromPresenter(ContentPresenter presenter)
    {
        presenter.SetCurrentValue(ContentPresenter.ContentProperty, (object?)null);
        presenter.UpdateChild();
        return true;
    }

    private static bool DetachFromContentControl(ContentControl contentControl)
    {
        contentControl.Content = null;
        return true;
    }

    private static bool DetachFromDecorator(Decorator decorator)
    {
        decorator.Child = null;
        return true;
    }
}
