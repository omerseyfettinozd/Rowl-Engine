# Scripts

Where the ready parts are not enough, you write your own rule: a mini game, a calculation, a sound in the middle of a line. Most games do not need a script.

## Blocks

The {{Panel.Code}} panel opens with blocks. Each block is a sentence; you write in its blanks or choose from the list. {{Block.Add}} adds a new block, and you move it by dragging. A block with an empty place is not saved and says what is missing.

The {{Block.ShowCode}} button shows the same script in the Luau language. Both are the same text: what you do in one appears in the other.

## When it runs

- In a scene: open the script and click {{Code.UseHere}}.
- In every scene: click {{Code.Everywhere}}. It runs before the scene's own scripts.

```lua
-- Runs when the scene is entered.
function on_enter()
  if rowl.var_get("money") >= 3 then
    rowl.play("audio/coin.ogg")
  end
end

-- Runs on every line.
function on_line(line)
  if line == 2 then
    rowl.set("Lamp", "sprite.opacity", 0, 1.5) -- fades out in 1.5 seconds
  end
end

-- Runs when the player chooses.
function on_choice(option)
  rowl.var_change("choices", "push", option)
end
```

Values created by a function do not stay between calls. Put what you want to keep into a variable.

## Dice

`math.random(1, 6)` rolls a die. When a save is loaded or when you go back, the same number comes; the player cannot get another number by loading again.

## What they cannot do

- They cannot jump to another scene. Change a variable and choose the path with a condition. That way, the flow and the bot see all paths.
- They have no files, internet, or clock.
- A call takes at most 5 milliseconds. A call that gives an error or takes too long changes nothing and is reported as a problem.

All functions: [Script functions](ref-scripts.md).
