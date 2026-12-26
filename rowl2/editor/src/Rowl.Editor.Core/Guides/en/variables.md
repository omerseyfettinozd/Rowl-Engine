# Variables and conditions

A variable is something the game remembers: how much money there is, whether the key was taken, and what the player's name is. It is added from the {{Panel.Variables}} panel.

## Type

| Type | Example |
|---|---|
| {{Value.bool}} | `door_open` |
| {{Value.int}} | `money` |
| {{Value.float}} | `love` |
| {{Value.string}} | `name` |
| List | `seen_places` |
| Table | `scores`, each name has its own value |

A variable name can have Latin letters, numbers, and underscores. A normal variable starts over in each new game; a {{Value.persistent}} variable is the same for all saves and is not deleted in a new game.

## Changing

- When a scene starts: add a {{Schema.SetVariables}} component to an object.
- When the player chooses something: change it in the scene you go to.
- At a specific line or with a calculation: [script](scripts.md).

## Condition

Options, exits, clickable areas, achievements, and screen parts take a condition. You build the condition like a sentence; the button next to it opens the text. As text:

| Written as | Meaning |
|---|---|
| `money >= 3` | at least three |
| `name == "Deniz"` | equal |
| `door_open` | if true |
| `not door_open` | if not true |
| `money >= 3 and door_open` | both |
| `money >= 3 or door_open` | at least one |
| `has(inventory, "key")` | is it in the list |
| `#seen_places >= 4` | how many |
| `(money + 2) * 3 > 20` | a calculation |

To ask if something is equal, use two equal signs. Not equal: `~=`.

A spelling mistake or a name that does not exist appears in the {{Panel.Issues}} panel.
