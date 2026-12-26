# Export

`Ctrl+E` opens the **Export** panel. Give the game a name, a version, and an icon, choose where it will be played, and press **Export the game**.

| Output | What you get |
|---|---|
| **Windows** | An install file. You double-click it and it goes into the Start menu. Because it is unsigned, Windows warns you the first time. |
| **Windows, without installing** | Zip. It opens; you double-click the game inside it. |
| **Linux** | Zip. You run the game inside it. `install.sh` adds it to the menu. |
| **Android** | APK. It is installed directly on the phone. |
| **Google Play** | AAB. It is uploaded only to Google Play Console. |
| **Web** | Zip. Upload what is inside to a website or itch.io. Try it first: **Try in a browser**. |
| **Update** | A small file for people who have the old version. |
| **macOS (not tried)**, **iPhone and iPad (not tried)** | Not tried on any Apple device. A Mac is needed to sign it. |

## Your key

At the first export, a key file is made. Your games are signed with it. The phone knows an update by this signature.

> Keep a copy of your key and give it to no one. If you lose it, you can never update your games on the phone again. The **Save a copy of the key** button is for this.

## Giving an update

1. Leave the file of the old version in the output folder.
2. Increase the version number and get the **Update** output.
3. The player puts the file in the folder of the game on the computer. The game renews itself as it opens.

On the phone and on the web, the whole game is renewed. Saves stay in every case: even if the place of the lines changes, the save finds the same line.

## The ID on the phone

It is a name like `com.example.game`. Do not change it after you give the game to people. The phone counts it as another game.
