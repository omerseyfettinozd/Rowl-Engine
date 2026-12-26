# Scenes and paths

A game is made of chapters, and chapters are made of scenes. When the place or the time changes, start a new scene; short scenes are easy to edit.

## Scenes panel

The {{Panel.Scenes}} panel lists all of them. The plus button adds a scene or a chapter, and you put them in order by dragging. Use {{Scenes.Start}} in a scene menu to set the first scene of the game.

## Flow

The {{Panel.Flow}} panel is the map of the story. A card is a scene, and a line is a path.

- Drag a line from a card and drop it on another card to join two scenes. If you drop it on an empty place, a new scene opens.
- A scene with no path coming into it is marked {{Flow.Unreached}}.
- Press {{key:group}} to draw a frame around the selected cards. You can also add a note; neither shows in the game.
- Use {{Flow.Keep}} to save the cards and use them again somewhere else.
- When you highlight a chapter, the others fade.

## How a scene ends

If the scene has a choice or a clickable area, the player follows the path they chose. If there is none, the scene exits are tried from top to bottom, and the first exit whose condition is met is taken; put the exit with no condition last. In a scene with no exit, the story ends.

> If all exits have conditions and none is met, the story is stuck there. The bot finds this during export and tells you.

## Chapter settings

When you click a chapter in the {{Panel.Scenes}} panel, its settings open in the {{Panel.Inspector}} panel. There you can let the player pick the chapter: [Extras](extras.md).
