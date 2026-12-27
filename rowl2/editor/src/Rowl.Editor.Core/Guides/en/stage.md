# Setting up the scene

The {{Panel.Scene}} panel shows the scene as the player sees it. A picture, a character, a speech box, and choices are all objects.

## Adding objects

Press the plus button or drop a file onto the scene. A file you drag from your computer is copied into the project first. Accepted formats:

- Picture: PNG, JPEG, WebP
- Video: MP4, MOV, MKV, WebM, GIF, and others, see [Video](video.md)
- Sound: Ogg Vorbis, Opus, MP3, WAV, FLAC
- Font: TTF, OTF, TTC

For a background, pick the picture and choose {{Scene.Fill}} from its menu, then {{Scene.Back}}. A picture that covers the whole screen is dragged only with Alt, so it does not move by accident.

## Moving, resizing, and rotating

- Drag. Pull from a corner to resize, and from a little outside a corner to rotate. It aligns with the edges and the center.
- Arrow keys move it a little at a time.
- Click with Shift or Ctrl, draw a box from an empty place, or press {{key:select-all}} to select several objects. They all move, resize, and align together.
- The wheel zooms in, and dragging with the middle or right button pans the view. On a phone, use two fingers. Press {{key:fit}} to show it all.

## Objects panel

The {{Panel.Objects}} panel lists everything in the open scene; the one at the top is shown in front. Use the eye to hide it, and the lock to keep it from being picked by accident. If you drop one object on another, it attaches to it and moves with it.

## Inspector and components

The {{Panel.Inspector}} panel shows all settings of the thing you picked. Use {{Inspector.AddComponent}} to give an object a new ability: sound, script, animation, clickable area. Fields for all of them: [Components](ref-components.md).

## Camera and transition

Click an empty place in the scene and add a camera or a scene transition.

- **Camera** moves, zooms, rotates, and shakes.
- **Transition** says how you get to this scene from the previous one: fade, wipe, push, and the rest. The color tint and darkened edges are here too.

To see movements on the timeline: [Animation](motion.md).
