// SPDX-License-Identifier: FSL-1.1-MIT
using Avalonia;
using Avalonia.Controls;
using Rowl.Editor.UI.Plugins;

namespace Misbehaving;

public sealed class AtStart : IEditorPlugin
{
    public void Start(IPluginHost host)
    {
        ArgumentNullException.ThrowIfNull(host);
        host.AddPanel("never", () => "Never", "", _ => new Panel());
        throw new InvalidOperationException("not today");
    }
}

public sealed class InPanel : IEditorPlugin
{
    public void Start(IPluginHost host)
    {
        ArgumentNullException.ThrowIfNull(host);
        host.AddPanel("bad", () => throw new InvalidOperationException("no title"), "", _ => throw new InvalidOperationException("no panel"));
        host.AddCommand("bad", () => "Bad", "Ctrl+Z|Ctrl+Alt+Shift+B", _ => throw new InvalidOperationException("no command"));
        host.AddCommand("late", () => "Late", "", async _ =>
        {
            await Task.Yield();
            throw new InvalidOperationException("too late");
        });
    }
}

public sealed class WhenUsed : IEditorPlugin
{
    public void Start(IPluginHost host)
    {
        ArgumentNullException.ThrowIfNull(host);
        host.AddPanel("click", () => "Click", "", _ =>
        {
            var button = new Button { Content = "Break" };
            button.Click += (_, _) => throw new InvalidOperationException("clicked");
            return button;
        });
        host.AddPanel("size", () => "Size", "", _ => new NoSize());
        host.AddCommand("fine", () => "Fine", "", _ =>
        {
            host.Tell("fine");
            return Task.CompletedTask;
        });
    }

    private sealed class NoSize : Control
    {
        protected override Size MeasureOverride(Size availableSize) => throw new InvalidOperationException("no size");
    }
}
