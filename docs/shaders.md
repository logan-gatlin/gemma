# Shaders

Paste this program into the Shader node to draw a disc.

```plan wgsl drawn [{"settings":{"size":[400,400]},"output":"image"},{"settings":{"size":[400,400]},"output":"glow"}]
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

Set Size to 400 × 400. The main image should have an orange disc with a radius of 120 pixels. Glow fades from orange at the center to clear at 160 pixels. Both calculations multiply all four components because the result is [light with opacity](textures.md#light-and-opacity).

## Ports in WGSL

WGSL is a language for programs that run on the graphics card. Shader calls `draw` once per pixel. Put the declarations above `draw` and finish each one with `;`. One `name` line sets the title. An `input` line makes a port with a control.

Start each port name with a letter. Use `a` to `z`, `A` to `Z`, digits and `_`. Give each declaration a different name. Gemma reserves names starting with `gemma` in any mix of upper and lower case for its own code. Shader supplies `size` and the main output `image`. You can name an input `image` as in [Fade](#run-a-shader-from-javascript).

For a number or vector you can give a starting value, limits and a unit. A unit can be `%`, `°` or up to four letters. To describe any input, end the declaration with a comma and a sentence in double quotes.

| Input type | Example start | In the shader |
| --- | --- | --- |
| `f32` | `= 1` | A number that can have a fraction. |
| `i32` | `= 1` | A signed 32-bit integer. Use whole numbers for the start and limits. The input drops the fraction, so a rising value counts in steps. 2.9 gives 2 and −2.9 gives −2. |
| `bool` | `= true` | A boolean. |
| `vec2f`, `vec3f`, `vec4f` | `= 0, 0` for two components | A vector. |
| `color` | `= #ff8800` | A screen color converted to light. |
| `texture` | | Sample with `look(image, at)`. |
| `gray` | `= 1` | One number per pixel, its brightness in light. For an input named `depth` with a 50 % gray pixel, `look(depth, at).r` is about 0.21. |
| `map` | `= 1` | The numbers as painted. For the same gray pixel, `look(depth, at).r` is about 0.5. A pixel with two numbers `[x, y]` gives `vec4f(x, y, 0, 1)`. |
| `array<f32>`, `array<vec2f>`, `array<vec3f>`, `array<color>` | | For a list named `points` use `points[i]`. Gemma supplies `pointsCount`, an `i32` that includes [gaps](#gaps-in-a-shader-list). |

For `gray` and `map`, the starting value fills the texture when the input has no cable. A cable that brings `null` gives a clear texture.

Shader accepts up to 16 textures, including `gray` and `map`, and up to 8 lists. You can declare up to 500 inputs besides textures. Each vector or list counts once.

Each `output` line adds a texture. Assign a value to its name inside `draw`.

| Output line | What to assign at each pixel |
| --- | --- |
| `output glow: texture;` | A color with opacity, as in Disc. |
| `output depth: f32;` | One exact number, for example `depth = d;` in Disc. |
| `output flow: vec2f;` | Two exact numbers, for example `flow = fromMiddle(at);`. |

Use `gray` only for inputs. Extra outputs share 24 bytes per pixel. A `texture` or `vec2f` uses 8 bytes and an `f32` uses 4. For example, Glow, Depth and Flow together use 20 bytes.

## Gaps in a shader list

A [gap](lists.md#gaps) is a `null` item. It keeps its place and counts toward the length. Gemma puts `NaN` (“not a number”) in every component of that item.

For example, give `input points: array<vec2f>;` the list `[[2, 3], null, [4, 5]]`. Then `pointsCount` is 3 and both components of `points[1]` are `NaN`. A test such as `distance(points[i], at) < 10.0` skips that point because the comparison is false.

## Pixel functions

### draw(at)

Return a `vec4f` for one pixel. The argument `at` is a `vec2f` in pixels from the top left.

`size` holds the width and height. The output takes the size of the first input texture that has a value. To override it, choose Own size or connect a cable to Size. The center of the top left pixel is `[0.5, 0.5]`.

| Function | Result |
| --- | --- |
| `look(texture, at)` | The sampled color at this pixel. |
| `fromMiddle(at)` | The same point in pixels from the center, with positive y up. |
| `toPixel(position)` | The point back in top-left pixel coordinates. |

Use `fromMiddle` and `toPixel` in Shader, in [`pass`](#pass) and in [Surface Shader](#shade). For example, `fromMiddle(s.at)` gives the surface pixel’s position relative to the center of the picture. Deform and Force have no picture, so neither function is available there.

In WGSL use `toScreen(color)` to convert light to screen color, `toLight(color)` for the reverse and `brightnessOf(color)` to measure brightness. All three take a `vec4f`. The first two give a `vec4f` and the last gives an `f32`.

## Run a shader from JavaScript

```js
import { input, number, texture } from "@gemma/core";
import { pass } from "@gemma/graphics";

const code = `
  input image: texture;
  input amount: f32;
  fn draw(at: vec2f) -> vec4f {
    return look(image, at) * amount;
  }
`;

export default {
  name: "Fade",
  inputs: {
    image: texture(),
    amount: input(number({ min: 0, max: 1, unit: "%" }), 0.5),
  },
  outputs: { image: texture() },
  execute({ image, amount }) {
    if (image === null) return null;
    return pass(code, { image, amount });
  },
};
```

### pass(code, inputs)

Run Shader code with a value for each input line. Import `pass` from `@gemma/graphics`.

Fade takes its size from the input image. At Amount 0.5 it halves both the light and the opacity. To set the dimensions yourself, add `size: [width, height]` to the inputs. Supply `size` whenever there is no input texture to give the dimensions.

The result is `{ image }` plus one texture for each additional output. Declare the matching outputs on your node. To run the Disc code above, declare `outputs: { image: texture(), glow: texture() }` and call `pass(code, { radius, ink, size: [400, 400] })`. On a custom face, show a result with [`screen`](display.md#screen).

A `null` texture samples as transparent. So does `undefined` from a free optional texture input. A `null` for any other input, including a whole list, makes the entire result `null`. A `null` inside a list is a [gap](#gaps-in-a-shader-list).

## Meshes and particles

Deform, Surface Shader and Force have different entry functions. Use `look(texture, uv)` with coordinates from 0 to 1, starting at the bottom left. Leave out `output` lines. Gemma supplies the records below.

| Node | Function | Textures | Lists |
| --- | --- | --- | --- |
| Deform | `fn place(v: Vertex) -> vec3f` | 14 | 2 |
| Surface Shader | `fn shade(s: Surface) -> vec3f` | 11 | 3 |
| Force | `fn push(p: Particle) -> vec3f` | 12 | 4 |
| Force with neighbors | `fn meet(p: Particle, other: Particle) -> vec3f` | 12 | 3 |

### place(v)

Return the new position of a mesh vertex. Use `v.out` to move adjoining faces together. It is the shared outward direction where they meet.

`Vertex` has `position`, `normal` and `out` of type `vec3f`, `uv` of type `vec2f`, and `face` of type `u32`.

```wgsl
fn place(v: Vertex) -> vec3f {
  return v.position + 10.0 * v.out;
}
```

In Deform, this moves each corner of the [triangle](scenes.md) ten units toward you.

### shade(s)

Return light from a spot on a surface. Start with `s.lit` for the color under the lamps.

| Type in Surface | Fields |
| --- | --- |
| `vec3f` | `lit`, `color`, `normal`, `toEye`, `position` |
| `vec2f` | `uv`, `at` and `facing` (the normal as seen by the camera) |
| `f32` | `depth` |
| `u32` | `face`, `objectID` |

```wgsl
fn shade(s: Surface) -> vec3f {
  return s.lit * vec3f(1.0, 0.5, 0.0);
}
```

In Surface Shader, this keeps the red light, halves the green and removes the blue. Use `s.at` for the [pixel position](#pixel-functions) in the picture. To sample an image with `look(image, s.uv)`, give the [mesh](scenes.md#mesh-columns) a `uv` column.

### push(p)

Return a particle’s acceleration. A `Particle` has `position` and `velocity` of type `vec3f`, and `age` of type `f32` from 0 to 1.

```wgsl
fn push(p: Particle) -> vec3f {
  return vec3f(0.0, -100.0, 0.0);
}
```

In Force, a particle starting at rest with just this push moves downward at 100 units per second after one second.

### meet(p, other)

Return a push from one neighbor. Declare a number input named `reach` with type `f32`. Gemma averages the pushes from particles closer than `reach`. If you also define `push`, Gemma adds that acceleration to the average.

```wgsl
input reach: f32 = 50;
fn meet(p: Particle, other: Particle) -> vec3f {
  return other.position - p.position;
}
```

In Force, this pulls a particle toward the center of its neighbors. With neighbors 10 and 30 units to the right, the push is 20 units to the right. A neighbor exactly 50 units away has no effect.
