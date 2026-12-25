---
after: types
---

# Light and units

After this page you know what the numbers on the cables mean: colors, angles, places and times.

## Colors

A color is `[red, green, blue]`, each from 0 to 1. The numbers are those of a screen, only divided by 255. So `#FF8C33` is `[1, 0.55, 0.2]`.

A fourth number says how opaque the color is. 0 is clear and 1 is solid. Without it a color is solid. The other three numbers stay the same, however clear the color is.

```bench nodes/warmth warmth=0.9
```

## Light in pictures

A picture counts differently. Its numbers say how much light there is, and light does not grow like the numbers of a screen. The screen number 0.5 is only about a fifth of the light of 1. That is why pictures blur and mix as light does.

A picture also has red, green and blue already multiplied with the opacity. And it can be brighter than 1.

To put a color into a picture, or to read one out, you have to turn one into the other.

### light

Functions that turn the numbers of a screen into light and back.

- `light.linear(n)` turns a screen number into light: `light.linear(0.5)` is 0.214.
- `light.display(n)` turns light into a screen number: `light.display(0.214)` is 0.5.
- `light.brightness(red, green, blue)` says how bright a light looks. Green counts most and blue least.
- `light.bytes` is a list of 256 numbers: the light for every byte from 0 to 255.
- `light.wgsl` is a text with the same functions for a [shader](shaders.md): `linearRGB`, `displayRGB`, `brightnessOf` and `paintedOf`.

## Units

The nodes that come with Gemma count in these units. Your own node can use others, but then its neighbors need a calculation in between.

| What | How it is counted |
| --- | --- |
| Time | in seconds |
| Angle | in degrees |
| Tone | in hertz |
| Share, level, opacity | from 0 to 1 |
| Size of a picture | in pixels |
| Place in a picture | in pixels from the middle, to the right and up |
| Place in space | x to the right, y up, z toward you |

A turn goes against the clock, in a picture and around an axis that points at you.

The face of a node is different, because it is drawn like a page. There [0, 0] is the top left corner, and y goes down.
