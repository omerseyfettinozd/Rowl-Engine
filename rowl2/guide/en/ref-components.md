# Components

The parts that make an object in a scene. Each one's fields are written with the name shown in the inspector and the name in the file. From a script they are reached in the form `rowl.set("Object", "sprite.opacity", …)`: the component name without `rowl.`, a dot, the field.

## Ambience

`rowl.ambience`: A continuing sound, like rain or a crowd. Several can play together; a new one with the same name takes the place of the old one, and one without a file silences it.

| Field | Written as | Type | Default |
|---|---|---|---|
| File | `track` | `asset:audio` |  |
| Name | `bed` | `string` |  |
| Change time | `duration` | `float` ≥ 0 | `1` |
| Volume | `gain` | `float` 0–1 | `1` |
| Filter | `dsp_filter` | `string` |  |

## Animation

`rowl.animation`: Moves an object over time. Position values are relative to the object's place in the scene.

| Field | Written as | Type | Default |
|---|---|---|---|
| Tracks | `tracks` | `list<struct>` |  |
| Tracks › What changes | `tracks[].channel` | `enum`: `x` (Place across), `y` (Place down), `scale` (Scale), `rotation` (Rotation), `opacity` (Opacity) | `y` |
| Tracks › Keyframes | `tracks[].keys` | `list<struct>` |  |
| Tracks › Keyframes › Time (seconds) | `tracks[].keys[].at` | `float` ≥ 0 | `0` |
| Tracks › Keyframes › Value | `tracks[].keys[].value` | `float` | `0` |
| Tracks › Keyframes › Curve | `tracks[].keys[].easing` | `string` | `linear` |
| Repeat | `repeat` | `enum`: `once` (Once), `again` (Again and again), `back_and_forth` (Back and forth) | `once` |
| Delay | `delay` | `float` ≥ 0 | `0` |
| Speed | `speed` | `float` ≥ 0 | `1` |

## Camera

`rowl.camera`: Shifts, zooms, rotates, and shakes the scene.

| Field | Written as | Type | Default |
|---|---|---|---|
| Position | `position` | `vec2` | `[0, 0]` |
| Zoom | `zoom` | `float` 0.1–10 | `1` |
| Rotation | `rotation` | `float` | `0` |
| Pan duration | `pan_duration` | `float` ≥ 0 | `0` |
| Zoom duration | `zoom_duration` | `float` ≥ 0 | `0` |
| Easing | `easing` | `string` | `ease_in_out` |
| Shake | `shake` | `struct` |  |
| Shake › Intensity | `shake.intensity` | `float` ≥ 0 | `0` |
| Shake › Duration | `shake.duration` | `float` ≥ 0 | `0` |
| Shake › Frequency | `shake.frequency` | `float` ≥ 0 | `25` |
| Shake › Damping | `shake.damping` | `float` ≥ 0 | `1` |
| Shake › Direction | `shake.direction` | `vec2` | `[1, 1]` |
| Shake › Heartbeat | `shake.beats` | `bool` | `false` |

## Character

`rowl.character`: Shows a character and its expression. The character's images are in its own file.

| Field | Written as | Type | Default |
|---|---|---|---|
| Character | `definition` | `ref:character` |  |
| Expression | `expression` | `string` | `neutral` |
| Visible | `visible` | `bool` | `true` |

## Choice

`rowl.choice`: The question asked to the player and its options. It appears when the scene's lines end.

| Field | Written as | Type | Default |
|---|---|---|---|
| Prompt | `prompt` | `text` |  |
| Prompt id | `prompt_content_id` | `id` |  |
| Options | `options` | `list<struct>` |  |
| Options › Id | `options[].id` | `id` |  |
| Options › Text id | `options[].content_id` | `id` |  |
| Options › Text | `options[].text` | `text` |  |
| Options › Leads to | `options[].to` | `ref:scene` |  |
| Options › Condition | `options[].when` | `string` |  |
| Options › Label | `options[].label` | `string` |  |
| Options › If not met | `options[].if_false` | `enum`: `default` (As in the project), `hidden` (Hidden), `locked` (Locked) | `default` |
| Options › Locked hint | `options[].locked_hint` | `text` |  |
| Options › Hint id | `options[].locked_hint_content_id` | `id` |  |
| Options › Always show | `options[].always` | `bool` | `false` |
| Options › When time is over | `options[].late` | `enum`: `no` (Nothing), `too` (This is chosen), `only` (Chosen only then, not shown) | `no` |
| Options › Sent as a message | `options[].sends` | `bool` | `true` |
| Time (seconds, 0 = no limit) | `seconds` | `float` 0–600 | `0` |
| Box style | `box_style` | `ref:style` |  |

