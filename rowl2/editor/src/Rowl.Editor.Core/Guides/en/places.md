# Clickable areas and items

The player can click somewhere in a scene, find something and carry it, and use it somewhere else. No code is needed.

## Clickable area

In the {{Panel.Scene}} panel, add a {{Scene.NewSpot}} with the plus button, move it into place, and set its size. In the inspector:

- **Name.** The player sees it when the mouse is over it; a screen reader also reads it.
- **Where it goes.** If you leave it empty, the scene's own exit is used.
- **Condition.** If it is not met, the area is hidden or looks locked and shows the hint.
- **Visibility.** When the mouse is over it, always, or never. Even an area that never shows itself can be revealed by the player from the settings.

If you want an image itself to be clickable, add the component directly to that image.

A scene can have both a choice and an area; the player goes by whichever one they use. If there is only an area, after the last line of the scene the player is expected to find a place.

## Item

Add your item to the {{Panel.Items}} panel: its name, its picture, what is told to the player, and the short name used in conditions. The first item also brings the `inventory` variable, which holds the bag.

The area settings for the item:

- **Found here.** When clicked, it goes into the bag. While the player carries it, the area is not visible.
- **Required item.** The player must take the item from the bag and bring it here. You can also let it be enough to carry it, or have it used up.
- **Scene continues.** Clicking it does not go to another scene; the player keeps searching.

In conditions: `has(inventory, "key")`.

## Bag

The bag button appears by itself if there is at least one item in the game. You can change the look of the bag and its button from the {{Panel.Screens}} panel.
