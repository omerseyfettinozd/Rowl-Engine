# Making a mod

A mod is a single `.rowlmod` file added to a game or changing something in it. It is made with the same editor.

## Starting

- For your own game: choose **Make a mod or additional package** in the project menu on the main screen.
- For another person's game: choose **Make a mod of another game** and select the `game.rowlpkg` file in the game's folder.

A working copy of the game opens. Change what you want: add a scene, change an image, make translations. All panels work as usual.

If the game's maker does not allow other people's mods, the mod cannot be started.

## Exporting

The **Export** panel shows the difference from the game. Only the differences go into the file; the game itself does not.

- **Identity** is like `ada.night`. Saves and other mods recognize it by this; do not change it after you give it to someone.
- **Version** has three numbers. Increase the first number for a change that would break saves or mods that depend on your mod.
- **Mods needed first** and **Mods that do not work with it** are written in the form `ada.common ^1.0, ada.extra`.

## How it merges

- Scenes, screens, characters, and files change as a whole. If two mods change the same scene, the last one in order is used.
- Variables, translations, achievements, items, chats, gallery, music room, and endings are added one by one; they do not delete each other.
- The game's general settings do not change: first scene, resolution.
- You cannot delete from the game. Change the route to the scene you want to remove.

> Instead of rewriting a scene of the game that changes a lot, add a new scene that branches off from it. Your mod breaks less often when the game is updated.

## Add-on package

A mod you export for your own game with your own key is an add-on package: it opens without asking the player. The story can ask whether it is enabled: `has(installed_mods, "ada.night")`.

Rowl does not check who bought the package; selling is your store's job.

## Stability

Everything mods rely on is on the [Script functions](ref-scripts.md), [Components](ref-components.md), and [Screen parts](ref-screens.md) pages. These pages are generated from the engine itself. Do not rely on anything not written here; it may not be in the next version.

A working example: `samples/signal` in the engine source.
