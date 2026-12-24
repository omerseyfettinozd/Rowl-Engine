// SPDX-License-Identifier: FSL-1.1-MIT
using Avalonia.Controls;
using Rowl.Editor.Core.Panels;

namespace Rowl.Editor.UI.Panels;

/// <summary>Which control shows which panel. Panels of plugins are added the same way.</summary>
public sealed class PanelViewRegistry
{
    private readonly Dictionary<string, Func<IPanelViewModel, Control>> makers = [];

    public void Add(string panel, Func<IPanelViewModel, Control> make) => makers.Add(panel, make);

    /// <summary>A panel nobody drew anything for is empty, not an error: its plugin may be old.</summary>
    internal Control Make(string panel, IPanelViewModel model) =>
        makers.TryGetValue(panel, out var make) ? make(model) : new Panel();
}

/// <summary>
/// The controls of the panels of one project. Each is made when it is first seen and then kept: where
/// one was scrolled to and what was written in it survive every change of the layout.
/// </summary>
public sealed class PanelViews(PanelViewRegistry registry, PanelSet panels)
{
    private readonly Dictionary<string, Control> made = [];

    public Control Get(string panel)
    {
        if (!made.TryGetValue(panel, out var view))
        {
            made[panel] = view = registry.Make(panel, panels.Get(panel));
        }
        return view;
    }
}
