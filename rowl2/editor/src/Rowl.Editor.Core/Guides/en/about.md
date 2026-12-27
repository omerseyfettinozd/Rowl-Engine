# The texts of the reference pages

## ref-keys
To change them: {{App.Settings}} › {{Settings.Keys}}. This list shows the keys you chose. On Mac, ⌘ is used instead of Ctrl.

## ref-components
The parts that make an object in a scene. Each one's fields are written with the name shown in the inspector and the name in the file. From a script they are reached in the form `rowl.set("Object", "sprite.opacity", …)`: the component name without `rowl.`, a dot, the field.

## ref-scripts
Everything scripts can use. The language is Luau. How to start is on the [Scripts](scripts.md) page.

## ref-screens
The parts of a screen (`ui/<name>.screen.json`), what buttons can do, and the fields of a style. How to change a screen by hand is on the [Screens and styles](screens.md) page.

## ref-files
A project is an ordinary folder; its files are text and can also be opened by hand. At the start of each file are its format and version: `"format": "rowl.scene/1"`. Older versions are updated when opened, and unrecognized fields are not deleted.

## component.ambience
A continuing sound, like rain or a crowd. Several can play together; a new one with the same name takes the place of the old one, and one without a file silences it.

## component.animation
Moves an object over time. Position values are relative to the object's place in the scene.

## component.camera
Shifts, zooms, rotates, and shakes the scene.

## component.character
Shows a character and its expression. The character's images are in its own file.

## component.choice
The question asked to the player and its options. It appears when the scene's lines end.

## component.dialogue
Lines that are spoken. If messaging is chosen, the same lines appear on the phone.

## component.hotspot
Makes the object clickable: it takes you somewhere, gives an item, or asks for an item.

## component.music
The scene's music. One track plays at a time and continues between scenes.

## component.script
A Luau script tied to the scene: a file, or code written here.

## component.set_variables
Changes variables when the scene is entered.

## component.sound
A sound played once. A delay can be given.

## component.sprite
Shows an image; if you want, it plays frame by frame.

## component.transform
The object's place, size, rotation, whether it is in front or in back, and how it enters and leaves the scene.

## component.transition
The move from the previous scene to this one, a light flash, a color tint, and darkening at the edges.

## component.video
When the image of the object is a video: its sound, whether it loops or can be skipped, and what happens at its end.

## component.particles
Many small things in place of the object: rain, snow, dust, sparks or an image of your own.

## type.any
Any value; its type must be the same as the variable's.

## type.asset:audio
A sound in the project: `asset:audio/rain.ogg`

## type.asset:image
An image in the project: `asset:images/town.png` or a video: `asset:videos/opening.webm`

## type.asset:script
A script in the project: `asset:scripts/shop.luau`

## type.bool
`true` or `false`

## type.color
Color: `#RRGGBB`; two more digits at the end are opacity

## type.enum
One of the written values

## type.float
A number, can be fractional

## type.id
The ID given by the editor. Translations and saves find things with it; do not change it by hand

## type.int
Whole number

## type.list<struct>
Ordered list; the fields of each element are written below

## type.ref:character
The ID of a character

## type.ref:chat
The ID of a chat

## type.ref:item
The ID of an item

## type.ref:scene
The ID of a scene

## type.ref:style
The ID of a style

## type.ref:variable
The name of a variable

## type.string
Text

## type.struct
Fields that stand together; written below

## type.text
Text the player reads. It is translated; it takes tags and variables

## type.vec2
Two numbers, horizontal and vertical: `[960, 540]`

## script.call
Calls a function in the mod's WebAssembly plugin. The game's own scripts have no plugin. [WebAssembly plugin](mod-plugin.md)

## script.get
Reads a field of an object in the scene: `rowl.get("Lamp", "sprite.opacity")`

## script.on
Runs a function when a moment comes. In the event, `name` and `line` are present, and in a choice, `option` and `id`. Several functions can wait for the same moment.

## script.play
Plays a sound. If no channel is written, it is an effect: `rowl.play("audio/rain.ogg", { channel = "ambience", bed = "rain", seconds = 2 })`

## script.scene
The name of the current scene. It is not a function; it is read directly.

