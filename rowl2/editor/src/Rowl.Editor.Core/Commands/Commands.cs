// SPDX-License-Identifier: FSL-1.1-MIT
using System.Text.Json.Nodes;

namespace Rowl.Editor.Core.Commands;

/// <summary>The only way to change a project.</summary>
public interface ICommandBus
{
    /// <summary>Done, written to the disk and told to everybody when this is over.</summary>
    /// <exception cref="Bridge.BridgeException">It was refused; nothing has changed.</exception>
    Task DispatchAsync(IEditorCommand command);

    Task UndoAsync();

    Task RedoAsync();
}

/// <summary>Something an author does. It runs on the thread of the engine.</summary>
public interface IEditorCommand
{
    void Run(IProjectWriter project);
}

/// <param name="Made">The ids of what is new.</param>
/// <param name="Assets">The names of files that were taken in, in the order of the commands.</param>
public sealed record CommandAnswer(IReadOnlyList<string> Made, IReadOnlyList<string> Assets);

/// <summary>What a command can do to a project. The engine keeps the way back.</summary>
public interface IProjectWriter
{
    void Set(string id, string path, string? json, bool join);

    /// <summary>Everything else that the engine can do, such as <c>{"do": "link", …}</c>.</summary>
    /// <exception cref="Bridge.BridgeException">It was refused; nothing has changed.</exception>
    CommandAnswer Run(JsonObject command);

    /// <summary>What is written there now; null if there is nothing.</summary>
    JsonNode? Written(string target);
}

/// <summary>Something that the engine does as it is told, such as <c>{"do": "add_scene", "title": "Garden"}</c>.</summary>
public sealed record EngineCommand(JsonObject Command) : IEditorCommand
{
    /// <summary>The ids of what is new, once it is done.</summary>
    public IReadOnlyList<string> Made { get; private set; } = [];

    /// <summary>The names of files that were taken in, once it is done.</summary>
    public IReadOnlyList<string> Assets { get; private set; } = [];

    public void Run(IProjectWriter project) => (Made, Assets) = project.Run(Command);
}

/// <summary>Changes one value.</summary>
/// <param name="Id">What the path starts at: a scene, an object, a component.</param>
/// <param name="Path">Such as <c>/data/lines/0/text</c>.</param>
/// <param name="Json">The new value; null takes it away.</param>
/// <param name="Join">One step with the change before, if that was the same value: the next letter.</param>
public sealed record SetFieldCommand(string Id, string Path, string? Json, bool Join = false) : IEditorCommand
{
    public void Run(IProjectWriter project) => project.Set(Id, Path, Json, Join);
}
