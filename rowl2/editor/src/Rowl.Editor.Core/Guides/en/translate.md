# Translation

You decide how many languages the game will be in; all of them go in the same file.

1. In the {{Panel.Translations}} panel, choose the language you wrote the story in.
2. Click {{Translate.Add}} to add a new language.
3. Translate the texts. Click {{Translate.Next}} to go to the next empty text.

A translation whose original changed later is marked as {{Translate.Old}}. If it is still right, click {{Translate.Confirm}}.

## Working with a translator

{{Translate.Export}} gives all texts as a table. The translator fills in the `translated_text` column, and you take them back with {{Translate.Import}}. If you put the table into the folder of the project, the same menu offers it by its name: {{Translate.Here}}. Tags and `{variables}` must stay as they are; the panel shows what is broken.

## Does it fit

The {{Translate.Trial}} option makes a fake language full of long letters and letters with accents. Play the game with it: text that does not fit and a place you forgot to translate stand out at once.

## Pictures and sound for a specific language

The file `assets/locales/de/images/sign.png` is used instead of `images/sign.png` when the game is in German. The same is true for sound and font. No setting is needed.

## Words of the menus

Ready words such as {{player:start}} come in Turkish and English. In other languages, you translate them too; in the panel they are filtered as {{Translate.Kind.word}}.
