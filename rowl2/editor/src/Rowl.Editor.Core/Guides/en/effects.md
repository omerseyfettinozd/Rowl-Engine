# Rain, snow and filters

You can add weather, dust or sparks to a scene, or show all of it like an old photograph. You need no image and no video for that.

## Add rain

When you add an object to the scene, choose {{Scene.NewParticles}}. It rains in the whole picture. What falls is set by {{Schema.Particles.Kind}} in the component {{Schema.Particles}}: snow, dust, leaves, petals, sparks, smoke, fog, bubbles, stars.

If it should rain in the next scene too, copy the object there. With the same settings it goes on without a break.

## Make it your own

In the numbers below, 1 is what the kind does by itself; 2 is twice as much and 0.5 is half.

- {{Schema.Particles.Amount}}: how many there are. 0 shows none.
- {{Schema.Particles.Speed}}: how fast they are. A number below 0 sends them the other way.
- {{Schema.Particles.Size}}, {{Schema.Particles.Sway}}, {{Schema.Particles.Spin}}: how large they are, how far they swing and how fast they turn.
- {{Schema.Particles.Wind}}: carries all of them; so many pixels to the right and down in a second. Numbers below 0 are left and up.
- {{Schema.Particles.Blend}}: shine like light or darken like a shadow.

{{Schema.Sprite.Tint}} and {{Schema.Sprite.Opacity}} in the {{Schema.Sprite}} component of the object change the color and how clear they are. To let it rain behind other objects, make {{Schema.Transform.Layer}} smaller.

## Let your own image fall

Put an image into the {{Schema.Sprite}} component: hearts, coins, letters, whatever you like. The movement of the kind stays, and your image is what is seen. To build the movement yourself too, choose the kind {{Schema.Particles.Kind.own}}.

## Only in one place

While {{Schema.Transform.Size}} in the {{Schema.Transform}} component is zero, they are in the whole picture. Give it a size and they are only in that box: snow behind a window, sparks over a fire. {{Schema.Particles.Reach}} decides whether they stay in the box or leave it and fade.

## A filter for the whole scene

{{Schema.Transition.Filter}} in the {{Schema.Transition}} component changes the whole scene: black and white, an old photograph, blurred, dark. The dialogue box and the menus stay as they are. If the transition takes time, the filter comes slowly in that time; that suits memories and dreams.

The same component has {{Schema.Transition.Tint}}, {{Schema.Transition.Vignette}} and {{Schema.Transition.Flash}}.

## Good to know

- If the player has reduced motion, the particles are seen but stand still.
- One object shows 4000 particles at most. Keep it low for old phones.