## Dialogue

`rowl.dialogue`: Lines that are spoken. If messaging is chosen, the same lines appear on the phone.

| Field | Written as | Type | Default |
|---|---|---|---|
| Written on a phone in | `chat` | `ref:chat` |  |
| Speaker character | `speaker_character` | `ref:character` |  |
| Speaker | `speaker` | `string` |  |
| Lines | `lines` | `list<struct>` |  |
| Lines › Text id | `lines[].content_id` | `id` |  |
| Lines › Text | `lines[].text` | `text` |  |
| Lines › Who says this line | `lines[].speaker_character` | `ref:character` |  |
| Lines › Name shown for this line | `lines[].speaker` | `string` |  |
| Lines › Voice | `lines[].voice` | `asset:audio` |  |
| Lines › Expression | `lines[].expression` | `string` |  |
| Lines › Picture in the message | `lines[].picture` | `asset:image` |  |
| Letter by letter | `typewriter_enabled` | `bool` | `true` |
| Text speed | `text_speed` | `float` ≥ 0 | `30` |
| Typewriter sound | `typewriter_sound` | `asset:audio` |  |
| Voice blip | `voice_blip` | `struct` |  |
| Voice blip › Sound | `voice_blip.sound` | `asset:audio` |  |
| Voice blip › Pitch | `voice_blip.pitch` | `float` 0.25–4 | `1` |
| Voice blip › Variance | `voice_blip.variance` | `float` 0–0.5 | `0.08` |
| Voice blip › Letters per blip | `voice_blip.cadence` | `int` ≥ 1 | `1` |
| Voice blip › Skip punctuation | `voice_blip.skip_punctuation` | `bool` | `true` |
| Voice blip › Volume | `voice_blip.gain` | `float` 0–1 | `0.85` |
| Advance by itself | `auto_advance` | `bool` | `false` |
| Delay before advancing | `auto_advance_delay` | `float` ≥ 0 | `2` |
| Box style | `box_style` | `ref:style` |  |

## Clickable area

`rowl.hotspot`: Makes the object clickable: it takes you somewhere, gives an item, or asks for an item.

| Field | Written as | Type | Default |
|---|---|---|---|
| Name | `text` | `text` |  |
| Text id | `content_id` | `id` |  |
| Leads to | `to` | `ref:scene` |  |
| Condition | `when` | `string` |  |
| If the condition fails | `if_false` | `enum`: `hidden` (Hidden), `locked` (Locked) | `hidden` |
| Hint while locked | `locked_hint` | `text` |  |
| Id of the hint | `locked_hint_content_id` | `id` |  |
| Item needed | `item` | `ref:item` |  |
| Used without taking it out of the bag | `by_itself` | `bool` | `false` |
| The item is used up | `takes` | `bool` | `false` |
| Item found here | `gives` | `ref:item` |  |
| The scene goes on after it | `stays` | `bool` | `false` |
| When time is over | `late` | `enum`: `no` (Nothing), `too` (This is chosen), `only` (Chosen only then, not shown) | `no` |
| Its frame | `show` | `enum`: `pointed` (Seen when pointed at), `always` (Always seen), `never` (Never seen; players have to find it) | `pointed` |
| Frame color | `color` | `color` | `#38BDF8` |
| Corner radius | `radius` | `float` ≥ 0 | `12` |

## Music

`rowl.music`: The scene's music. One track plays at a time and continues between scenes.

| Field | Written as | Type | Default |
|---|---|---|---|
| Track | `track` | `asset:audio` |  |
| Transition | `transition` | `enum`: `default` (As in the project), `none` (None), `fade` (Fade), `crossfade` (Crossfade) | `default` |
| Duration | `duration` | `float` ≥ 0 | `0` |
| Loop | `loop` | `bool` | `true` |
| Volume | `gain` | `float` 0–1 | `1` |
| Filter | `dsp_filter` | `string` |  |

## Particles

`rowl.particles`: Many small things in place of the object: rain, snow, dust, sparks or an image of your own.

