// SPDX-License-Identifier: FSL-1.1-MIT
using Avalonia.Controls;
using Rowl.Editor.Core.Panels;

namespace Rowl.Editor.UI.Plugins;

/// <summary>
/// The class with which a plugin begins; it needs a public constructor without parameters. Everything
/// that is public here, and what <see cref="IEditorServices"/> leads to, stays as it is until the first
/// number of <see cref="Core.Services.PluginAbout.Api"/> grows.
/// </summary>
public interface IEditorPlugin
{
    /// <summary>Tells the editor what the plugin has, once and before there is a window.</summary>
    void Start(IPluginHost host);
}

/// <summary>What a plugin gets from the editor. Panels and commands can only be added in <see cref="IEditorPlugin.Start"/>.</summary>
public interface IPluginHost
{
    /// <summary>Where the files of the plugin are. An update brings another folder.</summary>
    string Folder { get; }

    /// <summary>A folder for what the plugin keeps; it is still there after an update.</summary>
    string Keeps { get; }

    /// <summary>A panel that can be anywhere, as those of the editor.</summary>
    /// <param name="id">Unique in the plugin, of the letters <c>a-z0-9_-</c>; layouts are saved with it.</param>
    /// <param name="title">Asked again when the language is another one.</param>
    /// <param name="icon">The name of an icon of the editor, such as <c>Puzzle</c>.</param>
    /// <param name="make">Makes it once for an open project. If it is <see cref="IDisposable"/>, that ends it.</param>
    void AddPanel(string id, Func<string> title, string icon, Func<IEditorServices, Control> make);

    /// <summary>Something that can be done while a project is open: from the list of commands and with keys.</summary>
    /// <param name="id">As for panels.</param>
    /// <param name="name">Asked again when the language is another one.</param>
    /// <param name="keys">Such as <c>Ctrl+Alt+W</c>, or nothing. Keys that the editor uses stay with it.</param>
    void AddCommand(string id, Func<string> name, string keys, Func<IEditorServices, Task> run);

    /// <summary>Shows people one line in the window.</summary>
    void Tell(string text);
}
