# Video

A finished video can be a cutscene, a moving background, or a character with a transparent ground. Drop the file onto the scene or add it in the {{Panel.Assets}} panel.

## Which files

MP4, MOV, MKV, WebM, AVI, and GIF. The editor converts the file to the format that every device can play (AV1 and Opus in WebM). The free program `ffmpeg` has to be installed on your computer for that. A file that has this format already is taken as it is; the editor on a phone takes only those.

The longer side of a converted video has at most 1920 pixels, and it has at most 60 pictures a second.

## Cutscene

In the menu of the video in the {{Panel.Assets}} panel choose {{Assets.ToScene}}, then {{Assets.AsCutscene}}. The video fills the screen, plays with its sound, and the story goes on when it ends. The {{Schema.Video}} component of the object has:

- {{Schema.Video.End}}: the story goes on, or the last picture stays.
- {{Schema.Video.Skip}}: without it the player watches the video to its end.
- {{Schema.Video.Gain}}: how loud it is. The player's setting for effects counts for it too.
- {{Schema.Video.Loop}}: it begins again at its end; the story does not wait for it.

The same scene can have a dialogue; its lines are read while the video plays.

## Moving picture

Wherever a picture can be, a video can be too: in the {{Schema.Sprite}} component, in a layer of a character, on screens. Without the {{Schema.Video}} component it is silent and loops. So that nobody notices the loop, its first and last picture should match.

## Transparent video

To see what is behind a character, export the video with transparency: ProRes 4444 (MOV), a transparent WebM, or GIF. The editor keeps it. A green screen has to be removed by the program that you make the video with.

## Good to know

- When the player wants less motion, looping videos stand still at their first picture. Cutscenes still play.
- In a browser, the browser itself plays the video. An old Safari that does not know AV1 skips the cutscene, so do not tell something important only in a video.
- Large videos can stutter on old phones. For a background 1280×720 with 30 pictures a second is usually enough.
