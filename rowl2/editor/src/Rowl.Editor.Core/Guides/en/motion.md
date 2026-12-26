# Animation

The {{Panel.Motion}} panel is the scene timeline: the scene transition, the camera, objects coming in, and your own animations sit one below the other.

## Ready animations

Select an object, press the plus button, and take one of the ready ones: {{Motion.Ready.float}}, {{Motion.Ready.breathe}}, {{Motion.Ready.sway}}, {{Motion.Ready.pulse}}, {{Motion.Ready.arrive}}, and the others. Then you can change their values.

## Your own animation

1. Pick the object and add a property: horizontal position, vertical position, scale, rotation, or opacity.
2. Move the playback line to a moment and press {{Motion.AddKey}}. Type the value.
3. Put a second keyframe at another moment. The space between fills in by itself.
4. {{Motion.Curve}} decides how the space between is passed: starting slowly, bouncing, swinging like a spring, or drawing your own curve.

Values are based on the object's place in the scene: horizontal position 0 is where the object is.

An animation plays once, repeats from the start, or moves back and forth.

## Frame-by-frame picture

To play a drawing whose frames are all in a single picture, type the number of columns and rows in the {{Schema.Sprite.Flipbook}} field of the {{Schema.Sprite}} component.

## If the player does not want it

The player can reduce motion. Then shaking and large movements do not play, and the object appears directly in its final place. The story must not depend on a movement to be understood.
