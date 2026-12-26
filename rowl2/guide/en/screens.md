# Screens and styles

Every screen the player sees is yours: the title, pause, saves, settings, and dialogue box. If you do not touch a screen, it works in its ready form.

## Style: the look of the box

If you only want to change the color, font, and position of the dialogue box and the options, **Styles** is enough. Start from a ready look, then click **Use in the whole game** or **Use in this scene**.

## Changing a screen

1. In the **Screens** panel, select the screen and click **Start changing it**. A copy of the screen is added to your project.
2. Drag the parts, put them in order, and add new ones. Set the look in the **Inspector** panel.
3. Use **States** to see the screen in another state: when there is no save, and when an option is locked.
4. If you do not like it, click **Go back to the ready one** in the menu.

If you say **Take it out of the game**, that screen never appears in the game. With **New screen** you make your own screen, and you open it by giving a button the **Opens another screen** job.

## Showing a value in text

If you write `{var_money}` in text on the screen, the value of the variable is shown: `var_` comes before the name of the variable. `{word_start}` is a ready word in the player's language.

The **Meter** part shows a value with a bar: love, health, and time left.

## The keys of the game

The player can change the keys on the **Keys** screen. To choose the first keys yourself, write them into `settings` in `project.rowl.json`: `"key_history": "KeyL F1"` for the keyboard, `"pad_history": "GamepadSelect"` for the controller. The tasks are `advance`, `back`, `skip_held`, `skip`, `auto`, `history`, `bag`, `pause`, `quick_save`, `quick_load`, and `fullscreen`. An empty text leaves a task without a key.

## Make it fit on every screen

Try the screen in the **Game** panel in phone, tablet, and wide screen sizes. If you give sizes as percentages instead of pixels, it fits every device. The player can make the text twice as big; do not give boxes a fixed height.

All parts and jobs: [Screen parts](ref-screens.md).
