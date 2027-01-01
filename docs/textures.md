# Textures

A texture is a grid of pixels.
Its `width` and `height` give the dimensions in pixels.
Its `data` holds the pixel values or a function that produces them.

```ts drawn
import type { Color, PictureSource } from "@gemma/core";

type Row = { ink: Color };
type Result = { image: PictureSource };

export default class Swatch {
  static meta = { name: "Swatch" };
  ink: Color = [1, 0.5, 0, 1];
  execute({ ink }: Row): Result {
    const [r, g, b, a] = ink;
    const width = 240, height = 150;
    function data() {
      const pixel = [r, g, b, a].map(n => Math.round(255 * n));
      const bytes = new Uint8Array(width * height * 4);
      for (let i = 0; i < bytes.length; i += 4) bytes.set(pixel, i);
      return bytes;
    }
    return { image: { width, height, data } };
  }
}
```

Swatch fills the texture with a single color.
Its default orange gives the first pixel the bytes `[255, 128, 0, 255]`.
A [pixel shader](#pixel-shaders) can compute the color of each pixel on the graphics card.

## Pixel order

Pixels run left to right in rows starting at the top left.
Column `x` and row `y` count from zero.
With four components per pixel, the first component is at index `4 * (y * width + x)`.

The [typed array](types.md#typed-arrays) and its length determine the format.
The length is `width * height` times the number of components per pixel.

| Array | What it holds | Numbers per pixel |
| --- | --- | --- |
| `Uint8Array` | Screen red, green, blue, and opacity, 0 to 255 | 4 |
| `Uint8Array` | A single level, 0 to 255 | 1 |
| `Float16Array` | [Light](#light-and-opacity) and opacity | 4 |
| `Float32Array` | Any numbers, such as a direction | 1 or 2 |

## Deferred pixels

A node can return an array as `data` or defer the work by returning a function.
Gemma calls that function at most once for the texture, by the time another operation needs the pixels.
It can run earlier when a texture crosses an async node boundary or when a node remembers a texture made from other pictures.

In TypeScript, a node produces a `PictureSource` whose `data` accepts either form.
A receiving node gets a `Picture` whose `data` is an array.

The function retains ordinary variables captured during `execute`.
Swatch captures `r`, `g`, `b`, and `a`.
A filter can capture the input picture and read `image.data` later.
A time-dependent pattern can capture `const ms = performance.now()`.

Reading a [clock](time.md#clocks) inside `data`, even with `Date.now()`, causes a fault at the node that made the texture.
The same applies to the input record, `read()`, and `signal()`, even for a field that `execute` already read.

## Pixel faults

A fault in `data` belongs to one picture.
Its dimensions remain available.
Other outputs, list items, and the receiving node can continue working.

During playback the source node shows the fault, and a port that needs the pixels receives `undefined`.
During [film export](time.md#exact-runs) the fault stops the film only when the pixels are read.

## Pixel access

In `execute`, the first read of `image.data` for a texture on the graphics card copies the pixels into memory.
Gemma keeps that copy.
Reading only `width` and `height` avoids the transfer.

Spreading a texture with `{ ...image }` preserves its identity without copying the pixels.
The spread omits `data`, which remains available on the original.
Spreading a mesh or a long list preserves its columns.

A [`display` function](display_and_fields.md#display) cannot read `image.data` directly because it would have to wait for the graphics card.
[`screen`](display_and_fields.md#screen) shows the texture directly.
`glance` provides a smaller copy for inspecting pixels.

### glance(texture)

Returns a copy up to 512 × 300 pixels for the face, or `null` while the copy is pending.
A failure to produce the texture causes a fault.
The TypeScript result type is `Glance | null`.

For color images, `data` is a `Uint8Array` with red, green, blue, and opacity from 0 to 255.
Even a texture in [linear light](#light-and-opacity) produces screen colors.
Other textures keep their [pixel format](#pixel-order).

```ts
import { glance, type Picture } from "@gemma/core";
import { field, plate, readout } from "@gemma/ui";

type Row = { image: Picture };

export default class FirstPixel {
  static meta = { name: "First pixel" };
  execute(_row: Row) {}
  display({ image }: Partial<Row>) {
    const copy = image && glance(image);
    return plate(field("image"), readout(copy?.data[0]));
  }
}
```

For a color image, `copy.data[0]` is the red component of the top left pixel.
It is 255 for opaque red and 0 for pure green.

## Light and opacity

Cable colors use screen values.
Shaders and four-channel `Float16Array` textures use linear light.
In linear light, 1 is white and higher values are brighter.
The red, green, and blue components are multiplied by opacity.
Opacity comes last.
Half-opaque red is `[0.5, 0, 0, 0.5]`.

| Function | Conversion in a node |
| --- | --- |
| `toLight(n)` | One screen component to light. |
| `toScreen(n)` | One light component to a screen value. |
| `brightnessOf(r, g, b)` | How bright the light looks. |

The [WGSL forms](#pixel-functions) take a color.

## Pixel shaders

A shader is a program written in WGSL that runs on the graphics card.
The Shader node calls [`draw`](#draw) once per pixel.
The function returns the main image color and can write additional textures.
A TypeScript node can run the same shader with [`pass`](#pass).

```plan wgsl drawn [{"values":{"size":[400,400]},"output":"image"},{"values":{"size":[400,400]},"output":"extras0"}]
name Disc;
input radius: f32 = 120, 0 to 500 px, "Distance to the rim.";
input ink: color = #ff8800;               | A color control
output glow: texture;                     | A second texture

fn draw(at: vec2f) -> vec4f {
  let d = length(fromMiddle(at));
  glow = ink * saturate(1.0 - d / (radius + 40.0));
  return ink * saturate(radius - d);       | The main texture
}
```

Disc has two outputs.
At 400 × 400 pixels, Image contains an orange disc with a radius of 120 pixels.
Glow fades to transparent at 160 pixels.
The two expressions scale all four components because [linear light uses premultiplied opacity](#light-and-opacity).

## Ports in WGSL

Gemma reads `name` and `input` declarations in both pixel shaders and [3D shaders](scenes.md#3d-shaders).
A single `name` line names the shader and leaves the node’s title unchanged.
Each `input` adds a row on the card.
Pixel shaders also accept `output` declarations.
Each declaration ends in `;`.

Port names start with an ASCII letter and can contain letters, digits, and `_`.
Names must be unique.
Gemma reserves the prefix `gemma` in any capitalization.
Shader supplies `size` and the main output `image`.
An input can also be named `image`.

Shader uses the Image port for the texture named `image`, or for the first texture if none has that name.
The remaining inputs appear in declaration order.
For Disc, Radius comes first and Ink second.
An unconnected control starts at the default in the code.
A value of the wrong type leaves the picture outputs empty and puts a warning on the card.

The additional outputs form a [group](io.md#input-groups) called `extras`.
In [workspace.json](workspace.md#cables), Disc’s Glow is `extras0`.
Connect inputs by their declared names, as in `"ink": "color.color"`.
Use `image` for the texture on Shader’s Image port, whatever its declared name.
For an input named `parameters` or a nontexture input named `image`, use `_parameters` or `_image`.
A saved shader preset has its own typed ports.

A numeric or vector declaration can specify a default, limits, and a unit.
Units are `%`, `°`, or up to four letters.
A final comma followed by a double-quoted sentence supplies the port description.

| Input type | Example default | Value in WGSL |
| --- | --- | --- |
| `f32` | `= 1` | Floating-point number. |
| `i32` | `= 1` | Signed 32-bit integer. Defaults and limits must be integers. Incoming values truncate toward zero, so 2.9 gives 2 and −2.9 gives −2. |
| `bool` | `= true` | Boolean. |
| `vec2f`, `vec3f`, `vec4f` | `= 0, 0` for two components | Vector. |
| `color` | `= #ff8800` | Screen color converted to linear light. |
| `texture` | | Image sampled with `look(image, at)`. |
| `gray` | `= 1` | Linear brightness. A 50 % gray pixel gives about 0.21 in `look(depth, at).r`. |
| `map` | `= 1` | Unconverted numbers. The same gray pixel gives about 0.5. A pair `[x, y]` gives `vec4f(x, y, 0, 1)`. |
| `array<f32>`, `array<vec2f>`, `array<vec3f>`, `array<color>` | | Indexed list. For `points[i]` the `i32` length is `pointsCount`, including [gaps](#gaps-in-a-shader-list). |

For `gray` and `map`, the default fills an unconnected texture.
A connected cable with no value gives a transparent texture.

Shader accepts up to 16 textures, including `gray` and `map`, and up to 8 lists.
The limit of 500 non-texture inputs counts each vector and each list once.

Each `output` declares an additional texture.
Assignments inside `draw` supply its pixel values.

| Declaration | Pixel value | Bytes per pixel |
| --- | --- | --- |
| `output glow: texture;` | Color with opacity | 8 |
| `output depth: f32;` | One number, as in `depth = d;` | 4 |
| `output flow: vec2f;` | Two numbers, as in `flow = fromMiddle(at);` | 8 |

Additional outputs share a limit of 24 bytes per pixel.
These three together use 20.
The `gray` and `map` types are input-only.

## Gaps in a shader list

A `null` item counts toward the length of a list.
Every component of the missing item is `NaN`.

With `input points: array<vec2f>;` and `[[2, 3], null, [4, 5]]`, `pointsCount` is 3.
Both components of `points[1]` are `NaN`, so `distance(points[i], at) < 10.0` is false for that point.

## Pixel functions

### draw(at)

Returns a `vec4f` for one pixel.
The argument `at` is a `vec2f` in pixels from the top left.
The first pixel’s center is `[0.5, 0.5]`.

`size` holds the width and height of the first input texture with a value.
Own size or a cable to Size overrides those dimensions.

| Function | Result |
| --- | --- |
| `look(texture, at)` | Gemma stretches the texture over the whole output and samples it at `at` in output pixels. To repeat it, use `look(image, fract(x) * size)` where each unit of `x` is one tile. |
| `fromMiddle(at)` | The same point in pixels from the center, with positive y up. |
| `toPixel(position)` | The point back in top-left pixel coordinates. |

`fromMiddle` and `toPixel` are available in Shader, [`pass`](#pass), and [Surface Shader](scenes.md#shade), all of which have a picture size.
Deform and Force have no picture coordinates.

The WGSL functions `toScreen(color)` and `toLight(color)` convert between linear light and screen color.
Both take and return a `vec4f`.
`brightnessOf(color)` takes a `vec4f` and returns an `f32`.

## Shaders in TypeScript

```ts
import type { Percent, Picture } from "@gemma/core";
import { pass } from "@gemma/graphics";

const code = `
  input image: texture;
  input amount: f32;
  fn draw(at: vec2f) -> vec4f {
    return look(image, at) * amount;
  }
`;

type Row = { image: Picture; amount: Percent };
type Result = { image: Picture };

export default class Fade {
  static meta = { name: "Fade" };
  amount = 0.5;
  execute({ image, amount }: Row): Result {
    return pass(code, { image, amount });
  }
}
```

### pass(code, inputs)

Runs Shader code from a node.
The function comes from `@gemma/graphics`.
Each input declaration has a corresponding key in `inputs`.

Fade takes its dimensions from the input texture.
An Amount of 0.5 halves both light and opacity.
An explicit `size: [width, height]` overrides the dimensions and is required for a shader with no texture inputs.

The result contains `image` and one texture per additional output.
For Disc, `pass(code, { radius, ink, size: [400, 400] })` supplies `image` and `glow`.
Both are pictures and can appear on a face in a [`screen`](display_and_fields.md#screen).

A `null` texture or a missing optional texture samples as transparent.
A `null` for another input, including a whole list, makes the result `null`.
A `null` item inside a list is a [gap](#gaps-in-a-shader-list).
