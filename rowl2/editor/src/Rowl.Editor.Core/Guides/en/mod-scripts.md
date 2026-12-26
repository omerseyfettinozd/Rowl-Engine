# Script in a mod

Your mod can have scripts in two places:

- In the {{Schema.Script}} components in its own scenes.
- In a single file that runs in every scene of the game. It is selected in the {{Panel.Export}} panel under {{Export.Mod.More}}.

```lua
function on_enter()
  if rowl.scene == "Town" and not rowl.var_get("night_opened") then
    rowl.set("Sky", "sprite.tint", "#334466", 2)
  end
end
```

## Limits

- Each mod's scripts run in a separate engine. One mod cannot see the functions of another; they communicate through variables.
- A script can call its own files, the files of the mods it lists in `depends`, and the game's files.
- Ask for permission to write to variables that are not deleted in a new game: {{Export.Mod.Persistent}}. The player sees this.
- They have no files, internet, or clock; a call takes at most 5 milliseconds.
- A mod with a script is not installed on iPhone and iPad. Only a mod that brings scenes, images, and translations works everywhere.

## Avoiding conflicts

Add your mod's name to the name of your variables: `night_opened`. If the game has a variable with the same name, yours is not used and you are warned.

## Trying it

Play the mod project with {{key:play}}. To try it in the game on the computer: `game --mod "Night-1.0.0.rowlmod"`.
