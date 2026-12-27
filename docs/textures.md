# Textures

A texture is a grid of pixels with three fields, `width`, `height` and `data`.

```js drawn
import { color, input, texture } from "@gemma/core";

export default {
  name: "Swatch",
  inputs: { ink: input(color(), [1, 0.5, 0]) },
  outputs: { image: texture() },
  execute({ ink }) {
    if (ink === null) return null;
    const [r, g, b, a = 1] = ink;
    const width = 240, height = 150;
    function data() {
      const pixel = [r, g, b, a].map(n => Math.round(255 * n));
      const bytes = new Uint8Array(width * height * 4);
      for (let i = 0; i < bytes.length; i += 4) bytes.set(pixel, i);
      return bytes;
    }
    return { image: { width, height, data } };
  },
};
```

Swatch fills the image with one color. The first four bytes are 255, 128, 0 and 255. To work on every pixel on the graphics card, use a [shader](shaders.md).

## Pixel order

Read rows starting at the top left. In an array with four numbers per pixel, the first number at column `x` and row `y` is at `4 * (y * width + x)`. Both counts start at 0.

The [typed array](types.md#typed-arrays) and its length determine the format. Multiply the last column by `width * height` to get the length to allocate.

| Array | What it holds | Numbers per pixel |
| --- | --- | --- |
| `Uint8Array` | Screen red, green, blue and opacity, 0 to 255 | 4 |
| `Uint8Array` | A single level, 0 to 255 | 1 |
| `Float16Array` | [Light](#light-and-opacity) and opacity | 4 |
| `Float32Array` | Any numbers, such as a direction | 1 or 2 |

## Make pixels later

If you have the array, return it as `data`. To make it later, use a function as Swatch does. Gemma calls it at most once for that texture, by the time someone asks for the pixels. It may run earlier when a texture goes into or comes out of an async node, or when you remember a texture made from other pictures.

Read everything you need in `execute` and keep it in variables. Swatch reads Ink once and uses `r`, `g`, `b` and `a` inside `data`. For a filter you can keep the input picture in `image` and read `image.data` inside the function.

When `execute` ends, its call is closed. Going back to `given` or `last` inside `data` causes a fault at the node that made the texture, even for a field you read earlier. The same goes for calling `all()`, `read()`, `signal()` or reading the clock there. To make a pattern move, for example, save `const ms = performance.now()` in `execute` and use `ms` in `data`.

## If the pixels fail

A fault in `data` belongs to that picture. Its dimensions still work. Other outputs, other list items and the node reading the picture can keep working.

- Live, the node that made the picture shows the fault. Reading the failed pixels gives `null` at the port.
- When [saving a film](time.md#exact-runs), reading the failed pixels stops the film. If nobody reads them, the film continues.

## When pixels move

In `execute`, read `image.data` to get the numbers. The first read of a texture on the graphics card copies the pixels off the card. Gemma keeps that copy. Read only `width` and `height` if you just need the dimensions.

You can pass `{ ...image }` anywhere a texture is expected. It refers to the same texture. Read `image.data` on the original. The copy leaves `data` out so that spreading the texture skips the cost of reading every pixel. Spreading a mesh or a long list keeps its columns.

In [`display`](display.md#display), Gemma refuses to read `image.data` because the face would have to wait for the graphics card. The error points you to `glance`.

### glance(texture)

Get a copy up to 512 × 300 pixels for the face. Pass just the texture.

It returns `null` while the copy is pending and throws if Gemma cannot make the texture. To show a texture directly, use [`screen`](display.md#screen).

For a color image, the copy’s `data` is a `Uint8Array` with four numbers per pixel, red, green, blue and opacity from 0 to 255. Even a texture in [light](#light-and-opacity) gives screen colors. Other textures keep their [pixel format](#pixel-order).

```js
import { glance, texture } from "@gemma/core";
import { field, plate, readout } from "@gemma/ui";

export default {
  name: "First pixel",
  inputs: { image: texture() },
  display({ image }) {
    const copy = image && glance(image);
    const first = copy?.data[0] ?? null;
    return plate(field("image"), readout(first));
  },
};
```

Connect Swatch to First pixel. The first number is the red component of the top left pixel. It should read 255. Set Ink to green and it should read 0.

## Light and opacity

A cable color uses screen values. A shader and a four-channel `Float16Array` use light. In light, 1 is white and higher values are brighter. Multiply red, green and blue by opacity and store opacity last. For example, half-opaque red in light is `[0.5, 0, 0, 0.5]`.

| Function | Conversion in JavaScript |
| --- | --- |
| `toLight(n)` | One screen component to light. |
| `toScreen(n)` | One light component to a screen value. |
| `brightnessOf(r, g, b)` | How bright the light looks. |

The [WGSL forms](shaders.md#pixel-functions) take a color.
