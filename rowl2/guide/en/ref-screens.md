# Parts of screens

The parts of a screen (`ui/<name>.screen.json`), what buttons can do, and the fields of a style. How to change a screen by hand is on the [Screens and styles](screens.md) page.

## Parts

| Written as | What |
|---|---|
| `box` | Box. Other parts are placed inside; it arranges them side by side or one under the other. |
| `row` | Row. A box that lines things up side by side |
| `text` | Text. Places with `{name}` written in them receive a value |
| `image` | Image. An image in the project |
| `button` | Button. Does something when pressed |
| `slider` | Slider. Changes a setting or a screen value by dragging |
| `check` | Switch. Turns a setting on or off |
| `meter` | Meter. Shows a value with a bar; does not change it |

### When it cannot be used

| Field | Written as | Type |
|---|---|---|
| Background | `background` | `color` |
| Border | `border` | `color` |
| Border width | `border_width` | `float` |
| Color | `color` | `color` |
| Filled part | `fill` | `color` |
| Image | `image` | `asset:image` |
| Knob | `knob` | `color` |
| Opacity | `opacity` | `float` |
| Corner radius | `radius` | `float` |
| Tint | `tint` | `color` |
| Track | `track` | `color` |

### Place

| Field | Written as | Type |
|---|---|---|
| From the bottom | `bottom` | `size` |
| From the left | `left` | `size` |
| From the right | `right` | `size` |
| From the top | `top` | `size` |

### Look

| Field | Written as | Type |
|---|---|---|
| Background | `background` | `color` |
| Border | `border` | `color` |
| Border width | `border_width` | `float` |
| Opacity | `opacity` | `float` |
| Corner radius | `radius` | `float` |

### When a player is on it

| Field | Written as | Type |
|---|---|---|
| Background | `background` | `color` |
| Border | `border` | `color` |
| Border width | `border_width` | `float` |
| Color | `color` | `color` |
| Filled part | `fill` | `color` |
| Image | `image` | `asset:image` |
| Knob | `knob` | `color` |
| Opacity | `opacity` | `float` |
| Corner radius | `radius` | `float` |
| Tint | `tint` | `color` |
| Track | `track` | `color` |

### How its parts stand

| Field | Written as | Type |
|---|---|---|
| Alignment | `align` | `enum`: `start` (Start), `center` (Center), `end` (End), `stretch` (Stretch) |
| Direction | `direction` | `enum`: `column` (Below each other), `row` (Side by side) |
| Gap | `gap` | `size` |
| Distribution | `justify` | `enum`: `start` (Start), `center` (Center), `end` (End), `between` (Between), `around` (Around), `evenly` (Evenly) |
| Padding | `padding` | `sides` |
| Scrolling | `scroll` | `enum`: `start` (Start), `end` (End) |
| Wraps | `wrap` | `bool` |

### Letters

| Field | Written as | Type |
|---|---|---|
| Alignment | `align` | `enum`: `start` (Start), `left` (Left), `center` (Center), `right` (Right), `justify` (Justify) |
| Color | `color` | `color` |
| Font | `font` | `font` |
| Line height | `line_height` | `float` |
| Size | `size` | `float` |
| Typed letter by letter | `typed` | `bool` |
| Vertical alignment | `vertical` | `enum`: `start` (Start), `center` (Center), `end` (End) |

### Image

| Field | Written as | Type |
|---|---|---|
| Fit | `fit` | `enum`: `cover` (Cover), `contain` (Contain), `stretch` (Stretch) |
| Image | `image` | `asset:image` |
| Tint | `tint` | `color` |

### Size

| Field | Written as | Type |
|---|---|---|
| Its own alignment | `align_self` | `enum`: `start` (Start), `center` (Center), `end` (End), `stretch` (Stretch) |
| Grows | `grow` | `float` |
| Height | `height` | `size` |
| Most height | `max_height` | `size` |
| Most width | `max_width` | `size` |
| Least height | `min_height` | `size` |
| Least width | `min_width` | `size` |
| Shrinks | `shrink` | `float` |
| Width | `width` | `size` |

### Slider and knob

| Field | Written as | Type |
|---|---|---|
| Filled part | `fill` | `color` |
| Knob | `knob` | `color` |
| Thickness | `thickness` | `float` |
| Track | `track` | `color` |

### Waiting mark

| Field | Written as | Type |
|---|---|---|
| Seen only when the line is over | `waits` | `bool` |

## What a button does

Written in the button's `do` field. The values next to it are in the `with` field; if `{name}` is written, the current value goes there.

| Written as | What | With |
|---|---|---|
| `ask_key` | Asks for a key and gives it a task | `button` (Of the controller), `for` (Task) |
| `auto` | Goes on by itself |  |
| `back` | Goes back a line |  |
| `change` | Changes a value of the screen | `close` (Closes the screen then), `from` (From), `name` (Name of the setting), `step` (Step), `to` (To), `value` (Value) |
| `choose` | Takes an option | `option` (Option) |
| `close` | Closes the screen |  |
| `continue` | Goes on where it was |  |
| `delete` | Deletes a save | `close` (Closes the screen then), `slot` (Slot) |
| `fullscreen` | Goes to fullscreen |  |
| `hold` | Takes an item into the hand | `item` (Item) |
| `listen` | Plays in the music room | `by` (Steps), `track` (Track) |
| `load` | Loads a save | `slot` (Slot) |
| `mod_move` | Moves a mod in the order | `by` (Steps), `mod` (Mod) |
| `mod_on` | Switches a mod on or off | `ask` (Screen that asks), `close` (Closes the screen then), `mod` (Mod), `value` (Value) |
| `mod_remove` | Deletes a mod | `close` (Closes the screen then), `mod` (Mod) |
| `mod_trust` | Trusts the author of a mod and switches it on | `close` (Closes the screen then), `mod` (Mod) |
| `open` | Opens another screen | `screen` (Screen) |
| `quit` | Quits |  |
| `report` | Shows the report of the last sudden stop |  |
| `reset` | Resets the settings | `keys` (Only the keys) |
| `return` | Ends seeing something again |  |
| `save` | Saves | `ask` (Screen that asks), `close` (Closes the screen then), `slot` (Slot) |
| `say` | Plays the voice of a line again | `voice` (Voice) |
| `set` | Changes a setting | `close` (Closes the screen then), `from` (From), `name` (Name of the setting), `step` (Step), `to` (To), `value` (Value) |
| `skip` | Skips what was read |  |
| `start` | Starts a new game | `chapter` (Chapter), `ending` (Ending), `replay` (Only shows it again) |
| `title` | Goes to the title |  |
| `turn` | Turns the page | `by` (Steps) |

