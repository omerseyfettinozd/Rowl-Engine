# Files

A project is an ordinary folder; its files are text and can also be opened by hand. At the start of each file are its format and version: `"format": "rowl.scene/1"`. Older versions are updated when opened, and unrecognized fields are not deleted.

| Format | What | Version |
|---|---|---|
| `rowl.achievements` | Achievements: `extras/achievements.json` | 1 |
| `rowl.chapter` | A chapter's name, order, first scene: `chapters/<chapter>/chapter.json` | 1 |
| `rowl.character` | A character's name, layers, expressions: `characters/<name>.character.json` | 1 |
| `rowl.chats` | Chats on the phone: `extras/chats.json` | 1 |
| `rowl.component-schema` | The fields of a component: `schemas/<type>.json` | 1 |
| `rowl.editor-layout` | Flow positions and notes; not included in the game: `.rowl-editor/layout.json` | 1 |
| `rowl.endings` | Collected endings: `extras/endings.json` | 1 |
| `rowl.gallery` | Gallery: `extras/gallery.json` | 1 |
| `rowl.items` | Items: `extras/items.json` | 1 |
| `rowl.locale` | A language's translations and menu words: `locales/<language>.json` | 1 |
| `rowl.music-room` | Music room: `extras/music-room.json` | 1 |
| `rowl.player-profile` | The player's settings and unlocked extras; not in the project, on the player's device | 1 |
| `rowl.project` | The game's name, version, languages, resolution, first scene: `project.rowl.json` | 1 |
| `rowl.redirects` | Where to go in place of moved or deleted scenes: `redirects.json` | 1 |
| `rowl.save` | A save; not in the project, on the player's device | 1 |
| `rowl.scene` | A scene's objects and paths: `chapters/<chapter>/<name>.scene.json` | 1 |
| `rowl.screen` | A screen: `ui/<name>.screen.json` | 1 |
| `rowl.style` | A dialogue style: `styles/<name>.style.json` | 1 |
| `rowl.theme` | The common look of screens: `ui/theme.json` | 1 |
| `rowl.variables` | Variables: `variables.json` | 1 |

## The manifest of a mod

The mod's declaration is the `mod.rowl.json` file; the **Export** panel writes it for you.

```json
{
  "id": "ada.night",
  "version": "1.0.0",
  "rowl_api": "^1",
  "game": "<game ID>",
  "name": { "tr": "Gece", "en": "Night" },
  "about": { "tr": "Yeni bir yol ve yeni bir son." },
  "author": "Ada",
  "depends": [{ "id": "ada.common", "version": "^1" }],
  "conflicts": [{ "id": "another.night", "version": "*" }],
  "load_after": ["zeyn.theme"],
  "permissions": ["persistent_vars"],
  "script": "scripts/night.luau",
  "plugin": "plugins/morse.wasm"
}
```

`script` and `plugin` are files under `assets/`. If `game` is not written, the mod fits every game. Mods in `depends` load first; `load_after` and `load_before` set the order only if that mod exists.

### Permissions

| Written as | What |
|---|---|
| `persistent_vars` | Writing to variables that are not deleted in a new game. It is told to the player when the mod is added. |
