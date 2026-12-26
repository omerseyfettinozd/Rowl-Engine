# Text tags

Used in dialogues, options, and screen text. An open tag must be closed: `<b>bold</b>`. Tags can be nested. An incorrectly written tag does not stop the game; it appears as text and shows in the {{Panel.Issues}} panel.

| Tag | What it does | Value |
|---|---|---|
| `<b>…</b>` | Bold | |
| `<i>…</i>` | Italic | |
| `<u>…</u>` | Underlined | |
| `<color=#ff8800>…</color>` | Color | `#RRGGBB` |
| `<size=48>…</size>` | Text size | 1–512 |
| `<font=name>…</font>` | Another font | A font in the project |
| `<speed=0.5>…</speed>` | How fast the letters appear; 1 is normal, 2 is twice as fast | 0–100 |
| `<pause=0.8>` | Waits while writing | 0–60 seconds |
| `<br>` | New line | |
| `<shake intensity=2>…</shake>` | Letters shake | How much |
| `<wave speed=2 amplitude=4>…</wave>` | Letters wave | Speed and height |
| `<ruby=reading>…</ruby>` | Writes the reading above it | Text |
| `<link=name>…</link>` | Marks a place by name | Name |

`<pause>` and `<br>` do not close.

## Special marks

| Written | Shown |
|---|---|
| `{money}` | The value of the variable; `{var_money}` in the texts of screens |
| `{{` | `{` |
| `\<` | `<` |

A value entered by the player is not treated as a tag; a player who writes `<b>` in a name sees it as it is.
