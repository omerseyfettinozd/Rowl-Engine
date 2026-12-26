# Export

{{key:export}} opens the {{Panel.Export}} panel. Give the game a name, a version, and an icon, choose where it will be played, and press {{Export.Start}}.

| Output | What you get |
|---|---|
| {{Export.For.setup}} | An install file. You double-click it and it goes into the Start menu. Because it is unsigned, Windows warns you the first time. |
| {{Export.For.windows}} | Zip. It opens; you double-click the game inside it. |
| {{Export.For.linux}} | Zip. You run the game inside it. `install.sh` adds it to the menu. |
| {{Export.For.android}} | APK. It is installed directly on the phone. |
| {{Export.For.play}} | AAB. It is uploaded only to Google Play Console. |
| {{Export.For.web}} | Zip. Upload what is inside to a website or itch.io. Try it first: {{Export.Play}}. |
| {{Export.For.update}} | A small file for people who have the old version. |
| {{Export.For.macos}}, {{Export.For.ios}} | Not tried on any Apple device. A Mac is needed to sign it. |

## Your key

At the first export, a key file is made. Your games are signed with it. The phone knows an update by this signature.

> Keep a copy of your key and give it to no one. If you lose it, you can never update your games on the phone again. The {{Export.KeySave}} button is for this.

## Giving an update

1. Leave the file of the old version in the output folder.
2. Increase the version number and get the {{Export.For.update}} output.
3. The player puts the file in the folder of the game on the computer. The game renews itself as it opens.

On the phone and on the web, the whole game is renewed. Saves stay in every case: even if the place of the lines changes, the save finds the same line.

## The ID on the phone

It is a name like `com.example.game`. Do not change it after you give the game to people. The phone counts it as another game.
