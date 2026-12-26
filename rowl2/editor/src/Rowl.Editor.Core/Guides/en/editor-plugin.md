# Editor plugin

A plugin adds panels and commands to the editor. It does not go inside your game and only runs on the computer.

## Using

From the {{Settings.Plugins}} page in {{App.Settings}}, add the `.rowlplugin` file and reopen the editor.

> A plugin can do everything the editor can do on your computer. Only add it if you trust its maker.

## Writing

It is a .NET 10 library. The `Rowl` property must point to the folder where the editor is installed:

```xml
<Project Sdk="Microsoft.NET.Sdk">
  <PropertyGroup>
    <TargetFramework>net10.0</TargetFramework>
    <EnableDynamicLoading>true</EnableDynamicLoading>
  </PropertyGroup>
  <ItemGroup>
    <PackageReference Include="Avalonia" Version="12.2.2" ExcludeAssets="runtime" />
    <Reference Include="$(Rowl)/Rowl.Editor.UI.dll;$(Rowl)/Rowl.Editor.Core.dll;$(Rowl)/Rowl.Bridge.dll" Private="false" />
    <None Include="plugin.rowl.json" CopyToOutputDirectory="PreserveNewest" />
  </ItemGroup>
</Project>
```

`plugin.rowl.json`:

| Field | What |
|---|---|
| `id` | Like `ada.word-counter`; never changes |
| `version` | Like `1.0.0` |
| `editor` | The interface version it needs, like `^1.0` |
| `file` | The `.dll` file of the code |
| `class` | Which `IEditorPlugin` to use if there are several |
| `name`, `about` | One text or per language: `{"en": "…", "tr": "…"}` |
| `author` | Optional |

The class that carries the `IEditorPlugin` interface calls `AddPanel` and `AddCommand` in `Start`. A panel gets `IEditorServices`: it reads the project with `Project` and changes it with `Commands.DispatchAsync`. Every change made this way can be undone.

## Trying and distributing

- Try: `rowl-editor --plugin bin/Debug/net10.0`
- Distribute: zip the output folder and make its name end with `.rowlplugin`.

A plugin that errors is stopped; the editor continues. A plugin that breaks the editor's startup is off at the next startup; `rowl-editor --no-plugins` starts none of them.

A working example: `editor/plugins/WordCount` in the engine source.