## States

States for the `when` and `enabled` conditions of parts on the screen. The story's variables are also used with their names starting with `var_`.

| Written as | What |
|---|---|
| `can_continue` | Can continue |
| `has_saves` | There are saves |
| `has_problem` | Something went wrong |
| `has_title` | There is a title |
| `has_window` | On a computer |
| `has_keys` | There is a keyboard or a controller |
| `waits` | Asking for a key |
| `waits_key` | Waiting for a key of the keyboard |
| `waits_button` | Waiting for a button of the controller |
| `playing` | The story has begun |
| `mode` | Mode |
| `has_line` | There is a line |
| `has_speaker` | There is a speaker |
| `has_voice` | The line has a voice |
| `has_options` | There are options |
| `has_time` | The choice has a time limit |
| `has_history` | There is a history |
| `has_icon` | Has a picture |
| `done` | Achieved |
| `has_achievements` | Has achievements |
| `has_items` | There are items |
| `can_use` | An item can be used |
| `has_gallery` | There is a gallery |
| `has_music_room` | There is a music room |
| `has_extras` | There are extras |
| `has_chapters` | There are chapters to choose |
| `has_endings` | There are endings to collect |
| `replays` | Seeing something again |
| `can_play` | Can be seen again |
| `heard` | Is heard now |
| `listening` | A track is heard |
| `has_image` | There is a picture to show |
| `has_image_text` | The picture has a text |
| `has_artist` | The artist is known |
| `has_track_artist` | The artist of what is heard is known |
| `has_track_icon` | What is heard has a picture |
| `bare` | Only the picture is seen |
| `many` | More than one of it |
| `has_text` | Has a description |
| `has_chat_icon` | The chat has a picture |
| `types` | Somebody is writing |
| `mine` | Message of the player |
| `theirs` | Message of somebody else |
| `note` | Note between messages |
| `has_picture` | Has a picture in it |
| `has_prompt` | The question has a text |
| `has_timed_choices` | There are timed choices |
| `has_mods` | There are mods |
| `fell` | The game did not start with mods |
| `lasting` | Can change what stays |
| `on` | On |
| `works` | Works |
| `own` | Came with the game |
| `first` | First |
| `last` | Last |
| `auto` | Goes on by itself |
| `skipping` | Skipping |
| `fullscreen` | Fullscreen |
| `has_spots` | There are clickable areas |
| `has_spot` | An area is pointed at |
| `spot` | Name of the area pointed at |
| `show_spots` | Areas are shown |

## Styles

The fields of a style (`styles/<name>.style.json`).

### Text box

| Field | Written as | Type |
|---|---|---|
| Border | `border_color` | `color` |
| Border width | `border_thickness` | `float` |
| Ground | `box_color` | `color` |
| Opacity of the ground | `box_opacity` | `float` |
| Corner radius | `corner_radius` | `float` |
| Image of the ground | `custom_box_texture` | `asset:image` |

### What is said

| Field | Written as | Type |
|---|---|---|
| Font | `font_family` | `font` |
| Size | `font_size` | `float` |
| Alignment | `text_alignment` | `enum`: `left` (Left), `center` (Center), `right` (Right), `justify` (Justify) |
| Text color | `text_color` | `color` |

### Ground of the options

| Field | Written as | Type |
|---|---|---|
| Ground | `option.background_color` | `color` |
| Image of the ground | `option.background_image` | `asset:image` |
| Border | `option.border_color` | `color` |
| Border width | `option.border_thickness` | `float` |
| Corner radius | `option.corner_radius` | `float` |
| Ground while it cannot be used | `option.disabled_color` | `color` |
| Ground while a player is at it | `option.hover_color` | `color` |
| Opacity | `option.opacity` | `float` |
| Bar of the time left | `option.timer_color` | `color` |

### Text of the options

| Field | Written as | Type |
|---|---|---|
| Font | `option.font_family` | `font` |
| Size | `option.font_size` | `float` |
| Alignment | `option.text_alignment` | `enum`: `left` (Left), `center` (Center), `right` (Right), `justify` (Justify) |
| Text color | `option.text_color` | `color` |

### Place of the options

| Field | Written as | Type |
|---|---|---|
| Gap | `option.gap` | `float` |
| Height | `option.height` | `float` |
| Width | `option.width` | `float` |
| From the left | `option.x` | `float` |
| From the top | `option.y` | `float` |

### Options that look different

| Field | Written as | Type |
|---|---|---|
| Options in order | `buttons` | `list<struct>` |

### Name of who speaks

| Field | Written as | Type |
|---|---|---|
| Color | `speaker_color` | `color` |
| Font | `speaker_font_family` | `font` |
| Size | `speaker_font_size` | `float` |
