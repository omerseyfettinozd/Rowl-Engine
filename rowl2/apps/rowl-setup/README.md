# rowl-setup

The installer of a game for Windows. `rowl-pack` puts a zip file behind this program: `setup.json`
([`Info`](src/bundle.rs)) and the game in `files/`. Without `files/` it is the program that takes
the game away again; the installer makes that one of itself.

A game is installed for one user, so nobody needs the rights of an administrator:

- `%LOCALAPPDATA%\Programs\<name>`: the game and `rowl-uninstall.exe`
- the start menu, and the desktop if the player likes
- `HKCU\Software\Microsoft\Windows\CurrentVersion\Uninstall\<id>`, which Windows shows in its list

`/S` asks nothing. Saves lie elsewhere and stay.
