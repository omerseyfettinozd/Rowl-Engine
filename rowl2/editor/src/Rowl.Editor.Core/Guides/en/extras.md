# Extras

Things the player earns and keeps. All of them are kept with the player, not in a save: they stay even if a save is deleted and even if a new game is started. The buttons appear only if the game has something like this.

| Panel | What | If you do not write a condition |
|---|---|---|
| {{Panel.Achievements}} | A card is shown when the condition is met | It is never earned; a condition or a counted thing is needed |
| {{Panel.Gallery}} | Pictures to look at again | The picture opens when it is seen in the story |
| {{Panel.MusicRoom}} | Music to listen to again | The track opens when it is heard in the story |
| {{Panel.Endings}} | Endings collected | An ending opens when you reach its scene |

The plus button in the Gallery, music room, and endings panels suggests what is in the story and is not yet added.

## Achievement

Write a condition or count something. The counted thing is a value such as `money` or `#endings`; when its target is reached, the achievement is earned and the player sees how much is left. The name of a hidden achievement is not shown until it is earned.

## Choosing a chapter

In the {{Panel.Scenes}} panel, click a chapter and check the {{Extra.Selectable}} box. When the player reaches that chapter once, they can watch it again from the list or start a new game from there. You set the variables for a game that starts there in the same place, for example `money = 5`.

Watching again does not change the player's current game.
