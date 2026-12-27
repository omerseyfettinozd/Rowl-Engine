# Rain, snow and filters

You can add weather, dust or sparks to a scene, or show all of it like an old photograph. You need no image and no video for that.

## Add rain

When you add an object to the scene, choose **Rain, snow, dust**. It rains in the whole picture. What falls is set by **Kind** in the component **Particles**: snow, dust, leaves, petals, sparks, smoke, fog, bubbles, stars.

If it should rain in the next scene too, copy the object there. With the same settings it goes on without a break.

## Make it your own

In the numbers below, 1 is what the kind does by itself; 2 is twice as much and 0.5 is half.

- **Amount**: how many there are. 0 shows none.
- **Speed**: how fast they are. A number below 0 sends them the other way.
- **Size**, **Sway**, **Spin**: how large they are, how far they swing and how fast they turn.
- **Wind**: carries all of them; so many pixels to the right and down in a second. Numbers below 0 are left and up.
- **Blend**: shine like light or darken like a shadow.

**Tint** and **Opacity** in the **Picture** component of the object change the color and how clear they are. To let it rain behind other objects, make **Layer** smaller.

## Let your own image fall

Put an image into the **Picture** component: hearts, coins, letters, whatever you like. The movement of the kind stays, and your image is what is seen. To build the movement yourself too, choose the kind **Plain (set it yourself)**.

## Only in one place

While **Size** in the **Transform** component is zero, they are in the whole picture. Give it a size and they are only in that box: snow behind a window, sparks over a fire. **Where** decides whether they stay in the box or leave it and fade.

## A filter for the whole scene

**Filter** in the **Transition** component changes the whole scene: black and white, an old photograph, blurred, dark. The dialogue box and the menus stay as they are. If the transition takes time, the filter comes slowly in that time; that suits memories and dreams.

The same component has **Tint**, **Vignette** and **Flash**.

## Good to know

- If the player has reduced motion, the particles are seen but stand still.
- One object shows 4000 particles at most. Keep it low for old phones.