| Field | Written as | Type | Default |
|---|---|---|---|
| Kind | `kind` | `enum`: `rain`, `snow`, `dust`, `leaves`, `petals`, `sparks`, `smoke`, `fog`, `bubbles`, `stars`, `own` | `rain` |
| Amount | `amount` | `float` ≥ 0 | `1` |
| Speed | `speed` | `float` | `1` |
| Size | `size` | `float` ≥ 0 | `1` |
| Wind | `wind` | `vec2` | `[0, 0]` |
| Sway | `sway` | `float` ≥ 0 | `1` |
| Spin | `spin` | `float` | `1` |
| Where | `reach` | `enum`: `kind`, `within`, `from` | `kind` |
| Blend | `blend` | `enum`: `kind`, `normal`, `add` (Add), `multiply` | `kind` |

## Script

`rowl.script`: A Luau script tied to the scene: a file, or code written here.

| Field | Written as | Type | Default |
|---|---|---|---|
| File | `file` | `asset:script` |  |
| Code | `code` | `string` |  |
| On enter | `on_enter` | `string` |  |
| On each line | `on_line` | `string` |  |
| On exit | `on_exit` | `string` |  |

## Set variables

`rowl.set_variables`: Changes variables when the scene is entered.

| Field | Written as | Type | Default |
|---|---|---|---|
| Operations | `ops` | `list<struct>` |  |
| Operations › Variable | `ops[].var` | `ref:variable` |  |
| Operations › Operation | `ops[].op` | `enum`: `set` (Set), `add` (Add), `sub` (Subtract), `toggle` (Turn around), `push` (Push), `remove` (Take out of the list), `set_key` (Write at a key) | `set` |
| Operations › Key | `ops[].key` | `string` |  |
| Operations › Value | `ops[].value` | `any` |  |

## Sound

`rowl.sound`: A sound played once. A delay can be given.

| Field | Written as | Type | Default |
|---|---|---|---|
| Track | `track` | `asset:audio` |  |
| Delay | `delay` | `float` ≥ 0 | `0` |
| Channel | `channel` | `int` | `0` |
| Volume | `gain` | `float` 0–1 | `1` |

## Picture

`rowl.sprite`: Shows an image; if you want, it plays frame by frame.

| Field | Written as | Type | Default |
|---|---|---|---|
| Image | `image` | `asset:image` |  |
| Read aloud as | `about` | `text` |  |
| Id of the description | `about_content_id` | `id` |  |
| Fit | `fit` | `enum`: `cover` (Cover), `contain` (Contain), `stretch` (Stretch) | `cover` |
| Tint | `tint` | `color` | `#ffffff` |
| Opacity | `opacity` | `float` 0–1 | `1` |
| Parallax | `parallax` | `vec2` | `[1, 1]` |
| Picture sequence | `flipbook` | `struct` |  |
| Picture sequence › Columns | `flipbook.columns` | `int` ≥ 1 | `1` |
| Picture sequence › Rows | `flipbook.rows` | `int` ≥ 1 | `1` |
| Picture sequence › Number of pictures | `flipbook.count` | `int` ≥ 0 | `0` |
| Picture sequence › Pictures per second | `flipbook.fps` | `float` ≥ 0 | `12` |
| Picture sequence › Repeat | `flipbook.repeat` | `enum`: `once` (Once), `again` (Again and again), `back_and_forth` (Back and forth) | `again` |
| Picture sequence › First picture | `flipbook.start` | `int` ≥ 0 | `0` |

## Transform

`rowl.transform`: The object's place, size, rotation, whether it is in front or in back, and how it enters and leaves the scene.

| Field | Written as | Type | Default |
|---|---|---|---|
| Position | `position` | `vec2` | `[0, 0]` |
| Size | `size` | `vec2` | `[0, 0]` |
| Scale | `scale` | `float` | `1` |
| Rotation | `rotation` | `float` | `0` |
| Layer | `layer` | `int` | `0` |
| Entrance | `enter` | `struct` |  |
| Entrance › Effect | `enter.effect` | `enum`: `none` (None), `fade` (Fade), `dissolve` (Dissolve), `wipe` (Wipe), `iris` (Iris), `slide` (Slide), `push` (Push), `flash` (Flash), `uncover` (Uncover), `blocks` (Blocks), `shrink` (Shrink) | `none` |
| Entrance › Duration | `enter.duration` | `float` ≥ 0 | `0` |
| Entrance › Direction | `enter.direction` | `enum`: `left` (Left), `right` (Right), `up` (Up), `down` (Down) | `left` |
| Entrance › Curve | `enter.easing` | `string` | `linear` |
| Exit | `exit` | `struct` |  |
| Exit › Effect | `exit.effect` | `enum`: `none` (None), `fade` (Fade), `dissolve` (Dissolve), `wipe` (Wipe), `iris` (Iris), `slide` (Slide), `push` (Push), `flash` (Flash), `uncover` (Uncover), `blocks` (Blocks), `shrink` (Shrink) | `none` |
| Exit › Duration | `exit.duration` | `float` ≥ 0 | `0` |
| Exit › Direction | `exit.direction` | `enum`: `left` (Left), `right` (Right), `up` (Up), `down` (Down) | `left` |
| Exit › Curve | `exit.easing` | `string` | `linear` |

