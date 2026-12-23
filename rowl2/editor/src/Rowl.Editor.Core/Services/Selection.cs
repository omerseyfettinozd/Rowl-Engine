// SPDX-License-Identifier: FSL-1.1-MIT
namespace Rowl.Editor.Core.Services;

/// <summary>What all panels talk about.</summary>
public interface ISelectionService
{
    string? Scene { get; }

    string? Object { get; }

    void SelectScene(string? scene);

    void SelectObject(string? item);
}

public sealed class SelectionService(IEventBus events) : ISelectionService
{
    public string? Scene { get; private set; }

    public string? Object { get; private set; }

    public void SelectScene(string? scene)
    {
        if (scene != Scene)
        {
            (Scene, Object) = (scene, null);
            events.Publish(new SelectionChanged(Scene, Object));
        }
    }

    public void SelectObject(string? item)
    {
        if (item != Object)
        {
            Object = item;
            events.Publish(new SelectionChanged(Scene, Object));
        }
    }
}
