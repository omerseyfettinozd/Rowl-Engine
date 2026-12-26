# Writing

The {{Panel.Script}} panel is the text of the open scene. Each line is a screen for the player to read.

- Enter opens a new line.
- Click the place at the start of a line and pick who is speaking. If no one is picked, it is narration.
- Type `/` in a line: the speaker, expression, message, {{Script.Choice}}, {{Script.Exit}}, and a new scene all come from the same list. If you type a name that is not in the list, it becomes a new character.
- Press {{key:move-up}} and {{key:move-down}} to move the line, and {{key:duplicate}} to duplicate it.

## Choice

{{Script.Choice}} comes at the end of the scene. The place next to each option shows where it goes; if you type a new name there, its scene opens by itself. With {{Script.AddCondition}} in the option menu, the option is shown only when a condition is true.

When you open the choice box in the {{Panel.Inspector}} panel, these are there too:

- **Time.** If it is above zero, the player has limited time. For each option, you choose what happens when time runs out: that option is picked, there is a hidden path only for the player who is late, or nothing happens. The player can extend the time or turn it off if they want; plan the game with that in mind.
- **Locked option.** An option whose condition is not met is hidden or shown locked. If it is locked, you can write a hint beside it.

## Decorating text

You can make the selected text {{Script.Bold}} or {{Script.Italic}}, and you can add tags: `<color=#ff8800>orange</color>`, `<wave>…</wave>`, `<pause=0.5>`. All tags: [Text tags](ref-tags.md).

## Variables in text

If you write `{money}`, the value of the variable shows in the game. Use `{{` to write a curly brace.

Text that changes with a number: `{ $money -> [0] I have no money. *[other] I have {$money}. }` The starred one is used when none of the others matches, and it must always be there.
