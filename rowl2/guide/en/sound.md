# Sound

Sounds stay in the **Assets** panel, and you listen to and set them in the **Sound** panel.

## Types

| Type | When |
|---|---|
| **Music** | One track plays at a time. It continues if a new scene does not ask for other music. |
| **Ambience** | Rain, crowd, wind. As many as you want can play together; each has a name and continues between scenes. |
| **Sound** | An effect heard once, such as a door or a bell. |
| Voice | The line's own voice. Pick the line and add it in the inspector. |

To put a sound in a scene, drag the sound from the **Assets** panel into the scene and choose its type. To mute a piece of music or an ambience sound, add the same component without a file; for ambience, write the same name.

## Mixer

The **Mixer** holds the starting sound levels of the game; the player can change these in the settings. With **Music under speech**, you set how much the music is lowered while a voiced line is spoken.

If the meter goes red, the sound is over the limit and will crackle. Lower the sound level of that file.

## Filters

Music and ambience can sound as if they come from a phone, under water, or from a cave.

## File size

Use Ogg Vorbis or Opus for long music; WAV takes ten times the space. Long files are read in pieces and do not fill memory.