## script.set
Changes an object in the scene. If a duration is given, place, scale, rotation, opacity, color, and camera change slowly; other fields change immediately: `rowl.set("Door", "transform.position", { 400, 300 }, 1, "ease_out")`

## script.stop
Silences a channel or a single ambient sound by name: `rowl.stop("music", { seconds = 2 })`

## script.var_change
Changes a variable with an operation: `rowl.var_change("money", "add", 5)`. For a table, the last value is the name to write to.

## script.var_get
A variable's current value.

## script.var_set
Gives a new value to a variable. Its type must be the same as the variable's.

## script.has
Says whether a value is in a list or a table. Also used in conditions.

## handlers
If you write a function with one of these names in a script, it runs by itself when its moment comes.

## script.on_choice
When the player chooses. The option's order (starting at 1) and ID

## script.on_enter
When entering a scene. Which line you are on

## script.on_exit
When leaving a scene. Which line you are on

## script.on_line
At every line. The line's number, starting at 1

## moment.enter
When entering a scene

## moment.line
At every line

## moment.choice
When the player chooses

## moment.exit
When leaving a scene

## change.set
Gives a new value

## change.add
Adds

## change.sub
Subtracts

## change.toggle
Makes true false and false true; takes no value

## change.push
Adds to the end of the list

## change.remove
Removes the value from a list, the name from a table

## change.set_key
Gives a value to a name in a table

## sound.channel
Which channel it plays on

## sound.bed
The name of the ambient sound; a new one with the same name takes the place of the old one

## sound.filter
Filter: `telephone`, `underwater`, `cave`

## sound.gain
Sound level, 1 is normal

## sound.pitch
Pitch, 1 is normal

## sound.delay
How many seconds later it starts

## sound.seconds
Fade in or transition time, in seconds

## sound.slot
A new sound in the same slot cuts off the old one

## sound.loop
Whether it starts again when it ends

## variable.installed_mods
The IDs of the enabled mods and add-on packages. Read only

## luau
These functions of the language itself are available. `math.random` is the die stored with the save.

## part.box
Other parts are placed inside; it arranges them side by side or one under the other.

## part.row
A box that lines things up side by side

## part.text
Places with `{name}` written in them receive a value

## part.image
An image in the project

## part.button
Does something when pressed

## part.slider
Changes a setting or a screen value by dragging

## part.check
Turns a setting on or off

## part.meter
Shows a value with a bar; does not change it

## deeds
Written in the button's `do` field. The values next to it are in the `with` field; if `{name}` is written, the current value goes there.

## states
States for the `when` and `enabled` conditions of parts on the screen. The story's variables are also used with their names starting with `var_`.

## styles
The fields of a style (`styles/<name>.style.json`).

## file.achievements
Achievements: `extras/achievements.json`

## file.chapter
A chapter's name, order, first scene: `chapters/<chapter>/chapter.json`

## file.character
A character's name, layers, expressions: `characters/<name>.character.json`

## file.chats
Chats on the phone: `extras/chats.json`

## file.component-schema
The fields of a component: `schemas/<type>.json`

## file.editor-layout
Flow positions and notes; not included in the game: `.rowl-editor/layout.json`

## file.endings
Collected endings: `extras/endings.json`

## file.gallery
Gallery: `extras/gallery.json`

## file.items
Items: `extras/items.json`

## file.locale
A language's translations and menu words: `locales/<language>.json`

## file.music-room
Music room: `extras/music-room.json`

## file.player-profile
The player's settings and unlocked extras; not in the project, on the player's device

## file.project
The game's name, version, languages, resolution, first scene: `project.rowl.json`

## file.redirects
Where to go in place of moved or deleted scenes: `redirects.json`

## file.save
A save; not in the project, on the player's device

## file.scene
A scene's objects and paths: `chapters/<chapter>/<name>.scene.json`

## file.screen
A screen: `ui/<name>.screen.json`

## file.style
A dialogue style: `styles/<name>.style.json`

## file.theme
The common look of screens: `ui/theme.json`

## file.variables
Variables: `variables.json`

## manifest
The mod's declaration is the `mod.rowl.json` file; the {{Panel.Export}} panel writes it for you.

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

## permission.persistent_vars
Writing to variables that are not deleted in a new game. It is told to the player when the mod is added.
