# If the game does not open

- **It does not open at all.** Make sure you extracted it from the Zip and all its files are in the same folder. Update your graphics card driver.
- **It closed suddenly.** Open the game again. It notices this and shows a report: {{player:report}}. You can send the report to the maker of the game. It does not go anywhere by itself.
- **It does not open after mods.** At the next opening, the mods you added are turned off. Find out which one it is by turning them on one by one from the {{player:mods}} screen. On a computer, you can also start the game with `--no-mods`.
- **No sound.** Look at the sound levels on the {{player:preferences}} screen, then at the sound of the device itself.
- **A save does not open.** A save that is broken or is from a newer version of the game tells you the reason. The others are not affected.

## Command line

| Option | What it does |
|---|---|
| `--window` | Opens in a window |
| `--no-mods` | Opens without the mods you added |
| `--mod file` | Opens with one mod |
| `--install`, `--uninstall` | On Linux, adds it to the app menu and removes it from there |