## Transition

`rowl.transition`: The move from the previous scene to this one, a light flash, a color tint, and darkening at the edges.

| Field | Written as | Type | Default |
|---|---|---|---|
| Effect | `effect` | `enum`: `fade` (Fade), `dissolve` (Dissolve), `wipe` (Wipe), `iris` (Iris), `slide` (Slide), `push` (Push), `flash` (Flash), `uncover` (Uncover), `blocks` (Blocks), `shrink` (Shrink) | `fade` |
| Duration | `duration` | `float` ≥ 0 | `1` |
| Direction | `direction` | `enum`: `left` (Left), `right` (Right), `up` (Up), `down` (Down) | `left` |
| Curve | `easing` | `string` | `linear` |
| Color | `color` | `color` | `#000000` |
| Flash | `flash` | `struct` |  |
| Flash › Color | `flash.color` | `color` | `#ffffff` |
| Flash › Duration | `flash.duration` | `float` ≥ 0 | `0` |
| Flash › Intensity | `flash.intensity` | `float` 0–1 | `0` |
| Tint | `tint` | `struct` |  |
| Tint › Color | `tint.color` | `color` | `#ffffff` |
| Tint › Opacity | `tint.opacity` | `float` 0–1 | `0` |
| Vignette | `vignette` | `struct` |  |
| Vignette › Color | `vignette.color` | `color` | `#000000` |
| Vignette › Intensity | `vignette.intensity` | `float` 0–1 | `0` |
| Vignette › Radius | `vignette.radius` | `float` 0–1 | `0.75` |
| Filter | `filter` | `struct` |  |
| Filter › Black and white | `filter.gray` | `float` 0–1 | `0` |
| Filter › Old photograph | `filter.sepia` | `float` 0–1 | `0` |
| Filter › Blur | `filter.blur` | `float` 0–200 | `0` |
| Filter › Brightness | `filter.brightness` | `float` 0–4 | `1` |
| Filter › Contrast | `filter.contrast` | `float` 0–4 | `1` |

## Video

`rowl.video`: When the image of the object is a video: its sound, whether it loops or can be skipped, and what happens at its end.

| Field | Written as | Type | Default |
|---|---|---|---|
| Loop | `loop` | `bool` | `false` |
| Volume | `gain` | `float` 0–1 | `1` |
| At the end | `end` | `enum`: `next`, `stay` | `next` |
| Can be skipped | `skip` | `bool` | `true` |

## Types

| Type | What |
|---|---|
| `any` | Any value; its type must be the same as the variable's. |
| `asset:audio` | A sound in the project: `asset:audio/rain.ogg` |
| `asset:image` | An image in the project: `asset:images/town.png` or a video: `asset:videos/opening.webm` |
| `asset:script` | A script in the project: `asset:scripts/shop.luau` |
| `bool` | `true` or `false` |
| `color` | Color: `#RRGGBB`; two more digits at the end are opacity |
| `enum` | One of the written values |
| `float` | A number, can be fractional |
| `id` | The ID given by the editor. Translations and saves find things with it; do not change it by hand |
| `int` | Whole number |
| `list<struct>` | Ordered list; the fields of each element are written below |
| `ref:character` | The ID of a character |
| `ref:chat` | The ID of a chat |
| `ref:item` | The ID of an item |
| `ref:scene` | The ID of a scene |
| `ref:style` | The ID of a style |
| `ref:variable` | The name of a variable |
| `string` | Text |
| `struct` | Fields that stand together; written below |
| `text` | Text the player reads. It is translated; it takes tags and variables |
| `vec2` | Two numbers, horizontal and vertical: `[960, 540]` |
