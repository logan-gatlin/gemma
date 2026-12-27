# Drawings

A drawing paints paths, the lines and curves of a shape, in layers from back to front.

```js drawn {"output":"seal"}
import { color, input } from "@gemma/core";
import { drawing, drawings, ellipse } from "@gemma/graphics";

export default {
  name: "Seal",
  inputs: { ink: input(color(), [0.8, 0.2, 0.1, 1]) },
  outputs: { seal: drawing() },
  execute({ ink }) {
    if (ink === null) return null;
    const path = ellipse({ width: 180, height: 180 });
    const fill = {
      gradient: "Linear", from: [0, -90], to: [0, 90],
      stops: [[0, 1, 0.7, 0.3, 1], [1, 1, 1, 1, 1]],
    };
    const stroke = { paint: ink, width: 8, dash: [16, 8] };
    const layers = [{ path, fill }, { path, stroke }];
    return { seal: drawings.from(layers) };
  },
};
```

The dashes should follow the rim of the disc. Change Ink and only the rim changes. Import the functions below from `@gemma/graphics`.

## Make a path

A path has the form `{ contours: [{ closed, knots }] }`. Each contour is one continuous line. For a hole, run an inner contour in the opposite direction to the outer one. Where a path crosses itself the interior stays filled.

| Function | Path |
| --- | --- |
| `polyline(points, closed?)` | Join points with straight segments. |
| `through(points, closed?)` | Follow the points with a smooth curve. |
| `rectangle({ position, width, height, cornerRadius })` | Center a rectangle at `position`, by default `[0, 0]`. |
| `ellipse({ position, width, height })` | Make a circle with equal dimensions or an ellipse with unequal ones. |
| `polygon({ position, width, height, sides, cornerRadius })` | Start with a corner at the top. |
| `line({ position, width, height })` | Draw from lower left to upper right. |
| `knot(place, into?, out?)` | Add a point to a contour. The two curve handles are offsets from the point. |
| `together(paths)` | Combine several paths into one. |

## Follow or change a path

### measure(path)

Get the total `length`, a function `at(distance)` and a function `slice(from, to)`.

For the midpoint use `const m = measure(path)` and read `m.at(m.length / 2).position`. Each sample gives `{ position, tangent, normal, distance }`. The tangent runs along the curve and the normal runs across it. Use `slice` to get a stretch of the path.

| Function | Result |
| --- | --- |
| `outline(path, { width, cap, join })` | The thick line as a closed path you can fill. |
| `dash(path, pattern, offset?)` | One contour per dash. |
| `flatten(path, tolerance?)` | A list of `{ closed, points }` for the contours. |
| `bounds(value)` | `[left, bottom, right, top]` of a path or drawing, or `null`. |
| `transformed(value, transform)` | A copy of a path or drawing with a [transform](scenes.md#transforms) applied. |

## Layers

Use [`drawing()`](types.md#drawing) for the port type and `drawings.from(layers)` for the value.

### drawings.from(layers)

Make a complete drawing from a list of layers, back to front. For each stroke, Gemma fills in any missing `cap`, `join`, `dash` and `offset`.

Each layer has a `path` and a `fill`, a `stroke` or both. Leave out `fill` for just an outline and `stroke` for just the interior. Only closed paths take a fill.

### fill

A color or a gradient. Each gradient stop begins with a fraction of the distance and continues with the color components.

For `"Linear"` the color changes along the line from `from` to `to`. For `"Radial"`, `from` is the center and `to` is a point on the rim.

### stroke

Supply `paint` and `width`. Paint takes the same values as a fill. You can set any of the following fields in `drawings.from`. The stroke on the cable has all four.

| Field | Values |
| --- | --- |
| `cap` | End each line with `"Flat"`, `"Round"` or `"Square"`. |
| `join` | Meet at corners with `"Sharp"`, `"Round"` or `"Cut"`. |
| `dash` | Alternate lengths of ink and gaps, such as `[16, 8]`. |
| `offset` | Shift the pattern along the line. |

### layersOf(drawing)

Get the layers with the pieces of each path combined into one path. A stroke already has its values when it arrives on a cable.

### paint(drawings, { width, height, scale, center })

Turn a list of drawings into a [texture](textures.md). Set its pixel dimensions, the number of pixels per drawing unit in `scale` and the point to put in the middle in `center`.

## Text as shapes

```js drawn {"output":"sign"}
import { input, string } from "@gemma/core";
import {
  assemble, cut, drawing, drawings, path, silhouette, typeset
} from "@gemma/graphics";

export default {
  name: "Lettering",
  inputs: { text: input(string(), "Open") },
  outputs: { sign: drawing(), outline: path() },
  execute({ text }) {
    if (text === null) return null;
    const layout = typeset({
      text, size: 72, weight: "Medium", align: "Center",
      position: [0, 0], tracking: 0, leading: 1.25,
    });
    const pieces = cut(layout, "Letters", [1, 0.8, 0.5, 1]);
    const letters = assemble(pieces);
    const outline = silhouette(pieces);
    const stroke = { paint: [0.1, 0.05, 0, 1], width: 2 };
    const layers = [...letters.layers, { path: outline, stroke }];
    return { sign: drawings.from(layers), outline };
  },
};
```

The last layer draws a dark line around the lettering. Use the Outline output for the same shape without paint.

### typeset(options)

Lay out text at a position and size. Set `weight` to `"Regular"`, `"Medium"` or `"Bold"` and `align` to `"Left"`, `"Center"` or `"Right"`. Use `tracking` for letter spacing and `leading` for line spacing.

| Function | Result |
| --- | --- |
| `cut(layout, by, color)` | Split into `"Letters"`, `"Words"` or `"Lines"`. Each piece has `text`, `position` and `drawing`. |
| `assemble(pieces)` | A drawing of all the pieces. |
| `silhouette(pieces)` | The pieces as one path. |
